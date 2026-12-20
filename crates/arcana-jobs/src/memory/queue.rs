//! In-process [`JobQueue`].

use crate::config::JobsConfig;
use crate::error::{JobError, JobResult};
use crate::job::{JobData, JobId, JobInfo};
use crate::metrics::JobMetrics;
use crate::queue::{JobQueue, Priority};
use crate::retry::RetryPolicy;
use async_trait::async_trait;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::time::Duration;
use tracing::debug;

/// Where a stored job currently is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Slot {
    /// Waiting; runnable once `scheduled_at` has passed.
    Pending,
    /// Handed to a worker.
    Active(String),
    /// Retries exhausted.
    Dead,
}

#[derive(Default)]
struct State {
    jobs: HashMap<String, (JobData, Slot)>,
    completed: Vec<(DateTime<Utc>, JobData)>,
    /// unique key -> (owning job id, expiry)
    unique: HashMap<String, (String, DateTime<Utc>)>,
}

impl State {
    fn release_unique(&mut self, data: &JobData) {
        if let Some(key) = &data.unique_key {
            if self.unique.get(key).is_some_and(|(owner, _)| owner == data.id.as_str()) {
                self.unique.remove(key);
            }
        }
    }

    fn pending_in(&self, queue: &str) -> Vec<&JobData> {
        let mut pending: Vec<&JobData> = self
            .jobs
            .values()
            .filter(|(data, slot)| *slot == Slot::Pending && data.queue == queue)
            .map(|(data, _)| data)
            .collect();
        pending.sort_by_key(|data| (std::cmp::Reverse(data.priority), data.scheduled_at));
        pending
    }
}

/// Job queue held in this process's memory.
pub struct InMemoryJobQueue {
    state: Mutex<State>,
    dlq_enabled: bool,
}

impl InMemoryJobQueue {
    /// Creates an empty queue honouring `config.queue.dlq.enabled`.
    #[must_use]
    pub fn new(config: &JobsConfig) -> Self {
        Self {
            state: Mutex::new(State::default()),
            dlq_enabled: config.queue.dlq.enabled,
        }
    }

    /// Number of completed-job records currently retained.
    #[must_use]
    pub fn completed_count(&self) -> usize {
        self.state.lock().completed.len()
    }

    fn retry_delay(data: &JobData) -> Duration {
        data.retry_policy
            .as_deref()
            .and_then(|json| serde_json::from_str::<RetryPolicy>(json).ok())
            .map_or(Duration::from_secs(1), |policy| policy.delay_for_attempt(data.attempt))
    }

    fn should_retry(data: &JobData, error: &JobError) -> bool {
        let within_attempts = data
            .retry_policy
            .as_deref()
            .and_then(|json| serde_json::from_str::<RetryPolicy>(json).ok())
            .map_or(data.attempt < data.max_attempts, |policy| policy.should_retry(data.attempt));
        within_attempts && error.is_retryable()
    }
}

#[async_trait]
impl JobQueue for InMemoryJobQueue {
    async fn enqueue_data(&self, data: JobData) -> JobResult<JobId> {
        let id = data.id.clone();
        let now = Utc::now();
        {
            let mut state = self.state.lock();
            if let Some(key) = &data.unique_key {
                if state.unique.get(key).is_some_and(|(_, expires)| *expires > now) {
                    return Err(JobError::Duplicate(format!(
                        "a job with unique key '{key}' is already queued"
                    )));
                }
                let ttl = ChronoDuration::seconds(i64::try_from(data.unique_ttl_secs.max(1)).unwrap_or(i64::MAX));
                state.unique.insert(key.clone(), (id.to_string(), now + ttl));
            }
            debug!(job_id = %id, queue = %data.queue, scheduled_at = %data.scheduled_at, "Enqueued job (memory)");
            JobMetrics::job_enqueued(&data.queue, &data.name, &format!("{:?}", Priority::from(data.priority)));
            state.jobs.insert(id.to_string(), (data, Slot::Pending));
        }
        Ok(id)
    }

    async fn dequeue(&self, queues: &[&str], worker_id: &str) -> JobResult<Option<JobData>> {
        let now = Utc::now();
        let mut state = self.state.lock();
        for queue in queues {
            let next = state
                .pending_in(queue)
                .into_iter()
                .find(|data| data.scheduled_at <= now)
                .map(|data| data.id.to_string());
            if let Some(id) = next {
                if let Some((data, slot)) = state.jobs.get_mut(&id) {
                    data.increment_attempt();
                    *slot = Slot::Active(worker_id.to_string());
                    return Ok(Some(data.clone()));
                }
            }
        }
        Ok(None)
    }

    async fn complete(&self, job_id: &JobId) -> JobResult<()> {
        let mut state = self.state.lock();
        if let Some((data, _)) = state.jobs.remove(job_id.as_str()) {
            state.release_unique(&data);
            state.completed.push((Utc::now(), data));
        }
        Ok(())
    }

