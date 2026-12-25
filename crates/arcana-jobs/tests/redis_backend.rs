//! The Redis backend against a real Redis: delayed jobs, deduplication, dead
//! letters and the scheduler's leader lock, each with the competitors it exists
//! to keep apart.

mod common;

use arcana_jobs::config::RedisConfig;
use arcana_jobs::redis::{create_pool, RedisJobQueue, RedisSchedulerStore};
use arcana_jobs::{
    Job, JobContext, JobData, JobError, JobId, JobQueue, JobsConfig, Priority, QueuedJob, RetryPolicy,
    Scheduler, SchedulerStore,
};
use async_trait::async_trait;
use chrono::Utc;
use common::TestRedis;
use deadpool_redis::Pool;
use futures::future::join_all;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;

#[derive(Serialize, Deserialize)]
struct Plain(u32);

#[async_trait]
impl Job for Plain {
    const NAME: &'static str = "plain";
    async fn execute(&self, _ctx: JobContext) -> Result<(), JobError> {
        Ok(())
    }
}

/// Unique per account for `ttl` seconds.
#[derive(Serialize, Deserialize)]
struct Report {
    account: String,
    ttl: u64,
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
    fn unique_ttl(&self) -> u64 {
        self.ttl
    }
}

fn report(account: &str, ttl: u64) -> Report {
    Report { account: account.to_string(), ttl }
}

struct Backend {
    redis: TestRedis,
    pool: Pool,
    config: JobsConfig,
    queue: Arc<RedisJobQueue>,
}

impl Backend {
    async fn start() -> Self {
        let redis = TestRedis::start().await;
        let mut config = JobsConfig {
            redis: RedisConfig {
                url: redis.url.clone(),
                key_prefix: redis.prefix.clone(),
                pool_size: 32,
                ..RedisConfig::default()
            },
            ..JobsConfig::default()
        };
        config.scheduler.key_prefix.clone_from(&redis.prefix);
        config.scheduler.leader_ttl_secs = 1;
        let pool = create_pool(&config.redis).await.unwrap();
        let queue = Arc::new(RedisJobQueue::new(pool.clone(), config.clone()));
        Self { redis, pool, config, queue }
    }

    fn store(&self) -> RedisSchedulerStore {
        RedisSchedulerStore::new(self.pool.clone(), &self.redis.prefix)
    }

    fn scheduler(&self, pool: Pool) -> Scheduler<RedisJobQueue> {
        let queue = Arc::new(RedisJobQueue::new(pool.clone(), self.config.clone()));
        let scheduler = Scheduler::new(pool, queue, self.config.scheduler.clone());
        scheduler.schedule("tick", "* * * * * *", || Plain(0)).unwrap();
        scheduler
    }

    async fn take(&self) -> Option<JobData> {
        self.queue.dequeue(&["default"], "worker").await.unwrap()
    }
}

// ---------------------------------------------------------------------------
// Delay
// ---------------------------------------------------------------------------

