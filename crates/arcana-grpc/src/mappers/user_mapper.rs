//! User messages <-> user DTOs.

use super::non_empty;
use arcana_core::{ArcanaError, ArcanaResult, PageRequest, UserId};
use arcana_proto::convert::{
    page_request_to_proto, role_from_proto, role_to_proto, status_from_proto, status_to_proto,
    timestamp_from_proto, timestamp_to_proto,
};
use arcana_proto::{common, user};
use arcana_service::dto::{
    CreateUserRequest, UpdateUserRequest, UpdateUserRoleRequest, UpdateUserStatusRequest,
    UserListResponse, UserResponse,
};
use chrono::{DateTime, Utc};
use tonic::Status;
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Server side: message -> DTO -> message
// ---------------------------------------------------------------------------

/// Parses the user ID of a request.
///
/// # Errors
///
/// Returns `INVALID_ARGUMENT` if `id` is not a UUID.
pub fn parse_user_id(id: &str) -> Result<UserId, Status> {
    Uuid::parse_str(id)
        .map(UserId::from)
        .map_err(|e| Status::invalid_argument(format!("Invalid user ID: {e}")))
}

/// Page of a list request (the default page if none is given).
#[must_use]
pub fn page_request_from_proto(page: Option<common::PageRequest>) -> PageRequest {
    page.map_or_else(PageRequest::default, |p| {
        PageRequest::new(usize::try_from(p.page).unwrap_or(0), usize::try_from(p.size).unwrap_or(0))
    })
}

/// Create message → DTO.
#[must_use]
pub fn create_user_from_proto(req: user::CreateUserRequest) -> CreateUserRequest {
    CreateUserRequest {
        username: req.username,
        email: req.email,
        password: req.password,
        first_name: non_empty(req.first_name),
        last_name: non_empty(req.last_name),
    }
}

/// Update message → DTO.
#[must_use]
pub fn update_user_from_proto(req: user::UpdateUserRequest) -> UpdateUserRequest {
    UpdateUserRequest {
        first_name: non_empty(req.first_name),
        last_name: non_empty(req.last_name),
        avatar_url: non_empty(req.avatar_url),
    }
}

/// Role change message → DTO.
#[must_use]
pub fn update_role_from_proto(req: &user::UpdateUserRoleRequest) -> UpdateUserRoleRequest {
    UpdateUserRoleRequest { role: role_from_proto(req.role()) }
}

/// Status change message → DTO.
#[must_use]
pub fn update_status_from_proto(req: user::UpdateUserStatusRequest) -> UpdateUserStatusRequest {
    UpdateUserStatusRequest {
        status: status_from_proto(req.status()),
        reason: non_empty(req.reason),
    }
}

/// User DTO → message.
#[must_use]
pub fn user_to_proto(user: &UserResponse) -> user::User {
    user::User {
        id: user.id.to_string(),
        username: user.username.clone(),
        email: user.email.clone(),
        first_name: user.first_name.clone(),
        last_name: user.last_name.clone(),
        role: role_to_proto(user.role) as i32,
        status: status_to_proto(user.status) as i32,
        email_verified: user.email_verified,
        avatar_url: user.avatar_url.clone(),
        last_login_at: user.last_login_at.map(timestamp_to_proto),
        created_at: Some(timestamp_to_proto(user.created_at)),
        updated_at: Some(timestamp_to_proto(user.created_at)), // the DTO has no updated_at
    }
}

/// User DTO → the reply of every call that returns one user.
#[must_use]
pub fn user_reply(user: &UserResponse) -> user::UserResponse {
    user::UserResponse { user: Some(user_to_proto(user)) }
}

/// User page → list reply.
#[must_use]
pub fn user_list_to_proto(list: &UserListResponse) -> user::ListUsersResponse {
    let last_page = usize::try_from(list.total_pages.saturating_sub(1)).unwrap_or(usize::MAX);
    user::ListUsersResponse {
        users: list.users.iter().map(user_to_proto).collect(),
        page_info: Some(common::PageInfo {
            page: i32::try_from(list.page).unwrap_or(i32::MAX),
            size: i32::try_from(list.size).unwrap_or(i32::MAX),
            total_elements: i64::try_from(list.total_elements).unwrap_or(i64::MAX),
            total_pages: i64::try_from(list.total_pages).unwrap_or(i64::MAX),
            first: list.page == 0,
            last: list.page >= last_page,
        }),
    }
}

