//! gRPC Job Queue Service implementation.

use crate::mappers::{accepted_batch, job_data_to_proto, job_error_to_status, job_info_to_proto, queue_stats_reply};
use arcana_proto::jobs::v1::{
    job_queue_service_server::JobQueueService,
    worker_service_server::WorkerService,
    CancelJobRequest, CancelJobResponse, CompleteRequest, CompleteResponse,
    DequeueRequest, DequeueResponse, EnqueueBatchRequest, EnqueueBatchResponse,
    EnqueueRequest, EnqueueResponse, FailRequest, FailResponse,
    GetJobRequest, GetJobResponse, GetQueueStatsRequest, GetQueueStatsResponse,
    HeartbeatRequest, HeartbeatResponse, JobEvent, RegisterWorkerRequest,
    RegisterWorkerResponse, RetryJobRequest, RetryJobResponse, WatchJobsRequest,
};
use arcana_jobs::{JobId, JobQueueInterface};
use std::pin::Pin;
use std::sync::Arc;
use tokio_stream::Stream;
use tonic::{Request, Response, Status};
use tracing::{debug, info};

/// How often a registered worker is told to send a heartbeat.
const HEARTBEAT_INTERVAL_SECS: u64 = 30;

/// Job Queue gRPC Service.
pub struct JobQueueServiceImpl {
    /// Job queue interface (optional).
    job_queue: Option<Arc<dyn JobQueueInterface>>,
}

impl JobQueueServiceImpl {
    /// Create a new job queue service without a backend.
    #[must_use]
    pub fn new() -> Self {
        Self { job_queue: None }
    }

    /// Create a new job queue service with a backend.
    pub fn with_queue(job_queue: Arc<dyn JobQueueInterface>) -> Self {
        Self {
            job_queue: Some(job_queue),
        }
    }

    /// Get the job queue, returning an error if not configured.
    fn require_queue(&self) -> Result<&Arc<dyn JobQueueInterface>, Status> {
        self.job_queue
            .as_ref()
            .ok_or_else(|| Status::unavailable("Job queue not configured"))
    }
}

impl Default for JobQueueServiceImpl {
    fn default() -> Self {
        Self::new()
    }
}

#[tonic::async_trait]
impl JobQueueService for JobQueueServiceImpl {
    async fn enqueue(
        &self,
        request: Request<EnqueueRequest>,
    ) -> Result<Response<EnqueueResponse>, Status> {
        let req = request.into_inner();
        info!(job_name = %req.name, queue = %req.queue, "Enqueuing job via gRPC");

        // For now, return stub - full implementation would require Job trait impl
        let job_id = uuid::Uuid::new_v4().to_string();
        let scheduled_at = chrono::Utc::now().to_rfc3339();

        Ok(Response::new(EnqueueResponse {
            job_id,
            scheduled_at,
        }))
    }

    async fn enqueue_batch(
        &self,
        request: Request<EnqueueBatchRequest>,
    ) -> Result<Response<EnqueueBatchResponse>, Status> {
        let req = request.into_inner();
        info!(count = req.jobs.len(), "Enqueuing batch of jobs via gRPC");

        Ok(Response::new(accepted_batch(req.jobs.len())))
    }

    async fn get_job(
        &self,
        request: Request<GetJobRequest>,
    ) -> Result<Response<GetJobResponse>, Status> {
        let req = request.into_inner();
        debug!(job_id = %req.job_id, "Getting job via gRPC");

        let info = self
            .require_queue()?
            .get_job(&req.job_id)
            .await
            .map_err(job_error_to_status)?
            .ok_or_else(|| Status::not_found(format!("Job {} not found", req.job_id)))?;

        Ok(Response::new(GetJobResponse { job: Some(job_info_to_proto(&info)) }))
    }

