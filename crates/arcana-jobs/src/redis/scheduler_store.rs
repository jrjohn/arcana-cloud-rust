//! Redis-backed [`SchedulerStore`]: one leader across all scheduler replicas.

use super::RedisKeys;
use crate::error::JobResult;
use crate::scheduler_store::SchedulerStore;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use deadpool_redis::Pool;
use redis::AsyncCommands;
use std::time::Duration;

/// Leader lock (`SET NX EX`) and last-run keys in Redis.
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
        let lock_key = self.keys.scheduler_lock();
        let ttl_secs = i64::try_from(ttl.as_secs().max(1)).unwrap_or(i64::MAX);

        let acquired: Option<String> = redis::cmd("SET")
            .arg(&lock_key)
            .arg(owner)
            .arg("NX")
            .arg("EX")
            .arg(ttl_secs)
            .query_async(&mut *conn)
            .await?;
        if acquired.is_some() {
            return Ok(true);
        }

        let current: Option<String> = conn.get(&lock_key).await?;
        if current.as_deref() == Some(owner) {
            let _: () = conn.expire(&lock_key, ttl_secs).await?;
            return Ok(true);
        }
        Ok(false)
    }

    async fn release_leadership(&self, owner: &str) -> JobResult<()> {
        let mut conn = self.pool.get().await?;
        let lua_script = r#"
            if redis.call("get", KEYS[1]) == ARGV[1] then
                return redis.call("del", KEYS[1])
            else
                return 0
            end
        "#;
        let _: i32 = redis::Script::new(lua_script)
            .key(self.keys.scheduler_lock())
            .arg(owner)
            .invoke_async(&mut *conn)
            .await?;
        Ok(())
    }

    async fn last_run(&self, name: &str) -> JobResult<Option<DateTime<Utc>>> {
        let mut conn = self.pool.get().await?;
        let raw: Option<String> = conn.get(self.last_run_key(name)).await?;
        Ok(raw
            .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
            .map(Into::into))
    }

    async fn set_last_run(&self, name: &str, at: DateTime<Utc>) -> JobResult<()> {
        let mut conn = self.pool.get().await?;
        let _: () = conn.set(self.last_run_key(name), at.to_rfc3339()).await?;
        Ok(())
    }

    async fn clear_last_run(&self, name: &str) -> JobResult<()> {
        let mut conn = self.pool.get().await?;
        let _: () = conn.del(self.last_run_key(name)).await?;
        Ok(())
    }
}
