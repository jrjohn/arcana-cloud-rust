//! Authentication middleware.

use crate::{extractors::AuthenticatedUser, responses::AppError};
use arcana_core::UserRole;
use arcana_security::{Claims, ClaimsExt, TokenProvider, TokenProviderInterface};
use axum::{
    body::Body,
    extract::State,
    http::{header::AUTHORIZATION, HeaderMap, Request, StatusCode},
    middleware::Next,
    response::Response,
};
use std::sync::Arc;
use tracing::debug;

/// Authentication middleware state.
#[derive(Clone)]
pub struct AuthMiddlewareState {
    pub token_provider: Arc<dyn TokenProviderInterface>,
}

impl AuthMiddlewareState {
    /// Creates a new auth middleware state from a token provider.
    pub fn new(token_provider: Arc<dyn TokenProviderInterface>) -> Self {
        Self { token_provider }
    }

    /// Creates from a concrete `TokenProvider` (for backward compatibility).
    #[must_use]
    pub fn from_provider(provider: Arc<TokenProvider>) -> Self {
        Self {
            token_provider: provider,
        }
    }
}

/// Claims of the `Bearer` access token in `headers`, if it carries a valid one.
fn bearer_claims(headers: &HeaderMap, token_provider: &dyn TokenProviderInterface) -> Option<Claims> {
    let token = headers.get(AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")?;
    token_provider
        .validate_access_token(token)
        .inspect(|claims| debug!("Authenticated user: {}", claims.username))
        .inspect_err(|e| debug!("Token validation failed: {}", e))
        .ok()
}

/// Authentication middleware that validates JWT tokens.
///
/// This middleware extracts the token from the Authorization header,
/// validates it, and adds the claims to the request extensions.
///
/// # Errors
///
/// Never returns `Err`: a missing or invalid token only means no claims are
/// inserted, leaving handlers to decide whether authentication is required.
/// The `Result` return type matches the `from_fn` middleware signature.
pub async fn auth_middleware(
    State(state): State<AuthMiddlewareState>,
    mut request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    if let Some(claims) = bearer_claims(request.headers(), state.token_provider.as_ref()) {
        request.extensions_mut().insert(claims);
    }

    Ok(next.run(request).await)
}

/// Middleware that requires authentication.
///
/// Returns 401 if no valid token is present.
///
/// # Errors
///
/// Returns `StatusCode::UNAUTHORIZED` if no [`Claims`] were inserted into the
/// request extensions (i.e. `auth_middleware` found no valid access token).
pub async fn require_auth(
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    // Check if claims are present in extensions
    if request.extensions().get::<Claims>().is_none() {
        return Err(StatusCode::UNAUTHORIZED);
    }

    Ok(next.run(request).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcana_config::SecurityConfig;
    use std::sync::Arc;

    #[test]
    fn auth_middleware_state_new_stores_token_provider() {
        let config = Arc::new(SecurityConfig {
            jwt_secret: "test-secret-at-least-32-chars-long!!".to_string(), // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)], never used at runtime until=2027-06-01
            jwt_access_expiration_secs: 3600,
            jwt_refresh_expiration_secs: 604800,
            jwt_issuer: "test".to_string(),
            jwt_audience: "test".to_string(),
            grpc_tls_enabled: false,
            tls_cert_path: None,
            tls_key_path: None,
            password_hash_cost: 4,
        });
        let provider = Arc::new(TokenProvider::new(config).expect("test JWT secret"));
        let state = AuthMiddlewareState::new(provider as Arc<dyn TokenProviderInterface>);
        // Verify state was created without panicking
        let _ = state.token_provider.clone();
    }

    #[test]
    fn auth_middleware_state_from_provider_creates_state() {
        let config = Arc::new(SecurityConfig {
            jwt_secret: "test-secret-at-least-32-chars-long!!".to_string(), // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)], never used at runtime until=2027-06-01
            jwt_access_expiration_secs: 3600,
            jwt_refresh_expiration_secs: 604800,
            jwt_issuer: "test".to_string(),
            jwt_audience: "test".to_string(),
            grpc_tls_enabled: false,
            tls_cert_path: None,
            tls_key_path: None,
            password_hash_cost: 4,
        });
        let provider = Arc::new(TokenProvider::new(config).expect("test JWT secret"));
        let state = AuthMiddlewareState::from_provider(provider);
        let _ = state.token_provider.clone();
    }

    #[test]
    fn auth_middleware_state_clone() {
        let config = Arc::new(SecurityConfig {
            jwt_secret: "test-secret-at-least-32-chars-long!!".to_string(), // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)], never used at runtime until=2027-06-01
            jwt_access_expiration_secs: 3600,
            jwt_refresh_expiration_secs: 604800,
            jwt_issuer: "test".to_string(),
            jwt_audience: "test".to_string(),
            grpc_tls_enabled: false,
            tls_cert_path: None,
            tls_key_path: None,
            password_hash_cost: 4,
        });
        let provider = Arc::new(TokenProvider::new(config).expect("test JWT secret"));
        let state = AuthMiddlewareState::new(provider as Arc<dyn TokenProviderInterface>);
        let _cloned = state.clone();
    }
}

/// Lets only administrators through: `401` without a valid token, `403` below
/// `Admin`. Needs [`auth_middleware`] outside it.
///
/// For routers whose every route is for administrators; a route added later is
/// covered without anyone having to remember the check.
///
/// # Errors
///
/// Returns an [`AppError`] wrapping `Forbidden` if the caller is below `Admin`.
pub async fn require_admin(user: AuthenticatedUser, request: Request<Body>, next: Next) -> Result<Response, AppError> {
    user.require_role(UserRole::Admin)?;
    Ok(next.run(request).await)
}
