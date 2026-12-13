//! Inter-layer gRPC authentication.
//!
//! In a layered deployment the controller, service and repository tiers call
//! each other over gRPC. Those calls carry no end-user identity (the
//! controller has already authenticated the user over REST), so the tiers
//! authenticate each other with a shared secret instead:
//!
//! * the secret is read from the `GRPC_SHARED_SECRET` environment variable;
//!   there is no default, and a value shorter than 32 characters is rejected,
//!   so a process that would serve or call an inter-layer endpoint refuses to
//!   start without it;
//! * clients attach it to every call in the `x-internal-auth` metadata entry
//!   ([`InternalAuth::client_interceptor`]);
//! * servers hash the presented value with SHA-256 and compare it to the hash
//!   of the configured secret in constant time
//!   ([`InternalAuth::server_interceptor`]).
//!
//! The header name, variable name and minimum length are shared with the
//! other Arcana Cloud implementations so tiers written in different
//! languages interoperate.

use arcana_core::{ArcanaError, ArcanaResult};
use sha2::{Digest, Sha256};
use std::fmt;
use std::sync::Arc;
use tonic::metadata::MetadataValue;
use tonic::service::interceptor::InterceptedService;
use tonic::service::Interceptor;
use tonic::transport::Channel;
use tonic::{Request, Status};

/// Environment variable holding the shared inter-layer secret.
pub const GRPC_SHARED_SECRET_ENV: &str = "GRPC_SHARED_SECRET";

/// Metadata key carrying the shared secret on inter-layer calls.
pub const INTERNAL_AUTH_HEADER: &str = "x-internal-auth";

/// Minimum accepted secret length, in characters.
pub const MIN_SECRET_LENGTH: usize = 32;

/// Shared-secret credentials for inter-layer gRPC calls.
///
/// Cheap to clone; the secret itself is never printed by `Debug`.
#[derive(Clone)]
pub struct InternalAuth {
    inner: Arc<Inner>,
}

struct Inner {
    header_value: MetadataValue<tonic::metadata::Ascii>,
    digest: [u8; 32],
}

impl fmt::Debug for InternalAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InternalAuth").finish_non_exhaustive()
    }
}

impl InternalAuth {
    /// Builds credentials from an explicit secret.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Configuration` if the secret is shorter than
    /// [`MIN_SECRET_LENGTH`] characters or is not valid in a gRPC metadata value.
    pub fn new(secret: &str) -> ArcanaResult<Self> {
        if secret.chars().count() < MIN_SECRET_LENGTH {
            return Err(ArcanaError::Configuration(format!(
                "{GRPC_SHARED_SECRET_ENV} must be at least {MIN_SECRET_LENGTH} characters"
            )));
        }
        let header_value = MetadataValue::try_from(secret).map_err(|_| {
            ArcanaError::Configuration(format!(
                "{GRPC_SHARED_SECRET_ENV} must contain only visible ASCII characters"
            ))
        })?;
        Ok(Self {
            inner: Arc::new(Inner {
                header_value,
                digest: sha256(secret.as_bytes()),
            }),
        })
    }

    /// Reads the secret from the `GRPC_SHARED_SECRET` environment variable.
    ///
    /// # Errors
    ///
    /// Returns `ArcanaError::Configuration` if the variable is unset, shorter than
    /// [`MIN_SECRET_LENGTH`] characters, or not a valid metadata value.
    pub fn from_env() -> ArcanaResult<Self> {
        let secret = std::env::var(GRPC_SHARED_SECRET_ENV).map_err(|_| {
            ArcanaError::Configuration(format!(
                "{GRPC_SHARED_SECRET_ENV} must be set (at least {MIN_SECRET_LENGTH} characters) \
                 to serve or call inter-layer gRPC endpoints"
            ))
        })?;
        Self::new(&secret)
    }

    /// Returns `true` if `presented` matches the configured secret.
    ///
    /// Both values are hashed first, so the comparison always runs over 32
    /// bytes in constant time regardless of the presented length.
    #[must_use]
    pub fn verify(&self, presented: &[u8]) -> bool {
        constant_time_eq(&sha256(presented), &self.inner.digest)
    }

    /// Server-side interceptor: rejects calls without the correct secret with
    /// `UNAUTHENTICATED`.
    pub fn server_interceptor(
        &self,
    ) -> impl Fn(Request<()>) -> Result<Request<()>, Status> + Clone + Send + Sync + 'static {
        let auth = self.clone();
        move |request: Request<()>| {
            let ok = request
                .metadata()
                .get(INTERNAL_AUTH_HEADER)
                .is_some_and(|v| auth.verify(v.as_bytes()));
            if ok {
                Ok(request)
            } else {
                Err(Status::unauthenticated("inter-layer authentication required"))
            }
        }
    }

    /// Client-side interceptor: attaches the secret to every outgoing call.
    #[must_use]
    pub fn client_interceptor(&self) -> ClientAuthInterceptor {
        ClientAuthInterceptor { auth: self.clone() }
    }
}

/// Client-side interceptor that attaches the shared secret to every call.
///
/// A named type (rather than a closure) so remote clients can spell out
/// `InterceptedService<Channel, ClientAuthInterceptor>` in their fields.
#[derive(Clone, Debug)]
pub struct ClientAuthInterceptor {
    auth: InternalAuth,
}

impl Interceptor for ClientAuthInterceptor {
    fn call(&mut self, mut request: Request<()>) -> Result<Request<()>, Status> {
        request
            .metadata_mut()
            .insert(INTERNAL_AUTH_HEADER, self.auth.inner.header_value.clone());
        Ok(request)
    }
}

/// A channel whose calls all carry the inter-layer secret.
pub type AuthenticatedChannel = InterceptedService<Channel, ClientAuthInterceptor>;

fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

fn constant_time_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let diff = a.iter().zip(b.iter()).fold(0u8, |acc, (x, y)| acc | (x ^ y));
    std::hint::black_box(diff) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef"; // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)] until=2027-06-01

    #[test]
    fn rejects_short_secret() {
        assert!(InternalAuth::new("too-short").is_err());
        assert!(InternalAuth::new(&SECRET[..31]).is_err());
        assert!(InternalAuth::new(SECRET).is_ok());
    }

    #[test]
    fn server_rejects_missing_and_wrong_secret() {
        let auth = InternalAuth::new(SECRET).unwrap();
        let check = auth.server_interceptor();

        let err = check(Request::new(())).unwrap_err();
        assert_eq!(err.code(), tonic::Code::Unauthenticated);

        let mut wrong = Request::new(());
        wrong
            .metadata_mut()
            .insert(INTERNAL_AUTH_HEADER, "fedcba9876543210fedcba9876543210".parse().unwrap()); // safe-qube:allow(generic-api-key) test-only wrong-secret fixture inside #[cfg(test)] until=2027-06-01
        assert_eq!(check(wrong).unwrap_err().code(), tonic::Code::Unauthenticated);
    }

    #[test]
    fn client_header_is_accepted_by_server() {
        let auth = InternalAuth::new(SECRET).unwrap();
        let req = auth.client_interceptor().call(Request::new(())).unwrap();
        assert!(auth.server_interceptor()(req).is_ok());
    }

    #[test]
    fn debug_does_not_print_secret() {
        let auth = InternalAuth::new(SECRET).unwrap();
        assert!(!format!("{auth:?}").contains(SECRET));
    }
}
