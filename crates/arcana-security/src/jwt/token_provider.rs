//! JWT token provider for creating and validating tokens.

use super::Claims;
use arcana_config::SecurityConfig;
use arcana_core::{ArcanaError, ArcanaResult, Interface, UserId};
use arcana_core::UserRole;
use chrono::{DateTime, Duration, Utc};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use shaku::Component;
use std::sync::Arc;
use tracing::{debug, warn};

/// Token pair containing access and refresh tokens.
#[derive(Debug, Clone)]
pub struct TokenPair {
    /// Access token (short-lived).
    pub access_token: String,
    /// Refresh token (long-lived).
    pub refresh_token: String,
    /// Access token expiration timestamp.
    pub access_expires_at: i64,
    /// Refresh token expiration timestamp.
    pub refresh_expires_at: i64,
    /// Token type (always "Bearer").
    pub token_type: String,
    /// The session both tokens belong to.
    pub session_id: String,
}

/// Computes `now + secs`, rejecting lifetimes that do not fit in a
/// `chrono::Duration` / `DateTime<Utc>` instead of wrapping or panicking.
fn expiry_from_now(secs: u64, kind: &str) -> ArcanaResult<DateTime<Utc>> {
    i64::try_from(secs)
        .ok()
        .and_then(Duration::try_seconds)
        .and_then(|lifetime| Utc::now().checked_add_signed(lifetime))
        .ok_or_else(|| {
            ArcanaError::Configuration(format!(
                "JWT {kind} token lifetime of {secs}s is out of range"
            ))
        })
}

/// Interface for JWT token operations.
///
/// This trait abstracts token generation and validation for dependency injection.
pub trait TokenProviderInterface: Interface + Send + Sync {
    /// Generates a token pair for a user.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::Configuration`] if a configured token lifetime is
    /// too large to represent as an expiry timestamp, and
    /// [`ArcanaError::Internal`] if encoding either token fails.
    fn generate_tokens(
        &self,
        user_id: UserId,
        username: &str,
        email: &str,
        role: UserRole,
    ) -> ArcanaResult<TokenPair>;

    /// Generates the next token pair of an existing session.
    ///
    /// # Errors
    ///
    /// Same as [`Self::generate_tokens`].
    fn generate_session_tokens(
        &self,
        user_id: UserId,
        username: &str,
        email: &str,
        role: UserRole,
        session_id: &str,
    ) -> ArcanaResult<TokenPair>;

    /// Validates a token and returns the claims.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::TokenExpired`] if the token has expired, and
    /// [`ArcanaError::InvalidToken`] if the signature, issuer, audience or any
    /// other part of the token fails validation.
    fn validate_token(&self, token: &str) -> ArcanaResult<Claims>;

    /// Validates an access token specifically.
    ///
    /// # Errors
    ///
    /// Returns the same errors as `validate_token`, plus
    /// [`ArcanaError::InvalidToken`] if the token is valid but is not an access token.
    fn validate_access_token(&self, token: &str) -> ArcanaResult<Claims>;

    /// Validates a refresh token specifically.
    ///
    /// # Errors
    ///
    /// Returns the same errors as `validate_token`, plus
    /// [`ArcanaError::InvalidToken`] if the token is valid but is not a refresh token.
    fn validate_refresh_token(&self, token: &str) -> ArcanaResult<Claims>;

    /// Refreshes a token pair using a refresh token, within its session.
    ///
    /// Checks the token itself only, not whether its session is still open or
    /// the token was used before; `AuthService::refresh_token` does.
    ///
    /// # Errors
    ///
    /// Returns the errors of `validate_refresh_token` if the refresh token is
    /// invalid, [`ArcanaError::InvalidToken`] if its claims carry no user
    /// ID, and the errors of `generate_tokens` if issuing the new pair fails.
    fn refresh_tokens(&self, refresh_token: &str) -> ArcanaResult<TokenPair>;

