//! Cron scheduler for recurring jobs with distributed leader election.

use crate::config::SchedulerConfig;
use crate::error::{JobError, JobResult};
use crate::job::{Job, JobData};
use crate::queue::JobQueue;
use crate::redis::RedisSchedulerStore;
use crate::scheduler_store::SchedulerStore;
use chrono::{DateTime, Utc};
use cron::Schedule;
use deadpool_redis::Pool;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;
use tokio::time::interval;
use tracing::{debug, error, info, warn};
use uuid::Uuid;

/// Scheduled job definition.
#[derive(Clone)]
pub struct ScheduledJob {
    /// Unique name for this scheduled job.
    pub name: String,

    /// Cron expression.
    pub cron: String,

    /// Parsed cron schedule.
    schedule: Schedule,

    /// Job factory function.
    factory: Arc<dyn Fn() -> JobResult<JobData> + Send + Sync>,

    /// Next scheduled execution time.
    next_run: Option<DateTime<Utc>>,

    /// Is job enabled.
    pub enabled: bool,

    /// Timezone offset (optional).
    pub timezone_offset_hours: i32,
}

impl std::fmt::Debug for ScheduledJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScheduledJob")
            .field("name", &self.name)
            .field("cron", &self.cron)
            .field("enabled", &self.enabled)
            .field("timezone_offset_hours", &self.timezone_offset_hours)
            .field("next_run", &self.next_run)
            .finish_non_exhaustive()
    }
}

impl ScheduledJob {
    /// Create a new scheduled job.
    ///
    /// # Errors
    ///
    /// Returns [`JobError::Configuration`] if `cron_expr` is not a valid cron
    /// expression.
    pub fn new<J: Job>(
        name: impl Into<String>,
        cron_expr: &str,
        job_factory: impl Fn() -> J + Send + Sync + 'static,
    ) -> JobResult<Self> {
        let schedule = Schedule::from_str(cron_expr)
            .map_err(|e| JobError::Configuration(format!("Invalid cron expression: {e}")))?;

        let factory: Arc<dyn Fn() -> JobResult<JobData> + Send + Sync> =
            Arc::new(move || {
                let job = job_factory();
                JobData::new(&job)
            });

        Ok(Self {
            name: name.into(),
            cron: cron_expr.to_string(),
            schedule,
            factory,
            next_run: None,
            enabled: true,
            timezone_offset_hours: 0,
        })
    }

    /// Set whether the job is enabled.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Set timezone offset in hours.
    #[must_use]
    pub fn timezone_offset(mut self, hours: i32) -> Self {
        self.timezone_offset_hours = hours;
        self
    }

    /// Calculate the next run time from now.
    #[must_use]
    pub fn next_run_from(&self, from: DateTime<Utc>) -> Option<DateTime<Utc>> {
        self.schedule.after(&from).next()
    }

    /// Create job data for execution.
    ///
    /// # Errors
    ///
    /// Returns [`JobError::Serialization`] if the job produced by the factory
    /// (or its retry policy) cannot be serialized.
    pub fn create_job_data(&self) -> JobResult<JobData> {
        (self.factory)()
    }
}

/// Scheduler statistics.
#[derive(Debug, Clone, Default)]
pub struct SchedulerStats {
    /// Scheduler ID.
    pub id: String,

    /// Is this instance the leader.
    pub is_leader: bool,

    /// Number of scheduled jobs.
    pub scheduled_jobs: usize,

    /// Jobs executed count.
    pub jobs_executed: u64,

    /// Last leader election time.
    pub last_election: Option<DateTime<Utc>>,
}

/// Distributed cron scheduler with leader election.
///
/// Every replica runs the loop, but only the one holding the leader lock in
/// its [`SchedulerStore`] enqueues cron jobs, so a job fires once per slot no
/// matter how many scheduler replicas are up.
pub struct Scheduler<Q: JobQueue> {
    /// Unique scheduler ID (the leader-lock owner value).
    id: String,

    /// Leader lock and last-run bookkeeping.
    store: Arc<dyn SchedulerStore>,

    /// Queue cron jobs are enqueued on.
    queue: Arc<Q>,

    /// Scheduler configuration.
    config: SchedulerConfig,

    /// Registered scheduled jobs.
    jobs: Arc<RwLock<HashMap<String, ScheduledJob>>>,

