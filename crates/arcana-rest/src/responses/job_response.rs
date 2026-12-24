//! Replies of the job management endpoints.
//!
//! Unlike the rest of the API they are not wrapped in `ApiResponse`.

use arcana_jobs::JobError;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use serde::Serialize;

/// Result type for job handlers.
pub type JobReply<T> = Result<Json<T>, JobApiError>;

/// Error response for job operations.
#[derive(Debug)]
pub struct JobApiError {
    status: StatusCode,
    code: &'static str,
    error: String,
}

impl JobApiError {
    /// `503`: this process has no job queue.
    #[must_use]
    pub fn unavailable() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            code: "JOB_QUEUE_UNAVAILABLE",
            error: "Job queue not configured. Redis may not be enabled.".to_string(),
        }
    }

    /// `404`: no job has this ID.
    #[must_use]
    pub fn not_found(job_id: &str) -> Self {
        Self { status: StatusCode::NOT_FOUND, code: "NOT_FOUND", error: format!("Job {job_id} not found") }
    }

    /// `500` with the `code` of the operation that failed, for `map_err`.
    pub fn failed(code: &'static str) -> impl FnOnce(JobError) -> Self {
        move |err| Self { status: StatusCode::INTERNAL_SERVER_ERROR, code, error: err.to_string() }
    }
}

impl IntoResponse for JobApiError {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        struct Body {
            error: String,
            code: &'static str,
        }
        (self.status, Json(Body { error: self.error, code: self.code })).into_response()
    }
}
