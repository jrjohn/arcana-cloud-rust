//! `MySQL` `SessionDao` implementation, on the `oauth_tokens` table.

use crate::dao::{SessionDao, TokenRotation};
use crate::DatabasePoolInterface;
use arcana_core::{ArcanaResult, OAuthToken, User, UserId};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use shaku::Component;
use std::sync::Arc;
use tracing::{debug, warn};

/// `MySQL` implementation of [`SessionDao`].
#[derive(Component, Clone)]
#[shaku(interface = SessionDao)]
pub struct MySqlSessionDaoImpl {
    #[shaku(inject)]
    pool: Arc<dyn DatabasePoolInterface>,
}

impl MySqlSessionDaoImpl {
    /// Creates a new `MySqlSessionDaoImpl`.
    #[must_use]
    pub fn new(pool: Arc<dyn DatabasePoolInterface>) -> Self {
        Self { pool }
    }

    /// Removes the user's expired sessions, so the table does not grow with
    /// every sign-in. A failure costs only disk space, so it is not reported.
    async fn remove_expired(&self, user_id: UserId) {
        let removed = sqlx::query("DELETE FROM oauth_tokens WHERE user_id = ? AND expires_at < ?")
            .bind(user_id.to_string())
            .bind(Utc::now())
            .execute(self.pool.inner())
            .await;
        if let Err(e) = removed {
            warn!("Could not remove expired sessions of user {user_id}: {e}");
        }
    }
}

#[async_trait]
impl SessionDao for MySqlSessionDaoImpl {
    async fn save(&self, session: &OAuthToken, user: &User) -> ArcanaResult<bool> {
        debug!("MySQL DAO: save session of user {}", user.id);
        // The lock on the user's row orders this against a password change or
        // a status change (`MySqlUserDaoImpl::update`), which ends the user's
        // sessions under the same lock: either it sees this session, or this
        // sees the changed account.
        let mut tx = self.pool.inner().begin().await?;
        let current: Option<(String, String)> =
            sqlx::query_as("SELECT password_hash, status FROM users WHERE id = ? FOR UPDATE")
                .bind(user.id.to_string())
                .fetch_optional(&mut *tx)
                .await?;
        if current != Some((user.password_hash.clone(), user.status.to_string())) {
            return Ok(false);
        }
        sqlx::query(
            r"
            INSERT INTO oauth_tokens (id, user_id, token_hash, family_id, device_id, user_agent,
                                      ip_address, expires_at, created_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
            ",
        )
        .bind(session.id.to_string())
        .bind(session.user_id.to_string())
        .bind(&session.token_hash)
        .bind(&session.family_id)
        .bind(&session.device_id)
        .bind(&session.user_agent)
        .bind(&session.ip_address)
        .bind(session.expires_at)
        .bind(session.created_at)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        self.remove_expired(user.id).await;
        Ok(true)
    }

    async fn rotate(&self, rotation: &TokenRotation) -> ArcanaResult<bool> {
        debug!("MySQL DAO: rotate session {}", rotation.session_id);
        let now = Utc::now();
        let result = sqlx::query(
            r"
            UPDATE oauth_tokens
            SET token_hash = ?, expires_at = ?, last_used_at = ?
            WHERE family_id = ? AND user_id = ? AND token_hash = ?
              AND revoked = FALSE AND expires_at > ?
            ",
        )
        .bind(&rotation.next_hash)
        .bind(rotation.expires_at)
        .bind(now)
        .bind(&rotation.session_id)
        .bind(rotation.user_id.to_string())
        .bind(&rotation.presented_hash)
        .bind(now)
        .execute(self.pool.inner())
        .await?;
        Ok(result.rows_affected() > 0)
    }

    async fn revoke_unless_rotated_after(
        &self,
        user_id: UserId,
        session_id: &str,
        rotated_after: DateTime<Utc>,
    ) -> ArcanaResult<bool> {
        let result = sqlx::query(
            r"
            UPDATE oauth_tokens SET revoked = TRUE, revoked_at = ?
            WHERE family_id = ? AND user_id = ? AND revoked = FALSE
              AND (last_used_at IS NULL OR last_used_at < ?)
            ",
        )
        .bind(Utc::now())
        .bind(session_id)
        .bind(user_id.to_string())
        .bind(rotated_after)
        .execute(self.pool.inner())
        .await?;
        Ok(result.rows_affected() > 0)
    }

    async fn revoke(&self, user_id: UserId, session_id: &str) -> ArcanaResult<u64> {
        debug!("MySQL DAO: revoke session {session_id}");
        let result = sqlx::query(
            "UPDATE oauth_tokens SET revoked = TRUE, revoked_at = ? WHERE family_id = ? AND user_id = ? AND revoked = FALSE",
        )
        .bind(Utc::now())
        .bind(session_id)
        .bind(user_id.to_string())
        .execute(self.pool.inner())
        .await?;
        Ok(result.rows_affected())
    }

    async fn revoke_all(&self, user_id: UserId) -> ArcanaResult<u64> {
        debug!("MySQL DAO: revoke all sessions of user {user_id}");
        let result = sqlx::query(
            "UPDATE oauth_tokens SET revoked = TRUE, revoked_at = ? WHERE user_id = ? AND revoked = FALSE",
        )
        .bind(Utc::now())
        .bind(user_id.to_string())
        .execute(self.pool.inner())
        .await?;
        Ok(result.rows_affected())
    }
}

impl std::fmt::Debug for MySqlSessionDaoImpl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MySqlSessionDaoImpl").finish_non_exhaustive()
    }
}
