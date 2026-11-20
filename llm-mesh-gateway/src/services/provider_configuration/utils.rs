use std::{
    collections::HashSet,
    sync::{Arc, atomic::Ordering},
};

use arc_swap::ArcSwap;

use super::ds::{
    InMemoryProviderConfigurationProvider, ProviderConfiguration, ProviderConfigurationSnapshot,
    ProviderConfigurationSnapshotError, RawProviderConfigurationSnapshot,
};
use crate::providers::ProviderId;

/// Supplies the current immutable provider connection configuration.
pub trait ProviderConfigurationProvider: Send + Sync {
    fn current_provider_configurations(&self) -> Arc<ProviderConfigurationSnapshot>;
}

/// Publishes a complete validated provider configuration snapshot.
pub trait ProviderConfigurationSnapshotPublisher: Send + Sync {
    fn publish(&self, snapshot: ProviderConfigurationSnapshot);
}

impl ProviderConfigurationSnapshot {
    /// Returns a configured provider connection by its durable identifier.
    pub fn provider(&self, id: uuid::Uuid) -> Option<&ProviderConfiguration> {
        self.providers_by_id.get(&id)
    }

    /// Iterates over every configured provider connection.
    pub fn providers(&self) -> impl Iterator<Item = &ProviderConfiguration> {
        self.providers_by_id.values()
    }
}

impl InMemoryProviderConfigurationProvider {
    pub fn new(snapshot: ProviderConfigurationSnapshot) -> Self {
        Self {
            current: ArcSwap::from_pointee(snapshot),
            has_published: false.into(),
        }
    }

    /// Returns whether a validated snapshot has been published at least once.
    pub fn is_ready(&self) -> bool {
        self.has_published.load(Ordering::Acquire)
    }

    /// Replaces the active snapshot while existing readers retain the previous one.
    pub fn replace(&self, snapshot: ProviderConfigurationSnapshot) {
        self.current.store(Arc::new(snapshot));
        self.has_published.store(true, Ordering::Release);
    }
}

impl ProviderConfigurationProvider for InMemoryProviderConfigurationProvider {
    fn current_provider_configurations(&self) -> Arc<ProviderConfigurationSnapshot> {
        self.current.load_full()
    }
}

impl ProviderConfigurationSnapshotPublisher for InMemoryProviderConfigurationProvider {
    fn publish(&self, snapshot: ProviderConfigurationSnapshot) {
        self.replace(snapshot);
    }
}

/// Validates raw provider connections and builds an immutable snapshot keyed by provider UUID.
pub fn build_provider_configuration_snapshot(
    raw: RawProviderConfigurationSnapshot,
) -> Result<ProviderConfigurationSnapshot, ProviderConfigurationSnapshotError> {
    let mut provider_ids = HashSet::with_capacity(raw.providers.len());
    let mut provider_names = HashSet::with_capacity(raw.providers.len());
    let mut providers_by_id = std::collections::HashMap::with_capacity(raw.providers.len());

    for record in raw.providers {
        if !provider_ids.insert(record.id) {
            return Err(ProviderConfigurationSnapshotError::DuplicateId {
                provider_id: record.id,
            });
        }

        let name = record.name.trim().to_owned();
        if name.is_empty() {
            return Err(ProviderConfigurationSnapshotError::EmptyName {
                provider_id: record.id,
            });
        }
        if !provider_names.insert(name.clone()) {
            return Err(ProviderConfigurationSnapshotError::DuplicateName { name });
        }

        let provider_type = ProviderId::try_from(record.provider_type.as_str()).map_err(|_| {
            ProviderConfigurationSnapshotError::UnsupportedProviderType {
                provider_id: record.id,
                provider_type: record.provider_type,
            }
        })?;
        let has_base_url = record.base_url.is_some();
        let base_url = record
            .base_url
            .map(|base_url| base_url.trim().to_owned())
            .filter(|base_url| !base_url.is_empty());
        if has_base_url && base_url.is_none() {
            return Err(ProviderConfigurationSnapshotError::EmptyBaseUrl {
                provider_id: record.id,
            });
        }

        let credential_reference = record.credential_reference.trim().to_owned();
        if credential_reference.is_empty() {
            return Err(
                ProviderConfigurationSnapshotError::EmptyCredentialReference {
                    provider_id: record.id,
                },
            );
        }

        let timeout_ms = match record.timeout_ms {
            Some(timeout_ms) => Some(
                u32::try_from(timeout_ms)
                    .ok()
                    .filter(|value| *value > 0)
                    .ok_or(ProviderConfigurationSnapshotError::NonPositiveTimeout {
                        provider_id: record.id,
                    })?,
            ),
            None => None,
        };
        let max_retries = u32::try_from(record.max_retries).map_err(|_| {
            ProviderConfigurationSnapshotError::NegativeMaxRetries {
                provider_id: record.id,
            }
        })?;
        if !record.settings.is_object() {
            return Err(ProviderConfigurationSnapshotError::SettingsNotObject {
                provider_id: record.id,
            });
        }

        providers_by_id.insert(
            record.id,
            ProviderConfiguration {
                id: record.id,
                name,
                provider_type,
                base_url,
                credential_reference,
                region: record.region,
                timeout_ms,
                max_retries,
                settings: record.settings,
            },
        );
    }

    Ok(ProviderConfigurationSnapshot { providers_by_id })
}