    async fn cancel_job(
        &self,
        request: Request<CancelJobRequest>,
    ) -> Result<Response<CancelJobResponse>, Status> {
        let req = request.into_inner();
        info!(job_id = %req.job_id, "Cancelling job via gRPC");

        let queue = self.require_queue()?;
        let job_id = JobId::from_string(&req.job_id);

        match queue.cancel_job(&job_id).await {
            Ok(()) => Ok(Response::new(CancelJobResponse { success: true })),
            Err(e) => Err(Status::internal(e.to_string())),
        }
    }

    async fn retry_job(
        &self,
        request: Request<RetryJobRequest>,
    ) -> Result<Response<RetryJobResponse>, Status> {
        let req = request.into_inner();
        info!(job_id = %req.job_id, "Retrying job via gRPC");

        let queue = self.require_queue()?;
        let job_id = JobId::from_string(&req.job_id);

        match queue.retry_job(&job_id).await {
            Ok(()) => Ok(Response::new(RetryJobResponse {
                job_id: job_id.to_string(),
            })),
            Err(e) => Err(Status::internal(e.to_string())),
        }
    }

    async fn get_queue_stats(
        &self,
        request: Request<GetQueueStatsRequest>,
    ) -> Result<Response<GetQueueStatsResponse>, Status> {
        let req = request.into_inner();
        debug!(queues = ?req.queues, "Getting queue stats via gRPC");

        let stats = self
            .require_queue()?
            .get_stats_of(&req.queues)
            .await
            .map_err(job_error_to_status)?;

        Ok(Response::new(queue_stats_reply(&stats)))
    }

    type WatchJobsStream = Pin<Box<dyn Stream<Item = Result<JobEvent, Status>> + Send>>;

    async fn watch_jobs(
        &self,
        request: Request<WatchJobsRequest>,
    ) -> Result<Response<Self::WatchJobsStream>, Status> {
        let req = request.into_inner();
        info!(queues = ?req.queues, "Starting job watch stream via gRPC");

        // TODO: Implement actual job event streaming
        let stream = tokio_stream::empty();
        Ok(Response::new(Box::pin(stream)))
    }
}

/// Worker gRPC Service for job processing coordination.
pub struct WorkerServiceImpl {
    /// Job queue interface (optional).
    job_queue: Option<Arc<dyn JobQueueInterface>>,
}

impl WorkerServiceImpl {
    /// Create a new worker service without a backend.
    #[must_use]
    pub fn new() -> Self {
        Self { job_queue: None }
    }

    /// Create a new worker service with a backend.
    pub fn with_queue(job_queue: Arc<dyn JobQueueInterface>) -> Self {
        Self {
            job_queue: Some(job_queue),
        }
    }

    /// Get the job queue, returning an error if not configured.
    fn require_queue(&self) -> Result<&Arc<dyn JobQueueInterface>, Status> {
        self.job_queue
            .as_ref()
            .ok_or_else(|| Status::unavailable("Job queue not configured"))
    }
}

impl Default for WorkerServiceImpl {
    fn default() -> Self {
        Self::new()
    }
}

#[tonic::async_trait]
impl WorkerService for WorkerServiceImpl {
    async fn register_worker(
        &self,
        request: Request<RegisterWorkerRequest>,
    ) -> Result<Response<RegisterWorkerResponse>, Status> {
        let req = request.into_inner();
        info!(worker_id = %req.worker_id, queues = ?req.queues, "Worker registering via gRPC");

        self.require_queue()?
            .worker_registry()
            .register(&req.worker_id, req.queues, req.concurrency);

        Ok(Response::new(RegisterWorkerResponse {
            success: true,
            heartbeat_interval_secs: HEARTBEAT_INTERVAL_SECS,
        }))
    }

