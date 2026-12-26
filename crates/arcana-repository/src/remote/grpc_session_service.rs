//! gRPC service that exposes a local [`SessionRepository`] to the service tier.

use crate::dao::TokenRotation;
use crate::SessionRepository;
use arcana_core::{ArcanaError, OAuthToken, OAuthTokenId, UserId};
use arcana_proto::{common, convert, repository};
use chrono::{DateTime, Utc};
use std::sync::Arc;
use tonic::{Request, Response, Status};
use tracing::error;

/// Session repository gRPC service implementation.
pub struct SessionRepositoryGrpcService {
    sessions: Arc<dyn SessionRepository>,
}

impl SessionRepositoryGrpcService {
    /// Creates a new session repository gRPC service.
    pub fn new(sessions: Arc<dyn SessionRepository>) -> Self {
        Self { sessions }
    }
}

#[tonic::async_trait]
impl repository::session_repository_service_server::SessionRepositoryService for SessionRepositoryGrpcService {
    async fn save_session(
        &self,
        request: Request<repository::SaveSessionRequest>,
    ) -> Result<Response<repository::SessionSaved>, Status> {
        let request = request.into_inner();
        let user = request.user.ok_or_else(|| Status::invalid_argument("user is required"))?;
        let user_id = parse_user_id(&user.id)?;
        let data = request.session.ok_or_else(|| Status::invalid_argument("session is required"))?;

        let mut session = OAuthToken::new(
            user_id,
            data.token_hash,
            data.session_id,
            required_time(data.expires_at.as_ref(), "expires_at")?,
            data.device_id,
            data.user_agent,
            data.ip_address,
        );
        session.id = parse_uuid(&data.id).map(OAuthTokenId)?;
        session.created_at = required_time(data.created_at.as_ref(), "created_at")?;

        let saved = self
            .sessions
            .save(&session, &convert::user_from_data(&user))
            .await
            .map_err(|e| to_status(&e))?;
        Ok(Response::new(repository::SessionSaved { saved }))
    }

    async fn rotate_session(
        &self,
        request: Request<repository::RotateSessionRequest>,
    ) -> Result<Response<repository::SessionRotated>, Status> {
        let request = request.into_inner();
        let rotation = TokenRotation {
            user_id: parse_user_id(&request.user_id)?,
            session_id: request.session_id,
            presented_hash: request.presented_hash,
            next_hash: request.next_hash,
            expires_at: required_time(request.expires_at.as_ref(), "expires_at")?,
        };
        let rotated = self.sessions.rotate(&rotation).await.map_err(|e| to_status(&e))?;
        Ok(Response::new(repository::SessionRotated { rotated }))
    }

    async fn revoke_sessions(
        &self,
        request: Request<repository::RevokeSessionsRequest>,
    ) -> Result<Response<repository::SessionsRevoked>, Status> {
        let request = request.into_inner();
        let user_id = parse_user_id(&request.user_id)?;
        let revoked = match request.session_id {
            Some(session_id) => self.sessions.revoke(user_id, &session_id).await,
            None => self.sessions.revoke_all(user_id).await,
        }
        .map_err(|e| to_status(&e))?;
        Ok(Response::new(repository::SessionsRevoked { revoked }))
    }
}

fn parse_uuid(id: &str) -> Result<uuid::Uuid, Status> {
    uuid::Uuid::parse_str(id).map_err(|e| Status::invalid_argument(format!("Invalid ID: {e}")))
}

fn parse_user_id(id: &str) -> Result<UserId, Status> {
    parse_uuid(id).map(UserId::from)
}

fn required_time(time: Option<&common::Timestamp>, field: &str) -> Result<DateTime<Utc>, Status> {
    time.and_then(convert::timestamp_from_proto)
        .ok_or_else(|| Status::invalid_argument(format!("{field} is required")))
}

fn to_status(err: &ArcanaError) -> Status {
    error!("gRPC session repository error: {:?}", err);
    convert::error_to_status(err)
}