// ---------------------------------------------------------------------------
// Client side: DTO -> message -> DTO
// ---------------------------------------------------------------------------

/// Create DTO → message.
#[must_use]
pub fn create_user_to_proto(request: CreateUserRequest) -> user::CreateUserRequest {
    user::CreateUserRequest {
        username: request.username,
        email: request.email,
        password: request.password,
        first_name: request.first_name,
        last_name: request.last_name,
    }
}

/// Update DTO → message.
#[must_use]
pub fn update_user_to_proto(id: UserId, request: UpdateUserRequest) -> user::UpdateUserRequest {
    user::UpdateUserRequest {
        user_id: id.to_string(),
        first_name: request.first_name,
        last_name: request.last_name,
        avatar_url: request.avatar_url,
    }
}

/// Role change DTO → message.
#[must_use]
pub fn update_role_to_proto(id: UserId, request: &UpdateUserRoleRequest) -> user::UpdateUserRoleRequest {
    user::UpdateUserRoleRequest {
        user_id: id.to_string(),
        role: role_to_proto(request.role) as i32,
    }
}

/// Status change DTO → message.
#[must_use]
pub fn update_status_to_proto(id: UserId, request: UpdateUserStatusRequest) -> user::UpdateUserStatusRequest {
    user::UpdateUserStatusRequest {
        user_id: id.to_string(),
        status: status_to_proto(request.status) as i32,
        reason: request.reason,
    }
}

/// Page request → list message.
#[must_use]
pub fn list_users_to_proto(page: &PageRequest) -> user::ListUsersRequest {
    user::ListUsersRequest { page: Some(page_request_to_proto(page)), role_filter: None }
}

/// Message → user DTO. An unusable ID or date is replaced, never an error.
#[must_use]
pub fn user_from_proto(user: &user::User) -> UserResponse {
    UserResponse {
        id: UserId::parse(&user.id).unwrap_or_else(|_| UserId::new()),
        username: user.username.clone(),
        email: user.email.clone(),
        first_name: user.first_name.clone(),
        last_name: user.last_name.clone(),
        role: role_from_proto(user.role()),
        status: status_from_proto(user.status()),
        email_verified: user.email_verified,
        avatar_url: user.avatar_url.clone(),
        last_login_at: user.last_login_at.as_ref().map(timestamp_or_now),
        created_at: user.created_at.as_ref().map_or_else(Utc::now, timestamp_or_now),
    }
}

fn timestamp_or_now(ts: &common::Timestamp) -> DateTime<Utc> {
    timestamp_from_proto(ts).unwrap_or_else(Utc::now)
}

/// The user in a reply to a call about user `id`.
///
/// # Errors
///
/// Returns `ArcanaError::NotFound` for `id` if the reply carries no user.
pub fn user_from_reply(reply: &user::UserResponse, id: impl ToString) -> ArcanaResult<UserResponse> {
    reply
        .user
        .as_ref()
        .map(user_from_proto)
        .ok_or_else(|| ArcanaError::not_found("User", id))
}

