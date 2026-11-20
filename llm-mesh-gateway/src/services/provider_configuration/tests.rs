use serde_json::json;
use uuid::Uuid;

use super::*;

fn raw_provider(id: u128, name: &str) -> RawProviderConfigurationRecord {
    RawProviderConfigurationRecord {
        id: Uuid::from_u128(id),
        name: name.to_owned(),
        provider_type: "openai".to_owned(),
        base_url: Some("https://api.openai.com/v1".to_owned()),
        credential_reference: "OPENAI_API_KEY".to_owned(),
        region: None,
        timeout_ms: Some(30_000),
        max_retries: 2,
        settings: json!({ "api_version": "2026-10-01" }),
    }
}

#[test]
fn builds_provider_configuration_snapshot() {
    let snapshot = build_provider_configuration_snapshot(RawProviderConfigurationSnapshot {
        providers: vec![raw_provider(1, "primary-openai")],
    })
    .unwrap();

    let provider = snapshot.provider(Uuid::from_u128(1)).unwrap();
    assert_eq!(provider.name, "primary-openai");
    assert_eq!(
        provider.base_url.as_deref(),
        Some("https://api.openai.com/v1")
    );
    assert_eq!(provider.timeout_ms, Some(30_000));
    assert_eq!(provider.max_retries, 2);
}

#[test]
fn rejects_duplicate_provider_names() {
    let error = build_provider_configuration_snapshot(RawProviderConfigurationSnapshot {
        providers: vec![
            raw_provider(1, "primary-openai"),
            raw_provider(2, "primary-openai"),
        ],
    })
    .unwrap_err();

    assert_eq!(
        error,
        ProviderConfigurationSnapshotError::DuplicateName {
            name: "primary-openai".to_owned(),
        }
    );
}

#[test]
fn rejects_unsupported_provider_type() {
    let mut provider = raw_provider(1, "primary");
    provider.provider_type = "unsupported".to_owned();

    let error = build_provider_configuration_snapshot(RawProviderConfigurationSnapshot {
        providers: vec![provider],
    })
    .unwrap_err();

    assert_eq!(
        error,
        ProviderConfigurationSnapshotError::UnsupportedProviderType {
            provider_id: Uuid::from_u128(1),
            provider_type: "unsupported".to_owned(),
        }
    );
}

#[test]
fn rejects_invalid_runtime_values() {
    let mut provider = raw_provider(1, "primary");
    provider.timeout_ms = Some(0);

    assert_eq!(
        build_provider_configuration_snapshot(RawProviderConfigurationSnapshot {
            providers: vec![provider],
        })
        .unwrap_err(),
        ProviderConfigurationSnapshotError::NonPositiveTimeout {
            provider_id: Uuid::from_u128(1),
        }
    );
}
