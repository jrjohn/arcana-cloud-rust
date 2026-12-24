//! Authentication messages <-> auth DTOs.

use super::non_empty;
use arcana_core::{ArcanaError, ArcanaResult, UserId, UserRole};
use arcana_proto::auth;
use arcana_proto::convert::{role_from_i32, role_to_proto};
use arcana_security::Claims;
use arcana_service::dto::{AuthResponse, AuthUserInfo, LoginRequest, RegisterRequest};
use chrono::{Duration, Utc};

// ---------------------------------------------------------------------------
// Server side: message -> DTO -> message
// ---------------------------------------------------------------------------

/// Register message → DTO.
#[must_use]
pub fn register_from_proto(req: auth::RegisterRequest) -> RegisterRequest {
    RegisterRequest {
        username: req.username,
        email: req.email,
        password: req.password,
        first_name: non_empty(req.first_name),
        last_name: non_empty(req.last_name),
    }
}

/// Login message → DTO.
#[must_use]
pub fn login_from_proto(req: auth::LoginRequest) -> LoginRequest {
    LoginRequest {
        username_or_email: req.username_or_email,
        password: req.password,
        device_id: non_empty(req.device_id),
    }
}

/// Auth DTO → message.
#[must_use]
pub fn auth_to_proto(response: AuthResponse) -> auth::AuthResponse {
    auth::AuthResponse {
        access_token: response.access_token,
        refresh_token: response.refresh_token,
        token_type: response.token_type,
        expires_in: response.expires_in,
        user: Some(auth::AuthUserInfo {
            id: response.user.id.to_string(),
            username: response.user.username,
            email: response.user.email,
            role: role_to_proto(response.user.role).into(),
            first_name: response.user.first_name,
            last_name: response.user.last_name,
        }),
    }
}

/// Claims of a valid token → validation reply.
#[must_use]
pub fn claims_to_proto(claims: &Claims) -> auth::ValidateTokenResponse {
    auth::ValidateTokenResponse {
        valid: true,
        user_id: claims.user_id().map(|id| id.to_string()),
        username: Some(claims.username.clone()),
        role: Some(role_to_proto(claims.role).into()),
        expires_at: Some(claims.exp),
    }
}

// ---------------------------------------------------------------------------
// Client side: DTO -> message -> DTO
// ---------------------------------------------------------------------------

/// Register DTO → message.
#[must_use]
pub fn register_to_proto(request: RegisterRequest) -> auth::RegisterRequest {
    auth::RegisterRequest {
        username: request.username,
        email: request.email,
        password: request.password,
        first_name: request.first_name,
        last_name: request.last_name,
    }
}

/// Login DTO → message.
#[must_use]
pub fn login_to_proto(request: LoginRequest) -> auth::LoginRequest {
    auth::LoginRequest {
        username_or_email: request.username_or_email,
        password: request.password,
        device_id: request.device_id,
    }
}

/// Message → auth DTO.
#[must_use]
pub fn auth_from_proto(response: auth::AuthResponse) -> AuthResponse {
    AuthResponse {
        access_token: response.access_token,
        refresh_token: response.refresh_token,
        token_type: response.token_type,
        expires_in: response.expires_in,
        user: response.user.map_or_else(unknown_user, auth_user_from_proto),
    }
}

fn auth_user_from_proto(user: auth::AuthUserInfo) -> AuthUserInfo {
    AuthUserInfo {
        id: UserId::parse(&user.id).unwrap_or_else(|_| UserId::new()),
        username: user.username,
        email: user.email,
        role: role_from_i32(user.role),
        first_name: user.first_name,
        last_name: user.last_name,
    }
}

/// Stands in when a reply names no user: a fresh ID with the lowest role.
fn unknown_user() -> AuthUserInfo {
    AuthUserInfo {
        id: UserId::new(),
        username: String::new(),
        email: String::new(),
        role: UserRole::User,
        first_name: None,
        last_name: None,
    }
}

