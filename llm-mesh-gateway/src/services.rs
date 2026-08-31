#![allow(dead_code)] // Service implementations are wired when request middleware is introduced.

use std::sync::Arc;

/// Defines how the gateway authenticates a data-plane caller.
///
/// The first implementation is intentionally empty. A later implementation will
/// validate gateway API keys against the current configuration snapshot.
pub trait AuthenticationService: Send + Sync {}

/// Defines how the gateway evaluates policies for a data-plane request.
///
/// V1 policy evaluation will begin with model aliases and provider routing. It
/// can later include authorization, governance, and other policy decisions.
pub trait PolicyService: Send + Sync {}

/// Defines how the gateway accounts for and limits caller usage.
///
/// A later implementation will use Redis for low-latency limits and PostgreSQL
/// for durable usage and cost records.
pub trait UsageService: Send + Sync {}

/// Placeholder authentication implementation used until gateway API keys exist.
#[derive(Default)]
pub struct NoopAuthenticationService;

impl AuthenticationService for NoopAuthenticationService {}

/// Placeholder policy implementation used until routing policies exist.
#[derive(Default)]
pub struct NoopPolicyService;

impl PolicyService for NoopPolicyService {}

/// Placeholder usage implementation used until limits and usage tracking exist.
#[derive(Default)]
pub struct NoopUsageService;

impl UsageService for NoopUsageService {}

/// Creates the initial authentication service dependency.
pub fn default_authentication_service() -> Arc<dyn AuthenticationService> {
    return Arc::new(NoopAuthenticationService);
}

/// Creates the initial policy service dependency.
pub fn default_policy_service() -> Arc<dyn PolicyService> {
    return Arc::new(NoopPolicyService);
}

/// Creates the initial usage service dependency.
pub fn default_usage_service() -> Arc<dyn UsageService> {
    return Arc::new(NoopUsageService);
}
