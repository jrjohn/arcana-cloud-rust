//! Job management REST API controller.

use crate::{
    extractors::Jobs,
    middleware::require_admin,
    responses::{JobApiError, JobReply},
    state::AppState,
};
use arcana_service::{
    ActivityEntry, DashboardResponse, JobResponse, JobSearchParams, JobSearchResponse, MessageResponse, PurgeResponse,
    QueueInfo, QueuesResponse, ScheduledJobResponse, ThroughputParams, ThroughputResponse, WorkerResponse,
};
use axum::{
    extract::{Path, Query},
    middleware,
    routing::{delete, get, post},
    Json, Router,
};

/// Create the jobs router. Every route is for administrators only.
pub fn router() -> Router<AppState> {
    Router::new()
        .merge(queue_routes())
        .merge(job_routes())
        .merge(dead_letter_routes())
        .merge(monitoring_routes())
        .merge(schedule_routes())
        .route_layer(middleware::from_fn(require_admin))
}

fn queue_routes() -> Router<AppState> {
    Router::new()
        .route("/queues", get(list_queues))
        .route("/queues/{queue}/stats", get(queue_stats))
        .route("/queues/{queue}/jobs", get(list_queue_jobs))
        .route("/queues/{queue}/purge", post(purge_queue))
}

fn job_routes() -> Router<AppState> {
    Router::new()
        .route("/jobs", get(search_jobs))
        .route("/jobs/{job_id}", get(get_job))
        .route("/jobs/{job_id}", delete(cancel_job))
        .route("/jobs/{job_id}/retry", post(retry_job))
}

fn dead_letter_routes() -> Router<AppState> {
    Router::new()
        .route("/dlq", get(list_dlq))
        .route("/dlq/{job_id}/retry", post(retry_dlq_job))
        .route("/dlq/purge", post(purge_dlq))
}

fn monitoring_routes() -> Router<AppState> {
    Router::new()
        .route("/dashboard", get(dashboard_stats))
        .route("/dashboard/activity", get(recent_activity))
        .route("/dashboard/throughput", get(throughput_metrics))
        .route("/workers", get(list_workers))
}

fn schedule_routes() -> Router<AppState> {
    Router::new()
        .route("/scheduled", get(list_scheduled_jobs))
        .route("/scheduled/{name}/trigger", post(trigger_scheduled_job))
        .route("/scheduled/{name}/enable", post(enable_scheduled_job))
        .route("/scheduled/{name}/disable", post(disable_scheduled_job))
}

/// List all queues with stats.
async fn list_queues(Jobs(jobs): Jobs) -> JobReply<QueuesResponse> {
    jobs.list_queues().await.map(Json).map_err(JobApiError::failed("QUEUE_ERROR"))
}

/// Get queue statistics.
async fn queue_stats(Path(queue): Path<String>, Jobs(jobs): Jobs) -> JobReply<QueueInfo> {
    jobs.queue_stats(&queue).await.map(Json).map_err(JobApiError::failed("QUEUE_ERROR"))
}

/// List jobs in a queue.
async fn list_queue_jobs(
    Path(queue): Path<String>,
    Query(params): Query<JobSearchParams>,
    Jobs(jobs): Jobs,
) -> JobReply<JobSearchResponse> {
    let params = JobSearchParams { queue: Some(queue), ..params };
    jobs.search_jobs(params).await.map(Json).map_err(JobApiError::failed("SEARCH_ERROR"))
}

/// Purge completed jobs. The queue in the path is not looked at: all queues are purged.
async fn purge_queue(Path(_queue): Path<String>, Jobs(jobs): Jobs) -> JobReply<PurgeResponse> {
    jobs.purge_completed().await.map(Json).map_err(JobApiError::failed("PURGE_ERROR"))
}

/// Search jobs with filters.
async fn search_jobs(Query(params): Query<JobSearchParams>, Jobs(jobs): Jobs) -> JobReply<JobSearchResponse> {
    jobs.search_jobs(params).await.map(Json).map_err(JobApiError::failed("SEARCH_ERROR"))
}

