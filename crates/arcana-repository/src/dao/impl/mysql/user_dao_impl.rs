//! `MySQL` `UserDao` implementation.
//!
//! Low-level data access for the `users` table via `SQLx`.
//! Implements [`UserDao`] — the DAO layer directly beneath [`UserRepositoryImpl`].
//!
//! [`UserDao`]: crate::dao::UserDao
//! [`UserRepositoryImpl`]: crate::UserRepositoryImpl

use crate::{dao::UserDao, DatabasePoolInterface};
use crate::sql_convert::{count_to_u64, to_sql_bigint};
use arcana_core::{ArcanaError, ArcanaResult, Page, PageRequest, UserId};
use arcana_core::{Email, User, UserRole, UserStatus};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use shaku::Component;
use sqlx::{FromRow, MySqlTransaction};
use std::sync::Arc;
use tracing::debug;
use uuid::Uuid;

/// `MySQL` implementation of [`UserDao`].
///
/// Connects directly to a `MySQL` database via an `SQLx` connection pool.
/// In the 4-layer hierarchy this is the DAO Impl:
///
/// ```text
/// Service → Repository Interface → UserRepositoryImpl → UserDao → MySqlUserDaoImpl → MySQL
/// ```
#[derive(Component, Clone)]
#[shaku(interface = UserDao)]
pub struct MySqlUserDaoImpl {
    #[shaku(inject)]
    pool: Arc<dyn DatabasePoolInterface>,
}

impl MySqlUserDaoImpl {
    /// Creates a new `MySqlUserDaoImpl`.
    #[must_use]
    pub fn new(pool: Arc<dyn DatabasePoolInterface>) -> Self {
        Self { pool }
    }
}

