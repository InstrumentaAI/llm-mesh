use std::{future::IntoFuture, net::SocketAddr, sync::Arc, time::Duration};

use thiserror::Error;
use tokio::sync::{oneshot, watch};
use tracing::{info, warn};

use crate::{
    app_state::{AppState, ConfigurationSnapshotProviders},
    configuration::{
        AuthenticationConfigurationLoader, BudgetPolicyConfigurationLoader, ConfigurationLoader,
        ConfigurationManager, ConfigurationManagerError, ModelCatalogConfigurationLoader,
        ModelPermissionConfigurationLoader, ProviderConfigurationLoader,
        RateLimitPolicyConfigurationLoader,
    },
    routes::router,
    services::BudgetPolicyService,
    stores::{
        ConfigurationStore, PostgresConfigurationStore, PostgresConfigurationStoreBuildError,
        UsageStoreBuildError, default_usage_store,
    },
};

const CONFIGURATION_RELOAD_INTERVAL: Duration = Duration::from_secs(30);

/**
How long shutdown waits for in-flight requests before abandoning them.

Shorter than the 30-second termination grace period, so the process exits before it is killed.
This also makes it shorter than the 60-second provider timeout, so slow requests can be cut off.
*/
const DRAIN_DEADLINE: Duration = Duration::from_secs(20);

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
        let store: Arc<dyn ConfigurationStore> = Arc::new(PostgresConfigurationStore::from_env()?);
        let usage_store = default_usage_store().await?;
        let snapshots = ConfigurationSnapshotProviders::default();
        let budget_policy_service = Arc::new(BudgetPolicyService::new(Arc::clone(&usage_store)));

        // Routing currently contains aliases only. Until aliases have durable storage, an empty
        // snapshot is the complete valid routing configuration.
        snapshots.model_routing().replace(Default::default());

        let authentication_loader: Arc<dyn ConfigurationLoader> =
            Arc::new(AuthenticationConfigurationLoader::from_store(
                Arc::clone(&store),
                snapshots.client_identities(),
            ));
        let model_catalog_loader: Arc<dyn ConfigurationLoader> =
            Arc::new(ModelCatalogConfigurationLoader::from_store(
                Arc::clone(&store),
                snapshots.model_catalog(),
            ));
        let model_permission_loader: Arc<dyn ConfigurationLoader> =
            Arc::new(ModelPermissionConfigurationLoader::from_store(
                Arc::clone(&store),
                snapshots.model_permissions(),
            ));
        let rate_limit_policy_loader: Arc<dyn ConfigurationLoader> =
            Arc::new(RateLimitPolicyConfigurationLoader::from_store(
                Arc::clone(&store),
                snapshots.rate_limit_policies(),
            ));
        let provider_configuration_loader: Arc<dyn ConfigurationLoader> =
            Arc::new(ProviderConfigurationLoader::from_store(
                Arc::clone(&store),
                snapshots.provider_configurations(),
            ));
        let budget_policy_loader: Arc<dyn ConfigurationLoader> = Arc::new(
            BudgetPolicyConfigurationLoader::from_store(store, budget_policy_service.clone()),
        );
        let configuration = ConfigurationManager::new(
            vec![
                authentication_loader,
                model_catalog_loader,
                model_permission_loader,
                rate_limit_policy_loader,
                provider_configuration_loader,
                budget_policy_loader,
            ],
            CONFIGURATION_RELOAD_INTERVAL,
        )?;
        let state =
            AppState::from_defaults_with_configuration_and_usage_store(snapshots, usage_store)
                .with_budget_policy_service(budget_policy_service);
        Ok(Self::new(state, configuration, address))
    }

    /**
    Runs configuration loading in the background and serves the gateway.

    The listener starts while readiness is false; each configuration domain reports ready once
    it has published a snapshot. Serving ends on `SIGINT` or `SIGTERM`, after in-flight requests
    finish or DRAIN_DEADLINE passes.
    */
    pub async fn run(self) -> Result<(), GatewayApplicationError> {
        let listener = tokio::net::TcpListener::bind(self.address).await?;
        let app = router(self.state);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let configuration = Arc::clone(&self.configuration);
        tokio::spawn(async move {
            configuration.run(shutdown_rx).await;
        });

        info!(
            bind_address = %self.address.ip(),
            port = self.address.port(),
            "llm-mesh gateway started"
        );

        let (drain_tx, drain_rx) = oneshot::channel();
        // `into_future` so the server can be polled by both `select!`s below.
        let server = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = drain_rx.await;
            })
            .into_future();
        tokio::pin!(server);

        // Polling `server` here is what serves requests until a signal arrives. It cannot
        // complete first: it only returns after `drain_tx` fires, which happens below.
        tokio::select! {
            result = &mut server => return result.map_err(GatewayApplicationError::from),
            () = shutdown_signal() => {}
        }

        // The configuration worker is told to stop but not waited on: its state is in memory
        // and the process is about to exit, so there is nothing for it to finish.
        let _ = shutdown_tx.send(true);
        let _ = drain_tx.send(());

        // Stop waiting for in-flight requests on a second signal or at DRAIN_DEADLINE. Any
        // still running end when the runtime shuts down as `main` returns.
        tokio::select! {
            result = &mut server => result?,
            () = shutdown_signal() => {
                warn!("second shutdown signal received; abandoning the drain");
            }
            () = tokio::time::sleep(DRAIN_DEADLINE) => {
                warn!(
                    deadline_seconds = DRAIN_DEADLINE.as_secs(),
                    "requests still in flight at the shutdown deadline; abandoning the drain"
                );
            }
        }
        Ok(())
    }
}

/** Failures encountered while constructing or running the gateway application. */
#[derive(Debug, Error)]
pub enum GatewayApplicationError {
    #[error(transparent)]
    ConfigurationStore(#[from] PostgresConfigurationStoreBuildError),
    #[error(transparent)]
    UsageStore(#[from] UsageStoreBuildError),
    #[error(transparent)]
    Configuration(#[from] ConfigurationManagerError),
    #[error("gateway network operation failed: {0}")]
    Io(#[from] std::io::Error),
}

/**
Completes when the process is asked to terminate.

Handling these signals replaces their default of killing the process, which is why the drain
in [`GatewayApplication::run`] has its own deadline.
*/
async fn shutdown_signal() {
    let interrupt = async {
        tokio::signal::ctrl_c()
            .await
            .expect("installing the interrupt handler succeeds");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("installing the terminate handler succeeds")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}
