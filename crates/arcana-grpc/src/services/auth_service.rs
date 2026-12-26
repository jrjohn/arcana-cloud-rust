//! Authentication gRPC service implementation.

use crate::mappers::{auth_to_proto, claims_to_proto, login_from_proto, parse_user_id, register_from_proto, to_status};
use arcana_proto::{auth, common};
use arcana_service::dto::{LogoutScope, RefreshTokenRequest};
use arcana_service::AuthService;
use std::sync::Arc;
use tonic::{Request, Response, Status};
use tracing::debug;

/// Authentication gRPC service implementation.
pub struct AuthGrpcService {
    auth_service: Arc<dyn AuthService>,
}

impl AuthGrpcService {
    /// Creates a new auth gRPC service.
    pub fn new(auth_service: Arc<dyn AuthService>) -> Self {
        Self { auth_service }
    }
}

#[tonic::async_trait]
impl auth::auth_service_server::AuthService for AuthGrpcService {
    async fn register(
        &self,
        request: Request<auth::RegisterRequest>,
    ) -> Result<Response<auth::AuthResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC Register: {}", req.username);

        let response = self
            .auth_service
            .register(register_from_proto(req))
            .await
            .map_err(to_status)?;

        Ok(Response::new(auth_to_proto(response)))
    }

    async fn login(
        &self,
        request: Request<auth::LoginRequest>,
    ) -> Result<Response<auth::AuthResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC Login: {}", req.username_or_email);

        let response = self
            .auth_service
            .login(login_from_proto(req))
            .await
            .map_err(to_status)?;

        Ok(Response::new(auth_to_proto(response)))
    }

    async fn refresh_token(
        &self,
        request: Request<auth::RefreshTokenRequest>,
    ) -> Result<Response<auth::AuthResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC RefreshToken");

        let refresh_request = RefreshTokenRequest {
            refresh_token: req.refresh_token,
        };

        let response = self
            .auth_service
            .refresh_token(refresh_request)
            .await
            .map_err(to_status)?;

        Ok(Response::new(auth_to_proto(response)))
    }

    async fn validate_token(
        &self,
        request: Request<auth::ValidateTokenRequest>,
    ) -> Result<Response<auth::ValidateTokenResponse>, Status> {
        let req = request.into_inner();
        debug!("gRPC ValidateToken");

        let claims = self
            .auth_service
            .validate_token(&req.token)
            .await
            .map_err(to_status)?;

        Ok(Response::new(claims_to_proto(&claims)))
    }

    async fn logout(
        &self,
        request: Request<auth::LogoutRequest>,
    ) -> Result<Response<common::Empty>, Status> {
        let req = request.into_inner();
        debug!("gRPC Logout: {}", req.user_id);

        // Only other tiers reach this service; they name the user they authenticated.
        let user_id = parse_user_id(&req.user_id)?;
        let scope = if req.all_sessions {
            LogoutScope::AllSessions
        } else {
            LogoutScope::Session(req.session_id)
        };
        self.auth_service.logout(user_id, scope).await.map_err(to_status)?;

        Ok(Response::new(common::Empty {}))
    }

    async fn get_current_user(
        &self,
        _request: Request<common::Empty>,
    ) -> Result<Response<auth::CurrentUserResponse>, Status> {
        debug!("gRPC GetCurrentUser");

        // In a real implementation, we'd extract the claims from the request metadata
        // For now, return an error since we don't have the auth context
        Err(Status::unauthenticated("No authentication context available"))
    }
}
