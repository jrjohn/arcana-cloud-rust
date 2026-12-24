//! Job management service implementation.

use crate::dto::{
    ActivityEntry, DashboardResponse, JobResponse, JobSearchParams, JobSearchResponse, MessageResponse, PurgeResponse,
    QueueInfo, QueuesResponse, ThroughputParams, ThroughputResponse, WorkerResponse,
};
use crate::job_service::JobService;
use arcana_jobs::{JobId, JobQueueInterface, JobResult, JobSearchQuery, JobStatus, ThroughputPeriod};
use async_trait::async_trait;
use std::sync::Arc;

/// Completed jobs younger than this survive a purge.
const PURGE_AGE_SECS: u64 = 24 * 60 * 60;
/// Entries in the activity list.
const ACTIVITY_LIMIT: usize = 50;
const DEFAULT_QUEUE: &str = "default";

/// [`JobService`] on top of the process's job queue.
pub struct JobServiceImpl {
    queue: Arc<dyn JobQueueInterface>,
}

impl JobServiceImpl {
    /// Creates the service on `queue`.
    #[must_use]
    pub fn new(queue: Arc<dyn JobQueueInterface>) -> Self {
        Self { queue }
    }
}

/// An unknown period name means the last hour.
fn parse_period(period: &str) -> ThroughputPeriod {
    match period {
        "day" | "24h" => ThroughputPeriod::Last24Hours,
        "week" | "7d" => ThroughputPeriod::Last7Days,
        _ => ThroughputPeriod::LastHour,
    }
}

#[async_trait]
impl JobService for JobServiceImpl {
    async fn list_queues(&self) -> JobResult<QueuesResponse> {
        let stats = self.queue.get_all_queue_stats().await?;
        Ok(QueuesResponse { queues: stats.into_iter().map(Into::into).collect() })
    }

    async fn queue_stats(&self, queue: &str) -> JobResult<QueueInfo> {
        Ok(self.queue.get_queue_stats(queue).await?.into())
    }

    async fn purge_completed(&self) -> JobResult<PurgeResponse> {
        Ok(PurgeResponse { removed: self.queue.purge_completed(PURGE_AGE_SECS).await? })
    }

    async fn search_jobs(&self, params: JobSearchParams) -> JobResult<JobSearchResponse> {
        Ok(self.queue.search_jobs(params.into()).await?.into())
    }

    async fn get_job(&self, job_id: &str) -> JobResult<Option<JobResponse>> {
        Ok(self.queue.get_job(job_id).await?.map(Into::into))
    }

    async fn cancel_job(&self, job_id: &str) -> JobResult<MessageResponse> {
        let job_id = JobId::from_string(job_id);
        self.queue.cancel_job(&job_id).await?;
        Ok(MessageResponse::new(format!("Job {job_id} cancelled")))
    }

    async fn retry_job(&self, job_id: &str) -> JobResult<MessageResponse> {
        let job_id = JobId::from_string(job_id);
        self.queue.retry_job(&job_id).await?;
        Ok(MessageResponse::new(format!("Job {job_id} queued for retry")))
    }

    async fn list_dead_letters(&self, params: JobSearchParams) -> JobResult<JobSearchResponse> {
        let query = JobSearchQuery::new()
            .status(JobStatus::DeadLetter)
            .offset(params.offset)
            .limit(params.limit);
        Ok(self.queue.search_jobs(query).await?.into())
    }

    async fn retry_dead_letter(&self, job_id: &str) -> JobResult<MessageResponse> {
        let job_id = JobId::from_string(job_id);
        self.queue.retry_dlq_job(&job_id).await?;
        Ok(MessageResponse::new(format!("DLQ job {job_id} queued for retry")))
    }

    async fn dashboard(&self) -> JobResult<DashboardResponse> {
        Ok(self.queue.get_dashboard_stats().await?.into())
    }

