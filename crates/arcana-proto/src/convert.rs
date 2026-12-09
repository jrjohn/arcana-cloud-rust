//! The single place where domain types and protobuf types are converted.
//!
//! Both sides of every gRPC hop (the repository server, the remote repository
//! client, the user/auth gRPC services and clients) use these functions, so a
//! field added to the domain cannot be mapped on one side and forgotten on the
//! other.

use crate::{common, repository, user as user_proto};
use arcana_core::{ArcanaError, Email, Page, User, UserId, UserRole, UserStatus};
use chrono::{DateTime, Utc};
use tonic::{Code, Status};

// ---------------------------------------------------------------------------
// Enums
// ---------------------------------------------------------------------------

/// Domain role → proto role.
#[must_use]
pub const fn role_to_proto(role: UserRole) -> user_proto::UserRole {
    match role {
        UserRole::User => user_proto::UserRole::User,
        UserRole::Moderator => user_proto::UserRole::Moderator,
        UserRole::Admin => user_proto::UserRole::Admin,
        UserRole::SuperAdmin => user_proto::UserRole::SuperAdmin,
    }
}

/// Proto role → domain role (`Unspecified` becomes `User`).
#[must_use]
pub const fn role_from_proto(role: user_proto::UserRole) -> UserRole {
    match role {
        user_proto::UserRole::User | user_proto::UserRole::Unspecified => UserRole::User,
        user_proto::UserRole::Moderator => UserRole::Moderator,
        user_proto::UserRole::Admin => UserRole::Admin,
        user_proto::UserRole::SuperAdmin => UserRole::SuperAdmin,
    }
}

/// Raw proto role value → domain role (unknown values become `User`).
#[must_use]
pub fn role_from_i32(role: i32) -> UserRole {
    role_from_proto(user_proto::UserRole::try_from(role).unwrap_or(user_proto::UserRole::User))
}

/// Domain status → proto status.
#[must_use]
pub const fn status_to_proto(status: UserStatus) -> user_proto::UserStatus {
    match status {
        UserStatus::PendingVerification => user_proto::UserStatus::PendingVerification,
        UserStatus::Active => user_proto::UserStatus::Active,
        UserStatus::Suspended => user_proto::UserStatus::Suspended,
        UserStatus::Locked => user_proto::UserStatus::Locked,
        UserStatus::Deleted => user_proto::UserStatus::Deleted,
    }
}

/// Proto status → domain status (`Unspecified` becomes `PendingVerification`).
#[must_use]
pub const fn status_from_proto(status: user_proto::UserStatus) -> UserStatus {
    match status {
        user_proto::UserStatus::Unspecified | user_proto::UserStatus::PendingVerification => {
            UserStatus::PendingVerification
        }
        user_proto::UserStatus::Active => UserStatus::Active,
        user_proto::UserStatus::Suspended => UserStatus::Suspended,
        user_proto::UserStatus::Locked => UserStatus::Locked,
        user_proto::UserStatus::Deleted => UserStatus::Deleted,
    }
}

/// Raw proto status value → domain status (unknown values become `Active`).
#[must_use]
pub fn status_from_i32(status: i32) -> UserStatus {
    status_from_proto(
        user_proto::UserStatus::try_from(status).unwrap_or(user_proto::UserStatus::Active),
    )
}

// ---------------------------------------------------------------------------
// Timestamps / paging
// ---------------------------------------------------------------------------

/// `DateTime<Utc>` → proto timestamp.
#[must_use]
pub fn timestamp_to_proto(dt: DateTime<Utc>) -> common::Timestamp {
    common::Timestamp {
        seconds: dt.timestamp(),
        nanos: i32::try_from(dt.timestamp_subsec_nanos()).unwrap_or(i32::MAX),
    }
}

/// Proto timestamp → `DateTime<Utc>` (`None` if out of range).
#[must_use]
pub fn timestamp_from_proto(ts: &common::Timestamp) -> Option<DateTime<Utc>> {
    DateTime::from_timestamp(ts.seconds, u32::try_from(ts.nanos).ok()?)
}

