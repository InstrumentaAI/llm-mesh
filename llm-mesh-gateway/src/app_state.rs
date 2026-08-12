/// Shared dependencies for request handlers.
///
/// V1 starts without external dependencies. Provider clients, Redis, and other
/// shared services will be added here as their implementations are introduced.
#[derive(Clone, Default)]
pub struct AppState;
