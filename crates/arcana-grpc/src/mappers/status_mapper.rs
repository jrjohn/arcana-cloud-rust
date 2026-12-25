//! Domain errors <-> gRPC status, for the user and auth services.

use arcana_core::ArcanaError;
use tonic::{Code, Status};
use tracing::error;

/// Domain error → gRPC status (server side). Logs the error.
#[must_use]
pub fn to_status(err: ArcanaError) -> Status {
    error!("gRPC error: {:?}", err);

    match err {
        ArcanaError::NotFound { .. } => Status::not_found(err.to_string()),
        ArcanaError::Validation(msg) => Status::invalid_argument(msg),
        ArcanaError::Conflict(msg) => Status::already_exists(msg),
        ArcanaError::Unauthorized(_) => Status::unauthenticated("Unauthorized"),
        ArcanaError::Forbidden(msg) => Status::permission_denied(msg),
        ArcanaError::InvalidCredentials => Status::unauthenticated("Invalid credentials"),
        ArcanaError::InvalidToken(msg) => Status::unauthenticated(msg),
        ArcanaError::RateLimitExceeded => Status::resource_exhausted(err.to_string()),
        _ => Status::internal(err.to_string()),
    }
}

/// gRPC status → domain error (client side).
#[must_use]
pub fn from_status(status: &Status) -> ArcanaError {
    let message = status.message().to_string();
    match status.code() {
        Code::NotFound => ArcanaError::NotFound { resource_type: "Resource", id: message },
        Code::InvalidArgument => ArcanaError::Validation(message),
        Code::AlreadyExists => ArcanaError::Conflict(message),
        Code::Unauthenticated => ArcanaError::InvalidCredentials,
        Code::PermissionDenied => ArcanaError::Forbidden(message),
        _ => ArcanaError::Internal(format!("gRPC error: {message}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_domain_error_has_its_status() {
        let cases = [
            (ArcanaError::not_found("User", "7"), Code::NotFound, "User with id 7"),
            (ArcanaError::Validation("bad".into()), Code::InvalidArgument, "bad"),
            (ArcanaError::Conflict("taken".into()), Code::AlreadyExists, "taken"),
            (ArcanaError::Unauthorized("why".into()), Code::Unauthenticated, "Unauthorized"),
            (ArcanaError::Forbidden("no".into()), Code::PermissionDenied, "no"),
            (ArcanaError::InvalidCredentials, Code::Unauthenticated, "Invalid credentials"),
            (ArcanaError::InvalidToken("old".into()), Code::Unauthenticated, "old"),
        ];
        for (err, code, message) in cases {
            let status = to_status(err);
            assert_eq!(status.code(), code);
            assert!(status.message().contains(message), "{status:?}");
        }
        assert_eq!(to_status(ArcanaError::RateLimitExceeded).code(), Code::ResourceExhausted);
        assert_eq!(to_status(ArcanaError::Database("down".into())).code(), Code::Internal);
    }

    #[test]
    fn each_status_has_its_domain_error() {
        assert!(matches!(from_status(&Status::not_found("x")), ArcanaError::NotFound { id, .. } if id == "x"));
        assert!(matches!(from_status(&Status::invalid_argument("x")), ArcanaError::Validation(m) if m == "x"));
        assert!(matches!(from_status(&Status::already_exists("x")), ArcanaError::Conflict(m) if m == "x"));
        assert!(matches!(from_status(&Status::unauthenticated("x")), ArcanaError::InvalidCredentials));
        assert!(matches!(from_status(&Status::permission_denied("x")), ArcanaError::Forbidden(m) if m == "x"));
        assert!(matches!(from_status(&Status::unavailable("x")), ArcanaError::Internal(m) if m == "gRPC error: x"));
    }
}
