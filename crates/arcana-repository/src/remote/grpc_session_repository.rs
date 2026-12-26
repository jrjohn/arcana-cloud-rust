//! Remote session repository client via gRPC.

use super::REMOTE_REPOSITORY_SERVICE;
use crate::dao::TokenRotation;
use crate::SessionRepository;
use arcana_core::{ArcanaError, ArcanaResult, OAuthToken, User, UserId};
use arcana_proto::internal_auth::{AuthenticatedChannel, InternalAuth};
use arcana_proto::{convert, repository};
use arcana_resilience::ResilienceExecutor;
use async_trait::async_trait;
use shaku::Component;
use tonic::transport::{Channel, Endpoint};

type Client = repository::session_repository_service_client::SessionRepositoryServiceClient<AuthenticatedChannel>;

/// Remote session repository client that communicates via gRPC.
///
/// Calls go through a [`ResilienceExecutor`]. Ending a session is safe to
/// repeat and is retried. `save` and `rotate` are attempted once: repeating a
/// rotation whose answer was lost would present a token that is already used.
#[derive(Component, Clone)]
#[shaku(interface = SessionRepository)]
pub struct RemoteSessionRepository {
    client: Client,
    resilience: ResilienceExecutor,
}

impl RemoteSessionRepository {
    /// Creates a new remote session repository client.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Internal` if the gRPC channel to `addr` cannot be established
    /// (invalid URI or connection failure).
    pub async fn connect(addr: &str, auth: &InternalAuth) -> ArcanaResult<Self> {
        let failed = |e| ArcanaError::Internal(format!("Failed to connect to repository service: {e}"));
        let channel = Endpoint::try_from(addr.to_string()).map_err(failed)?.connect().await.map_err(failed)?;
        Ok(Self::from_channel(channel, auth))
    }

    /// Creates from an existing channel; every call carries the inter-layer secret.
    #[must_use]
    pub fn from_channel(channel: Channel, auth: &InternalAuth) -> Self {
        Self {
            client: repository::session_repository_service_client::SessionRepositoryServiceClient::with_interceptor(
                channel,
                auth.client_interceptor(),
            ),
            resilience: ResilienceExecutor::default(),
        }
    }

    /// Returns the gRPC client.
    ///
    /// This is used for Shaku component parameter extraction.
    #[must_use]
    pub fn client(&self) -> &Client {
        &self.client
    }

    async fn revoke_sessions(&self, user_id: UserId, session_id: Option<String>) -> ArcanaResult<u64> {
        let request = repository::RevokeSessionsRequest { user_id: user_id.to_string(), session_id };
        let response = self
            .resilience
            .run(|| {
                let mut client = self.client.clone();
                let request = request.clone();
                async move { client.revoke_sessions(request).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(response.into_inner().revoked)
    }
}

#[async_trait]
impl SessionRepository for RemoteSessionRepository {
    async fn save(&self, session: &OAuthToken, user: &User) -> ArcanaResult<bool> {
        let request = repository::SaveSessionRequest {
            session: Some(repository::SessionData {
                id: session.id.to_string(),
                session_id: session.family_id.clone(),
                token_hash: session.token_hash.clone(),
                expires_at: Some(convert::timestamp_to_proto(session.expires_at)),
                created_at: Some(convert::timestamp_to_proto(session.created_at)),
                device_id: session.device_id.clone(),
                user_agent: session.user_agent.clone(),
                ip_address: session.ip_address.clone(),
            }),
            user: Some(convert::user_to_data(user)),
        };
        let response = self
            .resilience
            .run_once(|| {
                let mut client = self.client.clone();
                let request = request.clone();
                async move { client.save_session(request).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(response.into_inner().saved)
    }

    async fn rotate(&self, rotation: &TokenRotation) -> ArcanaResult<bool> {
        let request = repository::RotateSessionRequest {
            user_id: rotation.user_id.to_string(),
            session_id: rotation.session_id.clone(),
            presented_hash: rotation.presented_hash.clone(),
            next_hash: rotation.next_hash.clone(),
            expires_at: Some(convert::timestamp_to_proto(rotation.expires_at)),
        };
        let response = self
            .resilience
            .run_once(|| {
                let mut client = self.client.clone();
                let request = request.clone();
                async move { client.rotate_session(request).await.map_err(|e| map_grpc_error(&e)) }
            })
            .await?;
        Ok(response.into_inner().rotated)
    }

    async fn revoke(&self, user_id: UserId, session_id: &str) -> ArcanaResult<u64> {
        self.revoke_sessions(user_id, Some(session_id.to_string())).await
    }

    async fn revoke_all(&self, user_id: UserId) -> ArcanaResult<u64> {
        self.revoke_sessions(user_id, None).await
    }
}

fn map_grpc_error(status: &tonic::Status) -> ArcanaError {
    convert::error_from_status(REMOTE_REPOSITORY_SERVICE, status)
}