/// Domain page metadata → proto page info.
#[must_use]
pub fn page_info_to_proto<T>(page: &Page<T>) -> common::PageInfo {
    common::PageInfo {
        page: i32::try_from(page.info.page).unwrap_or(i32::MAX),
        size: i32::try_from(page.info.size).unwrap_or(i32::MAX),
        total_elements: i64::try_from(page.info.total_elements).unwrap_or(i64::MAX),
        total_pages: i64::try_from(page.info.total_pages).unwrap_or(i64::MAX),
        first: page.info.first,
        last: page.info.last,
    }
}

/// Domain page request → proto page request.
#[must_use]
pub fn page_request_to_proto(page: &arcana_core::PageRequest) -> common::PageRequest {
    common::PageRequest {
        page: i32::try_from(page.page).unwrap_or(i32::MAX),
        size: i32::try_from(page.size).unwrap_or(i32::MAX),
    }
}

// ---------------------------------------------------------------------------
// User <-> repository::UserData
// ---------------------------------------------------------------------------

/// Domain user → repository wire format (includes the password hash; only used
/// between the service tier and the repository tier).
#[must_use]
pub fn user_to_data(user: &User) -> repository::UserData {
    repository::UserData {
        id: user.id.to_string(),
        username: user.username.clone(),
        email: user.email.as_str().to_string(),
        password_hash: user.password_hash.clone(),
        first_name: user.first_name.clone(),
        last_name: user.last_name.clone(),
        role: role_to_proto(user.role) as i32,
        status: status_to_proto(user.status) as i32,
        email_verified: user.email_verified,
        avatar_url: user.avatar_url.clone(),
        last_login_at: user.last_login_at.map(timestamp_to_proto),
        created_at: Some(timestamp_to_proto(user.created_at)),
        updated_at: Some(timestamp_to_proto(user.updated_at)),
    }
}

/// Repository wire format → domain user.
#[must_use]
pub fn user_from_data(user: &repository::UserData) -> User {
    User {
        id: UserId::parse(&user.id).unwrap_or_else(|_| UserId::new()),
        username: user.username.clone(),
        email: Email::new_unchecked(user.email.clone()),
        password_hash: user.password_hash.clone(),
        first_name: user.first_name.clone(),
        last_name: user.last_name.clone(),
        role: role_from_i32(user.role),
        status: status_from_i32(user.status),
        email_verified: user.email_verified,
        avatar_url: user.avatar_url.clone(),
        last_login_at: user.last_login_at.as_ref().and_then(timestamp_from_proto),
        created_at: user
            .created_at
            .as_ref()
            .and_then(timestamp_from_proto)
            .unwrap_or_else(Utc::now),
        updated_at: user
            .updated_at
            .as_ref()
            .and_then(timestamp_from_proto)
            .unwrap_or_else(Utc::now),
    }
}

/// Domain page of users → repository list result.
#[must_use]
pub fn user_page_to_result(page: &Page<User>) -> repository::UserListResult {
    repository::UserListResult {
        users: page.content.iter().map(user_to_data).collect(),
        page_info: Some(page_info_to_proto(page)),
    }
}

