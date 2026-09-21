use std::{
    collections::HashSet,
    sync::{Arc, RwLock},
    time::Duration,
};

use tokio::{
    sync::watch,
    time::{Instant, MissedTickBehavior, interval_at},
};
use tracing::{info, warn};

use super::{ConfigurationLoader, ConfigurationManagerError};

/**
Stores whether every required configuration domain has completed an initial load.

For example, `/ready` returns `503` while authentication is still loading and returns `200`
after authentication and every other registered loader have succeeded.
*/
#[derive(Clone)]
pub struct ConfigurationReadiness {
    required: Arc<HashSet<&'static str>>,
    loaded: Arc<RwLock<HashSet<&'static str>>>,
}

impl Default for ConfigurationReadiness {
    fn default() -> Self {
        Self::new()
    }
}

/** Provides read access and manager-owned updates to configuration readiness. */
impl ConfigurationReadiness {
    /** Creates readiness in the not-ready state used during gateway startup. */
    pub fn new() -> Self {
        Self::for_loaders(["configuration"])
    }

    /** Creates readiness already set for contexts that have no managed configuration loaders. */
    pub fn ready() -> Self {
        Self::for_loaders([])
    }

    /** Returns true after all required loaders have completed successfully at least once. */
    pub fn is_ready(&self) -> bool {
        let loaded = self
            .loaded
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.required.is_subset(&loaded)
    }

    fn for_loaders(names: impl IntoIterator<Item = &'static str>) -> Self {
        Self {
            required: Arc::new(names.into_iter().collect()),
            loaded: Arc::new(RwLock::new(HashSet::new())),
        }
    }

    /** Marks one required configuration domain as successfully loaded. */
    fn mark_loaded(&self, name: &'static str) {
        self.loaded
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(name);
    }
}

/**
Owns the lifecycle of all independently loadable configuration domains.

For example, one manager can trigger authentication, routing, and model loaders at startup and
on the same periodic interval while each loader remains responsible for its own snapshot.
*/
pub struct ConfigurationManager {
    loaders: Vec<Arc<dyn ConfigurationLoader>>,
    readiness: ConfigurationReadiness,
    reload_interval: Duration,
}

/** Implements initial loading, readiness publication, and periodic refresh. */
impl ConfigurationManager {
    /**
    Creates a manager for the registered loaders.

    A zero reload interval is rejected because Tokio intervals require a positive duration.
    */
    pub fn new(
        loaders: Vec<Arc<dyn ConfigurationLoader>>,
        reload_interval: Duration,
    ) -> Result<Self, ConfigurationManagerError> {
        if reload_interval.is_zero() {
            return Err(ConfigurationManagerError::InvalidReloadInterval(
                reload_interval,
            ));
        }

        let readiness = ConfigurationReadiness::for_loaders(
            loaders
                .iter()
                .map(|loader| loader.name())
                .collect::<Vec<_>>(),
        );

        Ok(Self {
            loaders,
            readiness,
            reload_interval,
        })
    }

    /** Returns the shared state read by the gateway readiness endpoint. */
    pub fn readiness(&self) -> ConfigurationReadiness {
        self.readiness.clone()
    }

    /**
    Loads every registered domain and marks the gateway ready only when all succeed.

    Loaders run sequentially in the first implementation to keep failure behavior simple.
    */
    pub async fn initial_load(&self) -> Result<(), ConfigurationManagerError> {
        let mut first_error = None;

        for loader in &self.loaders {
            match loader.load().await {
                Ok(()) => self.readiness.mark_loaded(loader.name()),
                Err(source) => {
                    let error = ConfigurationManagerError::Loader {
                        name: loader.name(),
                        source,
                    };
                    warn!(loader = loader.name(), error = %error, "initial configuration load failed");
                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                }
            }
        }

        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /**
    Runs startup loading and periodic refresh until shutdown.

    Failed startup loads leave readiness false and are retried. After readiness becomes true,
    individual refresh failures retain that domain's last-known-good snapshot and do not make the
    gateway immediately unready.
    */
    pub async fn run(&self, mut shutdown: watch::Receiver<bool>) {
        if *shutdown.borrow() {
            return;
        }

        while !self.readiness.is_ready() {
            match self.initial_load().await {
                Ok(()) => info!("initial gateway configuration loaded"),
                Err(error) => {
                    warn!(error = %error, "initial gateway configuration load failed; retrying")
                }
            }

            if self.readiness.is_ready() {
                break;
            }

            if wait_for_tick_or_shutdown(self.reload_interval, &mut shutdown).await {
                return;
            }
        }

        let mut ticker = interval_at(Instant::now() + self.reload_interval, self.reload_interval);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = ticker.tick() => self.reload_all().await,
                result = shutdown.changed() => {
                    if result.is_err() || *shutdown.borrow() {
                        return;
                    }
                }
            }
        }
    }

    /** Triggers every domain independently, retaining failed domains' active snapshots. */
    async fn reload_all(&self) {
        for loader in &self.loaders {
            match loader.load().await {
                Ok(()) => info!(loader = loader.name(), "configuration reloaded"),
                Err(error) => {
                    warn!(loader = loader.name(), error = %error, "configuration reload failed; retaining current snapshot")
                }
            }
        }
    }
}

/** Waits for the next startup retry or returns true when shutdown is requested. */
async fn wait_for_tick_or_shutdown(
    duration: Duration,
    shutdown: &mut watch::Receiver<bool>,
) -> bool {
    tokio::select! {
        _ = tokio::time::sleep(duration) => false,
        result = shutdown.changed() => result.is_err() || *shutdown.borrow(),
    }
}
