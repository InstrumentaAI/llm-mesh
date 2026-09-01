use std::sync::Arc;

/// Defines how the gateway evaluates policies for a data-plane request.
///
/// V1 policy evaluation will begin with model aliases and provider routing. It
/// can later include authorization, governance, and other policy decisions.
pub trait PolicyService: Send + Sync {}

/// Placeholder policy implementation used until routing policies exist.
#[derive(Default)]
pub struct NoopPolicyService;

impl PolicyService for NoopPolicyService {}

/// Creates the initial policy service dependency.
pub fn default_policy_service() -> Arc<dyn PolicyService> {
    return Arc::new(NoopPolicyService);
}
