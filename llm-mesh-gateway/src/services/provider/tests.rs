use std::{collections::HashMap, sync::Arc};

use uuid::Uuid;

use super::*;
use crate::providers::{OpenAiProvider, OpenAiProviderConfiguration, ProviderId};

fn openai_provider() -> Arc<dyn Provider> {
    Arc::new(OpenAiProvider::new(OpenAiProviderConfiguration::new(
        None,
        None,
        "test-key".to_owned(),
        None,
    )))
}

#[test]
fn publishes_and_atomically_replaces_provider_adapters() {
    let provider_id = Uuid::from_u128(1);
    let service = InMemoryProviderService::default();
    assert!(!service.is_ready());

    service.publish(HashMap::from([(provider_id, openai_provider())]));

    assert!(service.is_ready());
    assert_eq!(
        service.provider(provider_id).unwrap().id(),
        ProviderId::OpenAi
    );

    service.publish(ProviderSnapshot::default());

    assert!(service.provider(provider_id).is_none());
}
