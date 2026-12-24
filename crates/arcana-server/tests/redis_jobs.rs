//! The `scheduler` and `worker` deployment roles as separate processes on a
//! real Redis: one leader, failover when it is killed, retries, dead letters,
//! and all of it visible on the roles' `/metrics`.

mod common;

use arcana_jobs::config::RedisConfig;
use arcana_jobs::redis::{create_pool, RedisJobQueue};
use arcana_jobs::{Job, JobContext, JobError, JobQueue, JobsConfig};
use async_trait::async_trait;
use common::{Server, TestRedis};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Sum of every sample of `metric` whose labels contain `label`.
async fn metric(server: &Server, metric: &str, label: &str) -> f64 {
    let (status, text) = server.request("GET", "/metrics", None, "").await;
    assert_eq!(status, 200);
    text.lines()
        .filter(|line| line.starts_with(metric) && line.contains(label))
        .filter_map(|line| line.rsplit(' ').next()?.parse::<f64>().ok())
        .sum()
}

async fn eventually(what: &str, server: &Server, name: &str, label: &str, at_least: f64) {
    for _ in 0..200 {
        if metric(server, name, label).await >= at_least {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("{what}: {name}{{{label}}} never reached {at_least}\n{}", server.log());
}

/// A job type no worker has a handler for.
#[derive(Serialize, Deserialize)]
struct Orphan;

#[async_trait]
impl Job for Orphan {
    const NAME: &'static str = "orphan";
    async fn execute(&self, _ctx: JobContext) -> Result<(), JobError> {
        Ok(())
    }
}

const ENQUEUED: &str = "arcana_jobs_enqueued_total";
const ELECTED: &str = "Acquired scheduler leadership";
const PURGE: &str = "arcana.purge_completed_jobs";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn scheduler_and_worker_roles_share_a_real_redis() {
    let redis = TestRedis::start().await;
    let settings = |layer: &'static str| {
        vec![
            ("ARCANA_DEPLOYMENT__MODE", "layeredgrpc"),
            ("ARCANA_DEPLOYMENT__LAYER", layer),
            ("ARCANA_JOBS__REDIS__URL", redis.url.as_str()),
            ("ARCANA_JOBS__REDIS__KEY_PREFIX", redis.prefix.as_str()),
            ("ARCANA_JOBS__SCHEDULER__KEY_PREFIX", redis.prefix.as_str()),
            ("ARCANA_JOBS__SCHEDULER__PURGE_COMPLETED_CRON", "* * * * * *"),
            ("ARCANA_JOBS__SCHEDULER__POLL_INTERVAL_SECS", "1"),
            ("ARCANA_JOBS__SCHEDULER__LEADER_CHECK_INTERVAL_SECS", "1"),
            ("ARCANA_JOBS__SCHEDULER__LEADER_TTL_SECS", "3"),
        ]
    };

    // The first scheduler leads; the second only stands by.
    let mut leader = Server::start(&settings("scheduler")).await;
    eventually("leader enqueues", &leader, ENQUEUED, PURGE, 1.0).await;
    let mut standby = Server::start(&settings("scheduler")).await;
    let mut worker = Server::start(&settings("worker")).await;
    eventually("worker runs cron jobs", &worker, "arcana_jobs_completed_total", PURGE, 2.0).await;
    // Several slots with both schedulers up: every one goes to the leader.
    let before = metric(&leader, ENQUEUED, PURGE).await;
    eventually("leader keeps enqueueing", &leader, ENQUEUED, PURGE, before + 5.0).await;
    assert_eq!(metric(&standby, ENQUEUED, PURGE).await, 0.0, "only the leader enqueues");
    assert!(leader.log().contains(ELECTED));
    assert!(!standby.log().contains(ELECTED), "{}", standby.log());

    // Killed, not stopped: the lock is not released, it has to expire.
    leader.kill();
    eventually("standby takes over", &standby, ENQUEUED, PURGE, 1.0).await;

    // A job nobody handles goes to the dead letter queue.
    let config = JobsConfig {
        redis: RedisConfig { url: redis.url.clone(), key_prefix: redis.prefix.clone(), ..RedisConfig::default() },
        ..JobsConfig::default()
    };
    let pool = create_pool(&config.redis).await.unwrap();
    let queue = RedisJobQueue::new(pool.clone(), config);
    let orphan = queue.enqueue(Orphan).await.unwrap();
    eventually("orphan is dead-lettered", &worker, "arcana_jobs_dead_lettered_total", "orphan", 1.0).await;
    let dead = queue.list_dlq(100, 0).await.unwrap();
    assert!(dead.iter().any(|job| job.id == orphan), "{dead:?}");

    // Make the purge fail in Redis itself: it is retried, then dead-lettered.
    let mut conn = pool.get().await.unwrap();
    let _: () = redis::pipe()
        .del(format!("{}:completed", redis.prefix))
        .set(format!("{}:completed", redis.prefix), "not a sorted set")
        .query_async(&mut *conn)
        .await
        .unwrap();
    eventually("purge is retried", &worker, "arcana_jobs_retried_total", PURGE, 1.0).await;
    eventually("purge is dead-lettered", &worker, "arcana_jobs_dead_lettered_total", PURGE, 1.0).await;

    for role in [&mut standby, &mut worker] {
        assert!(role.terminate().await.success(), "{}", role.log());
    }
    // A clean stop releases the lock instead of letting it expire.
    let holder: Option<String> = redis::cmd("GET")
        .arg(format!("{}:scheduler:lock", redis.prefix))
        .query_async(&mut *conn)
        .await
        .unwrap();
    assert_eq!(holder, None);
}
