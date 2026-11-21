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
    stores::{
        ConfigurationStore, ConfigurationStoreError, StoredBudgetPolicyRecord,
        StoredClientAuthenticationRecord, StoredModelCatalogRecord, StoredModelPermissionRecord,
        StoredProviderConfigurationRecord, StoredRateLimitPolicyRecord,
    },
};
use sha2::{Digest, Sha256};
use tokio::sync::{Barrier, watch};
use uuid::Uuid;

const FIRST_KEY: &str = "llm_mesh_first_configuration_key";
const SECOND_KEY: &str = "llm_mesh_second_configuration_key";

struct FakeClientAuthenticationSource {
    results: Mutex<VecDeque<Result<RawClientAuthenticationSnapshot, ConfigurationSourceError>>>,
}

struct FakeConfigurationLoader {
    name: &'static str,
    results: Mutex<VecDeque<bool>>,
    loads: AtomicUsize,
}

struct BarrierConfigurationLoader {
    name: &'static str,
    barrier: Arc<Barrier>,
}

struct FakeConfigurationStore {
    clients: Mutex<Option<Result<Vec<StoredClientAuthenticationRecord>, ConfigurationStoreError>>>,
}

impl FakeConfigurationStore {
    fn new(
        clients: Result<Vec<StoredClientAuthenticationRecord>, ConfigurationStoreError>,
    ) -> Self {
        Self {
            clients: Mutex::new(Some(clients)),
        }
    }
}

#[async_trait]
impl ConfigurationStore for FakeConfigurationStore {
    async fn list_clients(
        &self,
    ) -> Result<Vec<StoredClientAuthenticationRecord>, ConfigurationStoreError> {
        self.clients
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
            .unwrap_or_else(|| {
                Err(ConfigurationStoreError::unavailable(io::Error::other(
                    "fake store has no queued result",
                )))
            })
    }

    async fn load_model_catalog(
        &self,
    ) -> Result<Vec<StoredModelCatalogRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_budget_policies(
        &self,
    ) -> Result<Vec<StoredBudgetPolicyRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_model_permissions(
        &self,
    ) -> Result<Vec<StoredModelPermissionRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_rate_limit_policies(
        &self,
    ) -> Result<Vec<StoredRateLimitPolicyRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }

    async fn load_provider_configurations(
        &self,
    ) -> Result<Vec<StoredProviderConfigurationRecord>, ConfigurationStoreError> {
        Ok(Vec::new())
    }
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

#[async_trait]
impl ConfigurationLoader for BarrierConfigurationLoader {
    fn name(&self) -> &'static str {
        self.name
    }

    async fn load(&self) -> Result<(), ConfigurationLoaderError> {
        self.barrier.wait().await;
        Ok(())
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
        }
    }
}

