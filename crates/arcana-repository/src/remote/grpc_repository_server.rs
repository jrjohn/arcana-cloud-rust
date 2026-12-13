//! gRPC server for the repository tier (exposes [`UserRepository`] to remote
//! service tiers).

use super::RepositoryGrpcService;
use crate::UserRepository;
use arcana_config::{SecurityConfig, ServerConfig};
use arcana_core::ArcanaResult;
use arcana_proto::health::health_server::{Health, HealthServer};
use arcana_proto::repository::repository_service_server::RepositoryServiceServer;
use arcana_proto::internal_auth::InternalAuth;
use arcana_proto::TlsConfigBuilder;
use std::net::SocketAddr;
use std::sync::Arc;
use tonic::transport::{Server, ServerTlsConfig};
use tracing::info;

/// gRPC server for repository layer (exposes `UserRepository`).
pub struct RepositoryGrpcServer {
    addr: SocketAddr,
    user_repository: Arc<dyn UserRepository>,
    tls_config: Option<ServerTlsConfig>,
    internal_auth: InternalAuth,
}

impl RepositoryGrpcServer {
    /// Creates a new repository gRPC server. Every repository call must carry
    /// `internal_auth`'s secret.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Configuration` if `config.grpc_addr()` is not a valid socket address.
    pub fn new(
        config: &ServerConfig,
        user_repository: Arc<dyn UserRepository>,
        internal_auth: InternalAuth,
    ) -> ArcanaResult<Self> {
        let addr = config.grpc_addr().parse().map_err(|e| {
            arcana_core::ArcanaError::Configuration(format!("Invalid gRPC address: {e}"))
        })?;

        Ok(Self {
            addr,
            user_repository,
            tls_config: None,
            internal_auth,
        })
    }

    /// Creates a new repository gRPC server with TLS configuration.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Configuration` if `config.grpc_addr()` is not a valid socket address,
    /// if TLS is enabled but the certificate or key path is missing, or if the certificate,
    /// key or CA file cannot be read.
    pub fn with_tls(
        config: &ServerConfig,
        security_config: &SecurityConfig,
        user_repository: Arc<dyn UserRepository>,
        internal_auth: InternalAuth,
    ) -> ArcanaResult<Self> {
        let addr = config.grpc_addr().parse().map_err(|e| {
            arcana_core::ArcanaError::Configuration(format!("Invalid gRPC address: {e}"))
        })?;

        let tls_config = TlsConfigBuilder::from_security_config(security_config)?
            .map(|builder| builder.build_server_config())
            .transpose()?;

        Ok(Self {
            addr,
            user_repository,
            tls_config,
            internal_auth,
        })
    }

