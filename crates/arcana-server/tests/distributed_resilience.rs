//! The service tier built by DI (`build_distributed_service_module`) talks to
//! the repository tier through the resilience policy from `[resilience]`
//! config: with `failure_threshold = 1` the second call against a failing
//! repository tier must fail fast with `CircuitBreakerOpen` and never reach it.

use arcana_config::{RedisConfig, ResilienceConfig, SecurityConfig};
use arcana_core::{ArcanaError, ArcanaResult, HasComponent, Page, PageRequest, User, UserId, UserRole};
use arcana_proto::repository::repository_service_server::RepositoryServiceServer;
use arcana_repository::remote::RepositoryGrpcService;
use arcana_repository::UserRepository;
use arcana_server::di::build_distributed_service_module;
use async_trait::async_trait;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tonic::transport::Server;

#[derive(Default)]
struct DownRepo {
    hits: AtomicU32,
}

impl DownRepo {
    fn fail<T>(&self) -> ArcanaResult<T> {
        self.hits.fetch_add(1, Ordering::SeqCst);
        Err(ArcanaError::Database("injected: database down".into()))
    }
}

#[async_trait]
impl UserRepository for DownRepo {
    async fn find_by_id(&self, _: UserId) -> ArcanaResult<Option<User>> { self.fail() }
    async fn find_by_username(&self, _: &str) -> ArcanaResult<Option<User>> { self.fail() }
    async fn find_by_email(&self, _: &str) -> ArcanaResult<Option<User>> { self.fail() }
    async fn find_by_username_or_email(&self, _: &str) -> ArcanaResult<Option<User>> { self.fail() }
    async fn exists_by_username(&self, _: &str) -> ArcanaResult<bool> { self.fail() }
    async fn exists_by_email(&self, _: &str) -> ArcanaResult<bool> { self.fail() }
    async fn find_all(&self, _: PageRequest) -> ArcanaResult<Page<User>> { self.fail() }
    async fn find_by_role(&self, _: UserRole, _: PageRequest) -> ArcanaResult<Page<User>> { self.fail() }
    async fn save(&self, _: &User) -> ArcanaResult<User> { self.fail() }
    async fn update(&self, _: &User) -> ArcanaResult<User> { self.fail() }
    async fn delete(&self, _: UserId) -> ArcanaResult<bool> { self.fail() }
    async fn count(&self) -> ArcanaResult<u64> { self.fail() }
    async fn count_by_role(&self, _: UserRole) -> ArcanaResult<u64> { self.fail() }
}

#[tokio::test]
async fn di_built_service_tier_opens_circuit_on_failing_repository_tier() {
    // Without it the module refuses to be built. The only test in this process sets it.
    std::env::set_var("GRPC_SHARED_SECRET", "test-secret-that-is-at-least-32-characters");
    let repo = Arc::new(DownRepo::default());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    tokio::spawn(
        Server::builder()
            .add_service(RepositoryServiceServer::new(RepositoryGrpcService::new(repo.clone())))
            .serve(addr),
    );
    for _ in 0..100 {
        if tokio::net::TcpStream::connect(addr).await.is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    let resilience = ResilienceConfig {
        max_attempts: 2,
        initial_backoff_ms: 1,
        failure_threshold: 1,
        open_duration_ms: 60_000,
        ..ResilienceConfig::default()
    };
    let security = SecurityConfig {
        jwt_secret: "test-secret-that-is-at-least-32-characters".into(),
        password_hash_cost: 4,
        ..SecurityConfig::default()
    };
    let redis = RedisConfig { enabled: false, ..RedisConfig::default() };

    let module = build_distributed_service_module(&format!("http://{addr}"), &redis, security, &resilience)
        .await
        .unwrap();
    let users: Arc<dyn UserRepository> = module.resolve();

    let first = users.count().await;
    assert!(matches!(first, Err(ArcanaError::ExternalService { .. })), "{first:?}");
    assert_eq!(repo.hits.load(Ordering::SeqCst), 2, "configured max_attempts = 2 -> one retry");

    let second = users.count().await;
    assert!(matches!(second, Err(ArcanaError::CircuitBreakerOpen(_))), "{second:?}");
    assert_eq!(repo.hits.load(Ordering::SeqCst), 2, "open circuit must not reach the repository tier");
}
