//! Inbound rate limiting for the gRPC server (a tower layer in front of every
//! service).

use arcana_resilience::RateLimiter;
use std::task::{Context, Poll};
use tonic::codegen::http;
use tonic::Status;
use tower::{Layer, Service};
use tracing::warn;

use arcana_proto::health::health_server::SERVICE_NAME as HEALTH_SERVICE;

/// Tower layer that answers `RESOURCE_EXHAUSTED` once the limiter is empty.
#[derive(Clone, Debug)]
pub struct RateLimitLayer {
    limiter: Option<RateLimiter>,
}

impl RateLimitLayer {
    /// `None` passes every request through (rate limiting disabled).
    #[must_use]
    pub fn new(limiter: Option<RateLimiter>) -> Self {
        Self { limiter }
    }
}

impl<S> Layer<S> for RateLimitLayer {
    type Service = RateLimitService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RateLimitService {
            inner,
            limiter: self.limiter.clone(),
        }
    }
}

/// Service produced by [`RateLimitLayer`].
#[derive(Clone, Debug)]
pub struct RateLimitService<S> {
    inner: S,
    limiter: Option<RateLimiter>,
}

impl<S, ReqBody, ResBody> Service<http::Request<ReqBody>> for RateLimitService<S>
where
    S: Service<http::Request<ReqBody>, Response = http::Response<ResBody>>,
    S::Future: Send + 'static,
    ResBody: Default + Send + 'static,
{
    type Response = http::Response<ResBody>;
    type Error = S::Error;
    type Future = std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Self::Response, Self::Error>> + Send>,
    >;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: http::Request<ReqBody>) -> Self::Future {
        let exhausted = self.limiter.as_ref().is_some_and(|limiter| {
            !is_health_probe(request.uri().path()) && limiter.check().is_err()
        });
        if exhausted {
            warn!(path = %request.uri().path(), "gRPC rate limit exceeded");
            let response = Status::resource_exhausted("rate limit exceeded").into_http();
            return Box::pin(async move { Ok(response) });
        }
        Box::pin(self.inner.call(request))
    }
}

/// Health probes (`/<health service>/<method>`) are never limited.
fn is_health_probe(path: &str) -> bool {
    path.strip_prefix('/')
        .and_then(|rest| rest.strip_prefix(HEALTH_SERVICE))
        .is_some_and(|rest| rest.starts_with('/'))
}
