//! `SessionDao` trait — low-level access to the sessions behind refresh tokens.
//!
//! One row per session, in the `oauth_tokens` table. The row holds the hash of
//! the one refresh token the session accepts at the moment; refreshing
//! replaces it, so every earlier token of the session stops matching.

use arcana_core::{ArcanaResult, Interface, OAuthToken, User, UserId};
use async_trait::async_trait;
use chrono::{DateTime, Utc};

/// The exchange of a session's refresh token for the next one.
#[derive(Debug, Clone)]
pub struct TokenRotation {
    /// Owner of the session.
    pub user_id: UserId,
    /// The session (`family_id`).
    pub session_id: String,
    /// Hash of the token that was presented.
    pub presented_hash: String,
    /// Hash of the token that replaces it.
    pub next_hash: String,
    /// When the new token expires.
    pub expires_at: DateTime<Utc>,
}

/// Low-level session data access object.
#[async_trait]
pub trait SessionDao: Interface + Send + Sync {
    /// Records a new session of `user`, unless the account is no longer as
    /// `user` describes it: `false` means its password or status has changed
    /// since it was read, and nothing was stored.
    async fn save(&self, session: &OAuthToken, user: &User) -> ArcanaResult<bool>;

    /// Replaces the session's token in one step. `false` means the presented
    /// token is not the one the session accepts now, or the session has ended.
    /// Of several simultaneous calls with the same token, one gets `true`.
    async fn rotate(&self, rotation: &TokenRotation) -> ArcanaResult<bool>;

    /// Ends the session unless its token was replaced after `rotated_after`.
    /// Returns whether it was ended by this call.
    async fn revoke_unless_rotated_after(
        &self,
        user_id: UserId,
        session_id: &str,
        rotated_after: DateTime<Utc>,
    ) -> ArcanaResult<bool>;

    /// Ends one session of the user. Returns how many were still open.
    async fn revoke(&self, user_id: UserId, session_id: &str) -> ArcanaResult<u64>;

    /// Ends every session of the user. Returns how many were still open.
    async fn revoke_all(&self, user_id: UserId) -> ArcanaResult<u64>;
}
