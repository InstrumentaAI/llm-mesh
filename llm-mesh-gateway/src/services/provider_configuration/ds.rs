use std::{collections::HashMap, sync::atomic::AtomicBool};

use arc_swap::ArcSwap;
use serde_json::Value;
use thiserror::Error;
use uuid::Uuid;

use crate::providers::ProviderId;

/// Validated configuration for one provider connection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProviderConfiguration {
    pub id: Uuid,
    pub name: String,
    pub provider_type: ProviderId,
    pub base_url: Option<String>,
    pub credential_reference: String,
    pub region: Option<String>,
    pub timeout_ms: Option<u32>,
    pub max_retries: u32,
    pub settings: Value,
}

/// Immutable provider connection configuration consumed by runtime provider construction.
#[derive(Debug, Default)]
pub struct ProviderConfigurationSnapshot {
    pub(super) providers_by_id: HashMap<Uuid, ProviderConfiguration>,
}

/// Unvalidated provider connection loaded through a configuration source.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RawProviderConfigurationRecord {
    pub id: Uuid,
    pub name: String,
    pub provider_type: String,
    pub base_url: Option<String>,
    pub credential_reference: String,
    pub region: Option<String>,
    pub timeout_ms: Option<i32>,
    pub max_retries: i32,
    pub settings: Value,
}

/// Complete unvalidated provider configuration loaded in one cycle.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RawProviderConfigurationSnapshot {
    pub providers: Vec<RawProviderConfigurationRecord>,
}

/// Failures that prevent a candidate provider configuration snapshot from being published.
#[derive(Debug, Error, Eq, PartialEq)]
pub enum ProviderConfigurationSnapshotError {
    #[error("provider '{provider_id}' has an empty name")]
    EmptyName { provider_id: Uuid },
    #[error("provider name '{name}' appears more than once")]
    DuplicateName { name: String },
    #[error("provider '{provider_id}' appears more than once")]
    DuplicateId { provider_id: Uuid },
    #[error("provider '{provider_id}' uses unsupported type '{provider_type}'")]
    UnsupportedProviderType {
        provider_id: Uuid,
        provider_type: String,
    },
    #[error("provider '{provider_id}' has an empty base URL")]
    EmptyBaseUrl { provider_id: Uuid },
    #[error("provider '{provider_id}' has an empty credential reference")]
    EmptyCredentialReference { provider_id: Uuid },
    #[error("provider '{provider_id}' has a non-positive timeout")]
    NonPositiveTimeout { provider_id: Uuid },
    #[error("provider '{provider_id}' has a negative retry count")]
    NegativeMaxRetries { provider_id: Uuid },
    #[error("provider '{provider_id}' settings must be a JSON object")]
    SettingsNotObject { provider_id: Uuid },
}

/// In-process provider configuration shared by the loader and later runtime construction.
pub struct InMemoryProviderConfigurationProvider {
    pub(super) current: ArcSwap<ProviderConfigurationSnapshot>,
    pub(super) has_published: AtomicBool,
}
