//! Authentication interceptor for gRPC.

use arcana_security::{Claims, TokenProvider};
use std::sync::Arc;
use tonic::{Request, Status};
use tracing::debug;

/// Authentication interceptor that validates JWT tokens.
pub fn auth_interceptor(
    token_provider: Arc<TokenProvider>,
) -> impl Fn(Request<()>) -> Result<Request<()>, Status> + Clone {
    move |mut request: Request<()>| {
        // Extract authorization header
        let auth_header = request
            .metadata()
            .get("authorization")
            .and_then(|v| v.to_str().ok());

        if let Some(auth_header) = auth_header {
            if let Some(token) = auth_header.strip_prefix("Bearer ") {
                // Validate token
                match token_provider.validate_access_token(token) {
                    Ok(claims) => {
                        debug!("gRPC: Authenticated user: {}", claims.username);
                        request.extensions_mut().insert(claims);
                    }
                    Err(e) => {
                        debug!("gRPC: Token validation failed: {}", e);
                        // Don't reject - let the service decide if auth is required
                    }
                }
            }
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
        let claims = request
            .metadata()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|h| h.strip_prefix("Bearer "))
            .and_then(|token| token_provider.validate_access_token(token).ok())
            .ok_or_else(|| Status::unauthenticated("Authentication required"))?;
        debug!("gRPC: Authenticated user: {}", claims.username);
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
