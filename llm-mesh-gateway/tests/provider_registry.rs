use llm_mesh_gateway::{
    providers::{ProviderId, UnknownProvider},
    services::{
        ModelRoutingSnapshotError, RawModelRoutingRecord, RawModelRoutingSnapshot,
        build_model_routing_snapshot,
    },
};
/// Verifies that a provider name round-trips through its configuration spelling.
#[test]
fn provider_name_parses_its_own_spelling() {
    for provider in ProviderId::ALL {
        assert_eq!(ProviderId::try_from(provider.as_str()), Ok(provider));
    }
}

/// Verifies that surrounding whitespace and letter case are normalised when parsing.
#[test]
fn provider_name_normalises_whitespace_and_case() {
    assert_eq!(ProviderId::try_from("  OpenAI "), Ok(ProviderId::OpenAi));
}

/// Verifies that an unrecognised provider is reported rather than silently accepted.
#[test]
fn provider_name_rejects_an_unknown_value() {
    assert_eq!(
        ProviderId::try_from("anthropic"),
        Err(UnknownProvider("anthropic".to_owned()))
    );
}

/// Verifies that routing rejects an alias without a concrete model UUID.
#[test]
fn routing_builder_rejects_a_nil_model_id() {
    let error = build_model_routing_snapshot(RawModelRoutingSnapshot {
        routes: vec![RawModelRoutingRecord {
            model_id: uuid::Uuid::nil(),
            alias: "small".to_owned(),
        }],
    })
    .err()
    .unwrap();

    assert_eq!(
        error,
        ModelRoutingSnapshotError::NilModelId {
            alias: "small".to_owned()
        }
    );
}
