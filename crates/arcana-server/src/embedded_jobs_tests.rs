//! The embedded job runtime that monolithic deployments start registers the
//! built-in cron job, its scheduler (the only leader in a single process)
//! enqueues it, and its worker pool executes it -- through `spawn_embedded`,
//! the same function `main` calls, on the in-process `memory` backend.

use crate::jobs_runtime::{run_scheduler, run_worker, spawn_embedded};
use arcana_config::AppConfig;
use arcana_core::ArcanaError;
use arcana_jobs::{JobsBackend, JobsConfig};
use std::time::{Duration, Instant};

fn memory_jobs(purge: bool) -> JobsConfig {
    let mut config = JobsConfig {
        enabled: true,
        backend: JobsBackend::Memory,
        ..JobsConfig::default()
    };
    config.scheduler.poll_interval_secs = 1;
    config.scheduler.leader_check_interval_secs = 1;
    config.scheduler.purge_completed_enabled = purge;
    config.worker.poll_interval_ms = 10;
    config.worker.queues = vec!["default".to_string()];
    config
}

#[tokio::test]
async fn embedded_runtime_runs_the_registered_cron_job_end_to_end() {
    let jobs = spawn_embedded(&memory_jobs(true)).await.unwrap().expect("enabled");
    let deadline = Instant::now() + Duration::from_secs(5);
    while jobs.counters() != (1, 1) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let counters = jobs.counters();
    jobs.shutdown().await;
    assert_eq!(counters, (1, 1), "(cron enqueued, worker completed)");
}

#[tokio::test]
async fn embedded_runtime_without_the_purge_schedules_nothing() {
    let jobs = spawn_embedded(&memory_jobs(false)).await.unwrap().expect("enabled");
    tokio::time::sleep(Duration::from_millis(2_200)).await;
    let counters = jobs.counters();
    jobs.shutdown().await;
    assert_eq!(counters, (0, 0));
}

#[tokio::test]
async fn dedicated_roles_refuse_the_process_local_backend() {
    for result in [
        run_worker(AppConfig::default(), memory_jobs(true)).await,
        run_scheduler(AppConfig::default(), memory_jobs(true)).await,
    ] {
        assert!(matches!(result, Err(ArcanaError::Configuration(_))), "got {result:?}");
    }
}
