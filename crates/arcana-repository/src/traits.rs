//! Repository trait definitions.

use crate::dao::TokenRotation;
use arcana_core::{ArcanaResult, Interface, Page, PageRequest, UserId};
use arcana_core::{OAuthToken, User, UserRole};
use async_trait::async_trait;

/// User repository trait.
#[async_trait]
pub trait UserRepository: Interface + Send + Sync {
    /// Finds a user by ID.
    async fn find_by_id(&self, id: UserId) -> ArcanaResult<Option<User>>;

    /// Finds a user by username.
    async fn find_by_username(&self, username: &str) -> ArcanaResult<Option<User>>;

    /// Finds a user by email.
    async fn find_by_email(&self, email: &str) -> ArcanaResult<Option<User>>;

    /// Finds a user by username or email.
    async fn find_by_username_or_email(&self, identifier: &str) -> ArcanaResult<Option<User>>;

    /// Checks if a username exists.
    async fn exists_by_username(&self, username: &str) -> ArcanaResult<bool>;

    /// Checks if an email exists.
    async fn exists_by_email(&self, email: &str) -> ArcanaResult<bool>;

    /// Finds all users with pagination.
    async fn find_all(&self, page: PageRequest) -> ArcanaResult<Page<User>>;

    /// Finds users by role.
    async fn find_by_role(&self, role: UserRole, page: PageRequest) -> ArcanaResult<Page<User>>;

    /// Saves a new user.
    async fn save(&self, user: &User) -> ArcanaResult<User>;

    /// Updates an existing user.
    async fn update(&self, user: &User) -> ArcanaResult<User>;

    /// Deletes a user by ID.
    async fn delete(&self, id: UserId) -> ArcanaResult<bool>;

    /// Counts all users.
    async fn count(&self) -> ArcanaResult<u64>;

    /// Counts users by role.
    async fn count_by_role(&self, role: UserRole) -> ArcanaResult<u64>;
}

/// Sessions behind refresh tokens.
///
/// A refresh token is accepted only while its session is open here and holds
/// the token's hash. A password change, an account that may no longer sign in
/// and a deleted account end the user's sessions together with the change
/// itself, in [`UserRepository::update`] and [`UserRepository::delete`].
#[async_trait]
pub trait SessionRepository: Interface + Send + Sync {
    /// Records a new session. `false` means the user's password or status has
    /// changed since `user` was read; nothing was stored.
    async fn save(&self, session: &OAuthToken, user: &User) -> ArcanaResult<bool>;

    /// Exchanges the session's token. `false` means the presented token is not
    /// accepted (any more). Of simultaneous exchanges of one token, one succeeds.
    async fn rotate(&self, rotation: &TokenRotation) -> ArcanaResult<bool>;

    /// Ends one session of the user. Returns how many were still open.
    async fn revoke(&self, user_id: UserId, session_id: &str) -> ArcanaResult<u64>;

    /// Ends every session of the user. Returns how many were still open.
    async fn revoke_all(&self, user_id: UserId) -> ArcanaResult<u64>;
}
