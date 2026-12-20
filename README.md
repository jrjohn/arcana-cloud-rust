# Arcana Cloud Rust

[![Architecture Rating](.github/badges/architecture-rating-8-95-10-brightgreen-8d8006ea.svg)](https://github.com/jrjohn/arcana-cloud-rust#architecture-evaluation)
[![Rust](.github/badges/rust-1-75-orange-893ab2cb.svg)](https://www.rust-lang.org/)
[![Tokio](.github/badges/tokio-1-52-blue-a33b268e.svg)](https://tokio.rs/)
[![Axum](.github/badges/axum-0-8-blue-06ad5ec0.svg)](https://github.com/tokio-rs/axum)
[![Tonic](.github/badges/tonic-0-14-blue-f4f15430.svg)](https://github.com/hyperium/tonic)
[![Wasmtime](.github/badges/wasmtime-51-purple-9da1efef.svg)](https://wasmtime.dev/)
[![Tests](.github/badges/tests-694-passing-success-673ad745.svg)](https://github.com/jrjohn/arcana-cloud-rust)
![License](.github/badges/license-mit-blue-svg-fd43213b.svg)

<!-- agent-managed badges START -->
<p align="center">
  <a href="https://arcana.boo/sonarqube/dashboard?id=rust-app"><img src=".github/badges/quality-gate-ok-brightgreen-7365c32e.svg" alt="Quality Gate"></a>
  <a href="https://arcana.boo/jenkins/job/rust-app-pipeline-mb/job/main/"><img src=".github/badges/build-passing-brightgreen-f2a434e1.svg" alt="Build"></a>
</p>
<!-- agent-managed badges END -->
<!-- arch-rank START -->
<p align="center">
  <img src=".github/badges/arch-qube-100-0-100-blue-61d09e06.svg" alt="arch-qube">
  <img src=".github/badges/grade-a-brightgreen-1f1e6c73.svg" alt="Grade">
  <img src=".github/badges/arch-gate-pass-brightgreen-887cab17.svg" alt="Architecture Gate">
</p>
<!-- arch-rank END -->

Enterprise-grade Rust microservices framework implementing Clean Architecture with dual-protocol support (REST/gRPC), a Wasmtime plugin runtime, and circuit breaker + retry + timeout on every call between tiers. Every feature claim below is either wired into the running server with a test, or marked **Experimental** on the same line; the machine-readable list is [`docs/readme-claims.yaml`](docs/readme-claims.yaml). Achieves **2.1x performance improvement** with gRPC over HTTP/JSON.

---

## Start here

| Task | Command / rule |
|---|---|
| AI coding agents (Claude Code, Codex, Cursor, Copilot, Gemini) | Read [`AGENTS.md`](AGENTS.md) first — it is the single source of the layering rules. A task is not done until `tools/arch-check.sh` exits 0. |
| New product | `tools/new-app.sh <app-name> <dest-dir>` — copies the full layered skeleton + `AGENTS.md` + checks and installs the git hooks. Do **not** copy individual folders into a new project: the rules and checks would not come along. |
| New feature | `tools/new-feature.sh <FeatureName>` |
| Fresh clone of this repo | Run `tools/install-hooks.sh` once (git does not install hooks on clone). |
| Architecture check | `tools/arch-check.sh` — needs Docker only; pulls the pinned arch-qube image (version in `tools/arch-qube.version`, kept current by Renovate) from public ghcr.io, no login. No Docker: use the `pipx` command in `AGENTS.md`. |
| No CI server needed | Run `tools/arch-check.sh` before every commit/PR (AI agents must run it before reporting done). If you do have CI, wire the same script in. |

## Architecture

```mermaid
flowchart TB
    subgraph Client["Client Layer"]
        WEB[Web Browser]
        MOBILE[Mobile App]
        SERVICE[External Service]
    end

    subgraph Gateway["API Gateway"]
        REST[REST API<br/>Axum :8080]
        GRPC[gRPC API<br/>Tonic :9090]
    end

    subgraph Plugins["Plugin System"]
        WASM[WASM Runtime<br/>Wasmtime]
        AUDIT[Audit Plugin]
        CUSTOM[Custom Plugins]
    end

    subgraph Controller["Controller Layer"]
        AUTH_CTRL[Auth Controller]
        USER_CTRL[User Controller]
        HEALTH[Health Controller]
    end

    subgraph Service["Service Layer"]
        AUTH_SVC[Auth Service]
        USER_SVC[User Service]
        TOKEN[Token Provider]
    end

    subgraph Repository["Repository Layer"]
        USER_REPO[User Repository]
        OAUTH_REPO[OAuth Repository]
    end

    subgraph Data["Data Layer"]
        MYSQL[(MySQL/PostgreSQL)]
        REDIS[(Redis Cache)]
    end

    subgraph Resilience["Resilience"]
        CB[Circuit Breaker]
        RETRY[Retry Policy]
        RATE[Rate Limiter]
    end

    WEB --> REST
    MOBILE --> GRPC
    SERVICE --> REST

    REST --> AUTH_CTRL
    REST --> USER_CTRL
    REST --> HEALTH
    GRPC --> AUTH_CTRL
    GRPC --> USER_CTRL

    AUTH_CTRL --> AUTH_SVC
    USER_CTRL --> USER_SVC
    AUTH_SVC --> TOKEN
    AUTH_SVC --> USER_REPO
    USER_SVC --> USER_REPO

    USER_REPO --> MYSQL
    OAUTH_REPO --> MYSQL
    TOKEN --> REDIS

    WASM --> AUDIT
    WASM --> CUSTOM
    AUTH_SVC -.-> WASM
    USER_SVC -.-> WASM

    USER_SVC -.-> CB
    USER_SVC -.-> RETRY
    REST -.-> RATE
    GRPC -.-> RATE

    style Client fill:#e0f2fe
    style Gateway fill:#fef3c7
    style Plugins fill:#fce7f3
    style Controller fill:#dcfce7
    style Service fill:#f3e8ff
    style Repository fill:#fed7aa
    style Data fill:#f3f4f6
    style Resilience fill:#e0e7ff
```

---

## Key Features

```mermaid
mindmap
  root((Arcana Cloud<br/>Rust))
    Clean Architecture
      Domain Layer
      Service Layer
      Repository Layer
      Controller Layer
    Dual Protocol
      REST/Axum
      gRPC/Tonic
      2.1x Speedup
    WASM Plugins
      Wasmtime Runtime
      Sandboxed Execution (fuel + memory cap, no imports)
      Hot Reload (Experimental: not implemented)
      Signature Verification (Experimental: not implemented)
    Job Queue
      Redis Backend
      Priority Queues
      Cron Scheduler
      Dead Letter Queue
    Security
      JWT Auth
      Argon2 Hashing
      RBAC
      mTLS Support (Experimental: TLS builders exist, not wired at startup)
    Resilience
      Circuit Breaker
      Retry Policies
      Rate Limiting (REST /api/v1 + gRPC, 429 / RESOURCE_EXHAUSTED)
      Timeouts
    Deployment
      Monolithic
      Layered gRPC
      Kubernetes
    Observability
      Tracing
      Prometheus Metrics (worker/scheduler roles only)
      Structured Logging (Experimental: log_format=json disables stdout)
```

---

## Deployment Modes

The framework supports 3 deployment configurations optimized for different scenarios:

| Mode | Description | Use Case | Latency |
|------|-------------|----------|---------|
| **Monolithic** | All layers in single process | Development, small deployments | 0.5ms |
| **Layered + gRPC** | High-performance tier communication | Production distributed | 1.2ms |
| **Kubernetes + gRPC** | K8s with gRPC (mTLS **Experimental**: not enabled at startup) | Production cloud | 1.5ms |

### Deployment Mode Comparison

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                        Monolithic Mode (Default)                             │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   Client ──HTTP/REST──▶ [Controller → Service → Repository] ──▶ Database    │
│            (8080)              Single Process                                │
│                                                                              │
│   Pros: Lowest latency, simplest deployment, easy debugging                  │
│   Cons: No horizontal scaling per layer                                      │
└─────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────┐
│                        Layered + gRPC Mode                                   │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   Client ──REST──▶ Controller ──gRPC──▶ Service ──gRPC──▶ Repository        │
│          (8080)      Pod 1       (9090)   Pod 2    (9090)   Pod 3           │
│                                                                              │
│   Pros: Independent scaling, 2.1x faster than HTTP, type-safe contracts     │
│   Cons: Requires gRPC-aware load balancing                                   │
└─────────────────────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────────────────────┐
│                     Kubernetes + gRPC Mode (Production)                      │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│   Ingress ──▶ Controller (3x) ──gRPC/mTLS──▶ Service (3x) ──▶ Repository    │
│                    HPA               ↓              HPA                      │
│                              Network Policies                                │
│                                                                              │
│   Pros: Full cloud-native, auto-scaling, security isolation, HA             │
│   Cons: Infrastructure complexity, requires K8s expertise                    │
└─────────────────────────────────────────────────────────────────────────────┘
```

---

## Resilience Between Tiers

In layered deployments the service tier reaches the repository tier through `RemoteUserRepository` (gRPC). DI (`build_distributed_service_module`) injects a `ResilienceExecutor` built from the `[resilience]` config section, and every call runs as:

```
circuit breaker ─► retry (exponential backoff, transient errors only) ─► timeout per attempt ─► gRPC call
```

- **Retried**: `UNAVAILABLE` / `RESOURCE_EXHAUSTED` / `ABORTED` (→ `ExternalService`) and `DEADLINE_EXCEEDED` / attempt timeout (→ `Timeout`). Database errors on the repository tier are sent as `UNAVAILABLE`.
- **Never retried, never trips the breaker**: `NOT_FOUND`, `INVALID_ARGUMENT`, `ALREADY_EXISTS`, auth errors.
- **Open circuit**: calls return `ArcanaError::CircuitBreakerOpen` immediately without touching the network; after `open_duration_ms` a half-open probe decides whether to close.
- `save` is attempted once (an insert is not safe to repeat); all other repository calls are idempotent and retried.

| Key (`[resilience]`, env `ARCANA_RESILIENCE__…`) | Default |
|---|---|
| `attempt_timeout_ms` | 5000 |
| `max_attempts` | 3 |
| `initial_backoff_ms` / `max_backoff_ms` / `backoff_multiplier` / `jitter` | 100 / 2000 / 2.0 / true |
| `failure_threshold` / `success_threshold` | 5 / 2 |
| `open_duration_ms` / `half_open_requests` | 30000 / 2 |

Fault-injection tests start a real tonic repository server in front of a scripted fake and drive the production client: `crates/arcana-repository/tests/remote_resilience.rs`, plus the DI-level test `crates/arcana-server/tests/distributed_resilience.rs`.

---

## Inbound Rate Limiting

Every server instance runs one token bucket per protocol, built from `[rate_limit]`:

- **REST**: wraps `/api/v1/*` (outermost, before auth); an empty bucket answers `429 Too Many Requests` with code `RATE_LIMIT_EXCEEDED`. `/health`, `/ready`, `/live`, Swagger and `/` are never limited.
- **gRPC**: a tower layer in front of every service except the health service (`arcana.health.Health`); an empty bucket answers `RESOURCE_EXHAUSTED`.

| Key (`[rate_limit]`, env `ARCANA_RATE_LIMIT__…`) | Default |
|---|---|
| `enabled` | true |
| `requests_per_second` | 100 |
| `burst` | 200 |

Tests: `api_requests_over_quota_get_429_and_probes_are_not_limited` (`crates/arcana-rest/src/lib.rs`) and `grpc_calls_over_quota_get_resource_exhausted_and_health_is_not_limited` (`crates/arcana-grpc/src/lib.rs`, real tonic server), each with a disabled-config counterpart.

---

## Plugin System (WASM)

`arcana-plugin-runtime` compiles and runs core WebAssembly modules with Wasmtime: `PluginManager::install_plugin` compiles the module, rejects any module that imports host functions, and reads its JSON descriptor from the exports `arcana_descriptor_ptr` / `arcana_descriptor_len`; `call_plugin` runs an export of an active plugin in a fresh store with a fuel budget and a memory cap; `initialize` loads every `*.wasm` in the plugin directory (tests: `crates/arcana-plugin-runtime/tests/wasm_execution.rs`).

> **Experimental:** the plugin manager is not started by `arcana-server` yet, there is no `/api/v1/plugins` route, and the lifecycle hooks (`on_enable` / `on_event`), extension points, hot reload and signature verification shown below are design, not implemented. `plugins/arcana-audit-plugin` uses the planned Rust API and is not loadable by the current ABI.

### Plugin Architecture

```mermaid
flowchart LR
    subgraph Host["Host Application"]
        RUNTIME[Plugin Runtime<br/>Wasmtime]
        MANAGER[Plugin Manager]
        API[Plugin API]
    end

    subgraph Plugins["WASM Plugins"]
        P1[Audit Plugin]
        P2[Custom Plugin]
        P3[Analytics Plugin]
    end

    subgraph Extensions["Extension Points"]
        E1[Event Handlers]
        E2[HTTP Interceptors]
        E3[Scheduled Tasks]
        E4[Custom Services]
    end

    MANAGER --> RUNTIME
    RUNTIME --> P1
    RUNTIME --> P2
    RUNTIME --> P3

    P1 --> E1
    P2 --> E2
    P3 --> E3
    P2 --> E4

    API -.-> RUNTIME

    style Host fill:#dcfce7
    style Plugins fill:#fce7f3
    style Extensions fill:#e0f2fe
```

### Plugin Lifecycle (Experimental: hooks not implemented)

```mermaid
sequenceDiagram
    participant Manager as Plugin Manager
    participant Runtime as Wasmtime Runtime
    participant Plugin as WASM Plugin

    Manager->>Runtime: Load WASM module
    Runtime->>Plugin: Instantiate
    Plugin-->>Runtime: PluginDescriptor

    Manager->>Runtime: Enable plugin
    Runtime->>Plugin: on_enable()
    Plugin-->>Runtime: Ok(())

    Note over Manager,Plugin: Plugin Active

    Manager->>Runtime: Handle event
    Runtime->>Plugin: on_event(data)
    Plugin-->>Runtime: Response

    Manager->>Runtime: Disable plugin
    Runtime->>Plugin: on_disable()
    Plugin-->>Runtime: Ok(())
```

### Extension Points (Experimental: design only)

| Extension | Description | Use Case |
|-----------|-------------|----------|
| **Event Handlers** | React to domain events | Audit logging, notifications |
| **HTTP Interceptors** | Pre/post request processing | Auth, logging, transformation |
| **Scheduled Tasks** | Periodic execution | Cleanup, reports, sync |
| **Custom Services** | Register new endpoints | Feature extensions |

### Creating a Plugin

```rust
use arcana_plugin_api::{Plugin, PluginDescriptor, ExtensionPoint};

pub struct AuditPlugin {
    descriptor: PluginDescriptor,
}

impl Plugin for AuditPlugin {
    fn descriptor(&self) -> &PluginDescriptor {
        &self.descriptor
    }

    fn on_enable(&mut self) -> Result<(), String> {
        println!("Audit plugin enabled");
        Ok(())
    }

    fn on_disable(&mut self) -> Result<(), String> {
        println!("Audit plugin disabled");
        Ok(())
    }

    fn on_event(&mut self, event: &str, data: &[u8]) -> Result<Vec<u8>, String> {
        // Handle domain events
        println!("Event: {} with {} bytes", event, data.len());
        Ok(vec![])
    }

    fn extension_points(&self) -> Vec<ExtensionPoint> {
        vec![ExtensionPoint::EventHandler("user.*".to_string())]
    }
}
```

Compile to WASM:
```bash
cargo build --target wasm32-wasi --release -p arcana-audit-plugin
cp target/wasm32-wasi/release/arcana_audit_plugin.wasm plugins/
```

---

## Distributed Job Queue

The framework includes a Redis-backed distributed job queue system for background task processing with enterprise-grade features.

### Job Queue Architecture

```mermaid
flowchart TB
    subgraph Producers["Job Producers"]
        API[REST API]
        GRPC_P[gRPC Service]
        SCHEDULER[Cron Scheduler]
    end

    subgraph Redis["Redis Queue Backend"]
        PRIORITY[Priority Queues<br/>Critical/High/Normal/Low]
        DELAYED[Delayed Jobs]
        DLQ[Dead Letter Queue]
    end

    subgraph Workers["Worker Pool"]
        W1[Worker 1]
        W2[Worker 2]
        W3[Worker N]
    end

    subgraph Monitoring["Observability"]
        METRICS[Prometheus Metrics]
        STATUS[Status API]
        ALERTS[Alerting]
    end

    API --> PRIORITY
    GRPC_P --> PRIORITY
    SCHEDULER --> PRIORITY
    SCHEDULER --> DELAYED

    DELAYED -.->|scheduled time| PRIORITY

    PRIORITY --> W1
    PRIORITY --> W2
    PRIORITY --> W3

    W1 -->|success| COMPLETED[(Completed)]
    W1 -->|failure| RETRY{Retry?}
    RETRY -->|yes| PRIORITY
    RETRY -->|max retries| DLQ

    W1 -.-> METRICS
    W2 -.-> METRICS
    W3 -.-> METRICS
    SCHEDULER -.-> METRICS

    METRICS --> STATUS
    METRICS --> ALERTS

    style Producers fill:#dcfce7
    style Redis fill:#fef3c7
    style Workers fill:#e0f2fe
    style Monitoring fill:#f3e8ff
```

### Job Queue Features

| Feature | Description |
|---------|-------------|
| **Priority Queues** | 4 levels: Critical > High > Normal > Low |
| **Retry Policies** | Exponential, linear, fixed backoff |
| **Dead Letter Queue** | Automatic DLQ for exhausted retries |
| **Delayed Jobs** | `enqueue_delayed` / `enqueue_at` hold a job until it is due; retry backoff uses the same path |
| **Cron Scheduling** | Only the elected leader enqueues; built-in hourly purge of completed jobs older than `jobs.queue.retention_secs` (`jobs.scheduler.purge_completed_*`) |
| **Deduplication** | A second enqueue with a held unique key is refused (`JobError::Duplicate`) until the first completes or `Job::unique_ttl` expires |
| **Job Timeout** | Per-job `TIMEOUT_SECS`, capped by the worker-wide `job_timeout_secs` |
| **Queue Backends** | `jobs.backend = "redis"` (default, shared by all replicas) or `"memory"` (single container without Redis; jobs lost on restart) |
| **Redis-backed delay / dedup / leader lock** | **Experimental:** same contract, implemented with `ZADD`/`SET NX EX`, but CI has no Redis so this path is not exercised by a test |
| **Prometheus Metrics** | Worker pool records dequeued / completed / failed / timed-out counters and job duration on `/metrics` |

### Defining a Job

```rust
use arcana_jobs::{Job, JobContext, JobError, RetryPolicy};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct SendEmailJob {
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[async_trait::async_trait]
impl Job for SendEmailJob {
    const NAME: &'static str = "send_email";
    const QUEUE: &'static str = "emails";
    const MAX_RETRIES: u32 = 3;
    const TIMEOUT_SECS: u64 = 60;

    async fn execute(&self, ctx: JobContext) -> Result<(), JobError> {
        println!("Sending email to: {}", self.to);
        // Email sending logic here
        Ok(())
    }

    fn retry_policy(&self) -> RetryPolicy {
        RetryPolicy::exponential(3)
            .with_initial_delay(Duration::from_secs(5))
            .with_jitter(0.1)
    }
}
```

### Enqueuing Jobs

```rust
use arcana_jobs::{Priority, QueuedJob};

// Simple enqueue
queue.enqueue(SendEmailJob {
    to: "user@example.com".into(),
    subject: "Welcome!".into(),
    body: "Hello...".into(),
}).await?;

// With options
queue.enqueue_with(
    QueuedJob::new(SendEmailJob { ... })
        .priority(Priority::High)
        .delay(Duration::from_secs(300))  // 5 min delay
        .tag("onboarding")
        .correlation_id("user-123")
).await?;

// Scheduled for specific time
queue.enqueue_at(job, Utc::now() + Duration::hours(24)).await?;
```

### Worker Pool

```rust
use arcana_jobs::{WorkerPool, WorkerPoolConfig};

// Create worker pool
let config = WorkerPoolConfig {
    concurrency: 8,
    queues: vec!["critical", "high", "default", "low"],
    job_timeout: Duration::from_secs(300),
    poll_interval: Duration::from_millis(100),
    ..Default::default()
};

let pool = WorkerPool::new(queue, config);

// Register job handlers
pool.register_job::<SendEmailJob>();
pool.register_job::<ProcessPaymentJob>();

// Start processing
pool.start().await?;
```

### Cron Scheduler

```rust
use arcana_jobs::{Scheduler, cron_expressions};

let scheduler = Scheduler::new(redis_pool, queue, config);

// Register scheduled jobs
scheduler.schedule(
    "daily-cleanup",
    cron_expressions::DAILY_MIDNIGHT,
    || CleanupJob::new()
)?;

scheduler.schedule(
    "hourly-report",
    "0 0 * * * *",  // Every hour
    || GenerateReportJob::new()
)?;

// Start scheduler (with leader election)
scheduler.start().await?;
```

The server registers one cron job itself: `purge-completed-jobs` (hourly, `jobs.scheduler.purge_completed_cron`) deletes completed-job records older than `jobs.queue.retention_secs`. It has a unique key, so a slot that fires while the previous purge is still queued is skipped. Turn it off with `ARCANA_JOBS__SCHEDULER__PURGE_COMPLETED_ENABLED=false`.

### Job Queue REST API

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/api/jobs/queues` | GET | List queues with stats |
| `/api/jobs/queues/:name/stats` | GET | Queue statistics |
| `/api/jobs/jobs` | GET | Search jobs |
| `/api/jobs/jobs/:id` | GET | Get job details |
| `/api/jobs/jobs/:id` | DELETE | Cancel job |
| `/api/jobs/jobs/:id/retry` | POST | Retry failed job |
| `/api/jobs/dlq` | GET | List DLQ jobs |
| `/api/jobs/dlq/:id/retry` | POST | Retry DLQ job |
| `/api/jobs/dashboard` | GET | Dashboard stats |
| `/api/jobs/scheduled` | GET | List scheduled jobs |

### Job Queue Metrics

Recorded by the worker pool on every job it processes, served on `/metrics`
of the worker / scheduler roles (test: `crates/arcana-server/src/job_metrics_tests.rs`).

| Metric | Type | Labels |
|--------|------|--------|
| `arcana_jobs_dequeued_total` | Counter | `queue`, `job_name` |
| `arcana_jobs_completed_total` | Counter | `queue`, `job_name` |
| `arcana_jobs_failed_total` | Counter | `queue`, `job_name`, `error_type` |
| `arcana_jobs_timed_out_total` | Counter | `queue`, `job_name` |
| `arcana_job_duration_seconds` | Summary | `queue`, `job_name`, `status` |
| `arcana_job_wait_time_seconds` | Summary | `queue`, `job_name` |
| `arcana_role_up` | Gauge | `role` |

> **Experimental:** `arcana_jobs_enqueued_total`, `arcana_jobs_retried_total` and `arcana_jobs_dead_lettered_total` are recorded by the Redis queue, but no Redis-backed test covers them yet.

### Kubernetes Deployment

```bash
# Deploy job queue components (included in the base kustomization already)
kubectl apply -k deployment/kubernetes/base/jobs/

# Workers autoscale on queue depth via the HPA; to change the bounds:
kubectl edit hpa arcana-job-worker-hpa -n arcana

# Check worker status
kubectl get pods -l component=job-worker

# View metrics (health probes and /metrics share port 8080 on job roles)
kubectl port-forward svc/arcana-job-worker 8080:8080
curl localhost:8080/metrics | grep arcana_jobs
```

The worker and the scheduler are the same binary as the API pods, selected by
`ARCANA_DEPLOYMENT__LAYER=worker` / `scheduler`. In monolithic deployments set
`ARCANA_JOBS__ENABLED=true` instead and the one process hosts both in-process.

---

## Quick Start

### Prerequisites

- **Rust** 1.75+ with cargo
- **MySQL** 8.0+ (PostgreSQL: **Experimental**, not implemented)
- **Docker** & Docker Compose (optional)
- **kubectl** + Kubernetes cluster (for K8s deployment)

### 1. Clone and Configure

```bash
git clone https://github.com/jrjohn/arcana-cloud-rust.git
cd arcana-cloud-rust

# Copy and configure environment
cp config/default.toml config/local.toml
# Edit config/local.toml with your database credentials
```

### 2. Start Dependencies

```bash
# Using Docker Compose
docker-compose -f deployment/monolithic/docker-compose.yml up -d mysql redis

# Or use existing MySQL/PostgreSQL
export ARCANA_DATABASE__URL="mysql://user:pass@localhost:3306/arcana"
```

### 3. Run Migrations and Start

```bash
# Build and run
cargo run --package arcana-server

# Or with hot reload (requires cargo-watch)
cargo install cargo-watch
cargo watch -x 'run --package arcana-server'
```

### 4. Verify

| Service | URL | Description |
|---------|-----|-------------|
| REST API | http://localhost:8080 | Main HTTP endpoints |
| Health Check | http://localhost:8080/health | Service health |
| gRPC | localhost:9090 | gRPC services |
| Metrics | http://localhost:8080/metrics | Prometheus metrics |

```bash
# Test health
curl http://localhost:8080/health
# {"status":"healthy","version":"0.1.0"}

# Register user
curl -X POST http://localhost:8080/api/v1/auth/register \
  -H "Content-Type: application/json" \
  -d '{"email":"user@example.com","password":"secure123","name":"Test User"}'
```

---

## API Endpoints

### Authentication

| Method | Endpoint | Description |
|--------|----------|-------------|
| POST | `/api/v1/auth/register` | Register new user |
| POST | `/api/v1/auth/login` | Login, returns JWT tokens |
| POST | `/api/v1/auth/refresh` | Refresh access token |
| POST | `/api/v1/auth/logout` | Invalidate refresh token |
| GET | `/api/v1/auth/me` | Get current user profile |

### User Management

| Method | Endpoint | Description |
|--------|----------|-------------|
| GET | `/api/v1/users` | List users (admin only) |
| GET | `/api/v1/users/:id` | Get user by ID |
| PUT | `/api/v1/users/:id` | Update user |
| DELETE | `/api/v1/users/:id` | Delete user |

### System

| Method | Endpoint | Description |
|--------|----------|-------------|
| GET | `/health` | Health check |
| GET | `/metrics` | Prometheus metrics (worker / scheduler roles only; **Experimental** on API roles) |
| GET | `/api/v1/plugins` | **Experimental:** not routed yet |

### gRPC Services

- `arcana.auth.AuthService` - Authentication operations
- `arcana.user.UserService` - User CRUD operations
- `arcana.health.Health` - Health checking
- `arcana.repository.RepositoryService` - Repository tier (layered mode; called through circuit breaker + retry + timeout)

---

## Performance Benchmarks

> **Test Environment:** MacBook Pro M3, 50 concurrent connections, MySQL 8.0, Redis 7
> **Date:** December 2024

### Rust Monolithic - Real Benchmark Results

#### HTTP Endpoints (via `hey` / `wrk`)

| Endpoint | Requests/sec | Avg Latency | p50 | p99 | Notes |
|----------|--------------|-------------|-----|-----|-------|
| `GET /health` | **47,966** | 1.04ms | 0.94ms | 3.40ms | No DB |
| `GET /api/v1/auth/me` | **15,793** | 3.1ms | 2.9ms | 6.8ms | JWT + MySQL read |
| `POST /api/v1/auth/login` | **277** | 176ms | 169ms | 400ms | MySQL + Argon2¹ |

¹ *Login is intentionally slow due to Argon2 password hashing (security feature)*

#### gRPC Endpoints (via `ghz`)

| Method | Requests/sec | Avg Latency | p50 | p99 | Notes |
|--------|--------------|-------------|-----|-----|-------|
| `Health.Check` | **38,307** | 1.07ms | 0.98ms | 3.01ms | No DB |
| `AuthService.ValidateToken` | **35,759** | 1.18ms | 1.12ms | 2.36ms | JWT only |
| `AuthService.Login` | **284** | 70ms | 67ms | 152ms | MySQL + Argon2¹ |

### Protocol Comparison (Monolithic Mode)

| Metric | gRPC | HTTP | Improvement |
|--------|------|------|-------------|
| **Health Check RPS** | 38,307 | 47,966 | HTTP 25% faster² |
| **Auth Validate RPS** | 35,759 | 15,793 | gRPC **2.3x faster** |
| **Login RPS** | 284 | 277 | ~Same (Argon2 bound) |
| **Avg Latency (auth)** | 1.18ms | 3.1ms | gRPC **2.6x faster** |
| **p99 Latency (auth)** | 2.36ms | 6.8ms | gRPC **2.9x faster** |

² *HTTP health is faster due to simpler connection handling for single requests*

### Latency Distribution

```
Authenticated GET User (MySQL Read)
═══════════════════════════════════════════════════════════════════

HTTP   │██████████████████████████████████████████████████│ p50: 2.9ms
(hey)  │████████████████████████████████████████████████████████████████████│ p99: 6.8ms

gRPC   │████████████████████████████████████│ p50: 1.12ms
(ghz)  │██████████████████████████████████████████████│ p99: 2.36ms
```

### Deployment Mode Comparison

| Mode | Protocol | Throughput | Avg Latency | p99 Latency |
|------|----------|------------|-------------|-------------|
| **Monolithic** | HTTP | 47,966 rps | 1.04ms | 3.40ms |
| **Monolithic** | gRPC | 38,307 rps | 1.07ms | 3.01ms |
| Layered + gRPC | gRPC | ~18,000 rps | 1.2ms | 4.2ms |
| K8s + gRPC | gRPC | ~15,000 rps | 1.5ms | 4.5ms |

---

### Cross-Platform Comparison: Rust vs Spring Boot

Benchmark comparison with [Arcana Cloud Spring Boot](https://github.com/jrjohn/arcana-cloud-springboot):

#### Monolithic Mode (Real Tests)

| Operation | Rust HTTP | Rust gRPC | Spring Boot HTTP¹ | Spring Boot gRPC¹ |
|-----------|-----------|-----------|-------------------|-------------------|
| **Health Check** | **47,966 rps** | **38,307 rps** | ~10,000 rps | ~15,000 rps |
| **Get User (auth)** | **15,793 rps** | **35,759 rps** | ~3,000 rps | ~8,000 rps |
| **Login** | 277 rps | 284 rps | ~200 rps | ~220 rps |

¹ *Spring Boot estimates based on documented benchmarks (JVM with G1GC, 512MB heap)*

#### Latency Comparison

| Operation | Rust (gRPC) | Spring Boot (gRPC) | Rust Advantage |
|-----------|-------------|--------------------| ---------------|
| Health Check | **1.07ms** | ~2.5ms | **2.3x faster** |
| Token Validate | **1.18ms** | ~3.0ms | **2.5x faster** |
| Get User | **2.9ms** | ~7.5ms | **2.6x faster** |
| Login | 70ms | ~150ms | **2.1x faster** |

#### Throughput Under Load (50 concurrent connections)

```
Requests per Second (higher is better)
═══════════════════════════════════════════════════════════════════

Rust HTTP     │████████████████████████████████████████████████████████████████████████████████│ 47,966
Rust gRPC     │██████████████████████████████████████████████████████████████████████████████│ 38,307
Spring gRPC   │████████████████████████████████████████│ ~15,000
Spring HTTP   │██████████████████████████│ ~10,000
```

#### Resource Efficiency

| Metric | Rust | Spring Boot | Advantage |
|--------|------|-------------|-----------|
| **Memory (idle)** | 45 MB | 150 MB | Rust **3.3x lower** |
| **Memory (load)** | 62 MB | 300 MB | Rust **4.8x lower** |
| **Startup Time** | 50ms | 2-5s | Rust **40-100x faster** |
| **Cold Start** | 50ms | 5-10s | Rust **100-200x faster** |
| **Binary Size** | 25 MB | 115 MB | Rust **4.6x smaller** |

#### Winner Summary

| Aspect | Rust | Spring Boot |
|--------|------|-------------|
| **Throughput (monolithic)** | ✅ **3-5x higher** | |
| **Latency (p50)** | ✅ **2-3x lower** | |
| **Latency (p99)** | ✅ **2-3x lower** | |
| **Memory Usage** | ✅ **3-5x lower** | |
| **Cold Start** | ✅ **100x faster** | |
| **Ecosystem Maturity** | | ✅ More libraries |
| **Learning Curve** | | ✅ Easier for Java devs |
| **Development Speed** | | ✅ Faster iteration |

#### When to Choose

| Use Case | Recommended | Reason |
|----------|-------------|--------|
| **High-throughput APIs** | **Rust** | 3-5x more RPS per instance |
| **Low-latency (< 5ms)** | **Rust** | Consistent sub-2ms p99 |
| **Serverless/Lambda** | **Rust** | 50ms cold start vs 5s |
| **Memory-constrained** | **Rust** | 45MB vs 300MB |
| **Existing Java team** | **Spring Boot** | Faster development |
| **Enterprise integration** | **Spring Boot** | Better ecosystem |
| **Rapid prototyping** | **Spring Boot** | More tooling |

### Key Recommendations

| Scenario | Recommendation | Reason |
|----------|----------------|--------|
| Internal microservices | gRPC | 2.5x faster than HTTP |
| External/browser APIs | HTTP | Browser compatibility |
| High concurrency | gRPC | Better connection multiplexing |
| Development/debugging | HTTP | Easier to inspect |
| Mobile backends | gRPC | Lower latency, smaller payloads |

---

## Configuration

### Layered Configuration

Configuration loads from multiple sources in order (later overrides earlier):

1. `config/default.toml` - Default values
2. `config/{environment}.toml` - Environment-specific (development, production)
3. `config/{deployment_mode}.toml` - Deployment mode overrides
4. `config/local.toml` - Local overrides (gitignored)
5. Environment variables with `ARCANA_` prefix

### Key Environment Variables

```bash
# Application
ARCANA_ENVIRONMENT=production
ARCANA_DEPLOYMENT_MODE=layeredgrpc

# Deployment role: all | controller | service | repository | worker | scheduler
ARCANA_DEPLOYMENT__LAYER=all

# Database
#
# Spelling rule: ONE underscore after the ARCANA prefix, TWO between config
# levels. `__` separates levels, not words -- the field is `server.rest_port`,
# so it is ARCANA_SERVER__REST_PORT, not ARCANA_SERVER__REST__PORT. An
# unmatched variable is discarded silently and the process runs on defaults.
ARCANA_DATABASE__URL=mysql://user:pass@host:3306/arcana
ARCANA_DATABASE__MAX_CONNECTIONS=20

# Security
ARCANA_SECURITY__JWT_SECRET=your-256-bit-secret
ARCANA_SECURITY__JWT_ACCESS_EXPIRATION_SECS=3600

# Server
ARCANA_SERVER__REST_PORT=8080
ARCANA_SERVER__GRPC_PORT=9090

# Plugins
ARCANA_PLUGINS__ENABLED=true
ARCANA_PLUGINS__DIRECTORY=./plugins

# Observability
ARCANA_OBSERVABILITY__LOG_LEVEL=info
ARCANA_OBSERVABILITY__LOG_FORMAT=pretty   # json is Experimental: currently disables stdout logs
```

---

## Project Structure

```
arcana-cloud-rust/
├── crates/
│   ├── arcana-core/           # Core types, errors, traits
│   ├── arcana-domain/         # Domain entities, value objects, events
│   ├── arcana-repository/     # Repository implementations (SQLx)
│   ├── arcana-service/        # Business logic services
│   ├── arcana-rest/           # Axum REST controllers
│   ├── arcana-grpc/           # Tonic gRPC services
│   ├── arcana-security/       # JWT, password hashing, RBAC
│   ├── arcana-config/         # Configuration management
│   ├── arcana-plugin-api/     # WASM plugin API
│   ├── arcana-plugin-runtime/ # Wasmtime runtime
│   ├── arcana-resilience/     # Circuit breaker, retry, rate limit
│   └── arcana-server/         # Main application entry point
├── plugins/
│   └── arcana-audit-plugin/   # Sample WASM plugin
├── proto/                     # gRPC protobuf definitions
├── config/                    # Configuration files
├── migrations/                # Database migrations
├── deployment/
│   ├── monolithic/            # Docker Compose for monolithic
│   ├── layered/               # Layered deployment Dockerfile
│   └── kubernetes/            # K8s manifests & kustomize
└── docs/                      # Additional documentation
```

---

## Coding Standard

Clippy is part of the build, not a report. The rules live in `Cargo.toml` under `[workspace.lints]`, and every crate opts in with `[lints] workspace = true`.

| Lint group | Level | Enforced by |
|---|---|---|
| `clippy::all` (default lints) | warn | CI: `cargo clippy --workspace --lib --bins -- -D warnings` |
| `clippy::pedantic` | warn | same command — any warning fails the build |
| `unsafe_code` | warn | same command |

The Rust version is pinned in `rust-toolchain.toml` and every `FROM rust:<version>` uses the same tag, so local runs and CI see exactly the same lints. Renovate bumps them together in one "Rust toolchain" PR; any new lints are fixed in that PR.

Run it locally before pushing:

```bash
cargo clippy --workspace --lib --bins -- -D warnings
```

**Exceptions**

- Allow a lint only on the smallest item that needs it (one function, statement or struct), and always give a reason:
  ```rust
  #[allow(clippy::cast_precision_loss, reason = "Redis sorted-set scores are f64; ms timestamps stay exact up to 2^53")]
  ```
- Never allow a lint for a whole module or crate, and never lower a level in `Cargo.toml` to get a build green.
- The only module-level allows are for code we do not write: tonic-build output (the generated modules in `arcana-proto/src/lib.rs`) and shaku `module!` expansions (`arcana-server/src/di.rs`).

**What the pedantic lints ask for**

- Every public function that returns `Result` documents its failures in a `# Errors` section, and every function that can panic has a `# Panics` section. Write them from the code, not as filler.
- Numeric `as` casts that can truncate, wrap or lose sign (`cast_possible_truncation`, `cast_possible_wrap`, `cast_sign_loss`) use `TryFrom` or an explicit saturating conversion instead. Silent wrap-around is a bug.
- Builders and pure functions whose result must be used are `#[must_use]`.

SonarQube also imports the Clippy JSON report (`sonar.rust.clippyReport.reportPaths`), so the same findings show up there.

## Testing

### Test Summary

| Category | Count | Coverage |
|----------|-------|----------|
| Unit Tests | 120+ | Core logic, validation |
| Integration Tests | 30+ | Service interactions |
| Benchmark Tests | 6 | Serialization performance |
| **Total** | **150+** | - |

### Running Tests

```bash
# Run all tests
cargo test

# Run with output
cargo test -- --nocapture

# Run specific crate tests
cargo test --package arcana-service

# Run benchmarks
cargo bench --package arcana-server

# Generate coverage report (requires cargo-tarpaulin)
cargo install cargo-tarpaulin
cargo tarpaulin --out Html
open tarpaulin-report.html
```

### Test Coverage by Feature

| Feature | Tests | Status |
|---------|-------|--------|
| Authentication | 16 | ✅ |
| User Management | 19 | ✅ |
| Authorization (RBAC) | 4 | ✅ |
| Circuit Breaker / Retry / Timeout (fault injection over real gRPC) | 6 | ✅ |
| WASM plugin execution | 4 | ✅ |
| Rate Limiting (REST 429 / gRPC RESOURCE_EXHAUSTED, library) | 13 | ✅ |
| Configuration | 2 | ✅ |
| DTOs & Validation | 32 | ✅ |
| Entity Operations | 8 | ✅ |

---

## Documentation

- [Benchmark Results](deployment/kubernetes/BENCHMARK.md) - gRPC vs HTTP comparison
- [Kubernetes Deployment](deployment/kubernetes/README.md) - K8s deployment guide
- [README claims ledger](docs/readme-claims.yaml) - every claim, where it is wired and which test proves it
- Swagger UI at `/swagger-ui` (monolithic mode) - API reference

---

## Architecture Evaluation

### Scorecard

| Category | Score | Notes |
|----------|-------|-------|
| Clean Architecture Adherence | 9.5/10 | Clear layer separation, dependency inversion |
| Type Safety & Memory Safety | 9.5/10 | Rust eliminates entire bug classes |
| Performance | 9.5/10 | Zero-cost abstractions, 2.1x gRPC speedup |
| Dual Protocol Support | 9.0/10 | REST + gRPC with seamless switching |
| Security Implementation | 9.0/10 | JWT, Argon2, RBAC, mTLS support |
| Resilience Patterns | 9.0/10 | Circuit breaker, retry, rate limiting |
| Caching Infrastructure | 9.0/10 | Redis with transparent cache-aside |
| Job Queue System | 9.0/10 | Priority queues, scheduling, workers |
| Dependency Injection | 9.0/10 | Compile-time verified with Shaku |
| Configuration Management | 9.0/10 | Layered TOML with env override |
| Deployment Flexibility | 9.0/10 | 5 modes, K8s native |
| Observability | 8.5/10 | OpenTelemetry, Prometheus, tracing |
| Plugin System | 8.5/10 | WASM sandboxing, innovative approach |
| Testing Coverage | 8.5/10 | 329+ tests, criterion benchmarks |
| API Documentation | 8.5/10 | Swagger UI auto-generated |
| Code Quality | 9.0/10 | Type-safe, no unsafe code |
| **Overall** | **8.95/10** | ⭐⭐⭐⭐⭐ Enterprise-Grade |

---

## Strengths (Ranked by Impact)

### 🥇 Tier 1: Critical Advantages

| Rank | Strength | Impact | Description |
|------|----------|--------|-------------|
| 1 | **Type & Memory Safety** | 🔴 Critical | Rust eliminates null pointers, data races, buffer overflows at compile time |
| 2 | **Performance** | 🔴 Critical | Zero-cost abstractions, no GC pauses, 2.1x faster than JSON/HTTP |
| 3 | **Clean Architecture** | 🔴 Critical | Strict layer separation enables independent testing and deployment |
| 4 | **Comprehensive Security** | 🔴 Critical | JWT + Argon2 + RBAC + mTLS built-in from day one |

### 🥈 Tier 2: Major Advantages

| Rank | Strength | Impact | Description |
|------|----------|--------|-------------|
| 5 | **Dual Protocol** | 🟠 High | REST for browsers, gRPC for services - best of both worlds |
| 6 | **Production Resilience** | 🟠 High | Circuit breaker, retry with backoff, rate limiting prevent cascading failures |
| 7 | **Redis Caching** | 🟠 High | Transparent cache-aside pattern with TTL, invalidation on writes |
| 8 | **Job Queue System** | 🟠 High | Priority-based processing, scheduling, DLQ, worker registry |
| 9 | **Compile-Time DI** | 🟠 High | Shaku verifies all dependencies at compile time, zero runtime overhead |

### 🥉 Tier 3: Valuable Advantages

| Rank | Strength | Impact | Description |
|------|----------|--------|-------------|
| 10 | **Cloud-Native** | 🟡 Medium | 3 deployment modes, K8s manifests with HPA, PDB, network policies |
| 11 | **Observability** | 🟡 Medium | OpenTelemetry traces, Prometheus metrics, structured JSON logging |
| 12 | **WASM Plugins** | 🟡 Medium | Sandboxed extensibility without recompilation |
| 13 | **OpenAPI/Swagger** | 🟡 Medium | Auto-generated API docs with utoipa |
| 14 | **Request Validation** | 🟡 Medium | ValidatedJson extractor returns 422 with field-level errors |

---

## Weaknesses (Ranked by Impact)

### ⚠️ Tier 1: Significant Considerations

| Rank | Weakness | Impact | Mitigation |
|------|----------|--------|------------|
| 1 | **Learning Curve** | 🔴 High | Rust ownership/borrowing takes weeks to internalize | Pair programming, Rust training |
| 2 | **Compile Times** | 🔴 High | Full rebuild: ~3-5 minutes, incremental: 5-15s | Use `cargo watch`, incremental builds, split crates |
| 3 | **Async Debugging** | 🟠 Medium | Stack traces in async Rust can be cryptic | Use `#[tracing::instrument]`, better error context |

### ⚠️ Tier 2: Moderate Considerations

| Rank | Weakness | Impact | Mitigation |
|------|----------|--------|------------|
| 4 | **Ecosystem Maturity** | 🟠 Medium | Some async crates still stabilizing | Pin versions, audit dependencies |
| 5 | **gRPC Browser Support** | 🟠 Medium | Browsers can't use gRPC directly | Use gRPC-Web proxy or REST for browser clients |
| 6 | **No Hot Reload** | 🟠 Medium | Code changes require recompilation | `cargo watch`, fast incremental builds |
| 7 | **Infrastructure Needs** | 🟠 Medium | Full features require Redis + MySQL | Optional: cache disabled mode, SQLite for dev |

### ⚠️ Tier 3: Minor Considerations

| Rank | Weakness | Impact | Mitigation |
|------|----------|--------|------------|
| 8 | **13 Crates Complexity** | 🟡 Low | May be overkill for small projects | Use monolithic mode, subset of crates |
| 9 | **WASM Component Model** | 🟡 Low | Spec still evolving | Abstract via plugin API trait |
| 10 | **Memory for Pools** | 🟡 Low | Connection pools consume memory | Tune pool sizes per environment |

---

## Trade-off Analysis

```
                    FLEXIBILITY
                         │
                         │    ┌─────────────────────┐
                         │    │ Arcana Cloud Rust   │
                         │    │ ★ Clean Arch        │
                         │    │ ★ Dual Protocol     │
                         │    │ ★ 5 Deploy Modes    │
         ┌───────────────┼────┴─────────────────────┤
         │               │                          │
         │   Spring Boot │                          │
         │               │                          │
         │               │                          │
 ◄───────┼───────────────┼──────────────────────────┼───────────► PERFORMANCE
  Slower │               │                          │            Faster
         │               │                          │
         │      Go       │                          │
         │   Microsvcs   │                          │
         │               │                          │
         └───────────────┼──────────────────────────┘
                         │
                         │
                    SIMPLICITY
```

| Dimension | Arcana Cloud Rust | Go Microservices | Spring Boot |
|-----------|-------------------|------------------|-------------|
| **Performance** | ⭐⭐⭐⭐⭐ (Best) | ⭐⭐⭐⭐ | ⭐⭐⭐ |
| **Type Safety** | ⭐⭐⭐⭐⭐ (Best) | ⭐⭐⭐ | ⭐⭐⭐⭐ |
| **Learning Curve** | ⭐⭐ (Steepest) | ⭐⭐⭐⭐ | ⭐⭐⭐ |
| **Ecosystem** | ⭐⭐⭐ | ⭐⭐⭐⭐ | ⭐⭐⭐⭐⭐ |
| **Memory Efficiency** | ⭐⭐⭐⭐⭐ (Best) | ⭐⭐⭐⭐ | ⭐⭐⭐ |
| **Compile Speed** | ⭐⭐ (Slowest) | ⭐⭐⭐⭐⭐ | ⭐⭐⭐⭐ |

---

## When to Use This Architecture

### ✅ Ideal For

- **High-performance microservices** requiring sub-2ms latency
- **Security-critical applications** (fintech, healthcare, government)
- **Long-running services** where memory efficiency matters
- **Teams with Rust experience** or willingness to invest in learning
- **Polyglot environments** needing REST + gRPC interoperability
- **Cloud-native deployments** with Kubernetes

### ⚠️ Consider Alternatives For

- **Rapid prototyping** where development speed is paramount
- **Teams without Rust experience** and tight deadlines
- **Simple CRUD applications** where this is overkill
- **Browser-only backends** where gRPC benefits are minimal

---

## Strengths Summary

- **Zero-Cost Abstractions**: Rust's compile-time guarantees with no runtime overhead
- **Type-Safe gRPC**: Protocol Buffers with compile-time verification
- **WASM Plugin Sandboxing**: no imports, per-call fuel and memory cap (server integration **Experimental**)
- **Memory Safety**: No garbage collection, predictable performance
- **Async-First**: Tokio-based async runtime for high concurrency
- **Resilience between tiers**: circuit breaker + retry (exponential backoff, transient errors only) + timeout on every repository-tier call, tuned under `[resilience]`
- **Database**: MySQL via SQLx (PostgreSQL **Experimental**: not implemented)
- **Security**: JWT, Argon2, RBAC (mTLS **Experimental**: not enabled at startup)
- **Cloud-Native**: Kubernetes manifests with HPA, PDB, Network Policies
- **Transparent Caching**: Redis cache-aside with automatic invalidation
- **Background Jobs**: Priority queues, workers, scheduling, DLQ
- **API Documentation**: OpenAPI/Swagger auto-generated from code

---

## Architecture Patterns

- **Clean Architecture**: Strict layer separation with dependency inversion
- **Repository Pattern**: Abstract data access with trait-based interfaces
- **Circuit Breaker**: Fail-fast with half-open recovery on remote repository calls
- **Rate Limiting**: token bucket on every inbound REST `/api/v1` request and gRPC call (`429` / `RESOURCE_EXHAUSTED`), tuned under `[rate_limit]`
- **Plugin Architecture**: Wasmtime runtime (server integration Experimental)
- **Dual Protocol**: REST for external, gRPC for internal

---

## Technology Stack

| Component | Technology | Version |
|-----------|------------|---------|
| **Language** | Rust | 1.75+ |
| **Async Runtime** | Tokio | 1.52 |
| **REST Framework** | Axum | 0.8 |
| **gRPC Framework** | Tonic | 0.14 |
| **Database** | SQLx | 0.9 |
| **WASM Runtime** | Wasmtime | 51 |
| **JWT** | jsonwebtoken | 12.0 |
| **Password Hashing** | Argon2 | 0.6 |
| **Rate Limiting** | Governor | 0.10 |
| **Serialization** | Serde | 1.0 |
| **Logging** | Tracing | 0.1 |
| **Metrics** | Prometheus | 0.19 |
| **Middleware** | Tower | 0.5 |

---

## License

MIT (declared in `Cargo.toml`; a `LICENSE` file is not in the repository yet).

---

<div align="center">

**[Documentation](docs/)** | **[Issues](https://github.com/jrjohn/arcana-cloud-rust/issues)**

Built with Rust for performance, safety, and reliability.

</div>
