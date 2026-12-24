//! Job service extractor.

use crate::{responses::JobApiError, state::AppState};
use arcana_service::JobService;
use axum::{extract::FromRequestParts, http::request::Parts};
use std::sync::Arc;

/// The job service of this process; answers `503` if it has none.
///
/// Put it after `Path` and `Query`, so that a malformed request is reported as such.
pub struct Jobs(pub Arc<dyn JobService>);

impl FromRequestParts<AppState> for Jobs {
    type Rejection = JobApiError;

    #[allow(
        clippy::unused_async_trait_impl,
        reason = "axum's FromRequestParts is an async trait method; this extractor only reads the state"
    )]
    async fn from_request_parts(_parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        state.job_service.clone().map(Self).ok_or_else(JobApiError::unavailable)
    }
}
