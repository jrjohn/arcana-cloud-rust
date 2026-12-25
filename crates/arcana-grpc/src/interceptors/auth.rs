//! Authentication interceptor for gRPC.

use arcana_security::{Claims, TokenProvider};
use std::sync::Arc;
use tonic::{metadata::MetadataMap, Request, Status};
use tracing::debug;

/// Claims of the `Bearer` access token in `metadata`, if it carries a valid one.
fn bearer_claims(metadata: &MetadataMap, token_provider: &TokenProvider) -> Option<Claims> {
    let token = metadata.get("authorization")?.to_str().ok()?.strip_prefix("Bearer ")?;
    token_provider
        .validate_access_token(token)
        .inspect(|claims| debug!("gRPC: Authenticated user: {}", claims.username))
        .inspect_err(|e| debug!("gRPC: Token validation failed: {}", e))
        .ok()
}

/// Authentication interceptor that validates JWT tokens.
///
/// Attaches the [`Claims`] of a valid token. Never rejects: the service
/// decides whether it needs them.
pub fn auth_interceptor(
    token_provider: Arc<TokenProvider>,
) -> impl Fn(Request<()>) -> Result<Request<()>, Status> + Clone {
    move |mut request: Request<()>| {
        if let Some(claims) = bearer_claims(request.metadata(), &token_provider) {
            request.extensions_mut().insert(claims);
        }
        Ok(request)
    }
}

/// Strict variant of [`auth_interceptor`] for externally reachable services:
/// rejects calls without a valid `Bearer` access token with `UNAUTHENTICATED`
/// and attaches the validated [`Claims`] otherwise.
pub fn require_jwt_interceptor(
    token_provider: Arc<TokenProvider>,
) -> impl Fn(Request<()>) -> Result<Request<()>, Status> + Clone {
    move |mut request: Request<()>| {
        let claims = bearer_claims(request.metadata(), &token_provider)
            .ok_or_else(|| Status::unauthenticated("Authentication required"))?;
        request.extensions_mut().insert(claims);
        Ok(request)
    }
}

/// Extracts claims from a gRPC request.
pub fn extract_claims<T>(request: &Request<T>) -> Option<&Claims> {
    request.extensions().get::<Claims>()
}

/// Requires authentication for a gRPC request.
///
/// # Errors
///
/// Returns `Status::unauthenticated` if the request carries no `Claims` extension
/// (i.e. the auth interceptor did not attach a validated token).
pub fn require_auth<T>(request: &Request<T>) -> Result<&Claims, Status> {
    extract_claims(request).ok_or_else(|| Status::unauthenticated("Authentication required"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcana_config::SecurityConfig;
    use arcana_core::{UserId, UserRole};
    use tonic::Code;

    fn provider() -> Arc<TokenProvider> {
        let config = SecurityConfig { jwt_secret: "x".repeat(48), ..SecurityConfig::default() };
        Arc::new(TokenProvider::new(Arc::new(config)).unwrap())
    }

    fn request(authorization: Option<&str>) -> Request<()> {
        let mut request = Request::new(());
        if let Some(value) = authorization {
            request.metadata_mut().insert("authorization", value.parse().unwrap());
        }
        request
    }

    #[test]
    fn a_valid_token_attaches_its_claims() {
        let provider = provider();
        let tokens = provider.generate_tokens(UserId::new(), "alice", "alice@example.com", UserRole::User).unwrap();
        let header = format!("Bearer {}", tokens.access_token);

        let optional = auth_interceptor(provider.clone())(request(Some(&header))).unwrap();
        assert_eq!(require_auth(&optional).unwrap().username, "alice");
        let strict = require_jwt_interceptor(provider)(request(Some(&header))).unwrap();
        assert_eq!(extract_claims(&strict).unwrap().username, "alice");
    }

    #[test]
    fn without_a_valid_token_only_the_strict_interceptor_rejects() {
        let provider = provider();
        for header in [None, Some("Bearer forged"), Some("Basic abc")] {
            let request_seen = auth_interceptor(provider.clone())(request(header)).unwrap();
            assert_eq!(require_auth(&request_seen).unwrap_err().code(), Code::Unauthenticated);
            let refused = require_jwt_interceptor(provider.clone())(request(header)).unwrap_err();
            assert_eq!(refused.code(), Code::Unauthenticated);
        }
    }
}
