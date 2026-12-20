//! Background job roles: `worker` and `scheduler`.
//!
//! These are the two deployment layers that serve no public API and open no
//! database pool. They exist as separate roles so a Kubernetes deployment can
//! size and scale them independently of the request-serving pods:
//!
//! - **worker** is stateless and scales on queue depth.
//! - **scheduler** elects a single leader, so extra replicas are standby only
//!   and it must never be attached to a `HorizontalPodAutoscaler`.
//!
//! Both expose the same small operations surface (`/health`, `/live`,
//! `/ready`, `/metrics`) on the configured REST port, which is what the
//! Kubernetes probes and the Prometheus scrape annotation point at.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use arcana_config::{AppConfig, ServerConfig};
use arcana_core::{ArcanaError, ArcanaResult};
use arcana_jobs::maintenance::{register_maintenance_handlers, schedule_maintenance_jobs};
use arcana_jobs::memory::{InMemoryJobQueue, InMemorySchedulerStore};
use arcana_jobs::redis::{create_pool, RedisJobQueue, RedisSchedulerStore};
use arcana_jobs::{
    JobQueue, JobsBackend, JobsConfig, Scheduler, SchedulerStore, WorkerPool, WorkerPoolConfig,
};
use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};
use tracing::{info, warn};

use crate::handler::ops::{ops_router, OpsState};

/// Runs the background job worker role.
///
/// # Errors
///
/// Returns [`ArcanaError::Internal`] if the Prometheus metrics recorder cannot
/// be installed (e.g. one is already installed) or the job-queue Redis pool
/// cannot be created.
pub async fn run_worker(config: AppConfig, jobs_config: JobsConfig) -> ArcanaResult<()> {
    info!("Starting Worker role");
    require_shared_backend(&jobs_config, "worker")?;

    let metrics = install_metrics("worker")?;
    let ready = Arc::new(AtomicBool::new(false));
    let ops = serve_ops(&config.server, ready.clone(), metrics);

    let pool = create_pool(&jobs_config.redis)
        .await
        .map_err(|e| ArcanaError::Internal(format!("Job queue Redis pool: {e}")))?;

    let worker_config = WorkerPoolConfig::from(&jobs_config.worker);
    info!(
        concurrency = worker_config.concurrency,
        queues = ?worker_config.queues,
        "Worker pool configured"
    );

    let queue = Arc::new(RedisJobQueue::new(pool, jobs_config.clone()));
    let worker_pool = Arc::new(WorkerPool::new(queue.clone(), worker_config.clone()));

    register_job_handlers(&worker_pool, queue);

    let runner = {
        let worker_pool = worker_pool.clone();
        tokio::spawn(async move { worker_pool.start().await })
    };

    ready.store(true, Ordering::SeqCst);
    crate::shutdown::wait_for_signal().await;

    info!("Draining worker pool...");
    ready.store(false, Ordering::SeqCst);
    worker_pool.stop();
    drain(runner, worker_config.shutdown_timeout, "worker pool").await;

    ops.abort();
    info!("Worker role shutdown complete");
    Ok(())
}

/// Runs the cron scheduler role.
///
/// # Errors
///
/// Returns [`ArcanaError::Configuration`] if `jobs.scheduler.enabled` is false,
/// and [`ArcanaError::Internal`] if the metrics recorder cannot be installed or
/// the scheduler Redis pool cannot be created.
pub async fn run_scheduler(config: AppConfig, jobs_config: JobsConfig) -> ArcanaResult<()> {
    info!("Starting Scheduler role");
    require_shared_backend(&jobs_config, "scheduler")?;

    if !jobs_config.scheduler.enabled {
        return Err(ArcanaError::Configuration(
            "deployment layer is 'scheduler' but jobs.scheduler.enabled is false".to_string(),
        ));
    }

    let metrics = install_metrics("scheduler")?;
    let ready = Arc::new(AtomicBool::new(false));
    let ops = serve_ops(&config.server, ready.clone(), metrics);

    let pool = create_pool(&jobs_config.redis)
        .await
        .map_err(|e| ArcanaError::Internal(format!("Scheduler Redis pool: {e}")))?;

    let queue = Arc::new(RedisJobQueue::new(pool.clone(), jobs_config.clone()));
    let scheduler = Arc::new(Scheduler::new(
        pool,
        queue,
        jobs_config.scheduler.clone(),
    ));

    register_scheduled_jobs(&scheduler, &jobs_config)?;

    let runner = {
        let scheduler = scheduler.clone();
        tokio::spawn(async move { scheduler.start().await })
    };

    ready.store(true, Ordering::SeqCst);
    crate::shutdown::wait_for_signal().await;

    info!("Releasing scheduler leadership...");
    ready.store(false, Ordering::SeqCst);
    scheduler.stop();
    drain(runner, Duration::from_secs(15), "scheduler").await;

    ops.abort();
    info!("Scheduler role shutdown complete");
    Ok(())
}