/// Database row representation of a user.
#[derive(Debug, FromRow)]
struct UserRow {
    id: String,
    username: String,
    email: String,
    password_hash: String,
    first_name: Option<String>,
    last_name: Option<String>,
    role: String,
    status: String,
    email_verified: bool,
    avatar_url: Option<String>,
    last_login_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TryFrom<UserRow> for User {
    type Error = ArcanaError;

    fn try_from(row: UserRow) -> Result<Self, Self::Error> {
        let id = Uuid::parse_str(&row.id)
            .map_err(|e| ArcanaError::Internal(format!("Invalid UUID in database: {e}")))?;

        Ok(User {
            id: UserId::from_uuid(id),
            username: row.username,
            email: Email::new_unchecked(row.email),
            password_hash: row.password_hash,
            first_name: row.first_name,
            last_name: row.last_name,
            role: parse_role(&row.role),
            status: parse_status(&row.status),
            email_verified: row.email_verified,
            avatar_url: row.avatar_url,
            last_login_at: row.last_login_at,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

fn parse_role(s: &str) -> UserRole {
    match s.to_lowercase().as_str() {
        "admin" => UserRole::Admin,
        "moderator" => UserRole::Moderator,
        "superadmin" => UserRole::SuperAdmin,
        _ => UserRole::User,
    }
}

fn parse_status(s: &str) -> UserStatus {
    match s.to_lowercase().as_str() {
        "pending_verification" => UserStatus::PendingVerification,
        "suspended" => UserStatus::Suspended,
        "locked" => UserStatus::Locked,
        "deleted" => UserStatus::Deleted,
        _ => UserStatus::Active,
    }
}

#[async_trait]
impl UserDao for MySqlUserDaoImpl {
    async fn find_by_id(&self, id: UserId) -> ArcanaResult<Option<User>> {
        debug!("MySQL DAO: find_by_id {}", id);
        let row = sqlx::query_as::<_, UserRow>(
            r"
            SELECT id, username, email, password_hash, first_name, last_name,
                   role, status, email_verified, avatar_url, last_login_at,
                   created_at, updated_at
            FROM users WHERE id = ? AND status != 'deleted'
            ",
        )
        .bind(id.into_inner().to_string())
        .fetch_optional(self.pool.inner())
        .await?;
        row.map(User::try_from).transpose()
    }

    async fn find_by_username(&self, username: &str) -> ArcanaResult<Option<User>> {
        debug!("MySQL DAO: find_by_username {}", username);
        let row = sqlx::query_as::<_, UserRow>(
            r"
            SELECT id, username, email, password_hash, first_name, last_name,
                   role, status, email_verified, avatar_url, last_login_at,
                   created_at, updated_at
            FROM users WHERE username = ? AND status != 'deleted'
            ",
        )
        .bind(username)
        .fetch_optional(self.pool.inner())
        .await?;
        row.map(User::try_from).transpose()
    }

    async fn find_by_email(&self, email: &str) -> ArcanaResult<Option<User>> {
        debug!("MySQL DAO: find_by_email {}", email);
        let row = sqlx::query_as::<_, UserRow>(
            r"
            SELECT id, username, email, password_hash, first_name, last_name,
                   role, status, email_verified, avatar_url, last_login_at,
                   created_at, updated_at
            FROM users WHERE LOWER(email) = LOWER(?) AND status != 'deleted'
            ",
        )
        .bind(email)
        .fetch_optional(self.pool.inner())
        .await?;
        row.map(User::try_from).transpose()
    }

    async fn find_by_username_or_email(&self, identifier: &str) -> ArcanaResult<Option<User>> {
        debug!("MySQL DAO: find_by_username_or_email {}", identifier);
        let row = sqlx::query_as::<_, UserRow>(
            r"
            SELECT id, username, email, password_hash, first_name, last_name,
                   role, status, email_verified, avatar_url, last_login_at,
                   created_at, updated_at
            FROM users
            WHERE (username = ? OR LOWER(email) = LOWER(?)) AND status != 'deleted'
            LIMIT 1
            ",
        )
        .bind(identifier)
        .bind(identifier)
        .fetch_optional(self.pool.inner())
        .await?;
        row.map(User::try_from).transpose()
    }

    async fn exists_by_username(&self, username: &str) -> ArcanaResult<bool> {
        let result: Option<i32> =
            sqlx::query_scalar("SELECT 1 FROM users WHERE username = ? LIMIT 1")
                .bind(username)
                .fetch_optional(self.pool.inner())
                .await?;
        Ok(result.is_some())
    }

    async fn exists_by_email(&self, email: &str) -> ArcanaResult<bool> {
        let result: Option<i32> =
            sqlx::query_scalar("SELECT 1 FROM users WHERE LOWER(email) = LOWER(?) LIMIT 1")
                .bind(email)
                .fetch_optional(self.pool.inner())
                .await?;
        Ok(result.is_some())
    }

    async fn find_all(&self, page: PageRequest) -> ArcanaResult<Page<User>> {
        debug!("MySQL DAO: find_all page={} size={}", page.page, page.size);
        let total: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE status != 'deleted'")
                .fetch_one(self.pool.inner())
                .await?;

        let rows = sqlx::query_as::<_, UserRow>(
            r"
            SELECT id, username, email, password_hash, first_name, last_name,
                   role, status, email_verified, avatar_url, last_login_at,
                   created_at, updated_at
            FROM users WHERE status != 'deleted'
            ORDER BY created_at DESC
            LIMIT ? OFFSET ?
            ",
        )
        .bind(to_sql_bigint(page.limit()))
        .bind(to_sql_bigint(page.offset()))
        .fetch_all(self.pool.inner())
        .await?;

        let users: Vec<User> = rows.into_iter().map(User::try_from).collect::<Result<_, _>>()?;
        Ok(Page::new(users, page.page, page.size, count_to_u64(total)))
    }

    async fn find_by_role(&self, role: UserRole, page: PageRequest) -> ArcanaResult<Page<User>> {
        debug!("MySQL DAO: find_by_role {:?}", role);
        let role_str = role.to_string();
        let total: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM users WHERE role = ? AND status != 'deleted'",
        )
        .bind(&role_str)
        .fetch_one(self.pool.inner())
        .await?;

        let rows = sqlx::query_as::<_, UserRow>(
            r"
            SELECT id, username, email, password_hash, first_name, last_name,
                   role, status, email_verified, avatar_url, last_login_at,
                   created_at, updated_at
            FROM users WHERE role = ? AND status != 'deleted'
            ORDER BY created_at DESC
            LIMIT ? OFFSET ?
            ",
        )
        .bind(&role_str)
        .bind(to_sql_bigint(page.limit()))
        .bind(to_sql_bigint(page.offset()))
        .fetch_all(self.pool.inner())
        .await?;

        let users: Vec<User> = rows.into_iter().map(User::try_from).collect::<Result<_, _>>()?;
        Ok(Page::new(users, page.page, page.size, count_to_u64(total)))
    }

    async fn save(&self, user: &User) -> ArcanaResult<User> {
        debug!("MySQL DAO: save user {}", user.username);
        let id_str = user.id.into_inner().to_string();
        sqlx::query(
            r"
            INSERT INTO users (id, username, email, password_hash, first_name, last_name,
                              role, status, email_verified, avatar_url, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            ",
        )
        .bind(&id_str)
        .bind(&user.username)
        .bind(user.email.as_str())
        .bind(&user.password_hash)
        .bind(&user.first_name)
        .bind(&user.last_name)
        .bind(user.role.to_string())
        .bind(user.status.to_string())
        .bind(user.email_verified)
        .bind(&user.avatar_url)
        .bind(user.created_at)
        .bind(user.updated_at)
        .execute(self.pool.inner())
        .await?;

        self.find_by_id(user.id)
            .await?
            .ok_or_else(|| ArcanaError::Internal("Failed to fetch inserted user".to_string()))
    }

    async fn update(&self, user: &User) -> ArcanaResult<User> {
        debug!("MySQL DAO: update user {}", user.id);
        let id_str = user.id.into_inner().to_string();
        let mut tx = self.pool.inner().begin().await?;
        let password_before = lock_user(&mut tx, user.id).await?;
        sqlx::query(
            r"
            UPDATE users
            SET username = ?, email = ?, password_hash = ?, first_name = ?,
                last_name = ?, role = ?, status = ?, email_verified = ?,
                avatar_url = ?, last_login_at = ?, updated_at = ?
            WHERE id = ?
            ",
        )
        .bind(&user.username)
        .bind(user.email.as_str())
        .bind(&user.password_hash)
        .bind(&user.first_name)
        .bind(&user.last_name)
        .bind(user.role.to_string())
        .bind(user.status.to_string())
        .bind(user.email_verified)
        .bind(&user.avatar_url)
        .bind(user.last_login_at)
        .bind(user.updated_at)
        .bind(&id_str)
        .execute(&mut *tx)
        .await?;
        let password_changed = password_before.is_some_and(|before| before != user.password_hash);
        if password_changed || !user.status.can_login() {
            end_sessions(&mut tx, user.id).await?;
        }
        tx.commit().await?;

        self.find_by_id(user.id)
            .await?
            .ok_or_else(|| ArcanaError::Internal("Failed to fetch updated user".to_string()))
    }

    async fn delete(&self, id: UserId) -> ArcanaResult<bool> {
        debug!("MySQL DAO: soft delete user {}", id);
        let mut tx = self.pool.inner().begin().await?;
        let result = sqlx::query(
            "UPDATE users SET status = 'deleted', updated_at = NOW() WHERE id = ?",
        )
        .bind(id.into_inner().to_string())
        .execute(&mut *tx)
        .await?;
        end_sessions(&mut tx, id).await?;
        tx.commit().await?;
        Ok(result.rows_affected() > 0)
    }

    async fn count(&self) -> ArcanaResult<u64> {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE status != 'deleted'")
                .fetch_one(self.pool.inner())
                .await?;
        Ok(count_to_u64(count))
    }

    async fn count_by_role(&self, role: UserRole) -> ArcanaResult<u64> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM users WHERE role = ? AND status != 'deleted'",
        )
        .bind(role.to_string())
        .fetch_one(self.pool.inner())
        .await?;
        Ok(count_to_u64(count))
    }
}

/// Locks the user's row until the transaction ends and returns the password
/// hash it holds. `MySqlSessionDaoImpl::save` takes the same lock, so a sign-in
/// with the old password cannot slip in a session next to the change.
async fn lock_user(tx: &mut MySqlTransaction<'_>, id: UserId) -> ArcanaResult<Option<String>> {
    Ok(sqlx::query_scalar("SELECT password_hash FROM users WHERE id = ? FOR UPDATE")
        .bind(id.to_string())
        .fetch_optional(&mut **tx)
        .await?)
}

/// Ends the user's sessions in the transaction that changes the account, so
/// that no refresh token outlives the password or the account it was issued for.
async fn end_sessions(tx: &mut MySqlTransaction<'_>, id: UserId) -> ArcanaResult<()> {
    sqlx::query("UPDATE oauth_tokens SET revoked = TRUE, revoked_at = ? WHERE user_id = ? AND revoked = FALSE")
        .bind(Utc::now())
        .bind(id.to_string())
        .execute(&mut **tx)
        .await?;
    Ok(())
}

impl std::fmt::Debug for MySqlUserDaoImpl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MySqlUserDaoImpl").finish_non_exhaustive()
    }
}