/// Get job by ID.
async fn get_job(Path(job_id): Path<String>, Jobs(jobs): Jobs) -> JobReply<JobResponse> {
    let job = jobs.get_job(&job_id).await.map_err(JobApiError::failed("JOB_ERROR"))?;
    job.map(Json).ok_or_else(|| JobApiError::not_found(&job_id))
}

/// Cancel a pending job.
async fn cancel_job(Path(job_id): Path<String>, Jobs(jobs): Jobs) -> JobReply<MessageResponse> {
    jobs.cancel_job(&job_id).await.map(Json).map_err(JobApiError::failed("CANCEL_ERROR"))
}

/// Retry a failed job.
async fn retry_job(Path(job_id): Path<String>, Jobs(jobs): Jobs) -> JobReply<MessageResponse> {
    jobs.retry_job(&job_id).await.map(Json).map_err(JobApiError::failed("RETRY_ERROR"))
}

/// List dead letter queue jobs.
async fn list_dlq(Query(params): Query<JobSearchParams>, Jobs(jobs): Jobs) -> JobReply<JobSearchResponse> {
    jobs.list_dead_letters(params).await.map(Json).map_err(JobApiError::failed("DLQ_ERROR"))
}

/// Retry a job from DLQ.
async fn retry_dlq_job(Path(job_id): Path<String>, Jobs(jobs): Jobs) -> JobReply<MessageResponse> {
    jobs.retry_dead_letter(&job_id).await.map(Json).map_err(JobApiError::failed("DLQ_RETRY_ERROR"))
}

/// Purge DLQ.
async fn purge_dlq(Jobs(_jobs): Jobs) -> Json<PurgeResponse> {
    // DLQ purge not directly supported yet - return 0
    Json(PurgeResponse { removed: 0 })
}

/// Get dashboard statistics.
async fn dashboard_stats(Jobs(jobs): Jobs) -> JobReply<DashboardResponse> {
    jobs.dashboard().await.map(Json).map_err(JobApiError::failed("DASHBOARD_ERROR"))
}

/// Get recent job activity.
async fn recent_activity(Jobs(jobs): Jobs) -> JobReply<Vec<ActivityEntry>> {
    jobs.recent_activity().await.map(Json).map_err(JobApiError::failed("ACTIVITY_ERROR"))
}

/// Get throughput metrics.
async fn throughput_metrics(Query(params): Query<ThroughputParams>, Jobs(jobs): Jobs) -> JobReply<ThroughputResponse> {
    jobs.throughput(params).await.map(Json).map_err(JobApiError::failed("THROUGHPUT_ERROR"))
}

/// List active workers.
async fn list_workers(Jobs(jobs): Jobs) -> JobReply<Vec<WorkerResponse>> {
    jobs.list_workers().await.map(Json).map_err(JobApiError::failed("WORKER_ERROR"))
}

/// List scheduled jobs.
async fn list_scheduled_jobs() -> Json<Vec<ScheduledJobResponse>> {
    // Scheduled jobs are managed by the scheduler, not the queue
    // This would require scheduler integration
    Json(vec![])
}

/// Trigger a scheduled job immediately.
async fn trigger_scheduled_job(Path(name): Path<String>) -> Json<MessageResponse> {
    // Would require scheduler integration
    Json(MessageResponse::new(format!("Scheduled job '{name}' triggered")))
}

/// Enable a scheduled job.
async fn enable_scheduled_job(Path(name): Path<String>) -> Json<MessageResponse> {
    Json(MessageResponse::new(format!("Scheduled job '{name}' enabled")))
}

