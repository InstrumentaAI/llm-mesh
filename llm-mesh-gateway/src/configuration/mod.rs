mod authentication;

pub use authentication::{
    AuthenticationConfigurationError, RawClientAuthenticationRecord,
    RawClientAuthenticationSnapshot, build_client_identity_snapshot,
};
