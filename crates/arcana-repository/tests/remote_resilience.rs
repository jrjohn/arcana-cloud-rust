//! Fault injection against the real gRPC hop between the service tier and the
//! repository tier.
//!
//! A real tonic server (`RepositoryGrpcService`) is started on a local port in
//! front of a scripted fake `UserRepository`; the production client
//! `RemoteUserRepository` talks to it over the network. The fake decides per
//! call whether to fail (database down), hang, or answer.

use arcana_core::{ArcanaError, ArcanaResult, Page, PageRequest, User, UserId, UserRole};
use arcana_proto::repository::repository_service_server::RepositoryServiceServer;
use arcana_repository::remote::{RemoteUserRepository, RepositoryGrpcService};
use arcana_repository::UserRepository;
use arcana_resilience::{
    CircuitBreakerConfig, CircuitState, ResilienceExecutor, ResilienceSettings, RetryPolicy,
};
use async_trait::async_trait;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tonic::transport::{Endpoint, Server};

const OK: u8 = 0;
const FAIL: u8 = 1;
const HANG: u8 = 2;
const INVALID: u8 = 3;

/// Fake repository tier. `fail_next` failures are served first, then `mode`.
#[derive(Default)]
struct ScriptedRepo {
    hits: AtomicU32,
    fail_next: AtomicU32,
    mode: AtomicU8,
}