/// The dedicated roles are separate processes, so they only work on a queue
/// every process shares.
fn require_shared_backend(jobs_config: &JobsConfig, role: &str) -> ArcanaResult<()> {
    if jobs_config.backend == JobsBackend::Memory {
        return Err(ArcanaError::Configuration(format!(
            "deployment layer '{role}' needs jobs.backend = \"redis\": a memory queue is not shared between processes"
        )));
    }
    Ok(())
}

/// Registers the job handlers this deployment knows how to execute.
///
/// The registry is deliberately explicit: an unregistered job name is failed
/// rather than silently dropped.
fn register_job_handlers<Q: JobQueue + 'static>(pool: &WorkerPool<Q>, queue: Arc<Q>) {
    register_maintenance_handlers(pool, queue);
    // Register application job types here as they are added.
}

/// Registers the cron entries this deployment owns.
fn register_scheduled_jobs<Q: JobQueue + 'static>(
    scheduler: &Scheduler<Q>,
    jobs_config: &JobsConfig,
) -> ArcanaResult<()> {
    schedule_maintenance_jobs(scheduler, jobs_config)
        .map_err(|e| ArcanaError::Configuration(format!("jobs.scheduler: {e}")))?;
    if scheduler.list_jobs().is_empty() {
        warn!("Scheduler started with no registered cron jobs; it will only hold leadership");
    }
    Ok(())
}

/// Installs the Prometheus recorder and describes the job metrics.
///
/// Also publishes `arcana_role_up`, so a scrape returns a series from the
/// first second. Without it the endpoint answers 200 with an empty body until
/// some job activity happens, which reads exactly like a broken exporter.
///
/// # Errors
///
/// Returns [`ArcanaError::Internal`] if a global metrics recorder is already
/// installed in this process.
pub fn install_metrics(role: &'static str) -> ArcanaResult<PrometheusHandle> {
    let handle = PrometheusBuilder::new()
        .install_recorder()
        .map_err(|e| ArcanaError::Internal(format!("Failed to install metrics recorder: {e}")))?;
    arcana_jobs::register_metrics();
    metrics::describe_gauge!("arcana_role_up", "1 while this deployment role is running");
    metrics::gauge!("arcana_role_up", "role" => role).set(1.0);
    Ok(handle)
}

/// Starts the operations HTTP server on the configured REST port.
///
/// Returned handle is aborted on shutdown; the server is intentionally not
/// part of the readiness path, so probes keep answering while the role drains.
fn serve_ops(
    server_config: &ServerConfig,
    ready: Arc<AtomicBool>,
    metrics: PrometheusHandle,
) -> tokio::task::JoinHandle<()> {
    let addr = server_config.rest_addr();
    let router = ops_router(OpsState::new(ready, metrics));

    tokio::spawn(async move {
        match tokio::net::TcpListener::bind(&addr).await {
            Ok(listener) => {
                info!("Operations endpoints listening on http://{addr}");
                if let Err(e) = axum::serve(listener, router).await {
                    warn!("Operations server stopped: {e}");
                }
            }
            Err(e) => warn!("Failed to bind operations server on {addr}: {e}"),
        }
    })
}

/// Waits for a spawned role to finish, bounded by `timeout`.
async fn drain<E: std::fmt::Display>(
    runner: tokio::task::JoinHandle<Result<(), E>>,
    timeout: Duration,
    what: &str,
) {
    match tokio::time::timeout(timeout, runner).await {
        Ok(Ok(Ok(()))) => info!("{what} stopped cleanly"),
        Ok(Ok(Err(e))) => warn!("{what} stopped with error: {e}"),
        Ok(Err(e)) => warn!("{what} task panicked: {e}"),
        Err(_) => warn!("{what} did not stop within {timeout:?}; exiting anyway"),
    }
}

// =============================================================================
// Embedded job runtime (monolithic / single-container deployments)
// =============================================================================