    /// Shutdown signal sender.
    shutdown_tx: broadcast::Sender<()>,

    /// Running flag.
    running: Arc<AtomicBool>,

    /// Is this instance the leader.
    is_leader: Arc<AtomicBool>,

    /// Jobs executed counter.
    jobs_executed: Arc<std::sync::atomic::AtomicU64>,
}

impl<Q: JobQueue + 'static> Scheduler<Q> {
    /// Create a scheduler whose leader lock lives in Redis.
    pub fn new(pool: Pool, queue: Arc<Q>, config: SchedulerConfig) -> Self {
        let store = Arc::new(RedisSchedulerStore::new(pool, &config.key_prefix));
        Self::with_store(store, queue, config)
    }

    /// Create a scheduler on an explicit [`SchedulerStore`].
    pub fn with_store(store: Arc<dyn SchedulerStore>, queue: Arc<Q>, config: SchedulerConfig) -> Self {
        let (shutdown_tx, _) = broadcast::channel(1);
        Self {
            id: format!("scheduler-{}", Uuid::new_v4()),
            store,
            queue,
            config,
            jobs: Arc::new(RwLock::new(HashMap::new())),
            shutdown_tx,
            running: Arc::new(AtomicBool::new(false)),
            is_leader: Arc::new(AtomicBool::new(false)),
            jobs_executed: Arc::new(std::sync::atomic::AtomicU64::new(0)),
        }
    }

    /// Register a scheduled job.
    pub fn register(&self, job: ScheduledJob) {
        let name = job.name.clone();
        self.jobs.write().insert(name.clone(), job);
        info!(job_name = %name, "Registered scheduled job");
    }

    /// Register a job with cron expression.
    ///
    /// # Errors
    ///
    /// Returns [`JobError::Configuration`] if `cron_expr` is not a valid cron
    /// expression; nothing is registered in that case.
    pub fn schedule<J: Job>(
        &self,
        name: impl Into<String>,
        cron_expr: &str,
        job_factory: impl Fn() -> J + Send + Sync + 'static,
    ) -> JobResult<()> {
        let scheduled_job = ScheduledJob::new(name, cron_expr, job_factory)?;
        self.register(scheduled_job);
        Ok(())
    }

    /// Unregister a scheduled job.
    #[must_use]
    pub fn unregister(&self, name: &str) -> Option<ScheduledJob> {
        self.jobs.write().remove(name)
    }

    /// Check if this instance is the leader.
    #[must_use]
    pub fn is_leader(&self) -> bool {
        self.is_leader.load(Ordering::SeqCst)
    }

    /// Get scheduler ID.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Try to acquire (or keep) leadership.
    async fn refresh_leadership(&self) -> JobResult<bool> {
        let ttl = Duration::from_secs(self.config.leader_ttl_secs);
        let outcome = self.store.try_acquire_leadership(&self.id, ttl).await;
        // An unreachable store means the lock may already be someone else's.
        let leader = matches!(outcome, Ok(true));
        let was = self.is_leader.swap(leader, Ordering::SeqCst);
        if leader && !was {
            info!(scheduler_id = %self.id, "Acquired scheduler leadership");
        } else if was && !leader {
            warn!(scheduler_id = %self.id, "Lost scheduler leadership");
        }
        outcome
    }

    /// Release leadership.
    async fn release_leadership(&self) -> JobResult<()> {
        if !self.is_leader.swap(false, Ordering::SeqCst) {
            return Ok(());
        }
        self.store.release_leadership(&self.id).await?;
        info!(scheduler_id = %self.id, "Released scheduler leadership");
        Ok(())
    }

    /// One scheduling pass: refresh leadership, then -- only if this instance
    /// is the leader -- enqueue every cron job whose slot has come.
    ///
    /// Returns how many cron jobs were enqueued.
    ///
    /// # Errors
    ///
    /// Returns the store's error if leadership or last-run state cannot be
    /// read or written.
    pub async fn run_once(&self) -> JobResult<usize> {
        if !self.refresh_leadership().await? {
            return Ok(0);
        }
        self.check_and_enqueue_jobs().await
    }

    /// Start the scheduler.
    ///
    /// Runs until [`Self::stop`] is called. Failures inside the loop
    /// (leadership checks, enqueueing) are logged, not returned.
    ///
    /// # Errors
    ///
    /// Returns [`JobError::Configuration`] if the scheduler is already running.
    pub async fn start(&self) -> JobResult<()> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Err(JobError::Configuration("Scheduler already running".to_string()));
        }

        info!(
            scheduler_id = %self.id,
            poll_interval_secs = self.config.poll_interval_secs,
            "Starting scheduler"
        );

        let mut shutdown_rx = self.shutdown_tx.subscribe();
        let mut poll_interval = interval(Duration::from_secs(self.config.poll_interval_secs.max(1)));
        let mut leader_check_interval = interval(Duration::from_secs(
            self.config.leader_check_interval_secs.max(1),
        ));

        loop {
            tokio::select! {
                _ = shutdown_rx.recv() => {
                    info!(scheduler_id = %self.id, "Received shutdown signal");
                    break;
                }

                _ = leader_check_interval.tick() => {
                    if let Err(e) = self.refresh_leadership().await {
                        error!(error = %e, "Failed to check leadership");
                    }
                }

                _ = poll_interval.tick() => {
                    if let Err(e) = self.run_once().await {
                        error!(error = %e, "Failed to check scheduled jobs");
                    }
                }
            }
        }

        if let Err(e) = self.release_leadership().await {
            warn!(error = %e, "Failed to release leadership on shutdown");
        }

        self.running.store(false, Ordering::SeqCst);
        info!(scheduler_id = %self.id, "Scheduler stopped");

        Ok(())
    }

    /// Stop the scheduler.
    pub fn stop(&self) {
        info!(scheduler_id = %self.id, "Stopping scheduler...");
        let _ = self.shutdown_tx.send(());
    }

    /// Enqueue the cron jobs whose next slot after their last run has passed.
    async fn check_and_enqueue_jobs(&self) -> JobResult<usize> {
        let now = Utc::now();

        // Snapshot the registry first: the parking_lot guard must never be
        // held across an await (deadlock + a non-Send future).
        let enabled_jobs: Vec<ScheduledJob> = {
            let jobs = self.jobs.read();
            jobs.values().filter(|job| job.enabled).cloned().collect()
        };

        let mut enqueued = 0;
        for scheduled_job in &enabled_jobs {
            let name = &scheduled_job.name;
            let last_run = self.store.last_run(name).await?;
            let due = match last_run {
                Some(last) => scheduled_job.next_run_from(last).is_some_and(|next| next <= now),
                None => true,
            };
            if !due {
                continue;
            }

            let job_data = match scheduled_job.create_job_data() {
                Ok(data) => data,
                Err(e) => {
                    error!(job_name = %name, error = %e, "Failed to create job data for scheduled job");
                    continue;
                }
            };

            // Claim the slot first: a slow enqueue, or a stalled ex-leader that
            // read the same last run, cannot fire it twice.
            if !self.store.claim_run(name, last_run, now).await? {
                debug!(job_name = %name, "Slot already claimed by another scheduler");
                continue;
            }
            match self.queue.enqueue_data(job_data).await {
                Ok(job_id) => {
                    debug!(job_name = %name, job_id = %job_id, "Enqueued scheduled job");
                    self.jobs_executed.fetch_add(1, Ordering::Relaxed);
                    enqueued += 1;
                }
                Err(JobError::Duplicate(reason)) => {
                    // The previous run is still queued or running: skipping
                    // this slot is the point of giving the job a unique key.
                    debug!(job_name = %name, %reason, "Scheduled job still pending; slot skipped");
                }
                Err(e) => {
                    error!(job_name = %name, error = %e, "Failed to enqueue scheduled job");
                    self.store.clear_last_run(name).await?;
                }
            }
        }

        Ok(enqueued)
    }

    /// Get scheduler statistics.
    #[must_use]
    pub fn stats(&self) -> SchedulerStats {
        SchedulerStats {
            id: self.id.clone(),
            is_leader: self.is_leader.load(Ordering::SeqCst),
            scheduled_jobs: self.jobs.read().len(),
            jobs_executed: self.jobs_executed.load(Ordering::Relaxed),
            last_election: None,
        }
    }

    /// List all registered scheduled jobs.
    #[must_use]
    pub fn list_jobs(&self) -> Vec<ScheduledJobInfo> {
        let now = Utc::now();
        self.jobs
            .read()
            .values()
            .map(|job| ScheduledJobInfo {
                name: job.name.clone(),
                cron: job.cron.clone(),
                enabled: job.enabled,
                next_run: job.next_run_from(now),
            })
            .collect()
    }

    /// Enable a scheduled job.
    #[must_use]
    pub fn enable_job(&self, name: &str) -> bool {
        if let Some(job) = self.jobs.write().get_mut(name) {
            job.enabled = true;
            true
        } else {
            false
        }
    }

    /// Disable a scheduled job.
    #[must_use]
    pub fn disable_job(&self, name: &str) -> bool {
        if let Some(job) = self.jobs.write().get_mut(name) {
            job.enabled = false;
            true
        } else {
            false
        }
    }

    /// Trigger a scheduled job immediately.
    ///
    /// # Errors
    ///
    /// - [`JobError::NotFound`] if no scheduled job is registered as `name`.
    /// - [`JobError::Serialization`] if the job data cannot be created.
    /// - Any error the queue returns from [`JobQueue::enqueue_data`].
    pub async fn trigger_job(&self, name: &str) -> JobResult<String> {
        let job_data = {
            let jobs = self.jobs.read();
            let scheduled_job = jobs
                .get(name)
                .ok_or_else(|| JobError::NotFound(format!("Scheduled job not found: {name}")))?;

            scheduled_job.create_job_data()?
        };

        Ok(self.queue.enqueue_data(job_data).await?.to_string())
    }
}