impl ScriptedRepo {
    async fn step(&self) -> ArcanaResult<()> {
        self.hits.fetch_add(1, Ordering::SeqCst);
        if self
            .fail_next
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
            .is_ok()
        {
            return Err(ArcanaError::Database("injected: connection reset".into()));
        }
        match self.mode.load(Ordering::SeqCst) {
            FAIL => Err(ArcanaError::Database("injected: database down".into())),
            HANG => {
                tokio::time::sleep(Duration::from_secs(10)).await;
                Ok(())
            }
            INVALID => Err(ArcanaError::Validation("injected: bad input".into())),
            _ => Ok(()),
        }
    }
    fn hits(&self) -> u32 {
        self.hits.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl UserRepository for ScriptedRepo {
    async fn find_by_id(&self, _: UserId) -> ArcanaResult<Option<User>> {
        self.step().await.map(|()| None)
    }
    async fn find_by_username(&self, _: &str) -> ArcanaResult<Option<User>> {
        self.step().await.map(|()| None)
    }
    async fn find_by_email(&self, _: &str) -> ArcanaResult<Option<User>> {
        self.step().await.map(|()| None)
    }
    async fn find_by_username_or_email(&self, _: &str) -> ArcanaResult<Option<User>> {
        self.step().await.map(|()| None)
    }
    async fn exists_by_username(&self, _: &str) -> ArcanaResult<bool> {
        self.step().await.map(|()| false)
    }
    async fn exists_by_email(&self, _: &str) -> ArcanaResult<bool> {
        self.step().await.map(|()| false)
    }
    async fn find_all(&self, p: PageRequest) -> ArcanaResult<Page<User>> {
        self.step().await.map(|()| Page::new(vec![], p.page, p.size, 0))
    }
    async fn find_by_role(&self, _: UserRole, p: PageRequest) -> ArcanaResult<Page<User>> {
        self.step().await.map(|()| Page::new(vec![], p.page, p.size, 0))
    }
    async fn save(&self, u: &User) -> ArcanaResult<User> {
        self.step().await.map(|()| u.clone())
    }
    async fn update(&self, u: &User) -> ArcanaResult<User> {
        self.step().await.map(|()| u.clone())
    }
    async fn delete(&self, _: UserId) -> ArcanaResult<bool> {
        self.step().await.map(|()| true)
    }
    async fn count(&self) -> ArcanaResult<u64> {
        self.step().await.map(|()| 7)
    }
    async fn count_by_role(&self, _: UserRole) -> ArcanaResult<u64> {
        self.step().await.map(|()| 7)
    }
}

/// Starts the real repository gRPC service on a free local port.
async fn start_repository_tier(repo: Arc<ScriptedRepo>) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    tokio::spawn(
        Server::builder()
            .add_service(RepositoryServiceServer::new(RepositoryGrpcService::new(repo)))
            .serve(addr),
    );
    // Wait until the port accepts connections.
    for _ in 0..100 {
        if tokio::net::TcpStream::connect(addr).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    format!("http://{addr}")
}

fn settings(max_attempts: u32, failure_threshold: u64, open_ms: u64, timeout_ms: u64) -> ResilienceSettings {
    ResilienceSettings {
        attempt_timeout: Duration::from_millis(timeout_ms),
        retry: RetryPolicy {
            max_attempts,
            initial_delay: Duration::from_millis(5),
            max_delay: Duration::from_millis(20),
            multiplier: 2.0,
            jitter: false,
        },
        circuit_breaker: CircuitBreakerConfig {
            failure_threshold,
            success_threshold: 1,
            timeout: Duration::from_millis(open_ms),
            half_open_requests: 1,
        },
    }
}

fn client(url: &str, s: ResilienceSettings) -> RemoteUserRepository {
    let channel = Endpoint::from_shared(url.to_string()).unwrap().connect_lazy();
    let auth = arcana_proto::internal_auth::InternalAuth::new("resilience-test-secret-0123456789abcdef").unwrap();
    RemoteUserRepository::from_channel(channel, &auth).with_resilience(ResilienceExecutor::new("repository", s))
}

#[tokio::test]
async fn transient_failures_are_retried_until_success() {
    let repo = Arc::new(ScriptedRepo::default());
    repo.fail_next.store(2, Ordering::SeqCst);
    let url = start_repository_tier(repo.clone()).await;
    let remote = client(&url, settings(3, 5, 1_000, 1_000));

    let count = remote.count().await;

    assert_eq!(count.unwrap(), 7, "third attempt should succeed");
    assert_eq!(repo.hits(), 3, "two failed attempts + one success");
    assert_eq!(remote.resilience().circuit_state(), CircuitState::Closed);
}

#[tokio::test]
async fn consecutive_failures_open_the_circuit_then_half_open_recovers() {
    let repo = Arc::new(ScriptedRepo::default());
    repo.mode.store(FAIL, Ordering::SeqCst);
    let url = start_repository_tier(repo.clone()).await;
    let remote = client(&url, settings(2, 2, 300, 1_000));

    // Two logical calls, each retried once, all failing -> breaker opens.
    for _ in 0..2 {
        let r = remote.find_by_id(UserId::new()).await;
        assert!(matches!(r, Err(ArcanaError::ExternalService { .. })), "{r:?}");
    }
    assert_eq!(repo.hits(), 4);
    assert_eq!(remote.resilience().circuit_state(), CircuitState::Open);

    // While open: fail fast, and the repository tier is not contacted at all.
    let started = Instant::now();
    let r = remote.find_by_id(UserId::new()).await;
    assert!(matches!(r, Err(ArcanaError::CircuitBreakerOpen(_))), "{r:?}");
    assert!(started.elapsed() < Duration::from_millis(50), "took {:?}", started.elapsed());
    assert_eq!(repo.hits(), 4, "open circuit must not reach the remote");

    // Remote recovers; after the open window a half-open probe closes the circuit.
    repo.mode.store(OK, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(350)).await;
    assert_eq!(remote.count().await.unwrap(), 7);
    assert_eq!(remote.resilience().circuit_state(), CircuitState::Closed);
}

#[tokio::test]
async fn hung_remote_is_aborted_by_timeout() {
    let repo = Arc::new(ScriptedRepo::default());
    repo.mode.store(HANG, Ordering::SeqCst);
    let url = start_repository_tier(repo.clone()).await;
    let remote = client(&url, settings(1, 5, 1_000, 100));

    let started = Instant::now();
    let r = remote.count().await;

    assert!(matches!(r, Err(ArcanaError::Timeout(_))), "{r:?}");
    assert!(started.elapsed() < Duration::from_secs(1), "took {:?}", started.elapsed());
}

#[tokio::test]
async fn definitive_errors_are_not_retried_and_do_not_trip_the_circuit() {
    let repo = Arc::new(ScriptedRepo::default());
    repo.mode.store(INVALID, Ordering::SeqCst);
    let url = start_repository_tier(repo.clone()).await;
    let remote = client(&url, settings(3, 1, 1_000, 1_000));

    for _ in 0..3 {
        let r = remote.count().await;
        assert!(matches!(r, Err(ArcanaError::Validation(_))), "{r:?}");
    }
    assert_eq!(repo.hits(), 3, "one attempt per call, no retries");
    assert_eq!(remote.resilience().circuit_state(), CircuitState::Closed);
}

#[tokio::test]
async fn unreachable_repository_tier_trips_the_circuit() {
    // Nothing listens on this port: connection refused = UNAVAILABLE.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let remote = client(&url, settings(2, 1, 60_000, 500));

    let first = remote.count().await;
    assert!(matches!(first, Err(ArcanaError::ExternalService { .. })), "{first:?}");
    let second = remote.count().await;
    assert!(matches!(second, Err(ArcanaError::CircuitBreakerOpen(_))), "{second:?}");
}
