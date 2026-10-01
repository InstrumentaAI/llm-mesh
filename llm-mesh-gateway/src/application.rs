use std::{future::IntoFuture, net::SocketAddr, sync::Arc, time::Duration};

use thiserror::Error;
use tokio::sync::{oneshot, watch};
use tracing::{error, info, warn};

use crate::{
    app_state::AppState,
    configuration::{ConfigurationManager, ConfigurationManagerError},
    routes::router,
    stores::UsageStoreBuildError,
};

/**
How long shutdown waits for in-flight requests before abandoning them.

Shorter than the 30 seconds orchestrators commonly allow, so the process ends on its own terms
rather than being killed. That also makes it shorter than a provider call's own timeout, so
shutdown will cut off requests that had time left; unavoidable while the grace period is the
shorter of the two.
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
        let state = AppState::from_defaults().await?;
        let configuration = ConfigurationManager::new(Vec::new(), Duration::from_secs(30))?;
        Ok(Self::new(state, configuration, address))
    }

    /**
    Runs configuration loading in the background and serves the gateway.

    The listener starts while readiness is false; each configuration domain reports ready once
    it has published a snapshot. Serving ends on `SIGINT` or `SIGTERM`, or if the configuration
    worker stops on its own, which it only does by failing.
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

        // Draining starts only when `drain_tx` fires, which is what lets the worker be
        // stopped first rather than after the drain.
        let (drain_tx, drain_rx) = oneshot::channel();
        // `into_future` because the server is polled in two places below; it implements
        // `IntoFuture` rather than `Future`, so `.await` alone would not allow that.
        let server = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = drain_rx.await;
            })
            .into_future();
        tokio::pin!(server, configuration_task);

        // The server branch below is what actually runs the gateway: a future does nothing
        // until something polls it, and `select!` polls every branch. Remove that branch and
        // the gateway stops answering requests.
        //
        // It is never the branch that finishes, though. `serve` returns only once the future
        // given to `with_graceful_shutdown` completes, and that one waits on `drain_rx`,
        // which nothing sends to until further down.
        let stop = tokio::select! {
            result = &mut server => return result.map_err(GatewayApplicationError::from),
            joined = &mut configuration_task => Stop::WorkerEnded(joined),
            () = shutdown_signal() => Stop::Signalled,
        };

        if let Stop::WorkerEnded(_) = &stop {
            // The worker runs until it is told to stop, and it has not been told yet, so
            // getting here means it panicked or returned early. Nothing else loads
            // configuration, so carrying on would mean serving whatever snapshot is already
            // in memory for as long as the pod lives, with no way to update it. Shut down
            // instead and let the orchestrator start a replacement.
            error!("configuration worker stopped before shutdown; shutting the gateway down");
        }

        // Stop the worker before draining rather than after. Draining waits for in-flight
        // requests and a request waiting on a provider can outlast the grace period, so
        // signalling afterwards would leave the worker to be killed mid-reload.
        let _ = shutdown_tx.send(true);
        let _ = drain_tx.send(());

        // Draining has no deadline of its own and a caller can raise a single request's
        // timeout, so it is abandoned on a second signal or at DRAIN_DEADLINE. Abandoning
        // stops *waiting*; it does not itself end in-flight connections, because axum runs
        // each on its own task. Those end when the runtime shuts down as `main` returns.
        let server_result = tokio::select! {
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
        };
        server_result?;

        // The worker is not waited on here. Its state is in memory and the process is about
        // to exit, so there is nothing to finish; waiting would only let a hung load hold
        // shutdown open past the deadline the drain just respected.
        match stop {
            Stop::Signalled => Ok(()),
            Stop::WorkerEnded(joined) => {
                joined?;
                Err(GatewayApplicationError::ConfigurationWorkerStopped)
            }
        }
    }
}

/// Why [`GatewayApplication::run`] left its serving loop.
enum Stop {
    /// The process was asked to terminate.
    Signalled,
    /// The configuration worker ended on its own, which it only does by failing.
    WorkerEnded(Result<(), tokio::task::JoinError>),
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
    #[error("the configuration worker stopped before shutdown")]
    ConfigurationWorkerStopped,
}

/**
Completes when the process is asked to terminate.

`axum::serve` never completes on its own, so without a signal to wait on there is nothing to
end the serving loop: in-flight requests are killed with the process and the configuration
worker is never told to stop.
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