    async fn recent_activity(&self) -> JobResult<Vec<ActivityEntry>> {
        let activities = self.queue.status_tracker().get_recent_activity(ACTIVITY_LIMIT).await?;
        Ok(activities.into_iter().map(Into::into).collect())
    }

    async fn throughput(&self, params: ThroughputParams) -> JobResult<ThroughputResponse> {
        let queue = params.queue.as_deref().unwrap_or(DEFAULT_QUEUE);
        let metrics = self.queue.status_tracker().get_throughput(queue, parse_period(&params.period)).await?;
        Ok(metrics.into())
    }

    async fn list_workers(&self) -> JobResult<Vec<WorkerResponse>> {
        Ok(self.queue.get_worker_health().await?.into_iter().map(Into::into).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcana_jobs::{
        queue::QueueStats, redis::RedisJobQueue, DashboardStats, JobData, JobInfo, JobSearchResult, JobStatusTracker,
        WorkerHealth, WorkerRegistry,
    };
    use parking_lot::Mutex;

    /// Records the calls it gets.
    #[derive(Default)]
    struct FakeQueue {
        workers: WorkerRegistry,
        calls: Mutex<Vec<String>>,
        searches: Mutex<Vec<JobSearchQuery>>,
    }

    impl FakeQueue {
        fn record(&self, call: &str, subject: impl ToString) -> JobResult<()> {
            self.calls.lock().push(format!("{call} {}", subject.to_string()));
            Ok(())
        }
    }

    fn stats(queue: &str) -> QueueStats {
        QueueStats { queue: queue.into(), pending: 1, active: 2, completed: 3, failed: 4, dead_letter: 5, delayed: 6 }
    }

    #[async_trait]
    impl JobQueueInterface for FakeQueue {
        fn redis_queue(&self) -> &RedisJobQueue {
            unimplemented!("no Redis in unit tests")
        }
        fn status_tracker(&self) -> &JobStatusTracker {
            unimplemented!("no Redis in unit tests")
        }
        async fn get_job(&self, job_id: &str) -> JobResult<Option<JobInfo>> {
            Ok((job_id == "known").then(|| JobInfo {
                id: JobId::new(),
                name: "send".into(),
                queue: "mail".into(),
                status: "pending".into(),
                attempt: 1,
                max_attempts: 3,
                created_at: chrono::DateTime::UNIX_EPOCH,
                scheduled_at: chrono::DateTime::UNIX_EPOCH,
                started_at: None,
                completed_at: None,
                priority: 10,
                last_error: None,
                tags: vec![],
                worker_id: None,
            }))
        }
        async fn search_jobs(&self, query: JobSearchQuery) -> JobResult<JobSearchResult> {
            let (offset, limit) = (query.offset, query.limit);
            self.searches.lock().push(query);
            Ok(JobSearchResult { jobs: vec![self.get_job("known").await?.unwrap()], total: 1, offset, limit })
        }
        async fn get_queue_stats(&self, queue_name: &str) -> JobResult<QueueStats> {
            Ok(stats(queue_name))
        }
        async fn get_all_queue_stats(&self) -> JobResult<Vec<QueueStats>> {
            Ok(vec![stats("default"), stats("mail")])
        }
        async fn get_dashboard_stats(&self) -> JobResult<DashboardStats> {
            Ok(DashboardStats { total_jobs: 21, total_dead_letter: 5, queues: vec![stats("mail")], ..Default::default() })
        }
        async fn get_worker_health(&self) -> JobResult<Vec<WorkerHealth>> {
            Ok(vec![])
        }
        async fn cancel_job(&self, job_id: &JobId) -> JobResult<()> {
            self.record("cancel", job_id)
        }
        async fn retry_job(&self, job_id: &JobId) -> JobResult<()> {
            self.record("retry", job_id)
        }
        async fn retry_dlq_job(&self, job_id: &JobId) -> JobResult<()> {
            self.record("retry-dlq", job_id)
        }
        async fn purge_completed(&self, older_than_secs: u64) -> JobResult<u64> {
            self.record("purge", older_than_secs).map(|()| 3)
        }
        fn queue_names(&self) -> &[String] {
            &[]
        }
        fn worker_registry(&self) -> &WorkerRegistry {
            &self.workers
        }
        async fn dequeue_for_worker(&self, _queues: &[&str], _worker_id: &str, _max: u32) -> JobResult<Vec<JobData>> {
            unimplemented!()
        }
        async fn complete_job(&self, _job_id: &JobId, _result: Option<String>) -> JobResult<()> {
            unimplemented!()
        }
        async fn fail_job(&self, _job_id: &JobId, _error: &str, _should_retry: bool) -> JobResult<(bool, bool)> {
            unimplemented!()
        }
    }

    fn service() -> (JobServiceImpl, Arc<FakeQueue>) {
        let queue = Arc::new(FakeQueue::default());
        (JobServiceImpl::new(queue.clone()), queue)
    }

    fn params() -> JobSearchParams {
        JobSearchParams { status: Some("failed".into()), queue: Some("mail".into()), name: None, tag: None, offset: 5, limit: 7 }
    }

    #[tokio::test]
    async fn queues_and_dashboard_are_summarised() {
        let (service, _) = service();
        let names: Vec<String> = service.list_queues().await.unwrap().queues.into_iter().map(|q| q.name).collect();
        assert_eq!(names, ["default", "mail"]);
        let mail = service.queue_stats("mail").await.unwrap();
        assert_eq!((mail.pending, mail.active, mail.completed, mail.failed, mail.delayed), (1, 2, 3, 4, 6));
        let dashboard = service.dashboard().await.unwrap();
        assert_eq!((dashboard.total_jobs, dashboard.dead_letter, dashboard.queues.len()), (21, 5, 1));
        assert!(service.list_workers().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn dead_letters_are_searched_by_status_and_paging_only() {
        let (service, queue) = service();
        let found = service.search_jobs(params()).await.unwrap();
        assert_eq!((found.total, found.offset, found.limit, found.jobs[0].name.as_str()), (1, 5, 7, "send"));
        service.list_dead_letters(params()).await.unwrap();

        let searches = queue.searches.lock();
        assert_eq!((searches[0].status, searches[0].queue.as_deref()), (Some(JobStatus::Failed), Some("mail")));
        assert_eq!((searches[1].status, searches[1].queue.as_deref()), (Some(JobStatus::DeadLetter), None));
        assert_eq!((searches[1].offset, searches[1].limit), (5, 7));
    }

    #[tokio::test]
    async fn job_commands_reach_the_queue() {
        let (service, queue) = service();
        let id = JobId::new().to_string();
        assert_eq!(service.cancel_job(&id).await.unwrap().message, format!("Job {id} cancelled"));
        assert_eq!(service.retry_job(&id).await.unwrap().message, format!("Job {id} queued for retry"));
        assert_eq!(service.retry_dead_letter(&id).await.unwrap().message, format!("DLQ job {id} queued for retry"));
        assert_eq!(service.purge_completed().await.unwrap().removed, 3);
        let expected = [format!("cancel {id}"), format!("retry {id}"), format!("retry-dlq {id}"), "purge 86400".into()];
        assert_eq!(*queue.calls.lock(), expected);

        assert!(service.get_job("known").await.unwrap().is_some());
        assert!(service.get_job("other").await.unwrap().is_none());
    }

    #[test]
    fn periods_have_two_names_and_a_default() {
        for (name, period) in [
            ("day", ThroughputPeriod::Last24Hours),
            ("24h", ThroughputPeriod::Last24Hours),
            ("week", ThroughputPeriod::Last7Days),
            ("7d", ThroughputPeriod::Last7Days),
            ("hour", ThroughputPeriod::LastHour),
            ("century", ThroughputPeriod::LastHour),
        ] {
            assert_eq!(parse_period(name), period);
        }
    }
}
