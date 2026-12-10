//! Remote repository client via gRPC.

use arcana_proto::{convert, repository};
use arcana_proto::build_client_tls_from_config;
use arcana_proto::internal_auth::{AuthenticatedChannel, InternalAuth};
use arcana_config::SecurityConfig;
use arcana_core::{ArcanaError, ArcanaResult, Page, PageRequest, User, UserId, UserRole};
use arcana_resilience::ResilienceExecutor;
use crate::UserRepository;
use async_trait::async_trait;
use shaku::Component;
use std::sync::Arc;
use tonic::transport::{Channel, Endpoint};
use tracing::{debug, info};

type Client = repository::repository_service_client::RepositoryServiceClient<AuthenticatedChannel>;

/// Name used for this client's circuit breaker and in error messages.
pub const REMOTE_REPOSITORY_SERVICE: &str = "repository";

/// Remote user repository client that communicates via gRPC.
///
/// Every call goes through a [`ResilienceExecutor`]: circuit breaker → retry
/// with exponential backoff (transient errors only) → timeout per attempt.
/// `save` is attempted once (an insert is not safe to repeat blindly); all
/// other calls are idempotent and are retried.
///
/// Note: Since gRPC channel creation is async, the client must be pre-created
/// and provided via Component parameters.
#[derive(Component, Clone)]
#[shaku(interface = UserRepository)]
pub struct RemoteUserRepository {
    client: Client,
    resilience: ResilienceExecutor,
}

impl RemoteUserRepository {
    /// Creates a new remote repository client.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Internal` if the gRPC channel to `addr` cannot be established
    /// (invalid URI or connection failure).
    pub async fn connect(addr: &str, auth: &InternalAuth) -> ArcanaResult<Self> {
        info!("Connecting to repository service at {} (no TLS)", addr);
        let channel = Endpoint::try_from(addr.to_string())
            .map_err(|e| ArcanaError::Internal(format!("Failed to connect to repository service: {e}")))?
            .connect()
            .await
            .map_err(|e| ArcanaError::Internal(format!("Failed to connect to repository service: {e}")))?;

        Ok(Self::from_channel(channel, auth))
    }

    /// Creates a new remote repository client with TLS configuration.
    ///
    /// If TLS is disabled in the security config, connects without TLS.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Configuration` if TLS is enabled but `tls_cert_path` is unset or
    /// the CA certificate cannot be read, if `addr` is not a valid endpoint URI, or if the TLS
    /// settings cannot be applied; returns `ArcanaError::Internal` if the connection fails.
    pub async fn connect_with_tls(
        addr: &str,
        security_config: &SecurityConfig,
        auth: &InternalAuth,
    ) -> ArcanaResult<Self> {
        let tls_config = build_client_tls_from_config(security_config)?;

        let endpoint = Endpoint::try_from(addr.to_string())
            .map_err(|e| ArcanaError::Configuration(format!("Invalid endpoint address: {e}")))?;

        let channel = if let Some(tls) = tls_config {
            info!("Connecting to repository service at {} with TLS", addr);
            endpoint
                .tls_config(tls)
                .map_err(|e| ArcanaError::Configuration(format!("Failed to configure TLS: {e}")))?
                .connect()
                .await
                .map_err(|e| ArcanaError::Internal(format!("Failed to connect with TLS: {e}")))?
        } else {
            info!("Connecting to repository service at {} (no TLS)", addr);
            endpoint
                .connect()
                .await
                .map_err(|e| ArcanaError::Internal(format!("Failed to connect: {e}")))?
        };

        Ok(Self::from_channel(channel, auth))
    }

    /// Creates from an existing channel; every call carries the inter-layer secret.
    #[must_use]
    pub fn from_channel(channel: Channel, auth: &InternalAuth) -> Self {
        Self {
            client: repository::repository_service_client::RepositoryServiceClient::with_interceptor(
                channel,
                auth.client_interceptor(),
            ),
            resilience: ResilienceExecutor::default(),
        }
    }

    /// Creates from an existing gRPC client.
    #[must_use]
    pub fn with_client(client: Client) -> Self {
        Self { client, resilience: ResilienceExecutor::default() }
    }

    /// Replaces the resilience policy (circuit breaker / retry / timeout).
    #[must_use]
    pub fn with_resilience(mut self, resilience: ResilienceExecutor) -> Self {
        self.resilience = resilience;
        self
    }

    /// The resilience policy applied to every call.
    #[must_use]
    pub fn resilience(&self) -> &ResilienceExecutor {
        &self.resilience
    }

    /// Returns the gRPC client.
    ///
    /// This is used for Shaku component parameter extraction.
    #[must_use]
    pub fn client(&self) -> &Client {
        &self.client
    }
}