/// List reply → user page.
#[must_use]
pub fn user_list_from_proto(reply: &user::ListUsersResponse) -> UserListResponse {
    let page_info = reply.page_info.unwrap_or_default();
    UserListResponse {
        users: reply.users.iter().map(user_from_proto).collect(),
        page: usize::try_from(page_info.page).unwrap_or(0),
        size: usize::try_from(page_info.size).unwrap_or(0),
        total_elements: u64::try_from(page_info.total_elements).unwrap_or(0),
        total_pages: u64::try_from(page_info.total_pages).unwrap_or(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcana_core::{UserRole, UserStatus};
    use tonic::Code;

    fn user() -> UserResponse {
        UserResponse {
            id: UserId::new(),
            username: "alice".into(),
            email: "alice@example.com".into(),
            first_name: Some("Alice".into()),
            last_name: None,
            role: UserRole::Moderator,
            status: UserStatus::Suspended,
            email_verified: true,
            avatar_url: Some("https://example.com/a.png".into()),
            last_login_at: Some(DateTime::from_timestamp(1_700_000_000, 5).unwrap()),
            created_at: DateTime::from_timestamp(1_600_000_000, 7).unwrap(),
        }
    }

    #[test]
    fn a_user_survives_the_round_trip() {
        let sent = user();
        let received = user_from_reply(&user_reply(&sent), sent.id).unwrap();
        assert_eq!(serde_json::to_value(&received).unwrap(), serde_json::to_value(&sent).unwrap());
    }

    #[test]
    fn a_reply_without_a_user_is_not_found() {
        let err = user_from_reply(&user::UserResponse { user: None }, "alice").unwrap_err();
        assert!(matches!(err, ArcanaError::NotFound { resource_type: "User", id } if id == "alice"));
    }

    #[test]
    fn unusable_id_and_dates_are_replaced() {
        let before = Utc::now();
        let mut message = user_to_proto(&user());
        message.id = "not-a-uuid".into();
        message.last_login_at = Some(common::Timestamp { seconds: 1, nanos: -1 });
        message.created_at = None;

        let user = user_from_proto(&message);
        assert!(user.last_login_at.unwrap() >= before);
        assert!(user.created_at >= before);
        assert_eq!(user.username, "alice");
    }

    #[test]
    fn list_reply_marks_first_and_last_page() {
        let list = |page, total_pages| UserListResponse {
            users: vec![user()],
            page,
            size: 10,
            total_elements: 21,
            total_pages,
        };
        let flags = |list: &UserListResponse| {
            let info = user_list_to_proto(list).page_info.unwrap();
            (info.first, info.last)
        };
        assert_eq!(flags(&list(0, 3)), (true, false));
        assert_eq!(flags(&list(1, 3)), (false, false));
        assert_eq!(flags(&list(2, 3)), (false, true));
        assert_eq!(flags(&list(0, 0)), (true, true));

        let back = user_list_from_proto(&user_list_to_proto(&list(1, 3)));
        assert_eq!((back.page, back.size, back.total_elements, back.total_pages), (1, 10, 21, 3));
        assert_eq!(back.users.len(), 1);
    }

    #[test]
    fn a_missing_page_means_the_default_page() {
        let default = PageRequest::default();
        let page = page_request_from_proto(None);
        assert_eq!((page.page, page.size), (default.page, default.size));

        let page = page_request_from_proto(list_users_to_proto(&PageRequest::new(2, 30)).page);
        assert_eq!((page.page, page.size), (2, 30));
    }

    #[test]
    fn empty_strings_mean_not_given() {
        let create = create_user_from_proto(user::CreateUserRequest {
            username: "bob".into(),
            email: "bob@example.com".into(),
            password: "pw".into(),
            first_name: Some(String::new()),
            last_name: Some("B".into()),
        });
        assert_eq!((create.first_name, create.last_name.as_deref()), (None, Some("B")));

        let update = update_user_from_proto(user::UpdateUserRequest {
            user_id: String::new(),
            first_name: Some("Bob".into()),
            last_name: None,
            avatar_url: Some(String::new()),
        });
        assert_eq!((update.first_name.as_deref(), update.last_name, update.avatar_url), (Some("Bob"), None, None));
    }

    #[test]
    fn requests_survive_the_round_trip() {
        let id = UserId::new();

        let create = create_user_from_proto(create_user_to_proto(CreateUserRequest {
            username: "bob".into(),
            email: "bob@example.com".into(),
            password: "pw".into(),
            first_name: Some("Bob".into()),
            last_name: None,
        }));
        assert_eq!((create.username.as_str(), create.email.as_str(), create.password.as_str()), ("bob", "bob@example.com", "pw"));
        assert_eq!((create.first_name.as_deref(), create.last_name), (Some("Bob"), None));

        let update = update_user_to_proto(
            id,
            UpdateUserRequest { first_name: None, last_name: Some("B".into()), avatar_url: Some("u".into()) },
        );
        assert_eq!(parse_user_id(&update.user_id).unwrap(), id);
        let update = update_user_from_proto(update);
        assert_eq!((update.last_name.as_deref(), update.avatar_url.as_deref()), (Some("B"), Some("u")));

        let role = update_role_to_proto(id, &UpdateUserRoleRequest { role: UserRole::Admin });
        assert_eq!(update_role_from_proto(&role).role, UserRole::Admin);

        let status = update_status_to_proto(
            id,
            UpdateUserStatusRequest { status: UserStatus::Locked, reason: Some("why".into()) },
        );
        let status = update_status_from_proto(status);
        assert_eq!((status.status, status.reason.as_deref()), (UserStatus::Locked, Some("why")));
    }

    #[test]
    fn an_id_that_is_not_a_uuid_is_refused() {
        assert_eq!(parse_user_id("7").unwrap_err().code(), Code::InvalidArgument);
    }
}
