//! Repository gRPC service implementation.
//!
//! This service exposes the repository layer via gRPC for distributed deployments.

use arcana_proto::{convert, repository};
use arcana_core::{PageRequest, UserId};
use crate::UserRepository;
use std::sync::Arc;
use tonic::{Request, Response, Status};
use tracing::{debug, error};

/// Repository gRPC service implementation.
pub struct RepositoryGrpcService {
    user_repository: Arc<dyn UserRepository>,
}

impl RepositoryGrpcService {
    /// Creates a new repository gRPC service.
    pub fn new(user_repository: Arc<dyn UserRepository>) -> Self {
        Self { user_repository }
    }
}

#[tonic::async_trait]
impl repository::repository_service_server::RepositoryService for RepositoryGrpcService {
    async fn find_user_by_id(
        &self,
        request: Request<repository::FindUserByIdRequest>,
    ) -> Result<Response<repository::UserResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC FindUserById: {}", req.user_id);

        let user_id = parse_user_id(&req.user_id)?;

        let user = self
            .user_repository
            .find_by_id(user_id)
            .await
            .map_err(to_status)?;

        Ok(Response::new(repository::UserResult {
            user: user.map(|u| convert::user_to_data(&u)),
        }))
    }

    async fn find_user_by_username(
        &self,
        request: Request<repository::FindUserByUsernameRequest>,
    ) -> Result<Response<repository::UserResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC FindUserByUsername: {}", req.username);

        let user = self
            .user_repository
            .find_by_username(&req.username)
            .await
            .map_err(to_status)?;

        Ok(Response::new(repository::UserResult {
            user: user.map(|u| convert::user_to_data(&u)),
        }))
    }

    async fn find_user_by_email(
        &self,
        request: Request<repository::FindUserByEmailRequest>,
    ) -> Result<Response<repository::UserResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC FindUserByEmail: {}", req.email);

        let user = self
            .user_repository
            .find_by_email(&req.email)
            .await
            .map_err(to_status)?;

        Ok(Response::new(repository::UserResult {
            user: user.map(|u| convert::user_to_data(&u)),
        }))
    }

    async fn find_user_by_username_or_email(
        &self,
        request: Request<repository::FindUserByUsernameOrEmailRequest>,
    ) -> Result<Response<repository::UserResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC FindUserByUsernameOrEmail: {}", req.identifier);

        let user = self
            .user_repository
            .find_by_username_or_email(&req.identifier)
            .await
            .map_err(to_status)?;

        Ok(Response::new(repository::UserResult {
            user: user.map(|u| convert::user_to_data(&u)),
        }))
    }

    async fn exists_by_username(
        &self,
        request: Request<repository::ExistsByUsernameRequest>,
    ) -> Result<Response<repository::ExistsResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC ExistsByUsername: {}", req.username);

        let exists = self
            .user_repository
            .exists_by_username(&req.username)
            .await
            .map_err(to_status)?;

        Ok(Response::new(repository::ExistsResult { exists }))
    }

    async fn exists_by_email(
        &self,
        request: Request<repository::ExistsByEmailRequest>,
    ) -> Result<Response<repository::ExistsResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC ExistsByEmail: {}", req.email);

        let exists = self
            .user_repository
            .exists_by_email(&req.email)
            .await
            .map_err(to_status)?;

        Ok(Response::new(repository::ExistsResult { exists }))
    }

    async fn find_all_users(
        &self,
        request: Request<repository::FindAllUsersRequest>,
    ) -> Result<Response<repository::UserListResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC FindAllUsers");

        let page_request = req.page.map_or_else(
            PageRequest::default,
            |p| PageRequest::new(usize::try_from(p.page).unwrap_or(0), usize::try_from(p.size).unwrap_or(0)),
        );

        let page = self
            .user_repository
            .find_all(page_request)
            .await
            .map_err(to_status)?;

        Ok(Response::new(convert::user_page_to_result(&page)))
    }

    async fn find_users_by_role(
        &self,
        request: Request<repository::FindUsersByRoleRequest>,
    ) -> Result<Response<repository::UserListResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC FindUsersByRole");

        let role = convert::role_from_i32(req.role);
        let page_request = req.page.map_or_else(
            PageRequest::default,
            |p| PageRequest::new(usize::try_from(p.page).unwrap_or(0), usize::try_from(p.size).unwrap_or(0)),
        );

        let page = self
            .user_repository
            .find_by_role(role, page_request)
            .await
            .map_err(to_status)?;

        Ok(Response::new(convert::user_page_to_result(&page)))
    }

    async fn save_user(
        &self,
        request: Request<repository::SaveUserRequest>,
    ) -> Result<Response<repository::UserResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC SaveUser");

        let user_data = req.user.ok_or_else(|| Status::invalid_argument("User is required"))?;
        let user = convert::user_from_data(&user_data);

        let saved = self
            .user_repository
            .save(&user)
            .await
            .map_err(to_status)?;

        Ok(Response::new(repository::UserResult {
            user: Some(convert::user_to_data(&saved)),
        }))
    }

    async fn update_user(
        &self,
        request: Request<repository::UpdateUserDataRequest>,
    ) -> Result<Response<repository::UserResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC UpdateUser");

        let user_data = req.user.ok_or_else(|| Status::invalid_argument("User is required"))?;
        let user = convert::user_from_data(&user_data);

        let updated = self
            .user_repository
            .update(&user)
            .await
            .map_err(to_status)?;

        Ok(Response::new(repository::UserResult {
            user: Some(convert::user_to_data(&updated)),
        }))
    }

    async fn delete_user(
        &self,
        request: Request<repository::DeleteUserDataRequest>,
    ) -> Result<Response<repository::DeleteResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC DeleteUser: {}", req.user_id);

        let user_id = parse_user_id(&req.user_id)?;

        let deleted = self
            .user_repository
            .delete(user_id)
            .await
            .map_err(to_status)?;

        Ok(Response::new(repository::DeleteResult { deleted }))
    }

    async fn count_users(
        &self,
        _request: Request<repository::CountUsersRequest>,
    ) -> Result<Response<repository::CountResult>, Status> {
        debug!("gRPC CountUsers");

        let count = self
            .user_repository
            .count()
            .await
            .map_err(to_status)?;

        Ok(Response::new(repository::CountResult { count }))
    }

    async fn count_users_by_role(
        &self,
        request: Request<repository::CountUsersByRoleRequest>,
    ) -> Result<Response<repository::CountResult>, Status> {
        let req = request.into_inner();
        debug!("gRPC CountUsersByRole");

        let role = convert::role_from_i32(req.role);

        let count = self
            .user_repository
            .count_by_role(role)
            .await
            .map_err(to_status)?;

        Ok(Response::new(repository::CountResult { count }))
    }
}

// Helper functions

fn parse_user_id(id: &str) -> Result<UserId, Status> {
    uuid::Uuid::parse_str(id)
        .map(UserId::from)
        .map_err(|e| Status::invalid_argument(format!("Invalid user ID: {e}")))
}

#[allow(
    clippy::needless_pass_by_value,
    reason = "used as `map_err(to_status)`, which hands over the error by value"
)]
fn to_status(err: arcana_core::ArcanaError) -> Status {
    error!("gRPC repository error: {:?}", err);
    convert::error_to_status(&err)
}
