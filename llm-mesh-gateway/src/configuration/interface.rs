use async_trait::async_trait;

use super::ConfigurationLoaderError;

/**
Defines one independently loadable configuration domain.

For example, authentication, routing, and model-catalog configuration each implement this
interface. The configuration manager triggers every registered loader without knowing the
domain-specific source, validation, or snapshot type.
*/
#[async_trait]
pub trait ConfigurationLoader: Send + Sync {
    /**
    Returns the stable name used to identify this loader in errors and logs.

    For example, the authentication loader returns `"authentication"`.
    */
    fn name(&self) -> &'static str;

    /**
    Loads, validates, and publishes one complete snapshot for this domain.

    Implementations must publish only after the complete candidate is valid so a failure leaves
    the last-known-good snapshot active.
    */
    async fn load(&self) -> Result<(), ConfigurationLoaderError>;
}
