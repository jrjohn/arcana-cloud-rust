//! Remote auth service client via gRPC.

use crate::mappers::{auth_from_proto, claims_from_proto, from_status, login_to_proto, register_to_proto};
use arcana_proto::auth;
use arcana_core::{ArcanaError, ArcanaResult, UserId};
use arcana_security::Claims;
use arcana_service::dto::{
    AuthResponse, AuthUserInfo, LoginRequest, LogoutScope, MessageResponse, RefreshTokenRequest, RegisterRequest,
};
use arcana_service::AuthService;
use async_trait::async_trait;
use std::sync::Arc;
use arcana_proto::internal_auth::{AuthenticatedChannel, InternalAuth};
use tonic::transport::{Channel, Endpoint};
use tracing::debug;

/// Remote auth service client that communicates via gRPC.
pub struct RemoteAuthServiceClient {
    client: auth::auth_service_client::AuthServiceClient<AuthenticatedChannel>,
}

impl RemoteAuthServiceClient {
    /// Creates a new remote auth service client.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Internal` if the gRPC channel to `addr` cannot be established
    /// (invalid URI or connection failure).
    pub async fn connect(addr: &str, auth: &InternalAuth) -> ArcanaResult<Self> {
        let channel = Endpoint::try_from(addr.to_string())
            .map_err(|e| ArcanaError::Internal(format!("Failed to connect to auth service: {e}")))?
            .connect()
            .await
            .map_err(|e| ArcanaError::Internal(format!("Failed to connect to auth service: {e}")))?;

        Ok(Self::from_channel(channel, auth))
    }

    /// Creates from an existing channel; every call carries the inter-layer secret.
    #[must_use]
    pub fn from_channel(channel: Channel, auth: &InternalAuth) -> Self {
        Self {
            client: auth::auth_service_client::AuthServiceClient::with_interceptor(channel, auth.client_interceptor()),
        }
    }
}

#[async_trait]
impl AuthService for RemoteAuthServiceClient {
    async fn register(&self, request: RegisterRequest) -> ArcanaResult<AuthResponse> {
        debug!("Remote Register: {}", request.username);

        let response = self
            .client
            .clone()
            .register(register_to_proto(request))
            .await
            .map_err(|e| from_status(&e))?;

        Ok(auth_from_proto(response.into_inner()))
    }

    async fn login(&self, request: LoginRequest) -> ArcanaResult<AuthResponse> {
        debug!("Remote Login: {}", request.username_or_email);

        let response = self
            .client
            .clone()
            .login(login_to_proto(request))
            .await
            .map_err(|e| from_status(&e))?;

        Ok(auth_from_proto(response.into_inner()))
    }

    async fn refresh_token(&self, request: RefreshTokenRequest) -> ArcanaResult<AuthResponse> {
        debug!("Remote RefreshToken");

        let proto_request = auth::RefreshTokenRequest {
            refresh_token: request.refresh_token,
        };

        let response = self
            .client
            .clone()
            .refresh_token(proto_request)
            .await
            .map_err(|e| from_status(&e))?;

        Ok(auth_from_proto(response.into_inner()))
    }

    async fn validate_token(&self, token: &str) -> ArcanaResult<Claims> {
        debug!("Remote ValidateToken");

        let proto_request = auth::ValidateTokenRequest {
            token: token.to_string(),
        };

        let response = self
            .client
            .clone()
            .validate_token(proto_request)
            .await
            .map_err(|e| from_status(&e))?;

        claims_from_proto(response.into_inner())
    }

    async fn logout(&self, user_id: UserId, scope: LogoutScope) -> ArcanaResult<MessageResponse> {
        debug!("Remote Logout: {}", user_id);

        let (all_sessions, session_id) = match scope {
            LogoutScope::AllSessions => (true, None),
            LogoutScope::Session(session_id) => (false, session_id),
        };
        let proto_request = auth::LogoutRequest { all_sessions, user_id: user_id.to_string(), session_id };

        self.client
            .clone()
            .logout(proto_request)
            .await
            .map_err(|e| from_status(&e))?;

        Ok(MessageResponse::new("Successfully logged out"))
    }

    async fn get_current_user(&self, claims: &Claims) -> ArcanaResult<AuthUserInfo> {
        debug!("Remote GetCurrentUser");

        // Get user ID from claims
        let user_id = claims.user_id().ok_or_else(|| {
            ArcanaError::InvalidToken("Invalid token: missing user ID".to_string())
        })?;

        // We can construct the AuthUserInfo from claims without calling the server
        Ok(AuthUserInfo {
            id: user_id,
            username: claims.username.clone(),
            email: claims.email.clone(),
            role: claims.role,
            first_name: None,
            last_name: None,
        })
    }
}

/// Creates a shareable auth service client.
///
/// # Errors
///
/// Returns `ArcanaError::Internal` if the gRPC channel to `addr` cannot be established.
pub async fn create_remote_auth_service(
    addr: &str,
    auth: &InternalAuth,
) -> ArcanaResult<Arc<dyn AuthService>> {
    let client = RemoteAuthServiceClient::connect(addr, auth).await?;
    Ok(Arc::new(client))
}
