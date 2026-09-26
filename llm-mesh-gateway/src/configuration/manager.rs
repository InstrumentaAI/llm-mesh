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

/// Tracks initial loader completion so the manager knows when to enter periodic reload mode.
struct InitialLoadTracker {
    required: HashSet<&'static str>,
    loaded: RwLock<HashSet<&'static str>>,
}

impl InitialLoadTracker {
    fn is_complete(&self) -> bool {
        let loaded = self
            .loaded
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        self.required.is_subset(&loaded)
    }

    fn for_loaders(names: impl IntoIterator<Item = &'static str>) -> Self {
        Self {
            required: names.into_iter().collect(),
            loaded: RwLock::new(HashSet::new()),
        }
    }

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
    initial_loads: InitialLoadTracker,
    reload_interval: Duration,
}

/** Implements initial loading, retries, and periodic refresh. */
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

        let initial_loads = InitialLoadTracker::for_loaders(
            loaders
                .iter()
                .map(|loader| loader.name())
                .collect::<Vec<_>>(),
        );

        Ok(Self {
            loaders,
            initial_loads,
            reload_interval,
        })
    }

    /**
    Loads every registered domain and records each loader's first success.

    Loaders run sequentially in the first implementation to keep failure behavior simple.
    */
    pub async fn initial_load(&self) -> Result<(), ConfigurationManagerError> {
        let mut first_error = None;

        for loader in &self.loaders {
            match loader.load().await {
                Ok(()) => self.initial_loads.mark_loaded(loader.name()),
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

    Failed startup loads are retried. Snapshot providers independently expose whether they have
    published successfully for `AppState` readiness; after initial loading completes, individual
    refresh failures retain that domain's last-known-good snapshot.
    */
    pub async fn run(&self, mut shutdown: watch::Receiver<bool>) {
        if *shutdown.borrow() {
            return;
        }

        while !self.initial_loads.is_complete() {
            match self.initial_load().await {
                Ok(()) => info!("initial gateway configuration loaded"),
                Err(error) => {
                    warn!(error = %error, "initial gateway configuration load failed; retrying")
                }
            }

            if self.initial_loads.is_complete() {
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
