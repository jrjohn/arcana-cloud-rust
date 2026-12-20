//! The worker pool records job counters into the Prometheus recorder that the
//! worker role installs, and they show up on its `/metrics` endpoint.
//!
//! Drives the production pieces end to end: `install_metrics` (the recorder the
//! worker role installs), `WorkerPool::start` (the processing loop that records)
//! and `ops_router` (the handler that renders `/metrics`). Only the queue is an
//! in-memory stand-in for Redis.

use arcana_jobs::{
    Job, JobContext, JobData, JobError, JobId, JobInfo, JobQueue, JobResult, QueuedJob,
    WorkerPool, WorkerPoolConfig,
};
use crate::handler::ops::{ops_router, OpsState};
use crate::jobs_runtime::install_metrics;
use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tower::ServiceExt;

#[derive(Serialize, Deserialize)]
struct SucceedingJob;

#[async_trait]
impl Job for SucceedingJob {
    const NAME: &'static str = "metrics_ok";
    async fn execute(&self, _ctx: JobContext) -> Result<(), JobError> {
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct FailingJob;

#[async_trait]
impl Job for FailingJob {
    const NAME: &'static str = "metrics_fail";
    async fn execute(&self, _ctx: JobContext) -> Result<(), JobError> {
        Err(JobError::ExecutionFailed("boom".to_string()))
    }
}

/// In-memory queue: hands out the seeded jobs once, records outcomes.
#[derive(Default)]
struct MemoryQueue {
    pending: Mutex<VecDeque<JobData>>,
    settled: Mutex<usize>,
}

impl MemoryQueue {
    fn settled(&self) -> usize {
        *self.settled.lock().unwrap()
    }
}

#[async_trait]
impl JobQueue for MemoryQueue {
    async fn enqueue_with<J: Job>(&self, queued: QueuedJob<J>) -> JobResult<JobId> {
        let data = queued.build()?;
        let id = data.id.clone();
        self.pending.lock().unwrap().push_back(data);
        Ok(id)
    }
    async fn dequeue(&self, _queues: &[&str], _worker_id: &str) -> JobResult<Option<JobData>> {
        Ok(self.pending.lock().unwrap().pop_front())
    }
    async fn complete(&self, _job_id: &JobId) -> JobResult<()> {
        *self.settled.lock().unwrap() += 1;
        Ok(())
    }
    async fn fail(&self, _job_id: &JobId, _error: &JobError) -> JobResult<()> {
        *self.settled.lock().unwrap() += 1;
        Ok(())
    }
    async fn retry(&self, _job_data: &JobData) -> JobResult<()> {
        Ok(())
    }
    async fn dead_letter(&self, _job_data: &JobData, _error: &JobError) -> JobResult<()> {
        Ok(())
    }
    async fn get_job(&self, _job_id: &JobId) -> JobResult<Option<JobInfo>> {
        Ok(None)
    }
    async fn queue_length(&self, _queue: &str) -> JobResult<u64> {
        Ok(0)
    }
    async fn list_jobs(&self, _queue: &str, _limit: usize, _offset: usize) -> JobResult<Vec<JobInfo>> {
        Ok(Vec::new())
    }
    async fn list_dlq(&self, _limit: usize, _offset: usize) -> JobResult<Vec<JobInfo>> {
        Ok(Vec::new())
    }
    async fn retry_dlq(&self, _job_id: &JobId) -> JobResult<()> {
        Ok(())
    }
    async fn delete(&self, _job_id: &JobId) -> JobResult<()> {
        Ok(())
    }
    async fn purge_completed(&self, _older_than: Duration) -> JobResult<u64> {
        Ok(0)
    }
    async fn cancel(&self, _job_id: &JobId) -> JobResult<()> {
        Ok(())
    }
    async fn health_check(&self) -> JobResult<()> {
        Ok(())
    }
}

async fn scrape(router: axum::Router) -> String {
    let response = router
        .oneshot(Request::builder().uri("/metrics").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    String::from_utf8(response.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
}

fn sample(body: &str, name: &str, labels: &[&str]) -> Option<f64> {
    body.lines()
        .filter(|line| line.starts_with(name) && labels.iter().all(|l| line.contains(l)))
        .find_map(|line| line.rsplit(' ').next()?.parse().ok())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn processed_jobs_are_counted_on_the_metrics_endpoint() {
    let handle = install_metrics("worker").expect("first recorder in this test binary");
    let router = ops_router(OpsState::new(Arc::new(AtomicBool::new(true)), handle));

    let before = scrape(router.clone()).await;
    assert_eq!(sample(&before, "arcana_jobs_completed_total", &["metrics_ok"]), None);

    let queue = Arc::new(MemoryQueue::default());
    queue.enqueue(SucceedingJob).await.unwrap();
    queue.enqueue(SucceedingJob).await.unwrap();
    queue.enqueue(FailingJob).await.unwrap();

    let pool = Arc::new(WorkerPool::new(
        queue.clone(),
        WorkerPoolConfig { concurrency: 1, poll_interval: Duration::from_millis(5), ..Default::default() },
    ));
    pool.register_job::<SucceedingJob>();
    pool.register_job::<FailingJob>();
    let runner = {
        let pool = pool.clone();
        tokio::spawn(async move { pool.start().await })
    };
    tokio::time::timeout(Duration::from_secs(10), async {
        while queue.settled() < 3 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("worker pool settles all three jobs");
    pool.stop();
    let _ = tokio::time::timeout(Duration::from_secs(5), runner).await;

    let after = scrape(router).await;
    assert_eq!(sample(&after, "arcana_jobs_dequeued_total", &["metrics_ok"]), Some(2.0), "{after}");
    assert_eq!(sample(&after, "arcana_jobs_completed_total", &["metrics_ok"]), Some(2.0), "{after}");
    assert_eq!(
        sample(&after, "arcana_jobs_failed_total", &["metrics_fail", "error_type=\"execution_failed\""]),
        Some(1.0),
        "{after}"
    );
    assert_eq!(sample(&after, "arcana_jobs_completed_total", &["metrics_fail"]), None, "{after}");
    assert_eq!(
        sample(&after, "arcana_job_duration_seconds_count", &["metrics_ok", "status=\"completed\""]),
        Some(2.0),
        "{after}"
    );
}
