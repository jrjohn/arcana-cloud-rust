//! Inbound rate limiting for the REST API.

use crate::responses::AppError;
use arcana_resilience::RateLimiter;
use axum::{
    body::Body,
    extract::State,
    http::Request,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    Router,
};
use tracing::warn;

/// Refuses the request with `429 Too Many Requests` when the limiter has no
/// capacity left; otherwise passes it on.
pub async fn rate_limit_middleware(
    State(limiter): State<RateLimiter>,
    request: Request<Body>,
    next: Next,
) -> Response {
    if let Err(e) = limiter.check() {
        warn!(target: "http", uri = %request.uri(), "rate limit exceeded");
        return AppError::from(e).into_response();
    }
    next.run(request).await
}

/// Wraps `router` with [`rate_limit_middleware`]; returns it unchanged when
/// rate limiting is disabled (`limiter` is `None`).
pub fn rate_limited<S>(router: Router<S>, limiter: Option<RateLimiter>) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    match limiter {
        Some(limiter) => router.layer(middleware::from_fn_with_state(limiter, rate_limit_middleware)),
        None => router,
    }
}