    /// Decodes a token without validation (for inspection).
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::InvalidToken`] if the token is malformed or its
    /// claims cannot be deserialized. The signature is not checked.
    fn decode_without_validation(&self, token: &str) -> ArcanaResult<Claims>;
}

/// JWT token provider service.
#[derive(Component, Clone)]
#[shaku(interface = TokenProviderInterface)]
pub struct TokenProvider {
    encoding_key: EncodingKey,
    decoding_key: DecodingKey,
    config: Arc<SecurityConfig>,
    validation: Validation,
}

impl TokenProvider {
    /// Creates a new token provider.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::Configuration`] if `jwt_secret` is empty: jsonwebtoken 12 refuses
    /// to build an HMAC key from an empty secret, and signing with one would be worthless anyway.
    pub fn new(config: Arc<SecurityConfig>) -> ArcanaResult<Self> {
        let invalid = |e: jsonwebtoken::errors::Error| {
            ArcanaError::Configuration(format!("invalid JWT secret (security.jwt_secret): {e}"))
        };
        let encoding_key = EncodingKey::from_secret(config.jwt_secret.as_bytes()).map_err(invalid)?;
        let decoding_key = DecodingKey::from_secret(config.jwt_secret.as_bytes()).map_err(invalid)?;

        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[&config.jwt_issuer]);
        validation.set_audience(&[&config.jwt_audience]);
        validation.validate_exp = true;
        validation.validate_nbf = true;

        Ok(Self {
            encoding_key,
            decoding_key,
            config,
            validation,
        })
    }

    /// Returns the encoding key.
    ///
    /// This is used for Shaku component parameter extraction.
    #[must_use]
    pub fn encoding_key(&self) -> &EncodingKey {
        &self.encoding_key
    }

    /// Returns the decoding key.
    ///
    /// This is used for Shaku component parameter extraction.
    #[must_use]
    pub fn decoding_key(&self) -> &DecodingKey {
        &self.decoding_key
    }

    /// Returns the validation configuration.
    ///
    /// This is used for Shaku component parameter extraction.
    #[must_use]
    pub fn validation(&self) -> &Validation {
        &self.validation
    }

    /// Generates a token pair for a user, starting a new session.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::Configuration`] if a configured token lifetime is
    /// too large to represent as an expiry timestamp, and
    /// [`ArcanaError::Internal`] if encoding either token fails.
    pub fn generate_tokens(
        &self,
        user_id: UserId,
        username: &str,
        email: &str,
        role: UserRole,
    ) -> ArcanaResult<TokenPair> {
        let session_id = uuid::Uuid::now_v7().to_string();
        self.generate_session_tokens(user_id, username, email, role, &session_id)
    }

    /// Generates the next token pair of the session `session_id`.
    ///
    /// # Errors
    ///
    /// Same as [`Self::generate_tokens`].
    pub fn generate_session_tokens(
        &self,
        user_id: UserId,
        username: &str,
        email: &str,
        role: UserRole,
        session_id: &str,
    ) -> ArcanaResult<TokenPair> {
        let access_token = self.access_token(user_id, username, email, role, Some(session_id))?;
        let refresh_token = self.generate_refresh_token(user_id, username, email, role, session_id)?;

        let access_expires_at =
            expiry_from_now(self.config.jwt_access_expiration_secs, "access")?.timestamp();
        let refresh_expires_at =
            expiry_from_now(self.config.jwt_refresh_expiration_secs, "refresh")?.timestamp();

        Ok(TokenPair {
            access_token,
            refresh_token,
            access_expires_at,
            refresh_expires_at,
            token_type: "Bearer".to_string(),
            session_id: session_id.to_string(),
        })
    }

    /// Generates an access token that belongs to no session.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::Configuration`] if the configured access-token
    /// lifetime is too large to represent, and [`ArcanaError::Internal`] if
    /// JWT encoding fails.
    pub fn generate_access_token(
        &self,
        user_id: UserId,
        username: &str,
        email: &str,
        role: UserRole,
    ) -> ArcanaResult<String> {
        self.access_token(user_id, username, email, role, None)
    }

    fn access_token(
        &self,
        user_id: UserId,
        username: &str,
        email: &str,
        role: UserRole,
        session_id: Option<&str>,
    ) -> ArcanaResult<String> {
        let expires_at = expiry_from_now(self.config.jwt_access_expiration_secs, "access")?;

        let mut claims = Claims::new_access(
            user_id,
            username.to_string(),
            email.to_string(),
            role,
            self.config.jwt_issuer.clone(),
            self.config.jwt_audience.clone(),
            expires_at,
        );
        claims.session_id = session_id.map(str::to_string);

        let token = encode(&Header::default(), &claims, &self.encoding_key)
            .map_err(|e| ArcanaError::Internal(format!("Failed to generate access token: {e}")))?;

        debug!("Generated access token for user {}", user_id);
        Ok(token)
    }

    /// Generates a refresh token.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::Configuration`] if the configured refresh-token
    /// lifetime is too large to represent, and [`ArcanaError::Internal`] if
    /// JWT encoding fails.
    pub fn generate_refresh_token(
        &self,
        user_id: UserId,
        username: &str,
        email: &str,
        role: UserRole,
        session_id: &str,
    ) -> ArcanaResult<String> {
        let expires_at = expiry_from_now(self.config.jwt_refresh_expiration_secs, "refresh")?;

        let claims = Claims::new_refresh(
            user_id,
            username.to_string(),
            email.to_string(),
            role,
            self.config.jwt_issuer.clone(),
            self.config.jwt_audience.clone(),
            expires_at,
            session_id.to_string(),
        );

        let token = encode(&Header::default(), &claims, &self.encoding_key)
            .map_err(|e| ArcanaError::Internal(format!("Failed to generate refresh token: {e}")))?;

        debug!("Generated refresh token for user {}", user_id);
        Ok(token)
    }

    /// Validates a token and returns the claims.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::TokenExpired`] if the token has expired, and
    /// [`ArcanaError::InvalidToken`] if the signature, issuer, audience or any
    /// other part of the token fails validation.
    pub fn validate_token(&self, token: &str) -> ArcanaResult<Claims> {
        let token_data = decode::<Claims>(token, &self.decoding_key, &self.validation)
            .map_err(|e| {
                warn!("Token validation failed: {}", e);
                match e.kind() {
                    jsonwebtoken::errors::ErrorKind::ExpiredSignature => ArcanaError::TokenExpired,
                    jsonwebtoken::errors::ErrorKind::InvalidToken
                    | jsonwebtoken::errors::ErrorKind::InvalidSignature => {
                        ArcanaError::InvalidToken("Invalid token signature".to_string())
                    }
                    jsonwebtoken::errors::ErrorKind::InvalidIssuer => {
                        ArcanaError::InvalidToken("Invalid token issuer".to_string())
                    }
                    jsonwebtoken::errors::ErrorKind::InvalidAudience => {
                        ArcanaError::InvalidToken("Invalid token audience".to_string())
                    }
                    _ => ArcanaError::InvalidToken(e.to_string()),
                }
            })?;

        Ok(token_data.claims)
    }

    /// Validates an access token specifically.
    ///
    /// # Errors
    ///
    /// Returns the same errors as `validate_token`, plus
    /// [`ArcanaError::InvalidToken`] if the token is valid but is not an access token.
    pub fn validate_access_token(&self, token: &str) -> ArcanaResult<Claims> {
        let claims = self.validate_token(token)?;

        if !claims.is_access_token() {
            return Err(ArcanaError::InvalidToken("Expected access token".to_string()));
        }

        Ok(claims)
    }

    /// Validates a refresh token specifically.
    ///
    /// # Errors
    ///
    /// Returns the same errors as `validate_token`, plus
    /// [`ArcanaError::InvalidToken`] if the token is valid but is not a refresh token.
    pub fn validate_refresh_token(&self, token: &str) -> ArcanaResult<Claims> {
        let claims = self.validate_token(token)?;

        if !claims.is_refresh_token() {
            return Err(ArcanaError::InvalidToken("Expected refresh token".to_string()));
        }

        Ok(claims)
    }

    /// Refreshes a token pair using a refresh token, within its session.
    ///
    /// Checks the token itself only, not whether its session is still open or
    /// the token was used before; `AuthService::refresh_token` does.
    ///
    /// # Errors
    ///
    /// Returns the errors of `validate_refresh_token` if the refresh token is
    /// invalid, [`ArcanaError::InvalidToken`] if its claims carry no user
    /// ID, and the errors of `generate_tokens` if issuing the new pair fails.
    pub fn refresh_tokens(&self, refresh_token: &str) -> ArcanaResult<TokenPair> {
        let claims = self.validate_refresh_token(refresh_token)?;

        let user_id = claims.user_id().ok_or_else(|| {
            ArcanaError::InvalidToken("Refresh token missing user ID".to_string())
        })?;

        let session_id = claims
            .session_id
            .ok_or_else(|| ArcanaError::InvalidToken("Refresh token missing session ID".to_string()))?;

        self.generate_session_tokens(user_id, &claims.username, &claims.email, claims.role, &session_id)
    }

    /// Decodes a token without validation (for inspection).
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::InvalidToken`] if the token is malformed or its
    /// claims cannot be deserialized. The signature is not checked.
    pub fn decode_without_validation(&self, token: &str) -> ArcanaResult<Claims> {
        // jsonwebtoken 11 removed `Validation::insecure_disable_signature_validation`
        // in favour of an explicitly named entry point. This decodes the claims
        // for inspection only -- the signature is NOT checked, so the result
        // must never be used to authorise anything.
        let token_data = jsonwebtoken::dangerous::insecure_decode::<Claims>(token)
            .map_err(|e| ArcanaError::InvalidToken(e.to_string()))?;

        Ok(token_data.claims)
    }
}

impl std::fmt::Debug for TokenProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenProvider")
            .field("issuer", &self.config.jwt_issuer)
            .field("audience", &self.config.jwt_audience)
            .finish_non_exhaustive()
    }
}

impl TokenProviderInterface for TokenProvider {
    fn generate_tokens(
        &self,
        user_id: UserId,
        username: &str,
        email: &str,
        role: UserRole,
    ) -> ArcanaResult<TokenPair> {
        Self::generate_tokens(self, user_id, username, email, role)
    }

    fn generate_session_tokens(
        &self,
        user_id: UserId,
        username: &str,
        email: &str,
        role: UserRole,
        session_id: &str,
    ) -> ArcanaResult<TokenPair> {
        Self::generate_session_tokens(self, user_id, username, email, role, session_id)
    }

    fn validate_token(&self, token: &str) -> ArcanaResult<Claims> {
        let token_data = decode::<Claims>(token, &self.decoding_key, &self.validation)
            .map_err(|e| {
                warn!("Token validation failed: {}", e);
                match e.kind() {
                    jsonwebtoken::errors::ErrorKind::ExpiredSignature => ArcanaError::TokenExpired,
                    jsonwebtoken::errors::ErrorKind::InvalidToken
                    | jsonwebtoken::errors::ErrorKind::InvalidSignature => {
                        ArcanaError::InvalidToken("Invalid token signature".to_string())
                    }
                    jsonwebtoken::errors::ErrorKind::InvalidIssuer => {
                        ArcanaError::InvalidToken("Invalid token issuer".to_string())
                    }
                    jsonwebtoken::errors::ErrorKind::InvalidAudience => {
                        ArcanaError::InvalidToken("Invalid token audience".to_string())
                    }
                    _ => ArcanaError::InvalidToken(e.to_string()),
                }
            })?;

        Ok(token_data.claims)
    }

    fn validate_access_token(&self, token: &str) -> ArcanaResult<Claims> {
        let claims = self.validate_token(token)?;

        if !claims.is_access_token() {
            return Err(ArcanaError::InvalidToken("Expected access token".to_string()));
        }

        Ok(claims)
    }

    fn validate_refresh_token(&self, token: &str) -> ArcanaResult<Claims> {
        let claims = self.validate_token(token)?;

        if !claims.is_refresh_token() {
            return Err(ArcanaError::InvalidToken("Expected refresh token".to_string()));
        }

        Ok(claims)
    }

    fn refresh_tokens(&self, refresh_token: &str) -> ArcanaResult<TokenPair> {
        let claims = self.validate_refresh_token(refresh_token)?;

        let user_id = claims.user_id().ok_or_else(|| {
            ArcanaError::InvalidToken("Refresh token missing user ID".to_string())
        })?;

        let session_id = claims
            .session_id
            .ok_or_else(|| ArcanaError::InvalidToken("Refresh token missing session ID".to_string()))?;

        self.generate_session_tokens(user_id, &claims.username, &claims.email, claims.role, &session_id)
    }

    fn decode_without_validation(&self, token: &str) -> ArcanaResult<Claims> {
        // jsonwebtoken 11 removed `Validation::insecure_disable_signature_validation`
        // in favour of an explicitly named entry point. This decodes the claims
        // for inspection only -- the signature is NOT checked, so the result
        // must never be used to authorise anything.
        let token_data = jsonwebtoken::dangerous::insecure_decode::<Claims>(token)
            .map_err(|e| ArcanaError::InvalidToken(e.to_string()))?;

        Ok(token_data.claims)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_provider() -> TokenProvider {
        let config = SecurityConfig {
            jwt_secret: "test-secret-key-for-testing-only".to_string(), // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)], never used at runtime until=2027-06-01
            jwt_access_expiration_secs: 3600,
            jwt_refresh_expiration_secs: 86400,
            jwt_issuer: "test-issuer".to_string(),
            jwt_audience: "test-audience".to_string(),
            ..Default::default()
        };
        TokenProvider::new(Arc::new(config)).expect("test JWT secret")
    }

    #[test]
    fn test_generate_and_validate_tokens() {
        let provider = create_test_provider();
        let user_id = UserId::new();

        let tokens = provider
            .generate_tokens(user_id, "testuser", "test@example.com", UserRole::User)
            .unwrap();

        let claims = provider.validate_access_token(&tokens.access_token).unwrap();
        assert_eq!(claims.username, "testuser");
        assert!(claims.is_access_token());

        let refresh_claims = provider.validate_refresh_token(&tokens.refresh_token).unwrap();
        assert!(refresh_claims.is_refresh_token());
    }

    #[test]
    fn test_token_pair_has_bearer_type() {
        let provider = create_test_provider();
        let user_id = UserId::new();
        let tokens = provider
            .generate_tokens(user_id, "testuser", "test@example.com", UserRole::User)
            .unwrap();
        assert_eq!(tokens.token_type, "Bearer");
    }

    #[test]
    fn test_token_expiry_timestamps() {
        let provider = create_test_provider();
        let user_id = UserId::new();
        let tokens = provider
            .generate_tokens(user_id, "testuser", "test@example.com", UserRole::User)
            .unwrap();
        assert!(tokens.access_expires_at > 0);
        assert!(tokens.refresh_expires_at > tokens.access_expires_at);
    }

    #[test]
    fn test_refresh_tokens() {
        let provider = create_test_provider();
        let user_id = UserId::new();

        let tokens = provider
            .generate_tokens(user_id, "testuser", "test@example.com", UserRole::User)
            .unwrap();

        let new_tokens = provider.refresh_tokens(&tokens.refresh_token).unwrap();
        assert_ne!(tokens.access_token, new_tokens.access_token);
    }

    #[test]
    fn test_invalid_token() {
        let provider = create_test_provider();
        let result = provider.validate_token("invalid-token");
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_access_token_with_refresh_token_fails() {
        let provider = create_test_provider();
        let user_id = UserId::new();
        let tokens = provider
            .generate_tokens(user_id, "testuser", "test@example.com", UserRole::User)
            .unwrap();

        // Trying to validate a refresh token as access token should fail
        let result = provider.validate_access_token(&tokens.refresh_token);
        assert!(result.is_err());
    }

    #[test]
    fn test_validate_refresh_token_with_access_token_fails() {
        let provider = create_test_provider();
        let user_id = UserId::new();
        let tokens = provider
            .generate_tokens(user_id, "testuser", "test@example.com", UserRole::User)
            .unwrap();

        // Trying to validate an access token as refresh token should fail
        let result = provider.validate_refresh_token(&tokens.access_token);
        assert!(result.is_err());
    }

    #[test]
    fn test_decode_without_validation() {
        let provider = create_test_provider();
        let user_id = UserId::new();
        let tokens = provider
            .generate_tokens(user_id, "testuser", "test@example.com", UserRole::User)
            .unwrap();

        let claims = provider.decode_without_validation(&tokens.access_token).unwrap();
        assert_eq!(claims.username, "testuser");
    }

    #[test]
    fn test_generate_access_token() {
        let provider = create_test_provider();
        let user_id = UserId::new();
        let token = provider
            .generate_access_token(user_id, "testuser", "test@example.com", UserRole::Admin)
            .unwrap();

        let claims = provider.validate_access_token(&token).unwrap();
        assert_eq!(claims.username, "testuser");
        assert_eq!(claims.role, UserRole::Admin);
    }

    #[test]
    fn test_generate_refresh_token() {
        let provider = create_test_provider();
        let user_id = UserId::new();
        let token = provider
            .generate_refresh_token(user_id, "testuser", "test@example.com", UserRole::User, "sess-1")
            .unwrap();

        let claims = provider.validate_refresh_token(&token).unwrap();
        assert!(claims.is_refresh_token());
        assert_eq!(claims.session_id, Some("sess-1".to_string()));
    }

    #[test]
    fn test_wrong_signature_fails() {
        let provider1 = create_test_provider();
        let config2 = SecurityConfig {
            jwt_secret: "different-secret-key-for-testing".to_string(), // safe-qube:allow(SQ002) test-only fixture inside #[cfg(test)], never used at runtime until=2027-06-01
            jwt_access_expiration_secs: 3600,
            jwt_refresh_expiration_secs: 86400,
            jwt_issuer: "test-issuer".to_string(),
            jwt_audience: "test-audience".to_string(),
            ..Default::default()
        };
        let provider2 = TokenProvider::new(Arc::new(config2)).expect("test JWT secret");

        let user_id = UserId::new();
        let tokens = provider1
            .generate_tokens(user_id, "testuser", "test@example.com", UserRole::User)
            .unwrap();

        // Token signed by provider1 should not validate with provider2
        let result = provider2.validate_access_token(&tokens.access_token);
        assert!(result.is_err());
    }

    #[test]
    fn test_interface_generate_tokens() {
        let provider = create_test_provider();
        let user_id = UserId::new();

        let tokens = TokenProviderInterface::generate_tokens(
            &provider, user_id, "testuser", "test@example.com", UserRole::User
        ).unwrap();

        assert!(!tokens.access_token.is_empty());
        assert!(!tokens.refresh_token.is_empty());
    }

    #[test]
    fn test_interface_validate_token() {
        let provider = create_test_provider();
        let user_id = UserId::new();
        let tokens = provider.generate_tokens(user_id, "u", "u@x.com", UserRole::User).unwrap();
        let claims = TokenProviderInterface::validate_token(&provider, &tokens.access_token).unwrap();
        assert!(claims.is_access_token());
    }

    #[test]
    fn test_interface_decode_without_validation() {
        let provider = create_test_provider();
        let user_id = UserId::new();
        let tokens = provider.generate_tokens(user_id, "u", "u@x.com", UserRole::User).unwrap();
        let claims = TokenProviderInterface::decode_without_validation(&provider, &tokens.access_token).unwrap();
        assert_eq!(claims.username, "u");
    }

    #[test]
    fn test_provider_debug() {
        let provider = create_test_provider();
        let debug_str = format!("{:?}", provider);
        assert!(debug_str.contains("TokenProvider"));
    }

    #[test]
    fn both_tokens_name_the_session_and_a_refresh_stays_in_it() {
        let provider = create_test_provider();
        let first = provider.generate_tokens(UserId::new(), "ann", "ann@example.com", UserRole::User).unwrap();
        let second = provider.refresh_tokens(&first.refresh_token).unwrap();
        for pair in [&first, &second] {
            for token in [&pair.access_token, &pair.refresh_token] {
                assert_eq!(provider.validate_token(token).unwrap().session_id.as_ref(), Some(&first.session_id));
            }
        }
        assert_ne!(first.refresh_token, second.refresh_token);
        let other = provider.generate_tokens(UserId::new(), "ann", "ann@example.com", UserRole::User).unwrap();
        assert_ne!(other.session_id, first.session_id);
    }
}