    async fn fail(&self, job_id: &JobId, error: &JobError) -> JobResult<()> {
        let data = {
            let mut state = self.state.lock();
            let Some((data, _)) = state.jobs.get_mut(job_id.as_str()) else {
                return Ok(());
            };
            data.set_error(error);
            data.clone()
        };
        if Self::should_retry(&data, error) {
            self.retry(&data).await?;
            JobMetrics::job_retried(&data.queue, &data.name, data.attempt);
        } else {
            self.dead_letter(&data, error).await?;
            JobMetrics::job_dead_lettered(&data.queue, &data.name, error.metric_label());
        }
        Ok(())
    }

    async fn retry(&self, job_data: &JobData) -> JobResult<()> {
        let mut retried = job_data.clone();
        retried.scheduled_at =
            Utc::now() + ChronoDuration::from_std(Self::retry_delay(job_data)).unwrap_or_default();
        self.state
            .lock()
            .jobs
            .insert(retried.id.to_string(), (retried, Slot::Pending));
        Ok(())
    }

    async fn dead_letter(&self, job_data: &JobData, error: &JobError) -> JobResult<()> {
        let mut state = self.state.lock();
        if self.dlq_enabled {
            let mut dead = job_data.clone();
            dead.set_error(error);
            state.jobs.insert(dead.id.to_string(), (dead, Slot::Dead));
        } else if let Some((data, _)) = state.jobs.remove(job_data.id.as_str()) {
            state.release_unique(&data);
        }
        Ok(())
    }

    async fn get_job(&self, job_id: &JobId) -> JobResult<Option<JobInfo>> {
        let state = self.state.lock();
        Ok(state.jobs.get(job_id.as_str()).map(|(data, slot)| {
            let mut info = JobInfo::from(data.clone());
            match slot {
                Slot::Pending if data.scheduled_at > Utc::now() => info.status = "scheduled".to_string(),
                Slot::Pending => {}
                Slot::Active(worker) => {
                    info.status = "running".to_string();
                    info.worker_id = Some(worker.clone());
                }
                Slot::Dead => info.status = "dead_letter".to_string(),
            }
            info
        }))
    }

    async fn queue_length(&self, queue: &str) -> JobResult<u64> {
        Ok(self.state.lock().pending_in(queue).len() as u64)
    }