    async fn heartbeat(
        &self,
        request: Request<HeartbeatRequest>,
    ) -> Result<Response<HeartbeatResponse>, Status> {
        let req = request.into_inner();
        debug!(
            worker_id = %req.worker_id,
            active_jobs = req.active_jobs,
            "Worker heartbeat via gRPC"
        );

        let queue = self.require_queue()?;
        let is_alive = queue
            .worker_registry()
            .heartbeat(&req.worker_id, req.active_jobs);

        Ok(Response::new(HeartbeatResponse {
            continue_processing: is_alive,
        }))
    }

    async fn dequeue(
        &self,
        request: Request<DequeueRequest>,
    ) -> Result<Response<DequeueResponse>, Status> {
        let req = request.into_inner();
        debug!(worker_id = %req.worker_id, queues = ?req.queues, max_jobs = req.max_jobs, "Worker dequeuing jobs via gRPC");

        let queue = self.require_queue()?;
        let queues: Vec<&str> = req.queues.iter().map(std::string::String::as_str).collect();

        let jobs = queue
            .dequeue_for_worker(&queues, &req.worker_id, req.max_jobs)
            .await
            .map_err(job_error_to_status)?;

        Ok(Response::new(DequeueResponse {
            jobs: jobs.iter().map(job_data_to_proto).collect(),
        }))
    }

    async fn complete(
        &self,
        request: Request<CompleteRequest>,
    ) -> Result<Response<CompleteResponse>, Status> {
        let req = request.into_inner();
        info!(
            worker_id = %req.worker_id,
            job_id = %req.job_id,
            "Job completed via gRPC"
        );

        self.require_queue()?
            .complete_for_worker(&req.worker_id, &JobId::from_string(&req.job_id), req.result)
            .await
            .map_err(job_error_to_status)?;

        Ok(Response::new(CompleteResponse { success: true }))
    }

