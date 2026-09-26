use std::{sync::Arc, time::Duration};

use tokio::{
    sync::watch,
    time::{Instant, MissedTickBehavior, interval_at},
};
use tracing::{info, warn};

use super::{ConfigurationLoader, ConfigurationManagerError};

/**
Owns the lifecycle of all independently loadable configuration domains.

For example, one manager can trigger authentication, routing, and model loaders at startup and
on the same periodic interval while each loader remains responsible for its own snapshot.
*/
pub struct ConfigurationManager {
    loaders: Vec<Arc<dyn ConfigurationLoader>>,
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

        Ok(Self {
            loaders,
            reload_interval,
        })
    }

    /**
    Loads every registered domain and returns the first failure after attempting them all.

    Loaders run sequentially in the first implementation to keep failure behavior simple.
    */
    pub async fn initial_load(&self) -> Result<(), ConfigurationManagerError> {
        let mut first_error = None;

        for loader in &self.loaders {
            match loader.load().await {
                Ok(()) => {}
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

    The manager attempts every loader immediately and retries failures during periodic refresh.
    Snapshot providers independently expose whether they have published successfully for
    `AppState` readiness.
    */
    pub async fn run(&self, mut shutdown: watch::Receiver<bool>) {
        if *shutdown.borrow() {
            return;
        }

        match self.initial_load().await {
            Ok(()) => info!("initial gateway configuration loaded"),
            Err(error) => {
                warn!(error = %error, "initial gateway configuration load failed; retrying during periodic refresh")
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