#[async_trait]
impl ClientAuthenticationSource for FakeClientAuthenticationSource {
    async fn load_clients(
        &self,
    ) -> Result<RawClientAuthenticationSnapshot, ConfigurationSourceError> {
        self.results
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .pop_front()
            .unwrap_or_else(|| {
                Err(ConfigurationSourceError::unavailable(io::Error::other(
                    "fake source has no queued result",
                )))
            })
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

fn stored_client(api_key: &str, client_id: u128) -> StoredClientAuthenticationRecord {
    StoredClientAuthenticationRecord {
        id: Uuid::from_u128(client_id),
        name: format!("client-{client_id}"),
        client_type: "service".to_owned(),
        status: "active".to_owned(),
        client_api_key_hash: Sha256::digest(api_key.as_bytes()).to_vec(),
        expires_at: None,
        revoked_at: None,
    }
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
async fn store_backed_loader_publishes_a_valid_snapshot() {
    let store = Arc::new(FakeConfigurationStore::new(Ok(vec![stored_client(
        FIRST_KEY, 1,
    )])));
    let provider = Arc::new(InMemoryClientIdentityProvider::new(Default::default()));
    let service = ApiKeyAuthenticationService::new(provider.clone());
    let loader = AuthenticationConfigurationLoader::from_store(store, provider);

    loader.load().await.unwrap();

    let authenticated = service
        .authenticate(&bearer_headers(FIRST_KEY))
        .await
        .unwrap();
    assert_eq!(authenticated.id, Uuid::from_u128(1));
}

#[tokio::test]
async fn store_backed_loader_preserves_store_error_category_and_cause() {
    let store = Arc::new(FakeConfigurationStore::new(Err(
        ConfigurationStoreError::timeout(
            "list_clients",
            io::Error::new(io::ErrorKind::TimedOut, "database timeout"),
        ),
    )));
    let provider = Arc::new(InMemoryClientIdentityProvider::new(Default::default()));
    let loader = AuthenticationConfigurationLoader::from_store(store, provider);

    let error = loader.load().await.unwrap_err();

    match error {
        ConfigurationLoaderError::Source(ConfigurationSourceError::Timeout { source }) => {
            let store_error = source
                .downcast_ref::<ConfigurationStoreError>()
                .expect("source error should retain the store failure");
            assert!(matches!(
                store_error,
                ConfigurationStoreError::Timeout {
                    operation: "list_clients",
                    ..
                }
            ));
            assert!(store_error.source().is_some());
        }
        other => panic!("expected timeout source error, received {other:?}"),
    }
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
    let error =
        ConfigurationSourceError::query_failed(io::Error::other("relation clients is missing"));

    assert!(matches!(
        &error,
        ConfigurationSourceError::QueryFailed { .. }
    ));
    assert_eq!(error.to_string(), "configuration source query failed");
    assert_eq!(
        error.source().map(ToString::to_string),
        Some("relation clients is missing".to_owned())
    );
}

#[tokio::test]
async fn manager_retries_failed_initial_loads_during_refresh() {
    let authentication = Arc::new(FakeConfigurationLoader::new(
        "authentication",
        [false, true],
    ));
    let routing = Arc::new(FakeConfigurationLoader::new("routing", [true, true]));
    let manager = ConfigurationManager::new(
        vec![authentication.clone(), routing.clone()],
        Duration::from_millis(10),
    )
    .unwrap();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let worker = tokio::spawn(async move { manager.run(shutdown_rx).await });

    tokio::time::timeout(Duration::from_secs(1), async {
        while authentication.loads.load(Ordering::Relaxed) < 2
            || routing.loads.load(Ordering::Relaxed) < 2
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    shutdown_tx.send(true).unwrap();
    worker.await.unwrap();
}

#[tokio::test]
async fn manager_starts_every_domain_concurrently() {
    let barrier = Arc::new(Barrier::new(3));
    let first = Arc::new(BarrierConfigurationLoader {
        name: "first",
        barrier: Arc::clone(&barrier),
    });
    let second = Arc::new(BarrierConfigurationLoader {
        name: "second",
        barrier: Arc::clone(&barrier),
    });
    let manager = ConfigurationManager::new(vec![first, second], Duration::from_secs(30)).unwrap();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let worker = tokio::spawn(async move { manager.run(shutdown_rx).await });

    tokio::time::timeout(Duration::from_secs(1), barrier.wait())
        .await
        .unwrap();
    shutdown_tx.send(true).unwrap();
    worker.await.unwrap();
}

#[tokio::test]
async fn periodic_loader_reloads_and_stops_on_shutdown() {
    let source = Arc::new(FakeClientAuthenticationSource::new([
        Ok(raw_snapshot(FIRST_KEY, 1)),
        Ok(raw_snapshot(SECOND_KEY, 2)),
    ]));
    let provider = Arc::new(InMemoryClientIdentityProvider::new(Default::default()));
    let service = ApiKeyAuthenticationService::new(provider.clone());
    let loader = Arc::new(loader(source, provider));
    let manager =
        Arc::new(ConfigurationManager::new(vec![loader], Duration::from_millis(10)).unwrap());
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let worker = tokio::spawn({
        let manager = Arc::clone(&manager);
        async move { manager.run(shutdown_rx).await }
    });

    tokio::time::timeout(Duration::from_secs(1), async {
        while service
            .authenticate(&bearer_headers(SECOND_KEY))
            .await
            .is_err()
        {
            tokio::task::yield_now().await;
        }
    })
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
