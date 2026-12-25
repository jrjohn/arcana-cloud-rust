//! JWT claims extractor.

use arcana_core::ArcanaError;
use arcana_security::Claims;
use axum::{
    extract::FromRequestParts,
    http::{header::AUTHORIZATION, request::Parts, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use crate::responses::ApiResponse;
use arcana_core::ErrorResponse;

/// Extractor for authenticated user claims.
///
/// This extractor validates the JWT token from the Authorization header
/// and provides the claims to the handler.
pub struct AuthenticatedUser(pub Claims);

impl std::ops::Deref for AuthenticatedUser {
    type Target = Claims;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Error type for authentication extraction.
pub struct AuthError(ArcanaError);

impl AuthError {
    fn unauthorized(reason: &str) -> Self {
        Self(ArcanaError::Unauthorized(reason.to_string()))
    }
}

/// Tells a request without credentials from one with credentials of another scheme.
fn require_bearer(headers: &HeaderMap) -> Result<(), AuthError> {
    let header = headers
        .get(AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .ok_or_else(|| AuthError::unauthorized("Missing authorization header"))?;
    if header.starts_with("Bearer ") {
        Ok(())
    } else {
        Err(AuthError::unauthorized("Invalid authorization format"))
    }
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let status = StatusCode::from_u16(self.0.status_code())
            .unwrap_or(StatusCode::UNAUTHORIZED);

        let error_response = ErrorResponse::from_error(&self.0);
        let body = Json(ApiResponse::<()>::error(error_response));

        (status, body).into_response()
    }
}

impl<S> FromRequestParts<S> for AuthenticatedUser
where
    S: Send + Sync,
{
    type Rejection = AuthError;

    #[allow(
        clippy::unused_async_trait_impl,
        reason = "axum's FromRequestParts is an async trait method; this extractor only reads request parts"
    )]
    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        require_bearer(&parts.headers)?;

        // Set by `auth_middleware`; absent if the token was invalid or expired.
        parts
            .extensions
            .get::<Claims>()
            .cloned()
            .map(AuthenticatedUser)
            .ok_or_else(|| AuthError::unauthorized("Invalid or expired token"))
    }
}

/// Optional authenticated user extractor.
///
/// Returns `None` if no valid token is present, instead of failing.
pub struct OptionalUser(pub Option<Claims>);

impl std::ops::Deref for OptionalUser {
    type Target = Option<Claims>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<S> FromRequestParts<S> for OptionalUser
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    #[allow(
        clippy::unused_async_trait_impl,
        reason = "axum's FromRequestParts is an async trait method; this extractor only reads request parts"
    )]
    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let claims = parts.extensions.get::<Claims>().cloned();
        Ok(OptionalUser(claims))
    }
}
