//! gRPC server setup.

use crate::di::{health_server, job_queue_server, worker_server};
use arcana_proto::{auth, user};
use crate::services::{AuthGrpcService, UserGrpcService};
use arcana_proto::internal_auth::InternalAuth;
use arcana_proto::tls::TlsConfigBuilder;
use crate::interceptors::{require_jwt_interceptor, RateLimitLayer};
use arcana_security::TokenProvider;
use arcana_config::{RateLimitConfig, SecurityConfig, ServerConfig};
use arcana_resilience::RateLimiter;
use arcana_core::ArcanaResult;
use arcana_service::{AuthService, UserService};
use std::net::SocketAddr;
use std::sync::Arc;
use tonic::service::interceptor::InterceptedService;
use tonic::transport::{Server, ServerTlsConfig};
use tokio_stream::wrappers::TcpListenerStream;
use tracing::info;

/// Credentials the gRPC server checks on incoming calls.
///
/// * `internal` — the inter-layer shared secret. Required by the services
///   that only other tiers call (`UserService`, `AuthService`,
///   `WorkerService`); in a layered deployment the controller reaches the
///   service tier through them.
/// * `token_provider` — validates end-user JWTs. Required by the externally
///   facing `JobQueueService`.
///
/// The health service stays unauthenticated for liveness/readiness probes.
#[derive(Clone)]
pub struct GrpcAuth {
    /// Inter-layer shared secret.
    pub internal: InternalAuth,
    /// End-user JWT validator.
    pub token_provider: Arc<TokenProvider>,
}

/// gRPC server builder for service layer (exposes `UserService` and `AuthService`).
pub struct GrpcServer {
    addr: SocketAddr,
    user_service: Arc<dyn UserService>,
    auth_service: Arc<dyn AuthService>,
    tls_config: Option<ServerTlsConfig>,
    auth: GrpcAuth,
    rate_limiter: Option<RateLimiter>,
}

impl GrpcServer {
    /// Creates a new gRPC server.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Configuration` if `config.grpc_addr()` is not a valid socket address.
    pub fn new(
        config: &ServerConfig,
        user_service: Arc<dyn UserService>,
        auth_service: Arc<dyn AuthService>,
        auth: GrpcAuth,
    ) -> ArcanaResult<Self> {
        let addr = config.grpc_addr().parse().map_err(|e| {
            arcana_core::ArcanaError::Configuration(format!("Invalid gRPC address: {e}"))
        })?;

        Ok(Self {
            addr,
            user_service,
            auth_service,
            tls_config: None,
            auth,
            rate_limiter: None,
        })
    }

    /// Creates a new gRPC server with TLS configuration.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Configuration` if `config.grpc_addr()` is not a valid socket address,
    /// if TLS is enabled but the certificate or key path is missing, or if the certificate,
    /// key or CA file cannot be read.
    pub fn with_tls(
        config: &ServerConfig,
        security_config: &SecurityConfig,
        user_service: Arc<dyn UserService>,
        auth_service: Arc<dyn AuthService>,
        auth: GrpcAuth,
    ) -> ArcanaResult<Self> {
        let addr = config.grpc_addr().parse().map_err(|e| {
            arcana_core::ArcanaError::Configuration(format!("Invalid gRPC address: {e}"))
        })?;

        let tls_config = TlsConfigBuilder::from_security_config(security_config)?
            .map(|builder| builder.build_server_config())
            .transpose()?;

        Ok(Self {
            addr,
            user_service,
            auth_service,
            tls_config,
            auth,
            rate_limiter: None,
        })
    }

    /// Applies inbound rate limiting from `[rate_limit]` to every service
    /// except health (`RESOURCE_EXHAUSTED` once the bucket is empty).
    #[must_use]
    pub fn with_rate_limit(mut self, config: &RateLimitConfig) -> Self {
        self.rate_limiter = RateLimiter::from_config(config);
        self
    }

    /// Starts the gRPC server.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Configuration` if the TLS configuration cannot be applied, and
    /// `ArcanaError::Internal` if the server fails to bind or terminates with a transport error.
    pub async fn serve(self) -> ArcanaResult<()> {
        let listener = tokio::net::TcpListener::bind(self.addr)
            .await
            .map_err(|e| arcana_core::ArcanaError::Internal(format!("Failed to bind gRPC: {e}")))?;
        self.serve_with_listener(listener).await
    }

    /// Serves on an already-bound listener (lets tests use an ephemeral port).
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Configuration` if the TLS configuration cannot be applied, and
    /// `ArcanaError::Internal` if the server terminates with a transport error.
    pub async fn serve_with_listener(self, listener: tokio::net::TcpListener) -> ArcanaResult<()> {
        let tls_status = if self.tls_config.is_some() { "with TLS" } else { "without TLS" };
        info!(
            "Starting gRPC server on {} {} (rate limit {})",
            self.addr,
            tls_status,
            if self.rate_limiter.is_some() { "on" } else { "off" }
        );

        // Create service implementations
        let user_grpc_service = UserGrpcService::new(self.user_service);
        let auth_grpc_service = AuthGrpcService::new(self.auth_service);

        let mut builder = Server::builder();

        // Apply TLS if configured
        if let Some(tls_config) = self.tls_config {
            builder = builder.tls_config(tls_config).map_err(|e| {
                arcana_core::ArcanaError::Configuration(format!("Failed to configure TLS: {e}"))
            })?;
        }

        let internal = self.auth.internal.server_interceptor();
        let jwt = require_jwt_interceptor(self.auth.token_provider);

        builder
            .layer(RateLimitLayer::new(self.rate_limiter))
            .add_service(health_server())
            .add_service(user::user_service_server::UserServiceServer::with_interceptor(
                user_grpc_service,
                internal.clone(),
            ))
            .add_service(auth::auth_service_server::AuthServiceServer::with_interceptor(
                auth_grpc_service,
                internal.clone(),
            ))
            .add_service(InterceptedService::new(job_queue_server(), jwt))
            .add_service(InterceptedService::new(worker_server(), internal))
            .serve_with_incoming(TcpListenerStream::new(listener))
            .await
            .map_err(|e| arcana_core::ArcanaError::Internal(format!("gRPC server error: {e}")))?;

        Ok(())
    }
}

/// Simple gRPC server without service injection (for testing/health only).
pub struct SimpleGrpcServer {
    addr: SocketAddr,
}

impl SimpleGrpcServer {
    /// Creates a new simple gRPC server.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Configuration` if `config.grpc_addr()` is not a valid socket address.
    pub fn new(config: &ServerConfig) -> ArcanaResult<Self> {
        let addr = config.grpc_addr().parse().map_err(|e| {
            arcana_core::ArcanaError::Configuration(format!("Invalid gRPC address: {e}"))
        })?;

        Ok(Self { addr })
    }

    /// Starts the gRPC server with only health service.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Internal` if the server fails to bind or terminates with a transport error.
    pub async fn serve(self) -> ArcanaResult<()> {
        info!("Starting gRPC server on {}", self.addr);

        Server::builder()
            .add_service(health_server())
            .serve(self.addr)
            .await
            .map_err(|e| arcana_core::ArcanaError::Internal(format!("gRPC server error: {e}")))?;

        Ok(())
    }
}
