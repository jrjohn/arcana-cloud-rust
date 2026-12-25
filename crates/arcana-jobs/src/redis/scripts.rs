//! Lua scripts for the queue transitions that must be atomic.
//!
//! Redis runs a script as one step, so two processes racing on the same job
//! (or lock) cannot both win, and a process that dies half-way cannot leave a
//! job in neither or both places. Issuing the same commands one by one -- or
//! in a pipeline that ignores the reply of the first -- gives neither
//! guarantee.

use crate::error::JobResult;
use redis::{Script, ScriptInvocation};
use std::sync::LazyLock;

/// Admit a job: claim its unique key (if any), store it, add it to a set.
/// KEYS: job, target set, [unique key]. ARGV: id, json, score, [ttl seconds].
static ENQUEUE: LazyLock<Script> = LazyLock::new(|| {
    Script::new(
        r"
        if KEYS[3] and not redis.call('SET', KEYS[3], ARGV[1], 'NX', 'EX', ARGV[4]) then
            return 0
        end
        redis.call('SET', KEYS[1], ARGV[2])
        redis.call('ZADD', KEYS[2], ARGV[3], ARGV[2])
        return 1
        ",
    )
});

/// Move a member between sorted sets, only if it is still in the source.
/// KEYS: source, target. ARGV: member, score.
static PROMOTE: LazyLock<Script> = LazyLock::new(|| {
    Script::new(
        r"
        if redis.call('ZREM', KEYS[1], ARGV[1]) == 0 then
            return 0
        end
        redis.call('ZADD', KEYS[2], ARGV[2], ARGV[1])
        return 1
        ",
    )
});

/// Put a dead job back on its queue with a fresh payload, only if it is dead.
/// KEYS: dlq, target, job. ARGV: dead json, fresh json, score.
static REVIVE: LazyLock<Script> = LazyLock::new(|| {
    Script::new(
        r"
        if redis.call('ZREM', KEYS[1], ARGV[1]) == 0 then
            return 0
        end
        redis.call('ZADD', KEYS[2], ARGV[3], ARGV[2])
        redis.call('SET', KEYS[3], ARGV[2])
        return 1
        ",
    )
});

/// Withdraw a job that no worker has taken yet.
/// KEYS: job, queue, delayed. ARGV: json.
static WITHDRAW: LazyLock<Script> = LazyLock::new(|| {
    Script::new(
        r"
        if redis.call('ZREM', KEYS[2], ARGV[1]) + redis.call('ZREM', KEYS[3], ARGV[1]) == 0 then
            return 0
        end
        redis.call('DEL', KEYS[1])
        return 1
        ",
    )
});

/// Delete a key only while it still holds the caller's value.
/// KEYS: key. ARGV: expected value.
static DELETE_IF_OWNED: LazyLock<Script> = LazyLock::new(|| {
    Script::new(
        r"
        if redis.call('GET', KEYS[1]) == ARGV[1] then
            return redis.call('DEL', KEYS[1])
        end
        return 0
        ",
    )
});

/// Take a free lock, or extend it when the caller already holds it.
/// KEYS: lock. ARGV: owner, ttl in milliseconds.
static ACQUIRE_OR_EXTEND: LazyLock<Script> = LazyLock::new(|| {
    Script::new(
        r"
        local holder = redis.call('GET', KEYS[1])
        if holder and holder ~= ARGV[1] then
            return 0
        end
        redis.call('SET', KEYS[1], ARGV[1], 'PX', ARGV[2])
        return 1
        ",
    )
});

/// Replace a value only if it is still the one the caller read.
/// KEYS: key. ARGV: expected value ('' = absent), new value.
static COMPARE_AND_SET: LazyLock<Script> = LazyLock::new(|| {
    Script::new(
        r"
        if (redis.call('GET', KEYS[1]) or '') ~= ARGV[1] then
            return 0
        end
        redis.call('SET', KEYS[1], ARGV[2])
        return 1
        ",
    )
});

type Connection = deadpool_redis::Connection;

async fn applied(invocation: &ScriptInvocation<'_>, conn: &mut Connection) -> JobResult<bool> {
    let changed: i64 = invocation.invoke_async(&mut **conn).await?;
    Ok(changed == 1)
}

/// Returns `false`, changing nothing, if the unique key is already held.
pub(super) async fn enqueue(
    conn: &mut Connection,
    job_key: &str,
    set_key: &str,
    unique: Option<(&str, u64)>,
    (id, json, score): (&str, &str, f64),
) -> JobResult<bool> {
    let mut call = ENQUEUE.key(job_key);
    call.key(set_key).arg(id).arg(json).arg(score);
    if let Some((unique_key, ttl_secs)) = unique {
        call.key(unique_key).arg(ttl_secs);
    }
    applied(&call, conn).await
}

/// Returns `false` if another process already moved `member`.
pub(super) async fn promote(
    conn: &mut Connection,
    from: &str,
    to: &str,
    member: &str,
    score: f64,
) -> JobResult<bool> {
    applied(PROMOTE.key(from).key(to).arg(member).arg(score), conn).await
}

/// Returns `false` if the job is not in the dead letter queue.
pub(super) async fn revive(
    conn: &mut Connection,
    (dlq, queue, job_key): (&str, &str, &str),
    dead_json: &str,
    fresh_json: &str,
    score: f64,
) -> JobResult<bool> {
    let mut call = REVIVE.key(dlq);
    call.key(queue).key(job_key).arg(dead_json).arg(fresh_json).arg(score);
    applied(&call, conn).await
}

/// Returns `false` if the job is no longer waiting.
pub(super) async fn withdraw(
    conn: &mut Connection,
    (job_key, queue, delayed): (&str, &str, &str),
    json: &str,
) -> JobResult<bool> {
    applied(WITHDRAW.key(job_key).key(queue).key(delayed).arg(json), conn).await
}

/// Returns whether `key` was deleted, i.e. still held `value`.
pub(super) async fn delete_if_owned(conn: &mut Connection, key: &str, value: &str) -> JobResult<bool> {
    applied(DELETE_IF_OWNED.key(key).arg(value), conn).await
}

/// Returns whether `owner` holds the lock afterwards.
pub(super) async fn acquire_or_extend(
    conn: &mut Connection,
    lock: &str,
    owner: &str,
    ttl_ms: u64,
) -> JobResult<bool> {
    applied(ACQUIRE_OR_EXTEND.key(lock).arg(owner).arg(ttl_ms), conn).await
}

/// Returns `false`, changing nothing, if `key` no longer holds `expected`.
pub(super) async fn compare_and_set(
    conn: &mut Connection,
    key: &str,
    expected: Option<&str>,
    value: &str,
) -> JobResult<bool> {
    applied(COMPARE_AND_SET.key(key).arg(expected.unwrap_or_default()).arg(value), conn).await
}
