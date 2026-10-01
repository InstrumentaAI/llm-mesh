use std::{env, net::SocketAddr, sync::Arc, time::Duration};

use thiserror::Error;
use tokio::sync::watch;
use tracing::info;

use crate::{
    app_state::{AppState, ConfigurationSnapshotProviders},
    configuration::{
        AuthenticationConfigurationLoader, ConfigurationLoader, ConfigurationManager,
        ConfigurationManagerError,
    },
    routes::router,
    stores::{
        ConfigurationStore, ConfigurationStoreError, PostgresConfigurationStore,
        UsageStoreBuildError,
    },
};

const DATABASE_URL_ENV: &str = "DATABASE_URL";
const CONFIGURATION_RELOAD_INTERVAL: Duration = Duration::from_secs(30);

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

    The application state reads readiness from the snapshot providers used by request services.
    */
    pub fn new(state: AppState, configuration: ConfigurationManager, address: SocketAddr) -> Self {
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
        let database_url = env::var(DATABASE_URL_ENV)?;
        let store: Arc<dyn ConfigurationStore> = Arc::new(
            PostgresConfigurationStore::connect_lazy(&database_url)
                .map_err(GatewayApplicationError::ConfigurationStore)?,
        );
        let snapshots = ConfigurationSnapshotProviders::default();
        let authentication_loader: Arc<dyn ConfigurationLoader> = Arc::new(
            AuthenticationConfigurationLoader::from_store(store, snapshots.client_identities()),
        );
        let configuration =
            ConfigurationManager::new(vec![authentication_loader], CONFIGURATION_RELOAD_INTERVAL)?;
        let state = AppState::from_defaults_with_configuration(snapshots).await?;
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
    #[error("failed to load DATABASE_URL: {0}")]
    DatabaseUrl(#[from] env::VarError),
    #[error("failed to initialize PostgreSQL configuration store: {0}")]
    ConfigurationStore(#[source] ConfigurationStoreError),
    #[error(transparent)]
    UsageStore(#[from] UsageStoreBuildError),
    #[error(transparent)]
    Configuration(#[from] ConfigurationManagerError),
    #[error("gateway network operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("configuration task failed: {0}")]
    ConfigurationTask(#[from] tokio::task::JoinError),
}
