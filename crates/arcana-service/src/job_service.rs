//! Job management service trait definition.

use crate::dto::{
    ActivityEntry, DashboardResponse, JobResponse, JobSearchParams, JobSearchResponse, MessageResponse, PurgeResponse,
    QueueInfo, QueuesResponse, ThroughputParams, ThroughputResponse, WorkerResponse,
};
use arcana_core::Interface;
use arcana_jobs::JobResult;
use async_trait::async_trait;

/// Inspects and manages the job queues for administrators.
#[async_trait]
pub trait JobService: Interface + Send + Sync {
    /// Lists all queues with their statistics.
    async fn list_queues(&self) -> JobResult<QueuesResponse>;

    /// Statistics of one queue.
    async fn queue_stats(&self, queue: &str) -> JobResult<QueueInfo>;

    /// Removes completed jobs that finished more than a day ago.
    async fn purge_completed(&self) -> JobResult<PurgeResponse>;

    /// Searches jobs.
    async fn search_jobs(&self, params: JobSearchParams) -> JobResult<JobSearchResponse>;

    /// One job, `None` if it is unknown.
    async fn get_job(&self, job_id: &str) -> JobResult<Option<JobResponse>>;

    /// Cancels a pending job.
    async fn cancel_job(&self, job_id: &str) -> JobResult<MessageResponse>;

    /// Queues a failed job again.
    async fn retry_job(&self, job_id: &str) -> JobResult<MessageResponse>;

    /// Lists dead-lettered jobs. Only the paging of `params` applies.
    async fn list_dead_letters(&self, params: JobSearchParams) -> JobResult<JobSearchResponse>;

    /// Queues a dead-lettered job again.
    async fn retry_dead_letter(&self, job_id: &str) -> JobResult<MessageResponse>;

    /// Totals over all queues.
    async fn dashboard(&self) -> JobResult<DashboardResponse>;

    /// The latest job events.
    async fn recent_activity(&self) -> JobResult<Vec<ActivityEntry>>;

    /// Throughput of a queue over a period.
    async fn throughput(&self, params: ThroughputParams) -> JobResult<ThroughputResponse>;

    /// Workers and their health.
    async fn list_workers(&self) -> JobResult<Vec<WorkerResponse>>;
}