#[tokio::test]
async fn delayed_job_is_held_in_redis_until_due() {
    let b = Backend::start().await;
    let id = b.queue.enqueue_delayed(Plain(1), Duration::from_millis(1_500)).await.unwrap();
    let at = b.queue.enqueue_at(Plain(2), Utc::now() + chrono::Duration::hours(1)).await.unwrap();
    let now = b.queue.enqueue(Plain(3)).await.unwrap();

    assert_eq!(b.take().await.unwrap().id, now, "an immediate job overtakes the delayed ones");
    assert!(b.take().await.is_none(), "not due yet");

    sleep(Duration::from_millis(1_700)).await;
    assert_eq!(b.take().await.unwrap().id, id);
    assert!(b.take().await.is_none(), "{at} is due in an hour");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn due_jobs_reach_exactly_one_of_many_competing_workers() {
    const JOBS: u32 = 100;
    let b = Backend::start().await;
    let due = Utc::now() + chrono::Duration::seconds(1);
    for n in 0..JOBS {
        // The last ones promoted are taken first, while slower workers are
        // still promoting them from the list they read earlier.
        let priority = if n + 3 < JOBS { Priority::Low } else { Priority::Critical };
        let at = due + chrono::Duration::milliseconds(n.into());
        b.queue.enqueue_with(QueuedJob::new(Plain(n)).priority(priority).at(at)).await.unwrap();
    }
    sleep(Duration::from_millis(1_500)).await;

    let workers = (0..16).map(|w| {
        let queue = Arc::clone(&b.queue);
        tokio::spawn(async move {
            let mut taken = Vec::new();
            let mut idle = 0;
            // Keep polling after the queue looks empty: a job put back by a
            // competitor shows up late.
            while idle < 5 {
                match queue.dequeue(&["default"], &format!("w{w}")).await.unwrap() {
                    Some(job) => {
                        queue.complete(&job.id).await.unwrap();
                        taken.push(job.id.to_string());
                    }
                    None => idle += 1,
                }
            }
            taken
        })
    });
    let mut deliveries: HashMap<String, u32> = HashMap::new();
    for taken in join_all(workers).await {
        for id in taken.unwrap() {
            *deliveries.entry(id).or_default() += 1;
        }
    }
    assert_eq!(deliveries.len(), JOBS as usize, "every job is delivered");
    let repeated: Vec<_> = deliveries.iter().filter(|(_, count)| **count > 1).collect();
    assert!(repeated.is_empty(), "delivered more than once: {repeated:?}");
}

#[tokio::test]
async fn higher_priority_leaves_the_queue_first() {
    let b = Backend::start().await;
    for priority in [Priority::Low, Priority::Critical, Priority::Normal, Priority::High] {
        b.queue.enqueue_with(QueuedJob::new(Plain(0)).priority(priority)).await.unwrap();
    }
    let mut order = Vec::new();
    while let Some(job) = b.take().await {
        order.push(Priority::from(job.priority));
    }
    assert_eq!(order, [Priority::Critical, Priority::High, Priority::Normal, Priority::Low]);
}

// ---------------------------------------------------------------------------
// Deduplication
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn of_many_concurrent_duplicates_exactly_one_is_accepted() {
    let b = Backend::start().await;
    let submissions = (0..32).map(|_| {
        let queue = Arc::clone(&b.queue);
        tokio::spawn(async move { queue.enqueue(report("acme", 60)).await })
    });
    let results: Vec<_> = join_all(submissions).await.into_iter().map(Result::unwrap).collect();

    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1, "{results:?}");
    assert!(results.iter().all(|r| matches!(r, Ok(_) | Err(JobError::Duplicate(_)))), "{results:?}");
    assert_eq!(b.queue.queue_length("default").await.unwrap(), 1);
    b.queue.enqueue(report("other", 60)).await.expect("a different key is independent");

    // Completing the job frees the key.
    let first = results.into_iter().find_map(Result::ok).unwrap();
    assert_eq!(b.take().await.unwrap().id, first);
    b.queue.complete(&first).await.unwrap();
    b.queue.enqueue(report("acme", 60)).await.unwrap();
}

#[tokio::test]
async fn an_expired_unique_key_is_not_released_by_its_old_owner() {
    let b = Backend::start().await;
    let slow = b.queue.enqueue(report("acme", 1)).await.unwrap();
    assert_eq!(b.take().await.unwrap().id, slow);

    // The key outlives neither its TTL nor ...
    sleep(Duration::from_millis(1_200)).await;
    b.queue.enqueue(report("acme", 60)).await.expect("key expired");

    // ... may the slow job, finishing late, drop the key its successor holds.
    b.queue.complete(&slow).await.unwrap();
    let third = b.queue.enqueue(report("acme", 60)).await;
    assert!(matches!(third, Err(JobError::Duplicate(_))), "{third:?}");
}

#[tokio::test]
async fn discarding_a_failed_job_without_a_dead_letter_queue_frees_its_key() {
    let mut b = Backend::start().await;
    b.config.queue.dlq.enabled = false;
    let queue = RedisJobQueue::new(b.pool.clone(), b.config.clone());
    let id = queue.enqueue(report("acme", 60)).await.unwrap();
    queue.dequeue(&["default"], "w").await.unwrap().unwrap();
    queue.fail(&id, &JobError::Cancelled).await.unwrap();
    assert!(queue.get_job(&id).await.unwrap().is_none());
    queue.enqueue(report("acme", 60)).await.unwrap();
}