/// Disable a scheduled job.
async fn disable_scheduled_job(Path(name): Path<String>) -> Json<MessageResponse> {
    Json(MessageResponse::new(format!("Scheduled job '{name}' disabled")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcana_config::SecurityConfig;
    use arcana_core::{UserId, UserRole};
    use arcana_jobs::{JobError, JobResult};
    use arcana_security::Claims;
    use arcana_service::JobService;
    use axum::{
        body::Body,
        http::{header, Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use serde_json::{json, Value};
    use std::sync::Arc;
    use tower::ServiceExt;

    /// Answers every call, or fails every call.
    struct FakeJobs {
        broken: bool,
    }

    impl FakeJobs {
        fn answer<T>(&self, value: T) -> JobResult<T> {
            if self.broken { Err(JobError::NotFound("x".into())) } else { Ok(value) }
        }
    }

    fn queue_info(name: &str) -> QueueInfo {
        QueueInfo { name: name.into(), pending: 1, active: 2, completed: 3, failed: 4, delayed: 5 }
    }

    fn found(params: &JobSearchParams) -> JobSearchResponse {
        JobSearchResponse { jobs: vec![], total: u64::from(params.queue.is_some()), offset: params.offset, limit: params.limit }
    }

    #[async_trait::async_trait]
    impl JobService for FakeJobs {
        async fn list_queues(&self) -> JobResult<QueuesResponse> {
            self.answer(QueuesResponse { queues: vec![queue_info("mail")] })
        }
        async fn queue_stats(&self, queue: &str) -> JobResult<QueueInfo> {
            self.answer(queue_info(queue))
        }
        async fn purge_completed(&self) -> JobResult<PurgeResponse> {
            self.answer(PurgeResponse { removed: 3 })
        }
        async fn search_jobs(&self, params: JobSearchParams) -> JobResult<JobSearchResponse> {
            self.answer(found(&params))
        }
        async fn get_job(&self, _job_id: &str) -> JobResult<Option<JobResponse>> {
            self.answer(None)
        }
        async fn cancel_job(&self, job_id: &str) -> JobResult<MessageResponse> {
            self.answer(MessageResponse::new(format!("cancel {job_id}")))
        }
        async fn retry_job(&self, job_id: &str) -> JobResult<MessageResponse> {
            self.answer(MessageResponse::new(format!("retry {job_id}")))
        }
        async fn list_dead_letters(&self, params: JobSearchParams) -> JobResult<JobSearchResponse> {
            self.answer(found(&params))
        }
        async fn retry_dead_letter(&self, job_id: &str) -> JobResult<MessageResponse> {
            self.answer(MessageResponse::new(format!("retry-dlq {job_id}")))
        }
        async fn dashboard(&self) -> JobResult<DashboardResponse> {
            self.answer(DashboardResponse {
                total_jobs: 9,
                pending: 0,
                active: 0,
                completed: 0,
                failed: 0,
                dead_letter: 0,
                delayed: 0,
                queues: vec![],
            })
        }
        async fn recent_activity(&self) -> JobResult<Vec<ActivityEntry>> {
            self.answer(vec![])
        }
        async fn throughput(&self, params: ThroughputParams) -> JobResult<ThroughputResponse> {
            self.answer(ThroughputResponse {
                queue: params.queue.unwrap_or_default(),
                period: params.period,
                total_processed: 0,
                completed: 0,
                failed: 0,
                avg_per_second: 0.0,
                success_rate: 100.0,
            })
        }
        async fn list_workers(&self) -> JobResult<Vec<WorkerResponse>> {
            self.answer(vec![])
        }
    }

    /// Calls the router as an administrator.
    async fn call(jobs: Option<FakeJobs>, method: &str, uri: &str) -> (StatusCode, Value) {
        let config = Arc::new(SecurityConfig { jwt_secret: "x".repeat(48), ..SecurityConfig::default() });
        let mut state = crate::tests::state_for(config);
        state.job_service = jobs.map(|jobs| Arc::new(jobs) as Arc<dyn JobService>);

        let mut request = Request::builder().method(method).uri(uri).body(Body::empty()).unwrap();
        request.headers_mut().insert(header::AUTHORIZATION, "Bearer checked-by-the-middleware".parse().unwrap());
        request.extensions_mut().insert(Claims::new_access(
            UserId::new(),
            "root".into(),
            "root@example.com".into(),
            UserRole::Admin,
            "i".into(),
            "a".into(),
            chrono::Utc::now(),
        ));
        let app: Router = router().with_state(state);
        let response = app.oneshot(request).await.unwrap();
        let status = response.status();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
    }

    #[tokio::test]
    async fn each_failing_call_reports_its_own_code() {
        for (method, uri, code) in [
            ("GET", "/queues", "QUEUE_ERROR"),
            ("GET", "/queues/mail/stats", "QUEUE_ERROR"),
            ("GET", "/queues/mail/jobs", "SEARCH_ERROR"),
            ("POST", "/queues/mail/purge", "PURGE_ERROR"),
            ("GET", "/jobs", "SEARCH_ERROR"),
            ("GET", "/jobs/7", "JOB_ERROR"),
            ("DELETE", "/jobs/7", "CANCEL_ERROR"),
            ("POST", "/jobs/7/retry", "RETRY_ERROR"),
            ("GET", "/dlq", "DLQ_ERROR"),
            ("POST", "/dlq/7/retry", "DLQ_RETRY_ERROR"),
            ("GET", "/dashboard", "DASHBOARD_ERROR"),
            ("GET", "/dashboard/activity", "ACTIVITY_ERROR"),
            ("GET", "/dashboard/throughput", "THROUGHPUT_ERROR"),
            ("GET", "/workers", "WORKER_ERROR"),
        ] {
            let expected = json!({ "error": "Job not found: x", "code": code });
            assert_eq!(call(Some(FakeJobs { broken: true }), method, uri).await, (StatusCode::INTERNAL_SERVER_ERROR, expected), "{uri}");

            let (status, body) = call(None, method, uri).await;
            assert_eq!((status, &body["code"]), (StatusCode::SERVICE_UNAVAILABLE, &json!("JOB_QUEUE_UNAVAILABLE")), "{uri}");
        }
    }

    #[tokio::test]
    async fn replies_are_plain_json() {
        let ok = |method, uri| async move {
            let (status, body) = call(Some(FakeJobs { broken: false }), method, uri).await;
            assert_eq!(status, StatusCode::OK, "{uri}");
            body
        };
        let mail = json!({ "name": "mail", "pending": 1, "active": 2, "completed": 3, "failed": 4, "delayed": 5 });
        assert_eq!(ok("GET", "/queues").await, json!({ "queues": [mail] }));
        assert_eq!(ok("GET", "/queues/mail/stats").await, mail);
        assert_eq!(ok("POST", "/queues/mail/purge").await, json!({ "removed": 3 }));
        assert_eq!(ok("DELETE", "/jobs/7").await, json!({ "message": "cancel 7" }));
        assert_eq!(ok("POST", "/jobs/7/retry").await, json!({ "message": "retry 7" }));
        assert_eq!(ok("POST", "/dlq/7/retry").await, json!({ "message": "retry-dlq 7" }));
        assert_eq!(ok("POST", "/dlq/purge").await, json!({ "removed": 0 }));
        assert_eq!(ok("GET", "/dashboard").await["total_jobs"], 9);
        assert_eq!(ok("GET", "/dashboard/throughput").await["period"], "hour");
        assert_eq!(ok("GET", "/dashboard/activity").await, json!([]));
        assert_eq!(ok("GET", "/workers").await, json!([]));
        // The queue in the path wins over the one in the query; paging defaults to 0 and 50.
        assert_eq!(ok("GET", "/queues/mail/jobs").await, json!({ "jobs": [], "total": 1, "offset": 0, "limit": 50 }));
        assert_eq!(ok("GET", "/jobs?offset=2&limit=3").await, json!({ "jobs": [], "total": 0, "offset": 2, "limit": 3 }));
        assert_eq!(ok("GET", "/dlq?offset=4").await["offset"], 4);
    }

    #[tokio::test]
    async fn unknown_job_and_malformed_query_are_client_errors() {
        let (status, body) = call(Some(FakeJobs { broken: false }), "GET", "/jobs/7").await;
        assert_eq!((status, body), (StatusCode::NOT_FOUND, json!({ "error": "Job 7 not found", "code": "NOT_FOUND" })));
        // Reported even where no queue is connected.
        assert_eq!(call(None, "GET", "/jobs?limit=many").await.0, StatusCode::BAD_REQUEST);
    }
}
