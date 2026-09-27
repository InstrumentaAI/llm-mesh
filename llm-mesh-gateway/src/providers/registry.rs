use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use super::{Provider, ProviderName};

/**
Holds one usable adapter per configured provider.

Only providers the gateway can actually call are registered: an adapter whose credentials are
absent is never inserted, so [`ProviderRegistry::configured`] answers "can this deployment serve
this provider", not "does this build know the name". Snapshot validation depends on that
distinction — a catalog entry is accepted only when its provider is present here.

```text
ProviderRegistry {
    providers: { ProviderName::OpenAi -> OpenAiProvider },
}
```
*/
#[derive(Default)]
pub struct ProviderRegistry {
    providers: HashMap<ProviderName, Arc<dyn Provider>>,
}

impl ProviderRegistry {
    /// Creates a registry from the adapters this deployment can call.
    pub fn new(providers: impl IntoIterator<Item = Arc<dyn Provider>>) -> Self {
        Self {
            providers: providers
                .into_iter()
                .map(|provider| (provider.name(), provider))
                .collect(),
        }
    }

    /// Returns the adapter for a routed provider, or `None` when it is not configured.
    pub fn get(&self, name: ProviderName) -> Option<&dyn Provider> {
        self.providers.get(&name).map(AsRef::as_ref)
    }

    /// Returns the providers this deployment can serve, for snapshot validation.
    pub fn configured(&self) -> HashSet<ProviderName> {
        self.providers.keys().copied().collect()
    }

    /// Returns whether any provider is configured at all.
    pub fn is_empty(&self) -> bool {
        self.providers.is_empty()
    }
}
