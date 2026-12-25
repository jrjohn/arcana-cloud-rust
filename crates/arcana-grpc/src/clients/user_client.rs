//! Remote user service client via gRPC.

use crate::mappers::{
    create_user_to_proto, from_status, list_users_to_proto, update_role_to_proto, update_status_to_proto,
    update_user_to_proto, user_from_proto, user_from_reply, user_list_from_proto,
};
use arcana_proto::user;
use arcana_core::{ArcanaError, ArcanaResult, PageRequest, UserId};
use arcana_service::dto::{
    ChangePasswordRequest, CreateUserRequest, UpdateUserRequest, UpdateUserRoleRequest,
    UpdateUserStatusRequest, UserListResponse, UserResponse,
};
use arcana_service::UserService;
use async_trait::async_trait;
use std::sync::Arc;
use arcana_proto::internal_auth::{AuthenticatedChannel, InternalAuth};
use tonic::transport::{Channel, Endpoint};
use tracing::debug;

/// Remote user service client that communicates via gRPC.
pub struct RemoteUserServiceClient {
    client: user::user_service_client::UserServiceClient<AuthenticatedChannel>,
}

impl RemoteUserServiceClient {
    /// Creates a new remote user service client.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Internal` if the gRPC channel to `addr` cannot be established
    /// (invalid URI or connection failure).
    pub async fn connect(addr: &str, auth: &InternalAuth) -> ArcanaResult<Self> {
        let channel = Endpoint::try_from(addr.to_string())
            .map_err(|e| ArcanaError::Internal(format!("Failed to connect to user service: {e}")))?
            .connect()
            .await
            .map_err(|e| ArcanaError::Internal(format!("Failed to connect to user service: {e}")))?;

        Ok(Self::from_channel(channel, auth))
    }

    /// Creates from an existing channel; every call carries the inter-layer secret.
    #[must_use]
    pub fn from_channel(channel: Channel, auth: &InternalAuth) -> Self {
        Self {
            client: user::user_service_client::UserServiceClient::with_interceptor(channel, auth.client_interceptor()),
        }
    }
}

#[async_trait]
impl UserService for RemoteUserServiceClient {
    async fn create_user(&self, request: CreateUserRequest) -> ArcanaResult<UserResponse> {
        debug!("Remote CreateUser: {}", request.username);

        let response = self
            .client
            .clone()
            .create_user(create_user_to_proto(request))
            .await
            .map_err(|e| ArcanaError::Internal(format!("gRPC error: {e}")))?;

        let user = response
            .into_inner()
            .user
            .ok_or_else(|| ArcanaError::Internal("No user in response".to_string()))?;

        Ok(user_from_proto(&user))
    }

    async fn get_user(&self, id: UserId) -> ArcanaResult<UserResponse> {
        debug!("Remote GetUser: {}", id);

        let response = self
            .client
            .clone()
            .get_user(user::GetUserRequest {
                user_id: id.to_string(),
            })
            .await
            .map_err(|e| from_status(&e))?;

        user_from_reply(&response.into_inner(), id)
    }

    async fn get_user_by_username(&self, username: &str) -> ArcanaResult<UserResponse> {
        debug!("Remote GetUserByUsername: {}", username);

        let response = self
            .client
            .clone()
            .get_user_by_username(user::GetUserByUsernameRequest {
                username: username.to_string(),
            })
            .await
            .map_err(|e| from_status(&e))?;

        user_from_reply(&response.into_inner(), username)
    }

    async fn list_users(&self, page: PageRequest) -> ArcanaResult<UserListResponse> {
        debug!("Remote ListUsers");

        let response = self
            .client
            .clone()
            .list_users(list_users_to_proto(&page))
            .await
            .map_err(|e| from_status(&e))?;

        Ok(user_list_from_proto(&response.into_inner()))
    }

    async fn update_user(&self, id: UserId, request: UpdateUserRequest) -> ArcanaResult<UserResponse> {
        debug!("Remote UpdateUser: {}", id);

        let response = self
            .client
            .clone()
            .update_user(update_user_to_proto(id, request))
            .await
            .map_err(|e| from_status(&e))?;

        user_from_reply(&response.into_inner(), id)
    }

    async fn update_user_role(&self, id: UserId, request: UpdateUserRoleRequest) -> ArcanaResult<UserResponse> {
        debug!("Remote UpdateUserRole: {}", id);

        let response = self
            .client
            .clone()
            .update_user_role(update_role_to_proto(id, &request))
            .await
            .map_err(|e| from_status(&e))?;

        user_from_reply(&response.into_inner(), id)
    }

    async fn update_user_status(&self, id: UserId, request: UpdateUserStatusRequest) -> ArcanaResult<UserResponse> {
        debug!("Remote UpdateUserStatus: {}", id);

        let response = self
            .client
            .clone()
            .update_user_status(update_status_to_proto(id, request))
            .await
            .map_err(|e| from_status(&e))?;

        user_from_reply(&response.into_inner(), id)
    }

    async fn change_password(&self, _id: UserId, _request: ChangePasswordRequest) -> ArcanaResult<()> {
        // Password changes should be handled by auth service
        Err(ArcanaError::Internal("Password change not supported via remote client".to_string()))
    }

    async fn delete_user(&self, id: UserId) -> ArcanaResult<()> {
        debug!("Remote DeleteUser: {}", id);

        self.client
            .clone()
            .delete_user(user::DeleteUserRequest {
                user_id: id.to_string(),
            })
            .await
            .map_err(|e| from_status(&e))?;

        Ok(())
    }

    async fn username_exists(&self, username: &str) -> ArcanaResult<bool> {
        let response = self
            .client
            .clone()
            .username_exists(user::UsernameExistsRequest {
                username: username.to_string(),
            })
            .await
            .map_err(|e| from_status(&e))?;

        Ok(response.into_inner().exists)
    }

    async fn email_exists(&self, email: &str) -> ArcanaResult<bool> {
        let response = self
            .client
            .clone()
            .email_exists(user::EmailExistsRequest {
                email: email.to_string(),
            })
            .await
            .map_err(|e| from_status(&e))?;

        Ok(response.into_inner().exists)
    }
}

/// Creates a shareable user service client.
///
/// # Errors
///
/// Returns `ArcanaError::Internal` if the gRPC channel to `addr` cannot be established.
pub async fn create_remote_user_service(
    addr: &str,
    auth: &InternalAuth,
) -> ArcanaResult<Arc<dyn UserService>> {
    let client = RemoteUserServiceClient::connect(addr, auth).await?;
    Ok(Arc::new(client))
}
