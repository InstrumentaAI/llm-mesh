use std::{net::SocketAddr, sync::Arc, time::Duration};

use thiserror::Error;
use tokio::sync::watch;
use tracing::info;

use crate::{
    app_state::AppState,
    configuration::{ConfigurationManager, ConfigurationManagerError},
    routes::router,
    stores::UsageStoreBuildError,
};

/**
Owns the gateway's configuration and HTTP-server lifecycle.

For example, `main` constructs one application and calls `run`; the application starts the
configuration manager, exposes its state through `/ready`, and then serves HTTP requests.
*/
pub struct GatewayApplication {
    state: AppState,
    configuration: Arc<ConfigurationManager>,
    address: SocketAddr,
}

/** Provides gateway construction and lifecycle orchestration. */
impl GatewayApplication {
    /**
    Creates an application from already constructed dependencies.

    The configuration manager's readiness state is installed into the application state so the
    HTTP endpoint and background worker observe the same value.
    */
    pub fn new(state: AppState, configuration: ConfigurationManager, address: SocketAddr) -> Self {
        let state = state.with_configuration_readiness(configuration.readiness());
        Self {
            state,
            configuration: Arc::new(configuration),
            address,
        }
    }

    /**
    Builds the currently available default gateway dependencies.

    Configuration-domain loaders are added here as their concrete storage sources are
    implemented; `main` remains unchanged when a new loader is registered.
    */
    pub async fn from_defaults(address: SocketAddr) -> Result<Self, GatewayApplicationError> {
        let state = AppState::from_defaults().await?;
        let configuration = ConfigurationManager::new(Vec::new(), Duration::from_secs(30))?;
        Ok(Self::new(state, configuration, address))
    }

    /**
    Runs configuration loading in the background and serves the gateway.

    The listener starts while readiness is false. The configuration manager changes readiness
    to true only after every registered loader completes its initial load.
    */
    pub async fn run(self) -> Result<(), GatewayApplicationError> {
        let listener = tokio::net::TcpListener::bind(self.address).await?;
        let app = router(self.state);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let configuration = Arc::clone(&self.configuration);
        let configuration_task = tokio::spawn(async move {
            configuration.run(shutdown_rx).await;
        });

        info!(
            bind_address = %self.address.ip(),
            port = self.address.port(),
            "llm-mesh gateway started"
        );

        let server_result = axum::serve(listener, app).await;
        let _ = shutdown_tx.send(true);
        configuration_task.await?;
        server_result?;
        Ok(())
    }
}

/** Failures encountered while constructing or running the gateway application. */
#[derive(Debug, Error)]
pub enum GatewayApplicationError {
    #[error(transparent)]
    UsageStore(#[from] UsageStoreBuildError),
    #[error(transparent)]
    Configuration(#[from] ConfigurationManagerError),
    #[error("gateway network operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("configuration task failed: {0}")]
    ConfigurationTask(#[from] tokio::task::JoinError),
}