    /// Starts the repository gRPC server, hosting `health` next to the
    /// repository service.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Configuration` if the TLS configuration cannot be applied, and
    /// `ArcanaError::Internal` if the server fails to bind or terminates with a transport error.
    pub async fn serve<H: Health>(self, health: H) -> ArcanaResult<()> {
        let tls_status = if self.tls_config.is_some() { "with TLS" } else { "without TLS" };
        info!("Starting Repository gRPC server on {} {}", self.addr, tls_status);

        let repository_service = RepositoryGrpcService::new(self.user_repository);

        let mut builder = Server::builder();

        // Apply TLS if configured
        if let Some(tls_config) = self.tls_config {
            builder = builder.tls_config(tls_config).map_err(|e| {
                arcana_core::ArcanaError::Configuration(format!("Failed to configure TLS: {e}"))
            })?;
        }

        builder
            .add_service(HealthServer::new(health))
            // Health stays open for probes; the repository service is
            // inter-layer only and requires the shared secret.
            .add_service(RepositoryServiceServer::with_interceptor(
                repository_service,
                self.internal_auth.server_interceptor(),
            ))
            .serve(self.addr)
            .await
            .map_err(|e| arcana_core::ArcanaError::Internal(format!("gRPC server error: {e}")))?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! Regression: the repository tier must refuse inter-layer calls that do
    //! not carry the shared secret, and serve the ones that do.

    use super::*;
    use arcana_core::{ArcanaResult, Page, PageRequest, User, UserId, UserRole};
    use arcana_proto::internal_auth::INTERNAL_AUTH_HEADER;
    use arcana_proto::repository::repository_service_client::RepositoryServiceClient;
    use arcana_proto::repository::DeleteUserDataRequest;
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;
    use tonic::transport::Channel;

    const SECRET: &str = "repository-tier-test-secret-0123456789"; // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)] until=2027-06-01

    #[derive(Default)]
    struct CountingRepo {
        deletes: AtomicU32,
    }

    #[async_trait]
    impl UserRepository for CountingRepo {
        async fn find_by_id(&self, _: UserId) -> ArcanaResult<Option<User>> { Ok(None) }
        async fn find_by_username(&self, _: &str) -> ArcanaResult<Option<User>> { Ok(None) }
        async fn find_by_email(&self, _: &str) -> ArcanaResult<Option<User>> { Ok(None) }
        async fn find_by_username_or_email(&self, _: &str) -> ArcanaResult<Option<User>> { Ok(None) }
        async fn exists_by_username(&self, _: &str) -> ArcanaResult<bool> { Ok(false) }
        async fn exists_by_email(&self, _: &str) -> ArcanaResult<bool> { Ok(false) }
        async fn find_all(&self, p: PageRequest) -> ArcanaResult<Page<User>> { Ok(Page::new(vec![], p.page, p.size, 0)) }
        async fn find_by_role(&self, _: UserRole, p: PageRequest) -> ArcanaResult<Page<User>> { Ok(Page::new(vec![], p.page, p.size, 0)) }
        async fn save(&self, u: &User) -> ArcanaResult<User> { Ok(u.clone()) }
        async fn update(&self, u: &User) -> ArcanaResult<User> { Ok(u.clone()) }
        async fn delete(&self, _: UserId) -> ArcanaResult<bool> {
            self.deletes.fetch_add(1, Ordering::SeqCst);
            Ok(true)
        }
        async fn count(&self) -> ArcanaResult<u64> { Ok(0) }
        async fn count_by_role(&self, _: UserRole) -> ArcanaResult<u64> { Ok(0) }
    }

    struct NoopHealth;

    #[tonic::async_trait]
    impl Health for NoopHealth {
        async fn check(
            &self,
            _: tonic::Request<arcana_proto::health::HealthCheckRequest>,
        ) -> Result<tonic::Response<arcana_proto::health::HealthCheckResponse>, tonic::Status> {
            Ok(tonic::Response::new(arcana_proto::health::HealthCheckResponse::default()))
        }

        type WatchStream = tonic::codegen::BoxStream<arcana_proto::health::HealthCheckResponse>;

        async fn watch(
            &self,
            _: tonic::Request<arcana_proto::health::HealthCheckRequest>,
        ) -> Result<tonic::Response<Self::WatchStream>, tonic::Status> {
            Err(tonic::Status::unimplemented("watch"))
        }
    }

    async fn start(repo: Arc<CountingRepo>) -> Channel {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let config = ServerConfig { grpc_host: "127.0.0.1".into(), grpc_port: port, ..ServerConfig::default() };
        let server =
            RepositoryGrpcServer::new(&config, repo, InternalAuth::new(SECRET).unwrap()).unwrap();
        tokio::spawn(server.serve(NoopHealth));
        let endpoint = tonic::transport::Endpoint::from_shared(format!("http://127.0.0.1:{port}")).unwrap();
        for _ in 0..50 {
            if let Ok(ch) = endpoint.connect().await {
                return ch;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("repository test server did not start");
    }

    fn delete_request(secret: Option<&str>) -> tonic::Request<DeleteUserDataRequest> {
        let mut req = tonic::Request::new(DeleteUserDataRequest { user_id: UserId::new().to_string() });
        if let Some(s) = secret {
            req.metadata_mut().insert(INTERNAL_AUTH_HEADER, s.parse().unwrap());
        }
        req
    }

    #[tokio::test]
    async fn inter_layer_calls_require_shared_secret() {
        let repo = Arc::new(CountingRepo::default());
        let mut client = RepositoryServiceClient::new(start(repo.clone()).await);

        let missing = client.delete_user(delete_request(None)).await.unwrap_err();
        assert_eq!(missing.code(), tonic::Code::Unauthenticated);

        let wrong = client
            .delete_user(delete_request(Some("not-the-secret-not-the-secret-0000")))
            .await
            .unwrap_err();
        assert_eq!(wrong.code(), tonic::Code::Unauthenticated);
        assert_eq!(repo.deletes.load(Ordering::SeqCst), 0, "rejected calls must not reach the repository");

        client.delete_user(delete_request(Some(SECRET))).await.unwrap();
        assert_eq!(repo.deletes.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn authenticated_client_attaches_secret() {
        let repo = Arc::new(CountingRepo::default());
        let channel = start(repo.clone()).await;
        let remote = crate::remote::RemoteUserRepository::from_channel(
            channel,
            &InternalAuth::new(SECRET).unwrap(),
        );
        assert!(remote.delete(UserId::new()).await.unwrap());
        assert_eq!(repo.deletes.load(Ordering::SeqCst), 1);
    }
}
