use std::{sync::Arc, time::Duration};

use tokio::{
    sync::watch,
    task::JoinSet,
    time::{Instant, MissedTickBehavior, interval_at},
};
use tracing::{info, warn};

use super::{ConfigurationLoader, ConfigurationManagerError};

#[derive(Clone, Copy)]
enum LoadPhase {
    Initial,
    Refresh,
}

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
    Runs startup loading and periodic refresh until shutdown.

    The manager attempts every loader immediately and retries failures during periodic refresh.
    Snapshot providers independently expose whether they have published successfully for
    `AppState` readiness.
    */
    pub async fn run(&self, mut shutdown: watch::Receiver<bool>) {
        if *shutdown.borrow() {
            return;
        }

        self.load_all(LoadPhase::Initial).await;

        let mut ticker = interval_at(Instant::now() + self.reload_interval, self.reload_interval);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = ticker.tick() => self.load_all(LoadPhase::Refresh).await,
                result = shutdown.changed() => {
                    if result.is_err() || *shutdown.borrow() {
                        return;
                    }
                }
            }
        }
    }

    /** Starts every loader concurrently and logs each result for the current lifecycle phase. */
    async fn load_all(&self, phase: LoadPhase) {
        let mut tasks = JoinSet::new();

        for loader in &self.loaders {
            let loader = Arc::clone(loader);
            tasks.spawn(async move { (loader.name(), loader.load().await) });
        }

        while let Some(result) = tasks.join_next().await {
            match result {
                Ok((name, Ok(()))) => match phase {
                    LoadPhase::Initial => info!(loader = name, "initial configuration loaded"),
                    LoadPhase::Refresh => info!(loader = name, "configuration reloaded"),
                },
                Ok((name, Err(error))) => match phase {
                    LoadPhase::Initial => {
                        warn!(loader = name, error = %error, "initial configuration load failed; retrying during periodic refresh")
                    }
                    LoadPhase::Refresh => {
                        warn!(loader = name, error = %error, "configuration reload failed; retaining current snapshot")
                    }
                },
                Err(error) => match phase {
                    LoadPhase::Initial => {
                        warn!(error = %error, "initial configuration loader task failed; retrying during periodic refresh")
                    }
                    LoadPhase::Refresh => {
                        warn!(error = %error, "configuration reload task failed; retaining current snapshots")
                    }
                },
            }
        }
    }
}
