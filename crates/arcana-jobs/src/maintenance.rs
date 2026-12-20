//! Built-in housekeeping jobs the job runtime schedules for itself.
//!
//! Completed jobs are kept as records (`complete` moves them to a completed
//! set) so they can be inspected; without a purge that set grows for ever.
//! [`PurgeCompletedJobs`] is the cron job that enforces
//! `jobs.queue.retention_secs`.

use crate::config::JobsConfig;
use crate::error::{JobError, JobResult};
use crate::job::{Job, JobContext};
use crate::queue::JobQueue;
use crate::scheduler::Scheduler;
use crate::worker::WorkerPool;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tracing::info;

/// Scheduler entry name of the completed-job purge.
pub const PURGE_COMPLETED_SCHEDULE: &str = "purge-completed-jobs";

/// Deletes completed-job records older than `older_than_secs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurgeCompletedJobs {
    /// Records completed longer ago than this many seconds are deleted.
    pub older_than_secs: u64,
}

#[async_trait]
impl Job for PurgeCompletedJobs {
    const NAME: &'static str = "arcana.purge_completed_jobs";
    const MAX_RETRIES: u32 = 1;
    const TIMEOUT_SECS: u64 = 120;

    /// The purge needs the queue, which a plain `Job` does not get; it runs
    /// through the handler [`register_maintenance_handlers`] installs.
    async fn execute(&self, _ctx: JobContext) -> Result<(), JobError> {
        Err(JobError::Configuration(
            "PurgeCompletedJobs must run through register_maintenance_handlers".to_string(),
        ))
    }

    /// One purge at a time: a slot that fires while the previous purge is
    /// still queued is skipped instead of stacking up.
    fn unique_key(&self) -> Option<String> {
        Some(Self::NAME.to_string())
    }
}

/// Installs the worker-side handlers of the built-in jobs.
pub fn register_maintenance_handlers<Q: JobQueue + 'static>(pool: &WorkerPool<Q>, queue: Arc<Q>) {
    pool.register::<PurgeCompletedJobs>(move |job, _ctx| {
        let queue = queue.clone();
        Box::pin(async move {
            let removed = queue
                .purge_completed(Duration::from_secs(job.older_than_secs))
                .await?;
            info!(removed, older_than_secs = job.older_than_secs, "Purged completed jobs");
            Ok(())
        })
    });
}

/// Registers the built-in cron entries that `config` enables.
///
/// # Errors
///
/// Returns [`JobError::Configuration`] if a configured cron expression is
/// invalid.
pub fn schedule_maintenance_jobs<Q: JobQueue + 'static>(
    scheduler: &Scheduler<Q>,
    config: &JobsConfig,
) -> JobResult<()> {
    if config.scheduler.purge_completed_enabled {
        let older_than_secs = config.queue.retention_secs;
        scheduler.schedule(
            PURGE_COMPLETED_SCHEDULE,
            &config.scheduler.purge_completed_cron,
            move || PurgeCompletedJobs { older_than_secs },
        )?;
    }
    Ok(())
}