/// Worker and scheduler running inside another process.
///
/// Monolithic and `layer = all` deployments are meant to be one container that
/// does everything, so they host the same job runtime in-process instead of
/// requiring the separate pods a layered deployment uses. The behaviour of a
/// job is identical either way -- only where it runs differs.
pub struct EmbeddedJobs {
    stop: Vec<Box<dyn Fn() + Send + Sync>>,
    worker_task: tokio::task::JoinHandle<arcana_jobs::JobResult<()>>,
    scheduler_task: Option<tokio::task::JoinHandle<arcana_jobs::JobResult<()>>>,
    shutdown_timeout: Duration,
    #[cfg(test)]
    probe: Box<dyn Fn() -> (u64, u64) + Send + Sync>,
}

impl EmbeddedJobs {
    /// Stops both components and waits for them to drain.
    pub async fn shutdown(self) {
        info!("Stopping embedded job runtime...");
        for stop in &self.stop {
            stop();
        }
        drain(self.worker_task, self.shutdown_timeout, "embedded worker pool").await;
        if let Some(task) = self.scheduler_task {
            drain(task, Duration::from_secs(15), "embedded scheduler").await;
        }
    }

    /// (cron jobs enqueued by the scheduler, jobs the worker completed).
    #[cfg(test)]
    pub(crate) fn counters(&self) -> (u64, u64) {
        (self.probe)()
    }
}

/// Starts the embedded job runtime when `jobs.enabled` is set.
///
/// Returns `Ok(None)` when the subsystem is switched off, which is the default:
/// a deployment without Redis must still start.
///
/// # Errors
///
/// Returns [`ArcanaError::Internal`] if jobs are enabled on the Redis backend
/// and the Redis pool cannot be created, and [`ArcanaError::Configuration`] if
/// a built-in cron expression is invalid.
pub async fn spawn_embedded(jobs_config: &JobsConfig) -> ArcanaResult<Option<EmbeddedJobs>> {
    if !jobs_config.enabled {
        info!("Embedded job runtime disabled (jobs.enabled = false)");
        return Ok(None);
    }

    info!(backend = ?jobs_config.backend, "Starting embedded job runtime");

    match jobs_config.backend {
        JobsBackend::Redis => {
            let pool = create_pool(&jobs_config.redis)
                .await
                .map_err(|e| ArcanaError::Internal(format!("Job queue Redis pool: {e}")))?;
            let queue = Arc::new(RedisJobQueue::new(pool.clone(), jobs_config.clone()));
            let store = Arc::new(RedisSchedulerStore::new(pool, &jobs_config.scheduler.key_prefix));
            start_embedded(queue, store, jobs_config).map(Some)
        }
        JobsBackend::Memory => {
            let queue = Arc::new(InMemoryJobQueue::new(jobs_config));
            let store = Arc::new(InMemorySchedulerStore::new());
            start_embedded(queue, store, jobs_config).map(Some)
        }
    }
}

fn start_embedded<Q: JobQueue + 'static>(
    queue: Arc<Q>,
    store: Arc<dyn SchedulerStore>,
    jobs_config: &JobsConfig,
) -> ArcanaResult<EmbeddedJobs> {
    let worker_config = WorkerPoolConfig::from(&jobs_config.worker);
    let shutdown_timeout = worker_config.shutdown_timeout;

    let worker_pool = Arc::new(WorkerPool::new(queue.clone(), worker_config));
    register_job_handlers(&worker_pool, queue.clone());

    let scheduler = if jobs_config.scheduler.enabled {
        let scheduler = Arc::new(Scheduler::with_store(store, queue, jobs_config.scheduler.clone()));
        register_scheduled_jobs(&scheduler, jobs_config)?;
        Some(scheduler)
    } else {
        info!("Embedded scheduler disabled (jobs.scheduler.enabled = false)");
        None
    };

    let worker_task = {
        let worker_pool = worker_pool.clone();
        tokio::spawn(async move { worker_pool.start().await })
    };
    let scheduler_task = scheduler.clone().map(|scheduler| {
        tokio::spawn(async move { scheduler.start().await })
    });

    let mut stop: Vec<Box<dyn Fn() + Send + Sync>> = Vec::new();
    {
        let worker_pool = worker_pool.clone();
        stop.push(Box::new(move || worker_pool.stop()));
    }
    if let Some(scheduler) = scheduler.clone() {
        stop.push(Box::new(move || scheduler.stop()));
    }

    Ok(EmbeddedJobs {
        stop,
        worker_task,
        scheduler_task,
        shutdown_timeout,
        #[cfg(test)]
        probe: Box::new(move || {
            let cron = scheduler.as_ref().map_or(0, |s| s.stats().jobs_executed);
            (cron, worker_pool.jobs_processed())
        }),
    })
}