    async fn list_jobs(&self, queue: &str, limit: usize, offset: usize) -> JobResult<Vec<JobInfo>> {
        let state = self.state.lock();
        Ok(state
            .pending_in(queue)
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|data| JobInfo::from(data.clone()))
            .collect())
    }

    async fn list_dlq(&self, limit: usize, offset: usize) -> JobResult<Vec<JobInfo>> {
        let state = self.state.lock();
        Ok(state
            .jobs
            .values()
            .filter(|(_, slot)| *slot == Slot::Dead)
            .skip(offset)
            .take(limit)
            .map(|(data, _)| JobInfo::from(data.clone()))
            .collect())
    }

    async fn retry_dlq(&self, job_id: &JobId) -> JobResult<()> {
        let mut state = self.state.lock();
        match state.jobs.get_mut(job_id.as_str()) {
            Some((data, slot)) if *slot == Slot::Dead => {
                data.attempt = 0;
                data.last_error = None;
                data.scheduled_at = Utc::now();
                *slot = Slot::Pending;
                Ok(())
            }
            _ => Err(JobError::NotFound(job_id.to_string())),
        }
    }

    async fn delete(&self, job_id: &JobId) -> JobResult<()> {
        let mut state = self.state.lock();
        if let Some((data, _)) = state.jobs.remove(job_id.as_str()) {
            state.release_unique(&data);
        }
        Ok(())
    }

    async fn purge_completed(&self, older_than: Duration) -> JobResult<u64> {
        let threshold = Utc::now() - ChronoDuration::from_std(older_than).unwrap_or_default();
        let mut state = self.state.lock();
        let before = state.completed.len();
        state.completed.retain(|(at, _)| *at > threshold);
        Ok((before - state.completed.len()) as u64)
    }

    async fn cancel(&self, job_id: &JobId) -> JobResult<()> {
        let mut state = self.state.lock();
        match state.jobs.get(job_id.as_str()) {
            None => Err(JobError::NotFound(job_id.to_string())),
            Some((_, Slot::Pending)) => {
                if let Some((data, _)) = state.jobs.remove(job_id.as_str()) {
                    state.release_unique(&data);
                }
                Ok(())
            }
            Some((_, slot)) => Err(JobError::InvalidState {
                expected: "pending".to_string(),
                actual: format!("{slot:?}").to_lowercase(),
            }),
        }
    }

    async fn health_check(&self) -> JobResult<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::{Job, JobContext};
    use crate::queue::QueuedJob;
    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize)]
    struct Report {
        account: String,
    }

    #[async_trait]
    impl Job for Report {
        const NAME: &'static str = "report";
        async fn execute(&self, _ctx: JobContext) -> Result<(), JobError> {
            Ok(())
        }
        fn unique_key(&self) -> Option<String> {
            Some(format!("report:{}", self.account))
        }
    }

    #[derive(Serialize, Deserialize)]
    struct Plain;

    #[async_trait]
    impl Job for Plain {
        const NAME: &'static str = "plain";
        async fn execute(&self, _ctx: JobContext) -> Result<(), JobError> {
            Ok(())
        }
    }

    fn queue() -> InMemoryJobQueue {
        InMemoryJobQueue::new(&JobsConfig::default())
    }

    fn report(account: &str) -> Report {
        Report { account: account.to_string() }
    }

    #[tokio::test]
    async fn second_enqueue_with_the_same_unique_key_is_refused_until_the_first_completes() {
        let q = queue();
        let first = q.enqueue(report("acme")).await.unwrap();

        let dup = q.enqueue(report("acme")).await;
        assert!(matches!(dup, Err(JobError::Duplicate(_))), "got {dup:?}");
        assert_eq!(q.queue_length("default").await.unwrap(), 1);

        let taken = q.dequeue(&["default"], "w").await.unwrap().unwrap();
        assert_eq!(taken.id, first);
        // Still held while running.
        assert!(matches!(q.enqueue(report("acme")).await, Err(JobError::Duplicate(_))));

        q.complete(&first).await.unwrap();
        q.enqueue(report("acme")).await.expect("key is released on completion");
    }

    #[tokio::test]
    async fn different_unique_keys_and_keyless_jobs_are_not_deduplicated() {
        let q = queue();
        q.enqueue(report("acme")).await.unwrap();
        q.enqueue(report("globex")).await.unwrap();
        q.enqueue(Plain).await.unwrap();
        q.enqueue(Plain).await.unwrap();
        assert_eq!(q.queue_length("default").await.unwrap(), 4);
    }

    #[tokio::test]
    async fn unique_key_expires_after_its_ttl() {
        let q = queue();
        let mut data = QueuedJob::new(report("acme")).build().unwrap();
        data.unique_ttl_secs = 1;
        q.enqueue_data(data).await.unwrap();
        assert!(matches!(q.enqueue(report("acme")).await, Err(JobError::Duplicate(_))));
        tokio::time::sleep(Duration::from_millis(1100)).await;
        q.enqueue(report("acme")).await.expect("expired key no longer blocks");
    }

    #[tokio::test]
    async fn delayed_job_is_held_until_due_while_an_immediate_job_runs_now() {
        let q = queue();
        let delayed = q.enqueue_delayed(Plain, Duration::from_millis(300)).await.unwrap();
        assert_eq!(
            q.get_job(&delayed).await.unwrap().unwrap().status,
            "scheduled"
        );
        assert!(q.dequeue(&["default"], "w").await.unwrap().is_none(), "not due yet");

        // Control: an immediate job enqueued afterwards is runnable at once.
        let now = q.enqueue(Plain).await.unwrap();
        assert_eq!(q.dequeue(&["default"], "w").await.unwrap().unwrap().id, now);

        tokio::time::sleep(Duration::from_millis(350)).await;
        assert_eq!(q.dequeue(&["default"], "w").await.unwrap().unwrap().id, delayed);
    }

    #[tokio::test]
    async fn failed_job_is_retried_after_its_backoff_not_immediately() {
        let q = queue();
        let id = q
            .enqueue_with(QueuedJob::new(Plain).with_retry(RetryPolicy::fixed(2, 300)))
            .await
            .unwrap();
        q.dequeue(&["default"], "w").await.unwrap().unwrap();
        q.fail(&id, &JobError::ExecutionFailed("boom".into())).await.unwrap();

        assert!(q.dequeue(&["default"], "w").await.unwrap().is_none(), "backoff not elapsed");
        tokio::time::sleep(Duration::from_millis(350)).await;
        let again = q.dequeue(&["default"], "w").await.unwrap().unwrap();
        assert_eq!((again.id, again.attempt), (id, 2));
    }

    #[tokio::test]
    async fn purge_removes_only_records_older_than_the_threshold() {
        let q = queue();
        let id = q.enqueue(Plain).await.unwrap();
        q.dequeue(&["default"], "w").await.unwrap();
        q.complete(&id).await.unwrap();
        assert_eq!(q.purge_completed(Duration::from_secs(3600)).await.unwrap(), 0);
        assert_eq!(q.completed_count(), 1);
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert_eq!(q.purge_completed(Duration::from_millis(1)).await.unwrap(), 1);
        assert_eq!(q.completed_count(), 0);
    }
}
