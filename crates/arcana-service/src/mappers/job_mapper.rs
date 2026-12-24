//! Job queue types <-> job DTOs.

use crate::dto::{
    ActivityEntry, DashboardResponse, JobResponse, JobSearchParams, JobSearchResponse, QueueInfo, ThroughputResponse,
    WorkerResponse,
};
use arcana_jobs::status::JobActivity;
use arcana_jobs::{
    queue::QueueStats, DashboardStats, JobInfo, JobSearchQuery, JobSearchResult, JobStatus, ThroughputMetrics,
    WorkerHealth,
};

/// An unknown status name filters nothing.
fn parse_status(status: &str) -> Option<JobStatus> {
    match status.to_lowercase().as_str() {
        "pending" => Some(JobStatus::Pending),
        "scheduled" => Some(JobStatus::Scheduled),
        "running" => Some(JobStatus::Running),
        "completed" => Some(JobStatus::Completed),
        "failed" => Some(JobStatus::Failed),
        "dead_letter" => Some(JobStatus::DeadLetter),
        "cancelled" => Some(JobStatus::Cancelled),
        _ => None,
    }
}

impl From<JobSearchParams> for JobSearchQuery {
    fn from(params: JobSearchParams) -> Self {
        Self {
            status: params.status.as_deref().and_then(parse_status),
            queue: params.queue,
            name: params.name,
            tag: params.tag,
            offset: params.offset,
            limit: params.limit,
        }
    }
}

impl From<JobInfo> for JobResponse {
    fn from(info: JobInfo) -> Self {
        Self {
            id: info.id.to_string(),
            name: info.name,
            queue: info.queue,
            status: format!("{:?}", info.status).to_lowercase(),
            attempt: info.attempt,
            max_attempts: info.max_attempts,
            priority: info.priority,
            created_at: info.created_at.to_rfc3339(),
            scheduled_at: info.scheduled_at.to_rfc3339(),
            started_at: info.started_at.map(|t| t.to_rfc3339()),
            completed_at: info.completed_at.map(|t| t.to_rfc3339()),
            last_error: info.last_error,
            tags: info.tags,
        }
    }
}

impl From<JobSearchResult> for JobSearchResponse {
    fn from(result: JobSearchResult) -> Self {
        Self {
            jobs: result.jobs.into_iter().map(Into::into).collect(),
            total: result.total,
            offset: result.offset,
            limit: result.limit,
        }
    }
}

impl From<QueueStats> for QueueInfo {
    fn from(stats: QueueStats) -> Self {
        Self {
            name: stats.queue,
            pending: stats.pending,
            active: stats.active,
            completed: stats.completed,
            failed: stats.failed,
            delayed: stats.delayed,
        }
    }
}

impl From<DashboardStats> for DashboardResponse {
    fn from(stats: DashboardStats) -> Self {
        Self {
            total_jobs: stats.total_jobs,
            pending: stats.total_pending,
            active: stats.total_active,
            completed: stats.total_completed,
            failed: stats.total_failed,
            dead_letter: stats.total_dead_letter,
            delayed: stats.total_delayed,
            queues: stats.queues.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<JobActivity> for ActivityEntry {
    fn from(activity: JobActivity) -> Self {
        Self {
            job_id: activity.job_id,
            job_name: activity.job_name,
            activity_type: format!("{:?}", activity.activity_type).to_lowercase(),
            timestamp: activity.timestamp.to_rfc3339(),
            queue: activity.queue,
            duration_ms: activity.duration_ms,
            error: activity.error,
        }
    }
}

impl From<ThroughputMetrics> for ThroughputResponse {
    fn from(metrics: ThroughputMetrics) -> Self {
        Self {
            queue: metrics.queue,
            period: format!("{:?}", metrics.period).to_lowercase(),
            total_processed: metrics.total_processed,
            completed: metrics.completed,
            failed: metrics.failed,
            avg_per_second: metrics.avg_per_second,
            success_rate: metrics.success_rate,
        }
    }
}

impl From<WorkerHealth> for WorkerResponse {
    fn from(worker: WorkerHealth) -> Self {
        Self {
            worker_id: worker.worker_id,
            status: format!("{:?}", worker.status).to_lowercase(),
            last_heartbeat: worker.last_heartbeat.map(|t| t.to_rfc3339()),
            ttl_remaining: worker.ttl_remaining,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcana_jobs::status::{ActivityType, WorkerStatus};
    use arcana_jobs::ThroughputPeriod;
    use chrono::DateTime;

    fn params(status: &str) -> JobSearchParams {
        JobSearchParams {
            status: Some(status.into()),
            queue: Some("mail".into()),
            name: Some("send".into()),
            tag: Some("t".into()),
            offset: 10,
            limit: 20,
        }
    }

    #[test]
    fn search_filters_are_carried_over() {
        let query = JobSearchQuery::from(params("Dead_Letter"));
        assert_eq!(query.status, Some(JobStatus::DeadLetter));
        assert_eq!((query.queue.as_deref(), query.name.as_deref(), query.tag.as_deref()), (Some("mail"), Some("send"), Some("t")));
        assert_eq!((query.offset, query.limit), (10, 20));
        assert_eq!(JobSearchQuery::from(params("lost")).status, None);
    }

    #[test]
    fn every_status_can_be_searched() {
        use JobStatus::{Cancelled, Completed, DeadLetter, Failed, Pending, Running, Scheduled};
        for status in [Pending, Scheduled, Running, Completed, Failed, DeadLetter, Cancelled] {
            assert_eq!(parse_status(&status.to_string()), Some(status));
        }
    }

    #[test]
    fn activity_throughput_and_workers_are_described() {
        let activity = ActivityEntry::from(JobActivity {
            job_id: "1".into(),
            job_name: "send".into(),
            activity_type: ActivityType::Completed,
            timestamp: DateTime::UNIX_EPOCH,
            queue: "mail".into(),
            duration_ms: Some(5),
            error: None,
        });
        assert_eq!((activity.activity_type.as_str(), activity.timestamp.as_str()), ("completed", "1970-01-01T00:00:00+00:00"));

        let throughput = ThroughputResponse::from(ThroughputMetrics {
            queue: "mail".into(),
            period: ThroughputPeriod::LastHour,
            total_processed: 4,
            completed: 3,
            failed: 1,
            avg_per_second: 0.5,
            success_rate: 75.0,
            buckets: vec![],
        });
        assert_eq!((throughput.period.as_str(), throughput.total_processed, throughput.failed), ("lasthour", 4, 1));

        let worker = WorkerResponse::from(WorkerHealth {
            worker_id: "w1".into(),
            status: WorkerStatus::Active,
            last_heartbeat: None,
            ttl_remaining: Some(9),
        });
        assert_eq!((worker.status.as_str(), worker.ttl_remaining), ("active", Some(9)));
    }
}
