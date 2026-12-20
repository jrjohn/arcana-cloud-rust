//! Job error types.

use thiserror::Error;

/// Result type for job operations.
pub type JobResult<T> = Result<T, JobError>;

/// Job-related errors.
#[derive(Debug, Error)]
pub enum JobError {
    /// Job execution failed.
    #[error("Job execution failed: {0}")]
    ExecutionFailed(String),

    /// Job was cancelled.
    #[error("Job was cancelled")]
    Cancelled,

    /// Job timed out.
    #[error("Job timed out after {0} seconds")]
    Timeout(u64),

    /// Serialization error.
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    /// Redis error.
    #[error("Redis error: {0}")]
    Redis(#[from] redis::RedisError),

    /// Redis pool error.
    #[error("Redis pool error: {0}")]
    Pool(#[from] deadpool_redis::PoolError),

    /// Job not found.
    #[error("Job not found: {0}")]
    NotFound(String),

    /// Invalid job state.
    #[error("Invalid job state: expected {expected}, got {actual}")]
    InvalidState { expected: String, actual: String },

    /// A job with the same unique key is already queued or running.
    #[error("Duplicate job: {0}")]
    Duplicate(String),

    /// Queue is full.
    #[error("Queue is full: {0}")]
    QueueFull(String),

    /// Worker error.
    #[error("Worker error: {0}")]
    Worker(String),

    /// Scheduler error.
    #[error("Scheduler error: {0}")]
    Scheduler(String),

    /// Configuration error.
    #[error("Configuration error: {0}")]
    Configuration(String),

    /// Max retries exceeded.
    #[error("Max retries exceeded for job {job_id}: {attempts} attempts")]
    MaxRetriesExceeded { job_id: String, attempts: u32 },

    /// Internal error.
    #[error("Internal error: {0}")]
    Internal(String),
}

impl JobError {
    /// Low-cardinality label for the `error_type` metric dimension.
    #[must_use]
    pub const fn metric_label(&self) -> &'static str {
        match self {
            Self::ExecutionFailed(_) => "execution_failed",
            Self::Cancelled => "cancelled",
            Self::Timeout(_) => "timeout",
            Self::Serialization(_) => "serialization",
            Self::Redis(_) | Self::Pool(_) => "redis",
            Self::NotFound(_) => "not_found",
            Self::InvalidState { .. } => "invalid_state",
            Self::QueueFull(_) => "queue_full",
            Self::Duplicate(_) => "duplicate",
            Self::Worker(_) => "worker",
            Self::Scheduler(_) => "scheduler",
            Self::Configuration(_) => "configuration",
            Self::MaxRetriesExceeded { .. } => "max_retries_exceeded",
            Self::Internal(_) => "internal",
        }
    }

    /// Returns true if this error is retryable.
    #[must_use]
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            JobError::ExecutionFailed(_)
                | JobError::Timeout(_)
                | JobError::Redis(_)
                | JobError::Pool(_)
                | JobError::Worker(_)
        )
    }

    /// Returns true if the job should be moved to dead letter queue.
    #[must_use]
    pub fn should_dlq(&self) -> bool {
        matches!(
            self,
            JobError::MaxRetriesExceeded { .. }
                | JobError::Serialization(_)
                | JobError::Configuration(_)
        )
    }
}

impl From<arcana_core::ArcanaError> for JobError {
    fn from(err: arcana_core::ArcanaError) -> Self {
        JobError::Internal(err.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_retryable_execution_failed() {
        let err = JobError::ExecutionFailed("oops".into());
        assert!(err.is_retryable());
    }

    #[test]
    fn test_is_retryable_timeout() {
        let err = JobError::Timeout(30);
        assert!(err.is_retryable());
    }

    #[test]
    fn test_is_retryable_worker_error() {
        let err = JobError::Worker("crash".into());
        assert!(err.is_retryable());
    }

    #[test]
    fn test_is_not_retryable_cancelled() {
        let err = JobError::Cancelled;
        assert!(!err.is_retryable());
    }

    #[test]
    fn test_is_not_retryable_not_found() {
        let err = JobError::NotFound("job-123".into());
        assert!(!err.is_retryable());
    }

    #[test]
    fn test_is_not_retryable_invalid_state() {
        let err = JobError::InvalidState {
            expected: "pending".into(),
            actual: "running".into(),
        };
        assert!(!err.is_retryable());
    }

    #[test]
    fn test_should_dlq_max_retries_exceeded() {
        let err = JobError::MaxRetriesExceeded {
            job_id: "abc".into(),
            attempts: 5,
        };
        assert!(err.should_dlq());
    }

    #[test]
    fn test_should_dlq_configuration() {
        let err = JobError::Configuration("missing key".into());
        assert!(err.should_dlq());
    }

    #[test]
    fn test_should_not_dlq_execution_failed() {
        let err = JobError::ExecutionFailed("transient".into());
        assert!(!err.should_dlq());
    }

    #[test]
    fn test_from_arcana_error() {
        let arcana_err = arcana_core::ArcanaError::Internal("database down".into());
        let job_err = JobError::from(arcana_err);
        match job_err {
            JobError::Internal(msg) => assert!(msg.contains("database down")),
            _ => panic!("Expected Internal error"),
        }
    }

    #[test]
    fn test_error_display_timeout() {
        let err = JobError::Timeout(60);
        assert!(err.to_string().contains("60"));
    }

    #[test]
    fn test_error_display_invalid_state() {
        let err = JobError::InvalidState {
            expected: "ready".into(),
            actual: "done".into(),
        };
        let msg = err.to_string();
        assert!(msg.contains("ready") && msg.contains("done"));
    }

    #[test]
    fn test_error_display_max_retries() {
        let err = JobError::MaxRetriesExceeded {
            job_id: "job-xyz".into(),
            attempts: 3,
        };
        let msg = err.to_string();
        assert!(msg.contains("job-xyz") && msg.contains("3"));
    }

    #[test]
    fn test_queue_full_error() {
        let err = JobError::QueueFull("main-queue".into());
        assert!(!err.is_retryable());
        assert!(!err.should_dlq());
    }

    #[test]
    fn test_scheduler_error() {
        let err = JobError::Scheduler("cron parse failed".into());
        assert!(!err.is_retryable());
        assert!(!err.should_dlq());
    }

    #[test]
    fn test_from_serde_json_error() {
        // Trigger a real serde_json::Error
        let json_err = serde_json::from_str::<i64>("not-a-number").unwrap_err();
        let job_err = JobError::from(json_err);
        assert!(matches!(job_err, JobError::Serialization(_)));
        // Serialization errors should NOT be retryable
        assert!(!job_err.is_retryable());
        // But they should go to DLQ
        assert!(job_err.should_dlq());
    }

    #[test]
    fn test_job_result_type_ok() {
        let r: super::JobResult<i32> = Ok(42);
        assert_eq!(r.unwrap(), 42);
    }

    #[test]
    fn test_job_result_type_err() {
        let r: super::JobResult<i32> = Err(JobError::Cancelled);
        assert!(r.is_err());
    }

    #[test]
    fn test_internal_error() {
        let err = JobError::Internal("something unexpected".into());
        assert!(!err.is_retryable());
        assert!(!err.should_dlq());
        assert!(err.to_string().contains("unexpected"));
    }

    #[test]
    fn test_not_found_error_display() {
        let err = JobError::NotFound("job-999".into());
        assert!(err.to_string().contains("job-999"));
    }

    #[test]
    fn test_worker_error_display() {
        let err = JobError::Worker("panicked".into());
        assert!(err.to_string().contains("panicked"));
        assert!(err.is_retryable());
    }
}