// ---------------------------------------------------------------------------
// Retry, dead letters, cancel
// ---------------------------------------------------------------------------

#[tokio::test]
async fn failed_job_waits_for_its_backoff_then_dies_and_is_revived_once() {
    let b = Backend::start().await;
    let once_more = QueuedJob::new(Plain(1)).with_retry(RetryPolicy::fixed(1, 1_000));
    let id = b.queue.enqueue_with(once_more).await.unwrap();
    let failure = JobError::ExecutionFailed("boom".to_string());

    b.take().await.unwrap();
    let not_dead = b.queue.retry_dlq(&id).await;
    assert!(matches!(not_dead, Err(JobError::NotFound(_))), "a running job is not in the DLQ: {not_dead:?}");
    b.queue.fail(&id, &failure).await.unwrap();
    assert!(b.take().await.is_none(), "retried before its backoff");
    sleep(Duration::from_millis(1_300)).await;
    let second = b.take().await.unwrap();
    assert_eq!((second.id.clone(), second.attempt), (id.clone(), 2));

    b.queue.fail(&id, &failure).await.unwrap();
    assert_eq!(b.queue.list_dlq(10, 0).await.unwrap().len(), 1);

    let revivals = join_all((0..8).map(|_| b.queue.retry_dlq(&id))).await;
    assert_eq!(revivals.iter().filter(|r| r.is_ok()).count(), 1, "{revivals:?}");
    assert_eq!(b.queue.queue_length("default").await.unwrap(), 1);
    assert!(b.queue.list_dlq(10, 0).await.unwrap().is_empty());
    assert_eq!(b.take().await.unwrap().attempt, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_job_is_either_cancelled_or_run_never_both() {
    let b = Backend::start().await;
    let (mut cancelled, mut ran) = (0, 0);
    for n in 0..100 {
        let id = b.queue.enqueue(Plain(n)).await.unwrap();
        let (cancel, taken) = tokio::join!(b.queue.cancel(&id), b.queue.dequeue(&["default"], "w"));
        match (cancel, taken.unwrap()) {
            (Ok(()), None) => cancelled += 1,
            (Err(JobError::InvalidState { .. }), Some(job)) => {
                ran += 1;
                b.queue.complete(&job.id).await.unwrap();
            }
            other => panic!("cancel and run disagree: {other:?}"),
        }
    }
    println!("cancelled {cancelled}, ran {ran}");
    let unknown = b.queue.cancel(&JobId::new()).await;
    assert!(matches!(unknown, Err(JobError::NotFound(_))));
}

// ---------------------------------------------------------------------------
// Leader lock
// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn of_many_competing_schedulers_exactly_one_leads_until_its_lock_expires() {
    let b = Backend::start().await;
    let store = Arc::new(b.store());
    let ttl = Duration::from_secs(1);

    let contenders = (0..16).map(|n| {
        let store = Arc::clone(&store);
        tokio::spawn(async move {
            let owner = format!("s{n}");
            store.try_acquire_leadership(&owner, ttl).await.unwrap().then_some(owner)
        })
    });
    let leaders: Vec<String> = join_all(contenders).await.into_iter().filter_map(Result::unwrap).collect();
    let [leader] = leaders.as_slice() else { panic!("leaders: {leaders:?}") };

    // Renewing keeps the lock past its original TTL ...
    for _ in 0..3 {
        sleep(Duration::from_millis(500)).await;
        assert!(store.try_acquire_leadership(leader, ttl).await.unwrap());
        assert!(!store.try_acquire_leadership("standby", ttl).await.unwrap());
    }
    // ... only the holder can release it ...
    store.release_leadership("standby").await.unwrap();
    assert!(!store.try_acquire_leadership("standby", ttl).await.unwrap());
    // ... and a leader that stops renewing loses it, for good.
    sleep(Duration::from_millis(1_200)).await;
    assert!(store.try_acquire_leadership("standby", ttl).await.unwrap());
    assert!(!store.try_acquire_leadership(leader, ttl).await.unwrap());
    // A clean release hands over at once.
    store.release_leadership("standby").await.unwrap();
    assert!(store.try_acquire_leadership(leader, ttl).await.unwrap());
}

#[tokio::test]
async fn standby_scheduler_takes_over_when_the_leader_dies() {
    let b = Backend::start().await;
    let (first, second) = (b.scheduler(b.pool.clone()), b.scheduler(b.pool.clone()));

    assert_eq!(first.run_once().await.unwrap(), 1);
    assert_eq!(second.run_once().await.unwrap(), 0);
    assert!(first.is_leader() && !second.is_leader());

    // `first` stops renewing without releasing, as a killed process would.
    sleep(Duration::from_millis(1_200)).await;
    assert_eq!(second.run_once().await.unwrap(), 1, "takes over and serves the next slot");
    assert_eq!(first.run_once().await.unwrap(), 0);
    assert!(second.is_leader() && !first.is_leader());
    assert_eq!(b.queue.queue_length("default").await.unwrap(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_slot_belongs_to_one_scheduler_even_if_several_believe_they_lead() {
    let b = Backend::start().await;
    let store = Arc::new(b.store());
    let mut previous = None;
    for round in 0..5 {
        let at = Utc::now();
        let claims = (0..16).map(|n| {
            let store = Arc::clone(&store);
            let at = at + chrono::Duration::milliseconds(n);
            tokio::spawn(async move { store.claim_run("tick", previous, at).await.unwrap() })
        });
        let won = join_all(claims).await.into_iter().filter(|c| *c.as_ref().unwrap()).count();
        assert_eq!(won, 1, "round {round}");
        previous = store.last_run("tick").await.unwrap();
        assert!(previous.is_some());
    }
}

#[tokio::test]
async fn an_unreadable_last_run_does_not_block_the_job_for_ever() {
    let b = Backend::start().await;
    let mut conn = b.pool.get().await.unwrap();
    let _: () = redis::cmd("SET")
        .arg(format!("{}:scheduled:last_run:tick", b.redis.prefix))
        .arg("yesterday")
        .query_async(&mut *conn)
        .await
        .unwrap();
    assert_eq!(b.scheduler(b.pool.clone()).run_once().await.unwrap(), 1);
}

#[tokio::test]
async fn a_leader_cut_off_from_redis_steps_down_and_recovers() {
    let b = Backend::start().await;
    let target = b.redis.url.trim_start_matches("redis://").to_string();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let link = tokio::spawn(proxy(listener, target.clone()));

    let config = RedisConfig { url: format!("redis://{address}"), connect_timeout_secs: 1, ..RedisConfig::default() };
    let scheduler = b.scheduler(create_pool(&config).await.unwrap());
    assert_eq!(scheduler.run_once().await.unwrap(), 1);
    assert!(scheduler.is_leader());

    link.abort();
    let _ = link.await;
    assert!(scheduler.run_once().await.is_err());
    assert!(!scheduler.is_leader(), "cannot know that it still holds the lock");
    assert!(create_pool(&config).await.is_err(), "an unreachable Redis is an error, not a hang");

    let listener = tokio::net::TcpListener::bind(address).await.unwrap();
    let _link = tokio::spawn(proxy(listener, target));
    tokio::time::timeout(Duration::from_secs(10), async {
        while !scheduler.is_leader() {
            let _ = scheduler.run_once().await;
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .expect("leads again once Redis is back");
}

/// Forwards connections to `target` until aborted, which cuts all of them.
async fn proxy(listener: tokio::net::TcpListener, target: String) {
    let mut links = tokio::task::JoinSet::new();
    while let Ok((mut client, _)) = listener.accept().await {
        let target = target.clone();
        links.spawn(async move {
            if let Ok(mut server) = tokio::net::TcpStream::connect(target).await {
                let _ = tokio::io::copy_bidirectional(&mut client, &mut server).await;
            }
        });
    }
}
