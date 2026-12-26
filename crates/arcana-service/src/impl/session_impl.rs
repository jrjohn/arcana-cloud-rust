//! Sessions of signed-in users: the one place that issues token pairs.
//!
//! A refresh token is accepted only while the session store holds its hash.
//! Access tokens are not looked up anywhere; they stay valid until they expire.

use crate::dto::{AuthResponse, AuthUserInfo, LogoutScope, MessageResponse};
use arcana_core::{ArcanaError, ArcanaResult, OAuthToken, User, UserId};
use arcana_repository::{SessionRepository, TokenRotation};
use arcana_security::{hash_token, Claims, TokenPair, TokenProviderInterface};
use chrono::{DateTime, Utc};
use tracing::{error, info};

/// Opens, renews and ends sessions with the given collaborators.
pub(super) struct Sessions<'a> {
    pub(super) tokens: &'a dyn TokenProviderInterface,
    pub(super) store: &'a dyn SessionRepository,
}

impl Sessions<'_> {
    /// Opens a session for a user whose credentials have just been checked.
    pub(super) async fn open(&self, user: &User) -> ArcanaResult<AuthResponse> {
        let tokens = self.tokens.generate_tokens(user.id, &user.username, user.email.as_str(), user.role)?;
        let session = OAuthToken::new(
            user.id,
            hash_token(&tokens.refresh_token),
            tokens.session_id.clone(),
            refresh_expiry(&tokens)?,
            None,
            None,
            None,
        );
        if !self.store.save(&session, user).await? {
            info!("Sign-in refused: account changed meanwhile - {}", user.id);
            return Err(ArcanaError::InvalidCredentials);
        }
        Ok(auth_response(tokens, user))
    }

    /// Exchanges `refresh_token`, already validated as `claims`, for a new pair.
    pub(super) async fn renew(&self, user: &User, claims: &Claims, refresh_token: &str) -> ArcanaResult<AuthResponse> {
        let refused = || ArcanaError::InvalidToken("Refresh token is no longer valid, sign in again".to_string());
        let session_id = claims.session_id.as_deref().ok_or_else(refused)?;
        let tokens = self.tokens.generate_session_tokens(
            user.id,
            &user.username,
            user.email.as_str(),
            user.role,
            session_id,
        )?;
        let rotation = TokenRotation {
            user_id: user.id,
            session_id: session_id.to_string(),
            presented_hash: hash_token(refresh_token),
            next_hash: hash_token(&tokens.refresh_token),
            expires_at: refresh_expiry(&tokens)?,
        };
        if !self.store.rotate(&rotation).await? {
            return Err(refused());
        }
        Ok(auth_response(tokens, user))
    }

    /// Ends the sessions in `scope`.
    pub(super) async fn end(&self, user_id: UserId, scope: &LogoutScope) -> ArcanaResult<MessageResponse> {
        let ended = match scope {
            LogoutScope::Session(Some(session_id)) => self.store.revoke(user_id, session_id).await,
            // An access token from before sessions were stored. The refresh
            // token that came with it is not in the store, so it is refused.
            LogoutScope::Session(None) => Ok(0),
            LogoutScope::AllSessions => self.store.revoke_all(user_id).await,
        }
        .inspect_err(|e| error!("Logout of user {user_id} failed: {e}"))
        .map_err(|_| {
            ArcanaError::Database("Logout failed, the session is still active. Please try again".to_string())
        })?;
        info!("User logged out: {user_id} ({ended} sessions ended)");
        Ok(MessageResponse::new("Successfully logged out"))
    }
}

fn refresh_expiry(tokens: &TokenPair) -> ArcanaResult<DateTime<Utc>> {
    DateTime::from_timestamp(tokens.refresh_expires_at, 0)
        .ok_or_else(|| ArcanaError::Internal("Refresh token expiry is out of range".to_string()))
}

fn auth_response(tokens: TokenPair, user: &User) -> AuthResponse {
    AuthResponse {
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
        token_type: tokens.token_type,
        expires_in: tokens.access_expires_at - Utc::now().timestamp(),
        user: AuthUserInfo {
            id: user.id,
            username: user.username.clone(),
            email: user.email.to_string(),
            role: user.role,
            first_name: user.first_name.clone(),
            last_name: user.last_name.clone(),
        },
    }
}

#[cfg(test)]
pub(super) mod testing {
    //! A session store in memory, for the unit tests of the services.

    use super::{ArcanaError, ArcanaResult, OAuthToken, SessionRepository, TokenRotation, User, UserId};
    use async_trait::async_trait;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    /// Open sessions only: a session that ends is removed.
    #[derive(Default)]
    pub(crate) struct MemorySessions {
        open: Mutex<Vec<OAuthToken>>,
        /// Every call fails, as with a database that is down.
        pub(crate) down: AtomicBool,
        /// `save` finds the account changed.
        pub(crate) account_changed: AtomicBool,
    }

    impl MemorySessions {
        fn reach(&self) -> ArcanaResult<std::sync::MutexGuard<'_, Vec<OAuthToken>>> {
            if self.down.load(Ordering::SeqCst) {
                return Err(ArcanaError::Database("connection refused".into()));
            }
            Ok(self.open.lock().unwrap())
        }

        fn remove(&self, matches: impl Fn(&OAuthToken) -> bool) -> ArcanaResult<u64> {
            let mut open = self.reach()?;
            let before = open.len();
            open.retain(|s| !matches(s));
            Ok((before - open.len()) as u64)
        }

        /// The hashes the store holds.
        pub(crate) fn hashes(&self) -> Vec<String> {
            self.open.lock().unwrap().iter().map(|s| s.token_hash.clone()).collect()
        }
    }

    #[async_trait]
    impl SessionRepository for MemorySessions {
        async fn save(&self, session: &OAuthToken, _: &User) -> ArcanaResult<bool> {
            if self.account_changed.load(Ordering::SeqCst) {
                return Ok(false);
            }
            self.reach()?.push(session.clone());
            Ok(true)
        }

        async fn rotate(&self, r: &TokenRotation) -> ArcanaResult<bool> {
            let mut open = self.reach()?;
            let session = open
                .iter_mut()
                .find(|s| s.family_id == r.session_id && s.user_id == r.user_id && s.token_hash == r.presented_hash);
            Ok(session.map(|s| s.token_hash.clone_from(&r.next_hash)).is_some())
        }

        async fn revoke(&self, user_id: UserId, session_id: &str) -> ArcanaResult<u64> {
            self.remove(|s| s.user_id == user_id && s.family_id == session_id)
        }

        async fn revoke_all(&self, user_id: UserId) -> ArcanaResult<u64> {
            self.remove(|s| s.user_id == user_id)
        }
    }
}
