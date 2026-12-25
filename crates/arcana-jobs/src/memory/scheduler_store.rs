//! In-process [`SchedulerStore`]: one process, so it always holds the lock.

use crate::error::JobResult;
use crate::scheduler_store::SchedulerStore;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::time::Duration;

/// Leader lock and last-run map held in memory.
#[derive(Default)]
pub struct InMemorySchedulerStore {
    leader: Mutex<Option<String>>,
    last_runs: Mutex<HashMap<String, DateTime<Utc>>>,
}

impl InMemorySchedulerStore {
    /// Creates an empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl SchedulerStore for InMemorySchedulerStore {
    async fn try_acquire_leadership(&self, owner: &str, _ttl: Duration) -> JobResult<bool> {
        let mut leader = self.leader.lock();
        if let Some(current) = leader.as_deref() {
            Ok(current == owner)
        } else {
            *leader = Some(owner.to_string());
            Ok(true)
        }
    }

    async fn release_leadership(&self, owner: &str) -> JobResult<()> {
        let mut leader = self.leader.lock();
        if leader.as_deref() == Some(owner) {
            *leader = None;
        }
        Ok(())
    }

    async fn last_run(&self, name: &str) -> JobResult<Option<DateTime<Utc>>> {
        Ok(self.last_runs.lock().get(name).copied())
    }

    async fn claim_run(
        &self,
        name: &str,
        previous: Option<DateTime<Utc>>,
        at: DateTime<Utc>,
    ) -> JobResult<bool> {
        let mut last_runs = self.last_runs.lock();
        if last_runs.get(name).copied() != previous {
            return Ok(false);
        }
        last_runs.insert(name.to_string(), at);
        Ok(true)
    }

    async fn clear_last_run(&self, name: &str) -> JobResult<()> {
        self.last_runs.lock().remove(name);
        Ok(())
    }
}
