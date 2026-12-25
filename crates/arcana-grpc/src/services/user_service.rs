//! User gRPC service implementation.

use crate::mappers::{
    create_user_from_proto, page_request_from_proto, parse_user_id, to_status, update_role_from_proto,
    update_status_from_proto, update_user_from_proto, user_list_to_proto, user_reply,
};
use arcana_proto::{common, user};
use arcana_service::UserService;
use std::sync::Arc;
use tonic::{Request, Response, Status};
use tracing::debug;

/// User gRPC service implementation.
pub struct UserGrpcService {
    user_service: Arc<dyn UserService>,
}

impl UserGrpcService {
    /// Creates a new user gRPC service.
    pub fn new(user_service: Arc<dyn UserService>) -> Self {
        Self { user_service }
    }
}

#[tonic::async_trait]
impl user::user_service_server::UserService for UserGrpcService {
    async fn get_user(
        &self,
        request: Request<user::GetUserRequest>,
    ) -> Result<Response<user::UserResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC GetUser: {}", req.user_id);

        let user_id = parse_user_id(&req.user_id)?;

        let response = self
            .user_service
            .get_user(user_id)
            .await
            .map_err(to_status)?;

        Ok(Response::new(user_reply(&response)))
    }

    async fn get_user_by_username(
        &self,
        request: Request<user::GetUserByUsernameRequest>,
    ) -> Result<Response<user::UserResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC GetUserByUsername: {}", req.username);

        let response = self
            .user_service
            .get_user_by_username(&req.username)
            .await
            .map_err(to_status)?;

        Ok(Response::new(user_reply(&response)))
    }

    async fn list_users(
        &self,
        request: Request<user::ListUsersRequest>,
    ) -> Result<Response<user::ListUsersResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC ListUsers");

        let response = self
            .user_service
            .list_users(page_request_from_proto(req.page))
            .await
            .map_err(to_status)?;

        Ok(Response::new(user_list_to_proto(&response)))
    }

    async fn create_user(
        &self,
        request: Request<user::CreateUserRequest>,
    ) -> Result<Response<user::UserResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC CreateUser: {}", req.username);

        let response = self
            .user_service
            .create_user(create_user_from_proto(req))
            .await
            .map_err(to_status)?;

        Ok(Response::new(user_reply(&response)))
    }

    async fn update_user(
        &self,
        request: Request<user::UpdateUserRequest>,
    ) -> Result<Response<user::UserResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC UpdateUser: {}", req.user_id);

        let user_id = parse_user_id(&req.user_id)?;

        let response = self
            .user_service
            .update_user(user_id, update_user_from_proto(req))
            .await
            .map_err(to_status)?;

        Ok(Response::new(user_reply(&response)))
    }

    async fn delete_user(
        &self,
        request: Request<user::DeleteUserRequest>,
    ) -> Result<Response<common::Empty>, Status> {
        let req = request.into_inner();
        debug!("gRPC DeleteUser: {}", req.user_id);

        let user_id = parse_user_id(&req.user_id)?;

        self.user_service
            .delete_user(user_id)
            .await
            .map_err(to_status)?;

        Ok(Response::new(common::Empty {}))
    }

    async fn update_user_role(
        &self,
        request: Request<user::UpdateUserRoleRequest>,
    ) -> Result<Response<user::UserResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC UpdateUserRole: {}", req.user_id);

        let user_id = parse_user_id(&req.user_id)?;

        let response = self
            .user_service
            .update_user_role(user_id, update_role_from_proto(&req))
            .await
            .map_err(to_status)?;

        Ok(Response::new(user_reply(&response)))
    }

    async fn update_user_status(
        &self,
        request: Request<user::UpdateUserStatusRequest>,
    ) -> Result<Response<user::UserResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC UpdateUserStatus: {}", req.user_id);

        let user_id = parse_user_id(&req.user_id)?;

        let response = self
            .user_service
            .update_user_status(user_id, update_status_from_proto(req))
            .await
            .map_err(to_status)?;

        Ok(Response::new(user_reply(&response)))
    }

    async fn username_exists(
        &self,
        request: Request<user::UsernameExistsRequest>,
    ) -> Result<Response<user::ExistsResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC UsernameExists: {}", req.username);

        let exists = self
            .user_service
            .username_exists(&req.username)
            .await
            .map_err(to_status)?;

        Ok(Response::new(user::ExistsResponse { exists }))
    }

    async fn email_exists(
        &self,
        request: Request<user::EmailExistsRequest>,
    ) -> Result<Response<user::ExistsResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC EmailExists: {}", req.email);

        let exists = self
            .user_service
            .email_exists(&req.email)
            .await
            .map_err(to_status)?;

        Ok(Response::new(user::ExistsResponse { exists }))
    }
}
