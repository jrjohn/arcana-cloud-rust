//! Job management DTOs.

use serde::{Deserialize, Serialize};

/// Query parameters for job search.
#[derive(Debug, Deserialize)]
pub struct JobSearchParams {
    /// Filter by status.
    pub status: Option<String>,
    /// Filter by queue.
    pub queue: Option<String>,
    /// Filter by job name.
    pub name: Option<String>,
    /// Filter by tag.
    pub tag: Option<String>,
    /// Pagination offset.
    #[serde(default)]
    pub offset: usize,
    /// Pagination limit.
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    50
}

/// Query parameters for throughput.
#[derive(Debug, Deserialize)]
pub struct ThroughputParams {
    /// Queue name.
    pub queue: Option<String>,
    /// Time period: hour, day, week.
    #[serde(default = "default_period")]
    pub period: String,
}

fn default_period() -> String {
    "hour".to_string()
}

/// Response for queue list.
#[derive(Debug, Serialize)]
pub struct QueuesResponse {
    pub queues: Vec<QueueInfo>,
}

/// Queue information.
#[derive(Debug, Serialize)]
pub struct QueueInfo {
    pub name: String,
    pub pending: u64,
    pub active: u64,
    pub completed: u64,
    pub failed: u64,
    pub delayed: u64,
}

/// Response for job details.
#[derive(Debug, Serialize)]
pub struct JobResponse {
    pub id: String,
    pub name: String,
    pub queue: String,
    pub status: String,
    pub attempt: u32,
    pub max_attempts: u32,
    pub priority: i8,
    pub created_at: String,
    pub scheduled_at: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub last_error: Option<String>,
    pub tags: Vec<String>,
}

/// Response for job search.
#[derive(Debug, Serialize)]
pub struct JobSearchResponse {
    pub jobs: Vec<JobResponse>,
    pub total: u64,
    pub offset: usize,
    pub limit: usize,
}

/// Dashboard statistics response.
#[derive(Debug, Serialize)]
pub struct DashboardResponse {
    pub total_jobs: u64,
    pub pending: u64,
    pub active: u64,
    pub completed: u64,
    pub failed: u64,
    pub dead_letter: u64,
    pub delayed: u64,
    pub queues: Vec<QueueInfo>,
}

/// Job activity entry.
#[derive(Debug, Serialize)]
pub struct ActivityEntry {
    pub job_id: String,
    pub job_name: String,
    pub activity_type: String,
    pub timestamp: String,
    pub queue: String,
    pub duration_ms: Option<u64>,
    pub error: Option<String>,
}

/// Throughput of one queue over a period.
#[derive(Debug, Serialize)]
pub struct ThroughputResponse {
    pub queue: String,
    pub period: String,
    pub total_processed: u64,
    pub completed: u64,
    pub failed: u64,
    pub avg_per_second: f64,
    pub success_rate: f64,
}

/// Worker health.
#[derive(Debug, Serialize)]
pub struct WorkerResponse {
    pub worker_id: String,
    pub status: String,
    pub last_heartbeat: Option<String>,
    pub ttl_remaining: Option<u64>,
}

/// Scheduled job info.
#[derive(Debug, Serialize)]
pub struct ScheduledJobResponse {
    pub name: String,
    pub cron: String,
    pub enabled: bool,
    pub next_run: Option<String>,
}

/// Purge response.
#[derive(Debug, Serialize)]
pub struct PurgeResponse {
    pub removed: u64,
}
