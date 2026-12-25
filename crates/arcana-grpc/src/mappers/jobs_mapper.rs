//! Job queue types -> job messages.

use arcana_jobs::{queue::QueueStats, JobData, JobError, JobInfo};
use arcana_proto::jobs::v1::{
    EnqueueBatchResponse, EnqueueResult, GetQueueStatsResponse, Job as ProtoJob, JobInfo as ProtoJobInfo,
    JobStatus as ProtoJobStatus, Priority as ProtoPriority, QueueStats as ProtoQueueStats,
};
use tonic::Status;

/// `JobInfo` keeps no timeout; this is the default of a new job.
const DEFAULT_TIMEOUT_SECS: u64 = 300;

/// Queue failure → gRPC status.
#[allow(clippy::needless_pass_by_value, reason = "used as `map_err(job_error_to_status)`")]
#[must_use]
pub fn job_error_to_status(err: JobError) -> Status {
    Status::internal(err.to_string())
}

/// Reply that accepts `count` jobs, each under a new ID.
#[must_use]
pub fn accepted_batch(count: usize) -> EnqueueBatchResponse {
    let accept = || EnqueueResult {
        success: true,
        job_id: Some(uuid::Uuid::new_v4().to_string()),
        error: None,
    };
    EnqueueBatchResponse { results: std::iter::repeat_with(accept).take(count).collect() }
}

/// Queued job → message.
#[must_use]
pub fn job_data_to_proto(data: &JobData) -> ProtoJob {
    ProtoJob {
        id: data.id.to_string(),
        name: data.name.clone(),
        queue: data.queue.clone(),
        payload: data.payload.clone(),
        priority: priority_to_proto(data.priority),
        attempt: data.attempt,
        max_attempts: data.max_attempts,
        timeout_secs: data.timeout_secs,
        created_at: data.created_at.to_rfc3339(),
        scheduled_at: data.scheduled_at.to_rfc3339(),
        correlation_id: data.correlation_id.clone(),
        tags: data.tags.clone(),
    }
}

/// Job status record → message.
#[must_use]
pub fn job_info_to_proto(info: &JobInfo) -> ProtoJobInfo {
    ProtoJobInfo {
        job: Some(described_job(info)),
        status: job_status_to_proto(&info.status.to_lowercase()),
        started_at: info.started_at.map(|t| t.to_rfc3339()),
        completed_at: info.completed_at.map(|t| t.to_rfc3339()),
        last_error: info.last_error.clone(),
        worker_id: info.worker_id.clone(),
    }
}

/// The job itself, as far as its status record knows it.
fn described_job(info: &JobInfo) -> ProtoJob {
    ProtoJob {
        id: info.id.to_string(),
        name: info.name.clone(),
        queue: info.queue.clone(),
        payload: String::new(), // not stored in JobInfo
        priority: priority_to_proto(info.priority),
        attempt: info.attempt,
        max_attempts: info.max_attempts,
        timeout_secs: DEFAULT_TIMEOUT_SECS,
        created_at: info.created_at.to_rfc3339(),
        scheduled_at: info.scheduled_at.to_rfc3339(),
        correlation_id: None,
        tags: info.tags.clone(),
    }
}

/// Queue statistics → reply, with their total.
#[must_use]
pub fn queue_stats_reply(stats: &[QueueStats]) -> GetQueueStatsResponse {
    GetQueueStatsResponse {
        queues: stats.iter().map(queue_stats_to_proto).collect(),
        total: Some(queue_stats_to_proto(&QueueStats::total(stats))),
    }
}

fn queue_stats_to_proto(stats: &QueueStats) -> ProtoQueueStats {
    ProtoQueueStats {
        queue: stats.queue.clone(),
        pending: stats.pending,
        active: stats.active,
        completed: stats.completed,
        failed: stats.failed,
        dead_letter: stats.dead_letter,
        delayed: stats.delayed,
    }
}

/// Convert Priority enum to proto.
#[must_use]
pub fn priority_to_proto(priority: i8) -> i32 {
    match priority {
        p if p >= 20 => ProtoPriority::Critical as i32,
        p if p >= 10 => ProtoPriority::High as i32,
        p if p <= -10 => ProtoPriority::Low as i32,
        _ => ProtoPriority::Normal as i32,
    }
}

/// Convert proto Priority to i8.
#[must_use]
pub fn proto_to_priority(proto: i32) -> i8 {
    match ProtoPriority::try_from(proto) {
        Ok(ProtoPriority::Critical) => 20,
        Ok(ProtoPriority::High) => 10,
        Ok(ProtoPriority::Low) => -10,
        _ => 0,
    }
}

/// Convert `JobStatus` enum to proto.
#[must_use]
pub fn job_status_to_proto(status: &str) -> i32 {
    match status {
        "pending" => ProtoJobStatus::Pending as i32,
        "scheduled" => ProtoJobStatus::Scheduled as i32,
        "running" => ProtoJobStatus::Running as i32,
        "completed" => ProtoJobStatus::Completed as i32,
        "failed" => ProtoJobStatus::Failed as i32,
        "dead_letter" => ProtoJobStatus::DeadLetter as i32,
        "cancelled" => ProtoJobStatus::Cancelled as i32,
        _ => ProtoJobStatus::Unspecified as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priorities_round_trip_by_band() {
        for priority in [20, 10, 0, -10] {
            assert_eq!(proto_to_priority(priority_to_proto(priority)), priority);
        }
        assert_eq!(priority_to_proto(15), ProtoPriority::High as i32);
        assert_eq!(priority_to_proto(-3), ProtoPriority::Normal as i32);
        assert_eq!(proto_to_priority(99), 0);
    }

    #[test]
    fn every_status_name_is_known() {
        let names = ["pending", "scheduled", "running", "completed", "failed", "dead_letter", "cancelled"];
        for name in names {
            assert_ne!(job_status_to_proto(name), ProtoJobStatus::Unspecified as i32, "{name}");
        }
        assert_eq!(job_status_to_proto("lost"), ProtoJobStatus::Unspecified as i32);
    }

    #[test]
    fn a_batch_reply_has_one_new_id_per_job() {
        let results = accepted_batch(3).results;
        let ids: std::collections::HashSet<_> = results.iter().map(|r| r.job_id.clone().unwrap()).collect();
        assert_eq!((results.len(), ids.len()), (3, 3));
    }
}