    async fn fail(
        &self,
        request: Request<FailRequest>,
    ) -> Result<Response<FailResponse>, Status> {
        let req = request.into_inner();
        info!(worker_id = %req.worker_id, job_id = %req.job_id, error = %req.error, should_retry = req.should_retry, "Job failed via gRPC");

        let (retried, dead_lettered) = self
            .require_queue()?
            .fail_for_worker(&req.worker_id, &JobId::from_string(&req.job_id), &req.error, req.should_retry)
            .await
            .map_err(job_error_to_status)?;

        Ok(Response::new(FailResponse { retried, dead_lettered }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::di::{job_queue_service_on, unconnected_job_services, worker_service_on};
    use arcana_jobs::{
        queue::QueueStats, redis::RedisJobQueue, DashboardStats, JobData, JobError, JobInfo, JobResult, JobSearchQuery, JobSearchResult, JobStatusTracker,
        WorkerHealth, WorkerRegistry,
    };
    use arcana_proto::jobs::v1::{Job, JobStatus, Priority};
    use tonic::Code;

    fn job() -> JobData {
        JobData {
            id: JobId::from_string("0190a1b2-0000-7000-8000-000000000001"),
            name: "mail".into(),
            queue: "default".into(),
            payload: "{}".into(),
            priority: 10,
            attempt: 1,
            max_attempts: 3,
            timeout_secs: 60,
            created_at: chrono::DateTime::UNIX_EPOCH,
            scheduled_at: chrono::DateTime::UNIX_EPOCH,
            correlation_id: Some("c1".into()),
            tags: vec!["t".into()],
            retry_policy: None,
            unique_key: None,
            unique_ttl_secs: 0,
            last_error: None,
        }
    }

    fn stats(queue: &str, pending: u64) -> QueueStats {
        QueueStats { queue: queue.into(), pending, active: 1, completed: 2, failed: 3, dead_letter: 4, delayed: 5 }
    }

    /// Knows one job (`mail`), hands it to live workers, and refuses the job ID `broken`.
    struct FakeQueue {
        workers: WorkerRegistry,
    }

    impl FakeQueue {
        fn accept(job_id: &JobId) -> JobResult<()> {
            if job_id.to_string() == job().id.to_string() { Ok(()) } else { Err(JobError::NotFound(job_id.to_string())) }
        }
    }

    #[async_trait::async_trait]
    impl JobQueueInterface for FakeQueue {
        fn redis_queue(&self) -> &RedisJobQueue {
            unimplemented!("no Redis in unit tests")
        }
        fn status_tracker(&self) -> &JobStatusTracker {
            unimplemented!("no Redis in unit tests")
        }
        async fn get_job(&self, job_id: &str) -> JobResult<Option<JobInfo>> {
            if job_id == "broken" {
                return Err(JobError::ExecutionFailed("down".into()));
            }
            Ok(Self::accept(&JobId::from_string(job_id)).is_ok().then(|| JobInfo { status: "RUNNING".into(), ..job().into() }))
        }
        async fn search_jobs(&self, _query: JobSearchQuery) -> JobResult<JobSearchResult> {
            unimplemented!()
        }
        async fn get_queue_stats(&self, queue_name: &str) -> JobResult<QueueStats> {
            Ok(stats(queue_name, 7))
        }
        async fn get_all_queue_stats(&self) -> JobResult<Vec<QueueStats>> {
            Ok(vec![stats("default", 10), stats("mail", 20)])
        }
        async fn get_dashboard_stats(&self) -> JobResult<DashboardStats> {
            unimplemented!()
        }
        async fn get_worker_health(&self) -> JobResult<Vec<WorkerHealth>> {
            unimplemented!()
        }
        async fn cancel_job(&self, job_id: &JobId) -> JobResult<()> {
            Self::accept(job_id)
        }
        async fn retry_job(&self, job_id: &JobId) -> JobResult<()> {
            Self::accept(job_id)
        }
        async fn retry_dlq_job(&self, job_id: &JobId) -> JobResult<()> {
            Self::accept(job_id)
        }
        async fn purge_completed(&self, _older_than_secs: u64) -> JobResult<u64> {
            unimplemented!()
        }
        fn queue_names(&self) -> &[String] {
            &[]
        }
        fn worker_registry(&self) -> &WorkerRegistry {
            &self.workers
        }
        async fn dequeue_for_worker(&self, _queues: &[&str], worker_id: &str, _max: u32) -> JobResult<Vec<JobData>> {
            Ok(if self.workers.is_worker_alive(worker_id) { vec![job()] } else { vec![] })
        }
        async fn complete_job(&self, job_id: &JobId, _result: Option<String>) -> JobResult<()> {
            Self::accept(job_id)
        }
        async fn fail_job(&self, job_id: &JobId, _error: &str, should_retry: bool) -> JobResult<(bool, bool)> {
            Self::accept(job_id).map(|()| (should_retry, !should_retry))
        }
    }

    fn queue() -> Arc<FakeQueue> {
        Arc::new(FakeQueue { workers: WorkerRegistry::new() })
    }

    #[tokio::test]
    async fn get_job_describes_the_job() {
        let service = job_queue_service_on(queue());
        let get = |id: String| service.get_job(Request::new(GetJobRequest { job_id: id }));

        let info = get(job().id.to_string()).await.unwrap().into_inner().job.unwrap();
        assert_eq!(info.status, JobStatus::Running as i32);
        let described = info.job.unwrap();
        assert_eq!((described.name.as_str(), described.priority, described.timeout_secs), ("mail", Priority::High as i32, 300));
        assert_eq!((described.payload.as_str(), described.correlation_id), ("", None));

        assert_eq!(get("other".into()).await.unwrap_err().code(), Code::NotFound);
        assert_eq!(get("broken".into()).await.unwrap_err().code(), Code::Internal);
    }

    #[tokio::test]
    async fn stats_cover_the_named_queues_or_all_and_add_up() {
        let service = job_queue_service_on(queue());
        let get = |queues: Vec<String>| service.get_queue_stats(Request::new(GetQueueStatsRequest { queues }));

        let all = get(vec![]).await.unwrap().into_inner();
        let total = all.total.unwrap();
        assert_eq!(all.queues.len(), 2);
        assert_eq!((total.queue.as_str(), total.pending, total.active, total.completed), ("total", 30, 2, 4));
        assert_eq!((total.failed, total.dead_letter, total.delayed), (6, 8, 10));

        let named = get(vec!["mail".into()]).await.unwrap().into_inner();
        assert_eq!((named.queues.len(), named.queues[0].queue.as_str(), named.queues[0].pending), (1, "mail", 7));
    }

    #[tokio::test]
    async fn cancel_retry_and_enqueue_answer() {
        let service = job_queue_service_on(queue());
        let id = job().id.to_string();
        assert!(service.cancel_job(Request::new(CancelJobRequest { job_id: id.clone(), ..Default::default() })).await.unwrap().into_inner().success);
        assert_eq!(service.retry_job(Request::new(RetryJobRequest { job_id: id.clone() })).await.unwrap().into_inner().job_id, id);
        let batch = EnqueueBatchRequest { jobs: vec![EnqueueRequest::default(), EnqueueRequest::default()] };
        assert_eq!(service.enqueue_batch(Request::new(batch)).await.unwrap().into_inner().results.len(), 2);
    }

    #[tokio::test]
    async fn a_worker_registers_takes_a_job_and_reports_it() {
        let queue = queue();
        let service = worker_service_on(queue.clone());
        let dequeue = || {
            service.dequeue(Request::new(DequeueRequest { worker_id: "w1".into(), queues: vec!["default".into()], max_jobs: 1 }))
        };
        assert!(dequeue().await.unwrap().into_inner().jobs.is_empty());

        let register = RegisterWorkerRequest {
            worker_id: "w1".into(),
            queues: vec!["default".into()],
            concurrency: 2,
            ..Default::default()
        };
        assert_eq!(service.register_worker(Request::new(register)).await.unwrap().into_inner().heartbeat_interval_secs, 30);
        let heartbeat = HeartbeatRequest { worker_id: "w1".into(), active_jobs: 1 };
        assert!(service.heartbeat(Request::new(heartbeat)).await.unwrap().into_inner().continue_processing);

        let jobs: Vec<Job> = dequeue().await.unwrap().into_inner().jobs;
        assert_eq!((jobs[0].payload.as_str(), jobs[0].timeout_secs, jobs[0].correlation_id.as_deref()), ("{}", 60, Some("c1")));

        let complete = |job_id: String| {
            service.complete(Request::new(CompleteRequest { worker_id: "w1".into(), job_id, result: None }))
        };
        complete(jobs[0].id.clone()).await.unwrap();
        assert_eq!(complete("other".into()).await.unwrap_err().code(), Code::Internal);

        let fail = |job_id: String| {
            service.fail(Request::new(FailRequest { worker_id: "w1".into(), job_id, error: "boom".into(), should_retry: true }))
        };
        let failed = fail(jobs[0].id.clone()).await.unwrap().into_inner();
        assert_eq!((failed.retried, failed.dead_lettered), (true, false));
        assert_eq!(fail("other".into()).await.unwrap_err().code(), Code::Internal);

        // A refused report does not count.
        let worker = queue.workers.get_worker("w1").unwrap();
        assert_eq!((worker.jobs_processed, worker.jobs_failed), (1, 1));
    }

    #[tokio::test]
    async fn without_a_queue_calls_are_unavailable() {
        let (jobs, workers) = unconnected_job_services();
        let get = jobs.get_job(Request::new(GetJobRequest { job_id: "1".into() })).await;
        assert_eq!(get.unwrap_err().code(), Code::Unavailable);
        let complete = CompleteRequest { worker_id: "w".into(), job_id: "1".into(), result: None };
        assert_eq!(workers.complete(Request::new(complete)).await.unwrap_err().code(), Code::Unavailable);
    }
}
