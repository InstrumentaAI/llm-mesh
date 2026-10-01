use std::{future::IntoFuture, net::SocketAddr, sync::Arc, time::Duration};

use thiserror::Error;
use tokio::sync::{oneshot, watch};
use tracing::{info, warn};

use crate::{
    app_state::AppState,
    configuration::{ConfigurationManager, ConfigurationManagerError},
    routes::router,
    stores::UsageStoreBuildError,
};

/**
How long shutdown waits for in-flight requests before abandoning them.

Shorter than the 30 seconds orchestrators commonly allow, so the process ends on its own terms
rather than being killed. It is also shorter than a provider call's own timeout, so shutdown
will cut off requests that had time left; that is unavoidable while the grace period is the
shorter of the two, and it is why the worker is stopped before the drain rather than after it.
*/
const DRAIN_DEADLINE: Duration = Duration::from_secs(20);

/**
How long shutdown waits for the configuration worker after the drain ends.

The worker checks for shutdown between reloads, so a load already in flight runs to
completion, and loads have no timeout of their own. Bounding the wait keeps a hung source from
undoing the bound on the drain. Together with [`DRAIN_DEADLINE`] this stays inside the 30
seconds orchestrators commonly allow.
*/
const WORKER_STOP_DEADLINE: Duration = Duration::from_secs(5);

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

        // Shutdown runs in two phases so each one is visible here rather than implied.
        // Draining starts only once `drain_tx` fires, which lets the first signal stop the
        // configuration worker before the drain rather than after it.
        let (drain_tx, drain_rx) = oneshot::channel();
        // `into_future` because the server is polled in two places below; it implements
        // `IntoFuture` rather than `Future`, so `.await` alone would not allow that.
        let server = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = drain_rx.await;
            })
            .into_future();
        tokio::pin!(server);

        let server_result = tokio::select! {
            // Serving happens here: `select!` polls this branch, which is what drives the
            // accept loop. It cannot actually complete first -- `serve` returns only once
            // its shutdown future does, and that waits on `drain_tx`, which only the arm
            // below sends on.
            result = &mut server => result,
            () = shutdown_signal() => {
                // Phase one. The worker stops now, so a rolling restart cannot kill it
                // mid-reload while requests are still draining.
                let _ = shutdown_tx.send(true);
                let _ = drain_tx.send(());

                // Phase two. Draining has no deadline of its own and a caller can raise a
                // single request's timeout, so it is abandoned on a second signal or at
                // DRAIN_DEADLINE. Abandoning it stops *waiting*; it does not itself end
                // in-flight connections, because axum runs each on its own task. Those end
                // when the runtime shuts down as `main` returns. Keeping this a normal
                // return is what lets destructors run and logs flush.
                tokio::select! {
                    result = &mut server => result,
                    () = shutdown_signal() => {
                        warn!("second shutdown signal received; abandoning the drain");
                        Ok(())
                    }
                    () = tokio::time::sleep(DRAIN_DEADLINE) => {
                        warn!(
                            deadline_seconds = DRAIN_DEADLINE.as_secs(),
                            "requests still in flight at the shutdown deadline; abandoning the drain"
                        );
                        Ok(())
                    }
                }
            }
        };

        // Harmless when phase one already sent, and keeps the worker from outliving this
        // function if `serve` ever gains a path that returns without one.
        let _ = shutdown_tx.send(true);

        // The worker only observes shutdown between reloads, and a load has no timeout of
        // its own, so a hung source would otherwise block here for as long as it hangs --
        // undoing the bound placed on the drain above. Past the deadline the handle is
        // dropped, leaving the task to the runtime.
        match tokio::time::timeout(WORKER_STOP_DEADLINE, configuration_task).await {
            Ok(joined) => joined?,
            Err(_) => warn!(
                deadline_seconds = WORKER_STOP_DEADLINE.as_secs(),
                "configuration worker did not stop within the deadline; abandoning it"
            ),
        }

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

/**
Completes when the process is asked to terminate.

Without this the server only returns on an accept-layer error, so the configuration worker is
never signalled and a rolling restart kills it mid-reload.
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