/// Validation reply → claims. The reply carries no email, so it is left empty.
///
/// # Errors
///
/// Returns `ArcanaError::InvalidToken` if the token is not valid or the reply
/// carries no usable user ID.
pub fn claims_from_proto(reply: auth::ValidateTokenResponse) -> ArcanaResult<Claims> {
    if !reply.valid {
        return Err(ArcanaError::InvalidToken("Token is not valid".to_string()));
    }
    let user_id = reply
        .user_id
        .and_then(|id| UserId::parse(&id).ok())
        .ok_or_else(|| ArcanaError::InvalidToken("Missing user ID in token".to_string()))?;

    Ok(Claims::new_access(
        user_id,
        reply.username.unwrap_or_default(),
        String::new(),
        reply.role.map_or(UserRole::User, role_from_i32),
        "arcana-cloud".to_string(),
        "arcana-api".to_string(),
        Utc::now() + Duration::seconds(reply.expires_at.unwrap_or(0)),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response() -> AuthResponse {
        AuthResponse {
            access_token: "access".into(),
            refresh_token: "refresh".into(),
            token_type: "Bearer".into(),
            expires_in: 3600,
            user: AuthUserInfo {
                id: UserId::new(),
                username: "alice".into(),
                email: "alice@example.com".into(),
                role: UserRole::Admin,
                first_name: Some("Alice".into()),
                last_name: None,
            },
        }
    }

    #[test]
    fn an_auth_response_survives_the_round_trip() {
        let sent = response();
        let received = auth_from_proto(auth_to_proto(sent.clone()));
        assert_eq!(serde_json::to_value(&received).unwrap(), serde_json::to_value(&sent).unwrap());
    }

    #[test]
    fn a_reply_without_a_user_gets_no_rights() {
        let mut message = auth_to_proto(response());
        message.user = None;
        let user = auth_from_proto(message).user;
        assert_eq!((user.username.as_str(), user.role), ("", UserRole::User));
    }

    #[test]
    fn requests_survive_the_round_trip_and_empty_means_not_given() {
        let register = register_from_proto(register_to_proto(RegisterRequest {
            username: "bob".into(),
            email: "bob@example.com".into(),
            password: "pw".into(),
            first_name: Some("Bob".into()),
            last_name: Some(String::new()),
        }));
        assert_eq!((register.username.as_str(), register.email.as_str(), register.password.as_str()), ("bob", "bob@example.com", "pw"));
        assert_eq!((register.first_name.as_deref(), register.last_name), (Some("Bob"), None));

        let login = login_from_proto(login_to_proto(LoginRequest {
            username_or_email: "bob".into(),
            password: "pw".into(),
            device_id: Some("phone".into()),
        }));
        assert_eq!((login.username_or_email.as_str(), login.password.as_str(), login.device_id.as_deref()), ("bob", "pw", Some("phone")));
    }

    #[test]
    fn claims_keep_user_name_and_role() {
        let id = UserId::new();
        let claims = Claims::new_access(
            id,
            "alice".into(),
            "alice@example.com".into(),
            UserRole::Admin,
            "issuer".into(),
            "audience".into(),
            Utc::now() + Duration::hours(1),
        );
        let received = claims_from_proto(claims_to_proto(&claims)).unwrap();
        assert_eq!(received.user_id(), Some(id));
        assert_eq!((received.username.as_str(), received.email.as_str(), received.role), ("alice", "", UserRole::Admin));
    }

    #[test]
    fn an_invalid_token_or_missing_user_yields_no_claims() {
        let reply = |valid, user_id: Option<&str>| auth::ValidateTokenResponse {
            valid,
            user_id: user_id.map(Into::into),
            username: None,
            role: None,
            expires_at: None,
        };
        let id = UserId::new().to_string();
        for refused in [reply(false, Some(&id)), reply(true, None), reply(true, Some("x"))] {
            assert!(matches!(claims_from_proto(refused), Err(ArcanaError::InvalidToken(_))));
        }
        assert_eq!(claims_from_proto(reply(true, Some(&id))).unwrap().role, UserRole::User);
    }
}
