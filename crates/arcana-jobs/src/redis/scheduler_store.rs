//! Redis-backed [`SchedulerStore`]: one leader across all scheduler replicas.

use super::{scripts, RedisKeys};
use crate::error::JobResult;
use crate::scheduler_store::SchedulerStore;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use deadpool_redis::Pool;
use redis::AsyncCommands;
use std::time::Duration;
use tracing::warn;

/// Leader lock (a key with a TTL, holding its owner) and last-run keys in Redis.
pub struct RedisSchedulerStore {
    pool: Pool,
    keys: RedisKeys,
}

impl RedisSchedulerStore {
    /// Creates a store using `key_prefix` for its keys.
    #[must_use]
    pub fn new(pool: Pool, key_prefix: &str) -> Self {
        Self {
            pool,
            keys: RedisKeys::new(key_prefix),
        }
    }

    fn last_run_key(&self, name: &str) -> String {
        format!("{}:last_run:{}", self.keys.scheduled(), name)
    }
}

#[async_trait]
impl SchedulerStore for RedisSchedulerStore {
    async fn try_acquire_leadership(&self, owner: &str, ttl: Duration) -> JobResult<bool> {
        let mut conn = self.pool.get().await?;
        let ttl_ms = u64::try_from(ttl.as_millis().max(1)).unwrap_or(u64::MAX);
        scripts::acquire_or_extend(&mut conn, &self.keys.scheduler_lock(), owner, ttl_ms).await
    }

    async fn release_leadership(&self, owner: &str) -> JobResult<()> {
        let mut conn = self.pool.get().await?;
        scripts::delete_if_owned(&mut conn, &self.keys.scheduler_lock(), owner).await?;
        Ok(())
    }

    async fn last_run(&self, name: &str) -> JobResult<Option<DateTime<Utc>>> {
        let mut conn = self.pool.get().await?;
        let key = self.last_run_key(name);
        let raw: Option<String> = conn.get(&key).await?;
        let Some(raw) = raw else { return Ok(None) };
        if let Ok(at) = DateTime::parse_from_rfc3339(&raw) {
            return Ok(Some(at.into()));
        }
        // An unreadable value would never match in `claim_run` and would block
        // this cron job for good.
        warn!(job_name = %name, value = %raw, "Discarding unreadable last-run timestamp");
        scripts::delete_if_owned(&mut conn, &key, &raw).await?;
        Ok(None)
    }

    async fn claim_run(
        &self,
        name: &str,
        previous: Option<DateTime<Utc>>,
        at: DateTime<Utc>,
    ) -> JobResult<bool> {
        let mut conn = self.pool.get().await?;
        let previous = previous.map(|at| at.to_rfc3339());
        scripts::compare_and_set(&mut conn, &self.last_run_key(name), previous.as_deref(), &at.to_rfc3339()).await
    }

    async fn clear_last_run(&self, name: &str) -> JobResult<()> {
        let mut conn = self.pool.get().await?;
        let _: () = conn.del(self.last_run_key(name)).await?;
        Ok(())
    }
}