#[async_trait]
impl UserRepository for RemoteUserRepository {
    async fn find_by_id(&self, id: UserId) -> ArcanaResult<Option<User>> {
        debug!("Remote FindUserById: {}", id);
        let req = repository::FindUserByIdRequest { user_id: id.to_string() };
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                let req = req.clone();
                async move { c.find_user_by_id(req).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(res.into_inner().user.as_ref().map(convert::user_from_data))
    }

    async fn find_by_username(&self, username: &str) -> ArcanaResult<Option<User>> {
        debug!("Remote FindUserByUsername: {}", username);
        let req = repository::FindUserByUsernameRequest { username: username.to_string() };
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                let req = req.clone();
                async move { c.find_user_by_username(req).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(res.into_inner().user.as_ref().map(convert::user_from_data))
    }

    async fn find_by_email(&self, email: &str) -> ArcanaResult<Option<User>> {
        debug!("Remote FindUserByEmail: {}", email);
        let req = repository::FindUserByEmailRequest { email: email.to_string() };
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                let req = req.clone();
                async move { c.find_user_by_email(req).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(res.into_inner().user.as_ref().map(convert::user_from_data))
    }

    async fn find_by_username_or_email(&self, identifier: &str) -> ArcanaResult<Option<User>> {
        debug!("Remote FindUserByUsernameOrEmail: {}", identifier);
        let req = repository::FindUserByUsernameOrEmailRequest { identifier: identifier.to_string() };
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                let req = req.clone();
                async move {
                    c.find_user_by_username_or_email(req).await.map_err(|e| map_grpc_error(&e))
                }
            })
            .await?;
        Ok(res.into_inner().user.as_ref().map(convert::user_from_data))
    }

    async fn exists_by_username(&self, username: &str) -> ArcanaResult<bool> {
        debug!("Remote ExistsByUsername: {}", username);
        let req = repository::ExistsByUsernameRequest { username: username.to_string() };
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                let req = req.clone();
                async move { c.exists_by_username(req).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(res.into_inner().exists)
    }

    async fn exists_by_email(&self, email: &str) -> ArcanaResult<bool> {
        debug!("Remote ExistsByEmail: {}", email);
        let req = repository::ExistsByEmailRequest { email: email.to_string() };
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                let req = req.clone();
                async move { c.exists_by_email(req).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(res.into_inner().exists)
    }

    async fn find_all(&self, page: PageRequest) -> ArcanaResult<Page<User>> {
        debug!("Remote FindAllUsers");
        let req = repository::FindAllUsersRequest { page: Some(convert::page_request_to_proto(&page)) };
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                                async move { c.find_all_users(req).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(convert::user_page_from_result(&res.into_inner()))
    }

    async fn find_by_role(&self, role: UserRole, page: PageRequest) -> ArcanaResult<Page<User>> {
        debug!("Remote FindUsersByRole: {:?}", role);
        let req = repository::FindUsersByRoleRequest {
            role: convert::role_to_proto(role) as i32,
            page: Some(convert::page_request_to_proto(&page)),
        };
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                                async move { c.find_users_by_role(req).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(convert::user_page_from_result(&res.into_inner()))
    }

    async fn save(&self, user: &User) -> ArcanaResult<User> {
        debug!("Remote SaveUser: {}", user.id);
        let req = repository::SaveUserRequest { user: Some(convert::user_to_data(user)) };
        // Not retried: if the first attempt timed out after the row was written,
        // a retry would surface as a misleading Conflict.
        let res = self
            .resilience
            .run_once(|| {
                let mut c = self.client.clone();
                let req = req.clone();
                async move { c.save_user(req).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        let saved = res
            .into_inner()
            .user
            .ok_or_else(|| ArcanaError::Internal("No user in save response".to_string()))?;
        Ok(convert::user_from_data(&saved))
    }

    async fn update(&self, user: &User) -> ArcanaResult<User> {
        debug!("Remote UpdateUser: {}", user.id);
        let req = repository::UpdateUserDataRequest { user: Some(convert::user_to_data(user)) };
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                let req = req.clone();
                async move { c.update_user(req).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        let updated = res
            .into_inner()
            .user
            .ok_or_else(|| ArcanaError::Internal("No user in update response".to_string()))?;
        Ok(convert::user_from_data(&updated))
    }

    async fn delete(&self, id: UserId) -> ArcanaResult<bool> {
        debug!("Remote DeleteUser: {}", id);
        let req = repository::DeleteUserDataRequest { user_id: id.to_string() };
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                let req = req.clone();
                async move { c.delete_user(req).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(res.into_inner().deleted)
    }

    async fn count(&self) -> ArcanaResult<u64> {
        debug!("Remote CountUsers");
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                async move {
                    c.count_users(repository::CountUsersRequest {})
                        .await
                        .map_err(|e| map_grpc_error(&e))
                }
            })
            .await?;
        Ok(res.into_inner().count)
    }

    async fn count_by_role(&self, role: UserRole) -> ArcanaResult<u64> {
        debug!("Remote CountUsersByRole: {:?}", role);
        let req = repository::CountUsersByRoleRequest { role: convert::role_to_proto(role) as i32 };
        let res = self
            .resilience
            .run(|| {
                let mut c = self.client.clone();
                async move { c.count_users_by_role(req).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(res.into_inner().count)
    }
}

/// Creates a shareable remote user repository.
///
/// # Errors
///
/// Returns `ArcanaError::Internal` if the gRPC channel to `addr` cannot be established.
pub async fn create_remote_user_repository(
    addr: &str,
    auth: &InternalAuth,
) -> ArcanaResult<Arc<dyn UserRepository>> {
    let client = RemoteUserRepository::connect(addr, auth).await?;
    Ok(Arc::new(client))
}

/// Creates a shareable remote user repository with TLS support.
///
/// # Errors
///
/// Same conditions as [`RemoteUserRepository::connect_with_tls`]: `ArcanaError::Configuration`
/// for missing/unreadable TLS material or an invalid address, `ArcanaError::Internal` if the
/// connection fails.
pub async fn create_remote_user_repository_with_tls(
    addr: &str,
    security_config: &SecurityConfig,
    auth: &InternalAuth,
) -> ArcanaResult<Arc<dyn UserRepository>> {
    let client = RemoteUserRepository::connect_with_tls(addr, security_config, auth).await?;
    Ok(Arc::new(client))
}

// Helper functions

fn map_grpc_error(status: &tonic::Status) -> ArcanaError {
    convert::error_from_status(REMOTE_REPOSITORY_SERVICE, status)
}
