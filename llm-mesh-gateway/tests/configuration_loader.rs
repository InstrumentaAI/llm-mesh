use std::{
    collections::VecDeque,
    error::Error as _,
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use axum::http::{HeaderMap, HeaderValue, header::AUTHORIZATION};
use llm_mesh_gateway::{
    configuration::{
        AuthenticationConfigurationLoader, ClientAuthenticationSource, ConfigurationLoader,
        ConfigurationLoaderError, ConfigurationManager, ConfigurationManagerError,
        ConfigurationSourceError,
    },
    services::{
        ApiKeyAuthenticationService, AuthenticationService, InMemoryClientIdentityProvider,
        RawClientAuthenticationRecord, RawClientAuthenticationSnapshot,
    },
};
use sha2::{Digest, Sha256};
use tokio::sync::{Notify, watch};
use uuid::Uuid;

const FIRST_KEY: &str = "llm_mesh_first_configuration_key";
const SECOND_KEY: &str = "llm_mesh_second_configuration_key";

struct FakeClientAuthenticationSource {
    results: Mutex<VecDeque<Result<RawClientAuthenticationSnapshot, ConfigurationSourceError>>>,
    loaded: Notify,
}

struct FakeConfigurationLoader {
    name: &'static str,
    results: Mutex<VecDeque<bool>>,
    loads: AtomicUsize,
}

impl FakeConfigurationLoader {
    fn new(name: &'static str, results: impl IntoIterator<Item = bool>) -> Self {
        Self {
            name,
            results: Mutex::new(results.into_iter().collect()),
            loads: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl ConfigurationLoader for FakeConfigurationLoader {
    fn name(&self) -> &'static str {
        self.name
    }

    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        self.loads.fetch_add(1, Ordering::Relaxed);
        let succeeds = self
            .results
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pop_front()
            .unwrap_or(true);

        if succeeds {
            Ok(())
        } else {
            Err(ConfigurationLoaderError::Source(
                ConfigurationSourceError::unavailable(io::Error::other("configured failure")),
            ))
        }
    }
}

impl FakeClientAuthenticationSource {
    fn new(
        results: impl IntoIterator<
            Item = Result<RawClientAuthenticationSnapshot, ConfigurationSourceError>,
        >,
    ) -> Self {
        Self {
            results: Mutex::new(results.into_iter().collect()),
            loaded: Notify::new(),
        }
    }
}

#[async_trait]
impl ClientAuthenticationSource for FakeClientAuthenticationSource {
    async fn load_clients(
        &self,
    ) -> Result<RawClientAuthenticationSnapshot, ConfigurationSourceError> {
        let result = self
            .results
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pop_front()
            .unwrap_or_else(|| {
                Err(ConfigurationSourceError::unavailable(io::Error::other(
                    "fake source has no queued result",
                )))
            });
        self.loaded.notify_waiters();
        result
    }
}

fn raw_snapshot(api_key: &str, client_id: u128) -> RawClientAuthenticationSnapshot {
    RawClientAuthenticationSnapshot {
        clients: vec![RawClientAuthenticationRecord {
            id: Uuid::from_u128(client_id),
            name: format!("client-{client_id}"),
            client_type: "service".to_owned(),
            status: "active".to_owned(),
            client_api_key_hash: Sha256::digest(api_key.as_bytes()).to_vec(),
            expires_at: None,
            revoked_at: None,
        }],
    }
}

fn bearer_headers(api_key: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {api_key}")).unwrap(),
    );
    headers
}

fn loader(
    source: Arc<dyn ClientAuthenticationSource>,
    provider: Arc<InMemoryClientIdentityProvider>,
) -> AuthenticationConfigurationLoader {
    AuthenticationConfigurationLoader::new(source, provider)
}

#[tokio::test]
async fn initial_load_publishes_a_valid_snapshot() {
    let source = Arc::new(FakeClientAuthenticationSource::new([Ok(raw_snapshot(
        FIRST_KEY, 1,
    ))]));
    let provider = Arc::new(InMemoryClientIdentityProvider::new(Default::default()));
    let service = ApiKeyAuthenticationService::new(provider.clone());
    let loader = loader(source, provider);

    loader.load().await.unwrap();

    let authenticated = service
        .authenticate(&bearer_headers(FIRST_KEY))
        .await
        .unwrap();
    assert_eq!(authenticated.id, Uuid::from_u128(1));
}

#[tokio::test]
async fn initial_load_returns_source_failures() {
    let source = Arc::new(FakeClientAuthenticationSource::new([Err(
        ConfigurationSourceError::unavailable(io::Error::other("PostgreSQL unavailable")),
    )]));
    let provider = Arc::new(InMemoryClientIdentityProvider::new(Default::default()));
    let loader = loader(source, provider);

    let error = loader.load().await.err().unwrap();

    assert!(matches!(error, ConfigurationLoaderError::Source(_)));
}

#[tokio::test]
async fn initial_load_returns_snapshot_validation_failures() {
    let mut invalid = raw_snapshot(FIRST_KEY, 1);
    invalid.clients[0].status = "unknown".to_owned();
    let source = Arc::new(FakeClientAuthenticationSource::new([Ok(invalid)]));
    let provider = Arc::new(InMemoryClientIdentityProvider::new(Default::default()));
    let loader = loader(source, provider);

    let error = loader.load().await.err().unwrap();

    assert!(matches!(
        error,
        ConfigurationLoaderError::InvalidSnapshot(_)
    ));
}

#[tokio::test]
async fn successful_reload_replaces_the_active_snapshot() {
    let source = Arc::new(FakeClientAuthenticationSource::new([
        Ok(raw_snapshot(FIRST_KEY, 1)),
        Ok(raw_snapshot(SECOND_KEY, 2)),
    ]));
    let provider = Arc::new(InMemoryClientIdentityProvider::new(Default::default()));
    let service = ApiKeyAuthenticationService::new(provider.clone());
    let loader = loader(source, provider);

    loader.load().await.unwrap();
    loader.load().await.unwrap();

    assert!(
        service
            .authenticate(&bearer_headers(FIRST_KEY))
            .await
            .is_err()
    );
    assert!(
        service
            .authenticate(&bearer_headers(SECOND_KEY))
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn failed_reload_retains_the_last_known_good_snapshot() {
    let source = Arc::new(FakeClientAuthenticationSource::new([
        Ok(raw_snapshot(FIRST_KEY, 1)),
        Err(ConfigurationSourceError::unavailable(io::Error::other(
            "PostgreSQL unavailable",
        ))),
    ]));
    let provider = Arc::new(InMemoryClientIdentityProvider::new(Default::default()));
    let service = ApiKeyAuthenticationService::new(provider.clone());
    let loader = loader(source, provider);

    loader.load().await.unwrap();
    assert!(loader.load().await.is_err());

    assert!(
        service
            .authenticate(&bearer_headers(FIRST_KEY))
            .await
            .is_ok()
    );
}

#[test]
fn rejects_a_zero_reload_interval() {
    let source = Arc::new(FakeClientAuthenticationSource::new([]));
    let provider = Arc::new(InMemoryClientIdentityProvider::new(Default::default()));

    let auth_loader = Arc::new(AuthenticationConfigurationLoader::new(source, provider));
    let result = ConfigurationManager::new(vec![auth_loader], Duration::ZERO);

    assert!(matches!(
        result,
        Err(ConfigurationManagerError::InvalidReloadInterval(duration))
            if duration == Duration::ZERO
    ));
}

#[test]
fn source_errors_preserve_their_category_and_original_cause() {
    let error = ConfigurationSourceError::query(io::Error::other("relation clients is missing"));

    assert!(matches!(&error, ConfigurationSourceError::Query { .. }));
    assert_eq!(error.to_string(), "configuration source query failed");
    assert_eq!(
        error.source().map(ToString::to_string),
        Some("relation clients is missing".to_owned())
    );
}

#[tokio::test]
async fn initial_load_attempts_every_domain_and_retries_failures() {
    let authentication = Arc::new(FakeConfigurationLoader::new(
        "authentication",
        [false, true],
    ));
    let routing = Arc::new(FakeConfigurationLoader::new("routing", [true, true]));
    let manager = ConfigurationManager::new(
        vec![authentication.clone(), routing.clone()],
        Duration::from_secs(30),
    )
    .unwrap();

    assert!(manager.initial_load().await.is_err());
    assert_eq!(authentication.loads.load(Ordering::Relaxed), 1);
    assert_eq!(routing.loads.load(Ordering::Relaxed), 1);

    manager.initial_load().await.unwrap();
    assert_eq!(authentication.loads.load(Ordering::Relaxed), 2);
    assert_eq!(routing.loads.load(Ordering::Relaxed), 2);
}

#[tokio::test]
async fn periodic_loader_reloads_and_stops_on_shutdown() {
    let source = Arc::new(FakeClientAuthenticationSource::new([
        Ok(raw_snapshot(FIRST_KEY, 1)),
        Ok(raw_snapshot(SECOND_KEY, 2)),
    ]));
    let provider = Arc::new(InMemoryClientIdentityProvider::new(Default::default()));
    let service = ApiKeyAuthenticationService::new(provider.clone());
    let loader = Arc::new(loader(source.clone(), provider));
    let manager =
        Arc::new(ConfigurationManager::new(vec![loader], Duration::from_millis(10)).unwrap());
    manager.initial_load().await.unwrap();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let worker = tokio::spawn({
        let manager = Arc::clone(&manager);
        async move { manager.run(shutdown_rx).await }
    });

    tokio::time::timeout(Duration::from_secs(1), source.loaded.notified())
        .await
        .unwrap();

    assert!(
        service
            .authenticate(&bearer_headers(SECOND_KEY))
            .await
            .is_ok()
    );
    shutdown_tx.send(true).unwrap();
    tokio::time::timeout(Duration::from_secs(1), worker)
        .await
        .unwrap()
        .unwrap();
}