/// Repository list result → domain page of users.
#[must_use]
pub fn user_page_from_result(result: &repository::UserListResult) -> Page<User> {
    let page_info = result.page_info.unwrap_or_default();
    Page::new(
        result.users.iter().map(user_from_data).collect(),
        usize::try_from(page_info.page).unwrap_or(0),
        usize::try_from(page_info.size).unwrap_or(0),
        u64::try_from(page_info.total_elements).unwrap_or(0),
    )
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Domain error → gRPC status (server side).
///
/// Infrastructure failures (database, cache, external service) become
/// `UNAVAILABLE` and timeouts become `DEADLINE_EXCEEDED`, so the calling tier
/// can tell a transient failure (worth retrying, counts against the circuit
/// breaker) from a definitive answer such as `NOT_FOUND`.
#[must_use]
pub fn error_to_status(err: &ArcanaError) -> Status {
    match err {
        ArcanaError::NotFound { .. } => Status::not_found(err.to_string()),
        ArcanaError::Validation(msg) => Status::invalid_argument(msg.clone()),
        ArcanaError::Conflict(msg) => Status::already_exists(msg.clone()),
        ArcanaError::InvalidCredentials => Status::unauthenticated(err.to_string()),
        ArcanaError::Forbidden(msg) => Status::permission_denied(msg.clone()),
        ArcanaError::Database(_)
        | ArcanaError::Cache(_)
        | ArcanaError::ExternalService { .. }
        | ArcanaError::CircuitBreakerOpen(_) => Status::unavailable(err.to_string()),
        ArcanaError::Timeout(_) => Status::deadline_exceeded(err.to_string()),
        ArcanaError::RateLimitExceeded => Status::resource_exhausted(err.to_string()),
        _ => Status::internal(err.to_string()),
    }
}

/// gRPC status → domain error (client side).
///
/// Transport-level and transient codes (`UNAVAILABLE`, `RESOURCE_EXHAUSTED`,
/// `ABORTED`) become [`ArcanaError::ExternalService`] and `DEADLINE_EXCEEDED`
/// becomes [`ArcanaError::Timeout`] — both retryable and counted by the circuit
/// breaker. Definitive answers keep their meaning and are never retried.
#[must_use]
pub fn error_from_status(service: &str, status: &Status) -> ArcanaError {
    let message = status.message().to_string();
    match status.code() {
        Code::NotFound => ArcanaError::NotFound {
            resource_type: "Resource",
            id: message,
        },
        Code::InvalidArgument => ArcanaError::Validation(message),
        Code::AlreadyExists => ArcanaError::Conflict(message),
        Code::Unauthenticated => ArcanaError::InvalidCredentials,
        Code::PermissionDenied => ArcanaError::Forbidden(message),
        Code::Unavailable | Code::ResourceExhausted | Code::Aborted => ArcanaError::ExternalService {
            service: service.to_string(),
            message,
        },
        Code::DeadlineExceeded => ArcanaError::Timeout(message),
        _ => ArcanaError::Internal(format!("gRPC error from {service}: {message}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_round_trips_through_repository_wire_format() {
        let mut user = User::new(
            "alice".into(),
            Email::new_unchecked("alice@example.com".to_string()),
            "hash".into(),
            Some("Alice".into()),
            None,
        );
        user.role = UserRole::Admin;
        user.status = UserStatus::Locked;
        user.last_login_at = Some(Utc::now());

        let back = user_from_data(&user_to_data(&user));
        assert_eq!(back.id, user.id);
        assert_eq!(back.username, user.username);
        assert_eq!(back.email.as_str(), user.email.as_str());
        assert_eq!(back.password_hash, user.password_hash);
        assert_eq!(back.role, user.role);
        assert_eq!(back.status, user.status);
        assert_eq!(back.created_at, user.created_at);
        assert_eq!(back.last_login_at, user.last_login_at);
    }

    #[test]
    fn every_role_and_status_round_trips() {
        for role in [UserRole::User, UserRole::Moderator, UserRole::Admin, UserRole::SuperAdmin] {
            assert_eq!(role_from_proto(role_to_proto(role)), role);
        }
        for status in [
            UserStatus::PendingVerification,
            UserStatus::Active,
            UserStatus::Suspended,
            UserStatus::Locked,
            UserStatus::Deleted,
        ] {
            assert_eq!(status_from_proto(status_to_proto(status)), status);
        }
    }

    #[test]
    fn transient_failures_survive_the_wire_as_retryable() {
        for err in [
            ArcanaError::Database("down".into()),
            ArcanaError::Timeout("slow".into()),
        ] {
            let back = error_from_status("repository", &error_to_status(&err));
            assert!(back.is_retriable(), "{err:?} became {back:?}");
            assert!(back.should_trip_circuit_breaker(), "{err:?} became {back:?}");
        }
        let nf = error_from_status(
            "repository",
            &error_to_status(&ArcanaError::NotFound { resource_type: "User", id: "1".into() }),
        );
        assert!(!nf.is_retriable());
        assert!(!nf.should_trip_circuit_breaker());
    }
}
