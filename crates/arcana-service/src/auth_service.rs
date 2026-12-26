//! Authentication service trait.

use crate::dto::{
    AuthResponse, AuthUserInfo, LoginRequest, LogoutScope, MessageResponse, RefreshTokenRequest, RegisterRequest,
};
use arcana_core::{ArcanaResult, Interface, UserId};
use arcana_security::Claims;
use async_trait::async_trait;

/// Authentication service trait.
#[async_trait]
pub trait AuthService: Interface + Send + Sync {
    /// Registers a new user.
    async fn register(&self, request: RegisterRequest) -> ArcanaResult<AuthResponse>;

    /// Logs in a user.
    async fn login(&self, request: LoginRequest) -> ArcanaResult<AuthResponse>;

    /// Exchanges a refresh token for a new token pair. Each refresh token
    /// works once, and only while its session is open.
    async fn refresh_token(&self, request: RefreshTokenRequest) -> ArcanaResult<AuthResponse>;

    /// Validates an access token and returns claims.
    async fn validate_token(&self, token: &str) -> ArcanaResult<Claims>;

    /// Ends the user's sessions in `scope`: their refresh tokens are refused
    /// from then on. Access tokens already issued stay valid until they expire.
    async fn logout(&self, user_id: UserId, scope: LogoutScope) -> ArcanaResult<MessageResponse>;

    /// Gets the current user from claims.
    async fn get_current_user(&self, claims: &Claims) -> ArcanaResult<AuthUserInfo>;
}
