//! Leader lock and last-run bookkeeping for the cron scheduler.
//!
//! Kept behind a trait so the scheduler's decisions (only the leader enqueues,
//! a slot fires once) do not depend on Redis being reachable: Redis backs it
//! across replicas, memory backs a single process, and tests inject a lock
//! they can grant or deny.

use crate::error::JobResult;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::time::Duration;

/// Storage the scheduler needs: a leader lock and each cron job's last run.
#[async_trait]
pub trait SchedulerStore: Send + Sync {
    /// Acquires the leader lock for `owner`, or refreshes it if `owner`
    /// already holds it. Returns whether `owner` is the leader afterwards.
    async fn try_acquire_leadership(&self, owner: &str, ttl: Duration) -> JobResult<bool>;

    /// Releases the leader lock if `owner` holds it.
    async fn release_leadership(&self, owner: &str) -> JobResult<()>;

    /// When the cron job `name` was last enqueued.
    async fn last_run(&self, name: &str) -> JobResult<Option<DateTime<Utc>>>;

    /// Records that the cron job `name` runs at `at`, but only if its last run
    /// is still `previous`. Returns whether the slot is the caller's.
    ///
    /// The leader lock alone does not make a slot fire once: a leader that
    /// stalls past the lock's TTL wakes up still believing it leads. Whoever
    /// claims the slot first gets it; the other sees `false`.
    async fn claim_run(
        &self,
        name: &str,
        previous: Option<DateTime<Utc>>,
        at: DateTime<Utc>,
    ) -> JobResult<bool>;

    /// Forgets the last run of `name` (so a failed enqueue is retried).
    async fn clear_last_run(&self, name: &str) -> JobResult<()>;
}