/// Information about a scheduled job.
#[derive(Debug, Clone)]
pub struct ScheduledJobInfo {
    /// Job name.
    pub name: String,

    /// Cron expression.
    pub cron: String,

    /// Is enabled.
    pub enabled: bool,

    /// Next scheduled run time.
    pub next_run: Option<DateTime<Utc>>,
}

/// Common cron expressions.
pub mod cron_expressions {
    /// Every minute.
    pub const EVERY_MINUTE: &str = "0 * * * * *";

    /// Every 5 minutes.
    pub const EVERY_5_MINUTES: &str = "0 */5 * * * *";

    /// Every 15 minutes.
    pub const EVERY_15_MINUTES: &str = "0 */15 * * * *";

    /// Every 30 minutes.
    pub const EVERY_30_MINUTES: &str = "0 */30 * * * *";

    /// Every hour.
    pub const EVERY_HOUR: &str = "0 0 * * * *";

    /// Every day at midnight.
    pub const DAILY_MIDNIGHT: &str = "0 0 0 * * *";

    /// Every day at 6 AM.
    pub const DAILY_6AM: &str = "0 0 6 * * *";

    /// Every Monday at midnight.
    pub const WEEKLY_MONDAY: &str = "0 0 0 * * MON";

    /// First day of every month at midnight.
    pub const MONTHLY: &str = "0 0 0 1 * *";
}


/// Compile-time guard: `Scheduler::start` must stay `Send`.
///
/// A `parking_lot` guard held across an `.await` silently makes this future
/// `!Send`, which means it can no longer be spawned as a task -- the failure
/// shows up as a build error in the caller, far from the cause. This function
/// is never called; it exists so the regression fails here instead.
#[allow(dead_code)]
fn assert_scheduler_start_future_is_send<Q: JobQueue + Send + Sync + 'static>(inner: &Scheduler<Q>) {
    fn is_send<T: Send>(_: &T) {}
    is_send(&inner.start());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cron_expression_parsing() {
        let schedule = Schedule::from_str(cron_expressions::EVERY_MINUTE).unwrap();
        let next = schedule.after(&Utc::now()).next();
        assert!(next.is_some());
    }

    #[test]
    fn test_scheduled_job_next_run() {
        use async_trait::async_trait;
        use serde::{Deserialize, Serialize};

        #[derive(Debug, Serialize, Deserialize)]
        struct TestJob;

        #[async_trait]
        impl Job for TestJob {
            const NAME: &'static str = "test_job";

            async fn execute(&self, _ctx: crate::job::JobContext) -> Result<(), JobError> {
                Ok(())
            }
        }

        let scheduled = ScheduledJob::new("test", cron_expressions::EVERY_MINUTE, || TestJob)
            .unwrap();

        let now = Utc::now();
        let next = scheduled.next_run_from(now);
        assert!(next.is_some());
        assert!(next.unwrap() > now);
    }

    mod leader_election {
        use super::super::*;
        use crate::config::JobsConfig;
        use crate::maintenance::{schedule_maintenance_jobs, PurgeCompletedJobs, PURGE_COMPLETED_SCHEDULE};
        use crate::memory::{InMemoryJobQueue, InMemorySchedulerStore};
        use async_trait::async_trait;

        /// Lock the test grants or denies; last runs kept in memory.
        struct FakeLock {
            grant: AtomicBool,
            inner: InMemorySchedulerStore,
        }

        #[async_trait]
        impl SchedulerStore for FakeLock {
            async fn try_acquire_leadership(&self, _owner: &str, _ttl: Duration) -> JobResult<bool> {
                Ok(self.grant.load(Ordering::SeqCst))
            }
            async fn release_leadership(&self, _owner: &str) -> JobResult<()> {
                Ok(())
            }
            async fn last_run(&self, name: &str) -> JobResult<Option<DateTime<Utc>>> {
                self.inner.last_run(name).await
            }
            async fn claim_run(
                &self,
                name: &str,
                previous: Option<DateTime<Utc>>,
                at: DateTime<Utc>,
            ) -> JobResult<bool> {
                self.inner.claim_run(name, previous, at).await
            }
            async fn clear_last_run(&self, name: &str) -> JobResult<()> {
                self.inner.clear_last_run(name).await
            }
        }

        fn setup(grant: bool) -> (Arc<FakeLock>, Arc<InMemoryJobQueue>, Scheduler<InMemoryJobQueue>) {
            let config = JobsConfig::default();
            let lock = Arc::new(FakeLock { grant: AtomicBool::new(grant), inner: InMemorySchedulerStore::new() });
            let queue = Arc::new(InMemoryJobQueue::new(&config));
            let scheduler = Scheduler::with_store(lock.clone(), queue.clone(), config.scheduler.clone());
            schedule_maintenance_jobs(&scheduler, &config).unwrap();
            (lock, queue, scheduler)
        }

        #[tokio::test]
        async fn only_the_leader_enqueues_the_registered_cron_job() {
            let (_lock, queue, follower) = setup(false);
            assert_eq!(follower.run_once().await.unwrap(), 0);
            assert!(!follower.is_leader());
            assert_eq!(queue.queue_length("default").await.unwrap(), 0);

            // Control: same registry, lock granted.
            let (_lock, queue, leader) = setup(true);
            assert_eq!(leader.run_once().await.unwrap(), 1);
            assert!(leader.is_leader());
            let job = queue.dequeue(&["default"], "w").await.unwrap().unwrap();
            assert_eq!(job.name, <PurgeCompletedJobs as Job>::NAME);
            assert_eq!(
                job.deserialize::<PurgeCompletedJobs>().unwrap().older_than_secs,
                JobsConfig::default().queue.retention_secs
            );
        }

        #[tokio::test]
        async fn losing_the_lock_stops_enqueueing() {
            let (lock, _queue, scheduler) = setup(true);
            assert_eq!(scheduler.run_once().await.unwrap(), 1);
            lock.grant.store(false, Ordering::SeqCst);
            lock.inner.clear_last_run(PURGE_COMPLETED_SCHEDULE).await.unwrap(); // slot due again
            assert_eq!(scheduler.run_once().await.unwrap(), 0);
            assert!(!scheduler.is_leader());
        }

        #[tokio::test]
        async fn a_slot_fires_once_until_the_next_cron_time() {
            let (_lock, queue, scheduler) = setup(true);
            assert_eq!(scheduler.run_once().await.unwrap(), 1);
            assert_eq!(scheduler.run_once().await.unwrap(), 0, "hourly job not due again");
            assert_eq!(queue.queue_length("default").await.unwrap(), 1);
        }

        #[tokio::test]
        async fn disabled_purge_registers_nothing() {
            let mut config = JobsConfig::default();
            config.scheduler.purge_completed_enabled = false;
            let queue = Arc::new(InMemoryJobQueue::new(&config));
            let scheduler = Scheduler::with_store(Arc::new(InMemorySchedulerStore::new()), queue, config.scheduler.clone());
            schedule_maintenance_jobs(&scheduler, &config).unwrap();
            assert!(scheduler.list_jobs().is_empty());
            assert_eq!(scheduler.run_once().await.unwrap(), 0);
        }
    }
}
