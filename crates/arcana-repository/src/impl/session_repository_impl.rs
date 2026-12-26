//! `SessionRepositoryImpl` — sessions behind refresh tokens.

use crate::dao::{SessionDao, TokenRotation};
use crate::traits::SessionRepository;
use arcana_core::{ArcanaResult, OAuthToken, User, UserId};
use async_trait::async_trait;
use chrono::{Duration, Utc};
use shaku::Component;
use std::sync::Arc;
use tracing::warn;

/// How long after a refresh the replaced token may still turn up without
/// ending the session. Two tabs of one client, or a retry, can send the same
/// token at nearly the same time; the late one is refused but does no harm.
const LATE_ARRIVAL_SECS: i64 = 30;

/// Repository implementation that orchestrates [`SessionDao`] access.
#[derive(Component)]
#[shaku(interface = SessionRepository)]
pub struct SessionRepositoryImpl {
    #[shaku(inject)]
    session_dao: Arc<dyn SessionDao>,
}

impl SessionRepositoryImpl {
    /// Creates a new `SessionRepositoryImpl` with the given DAO.
    #[must_use]
    pub fn new(session_dao: Arc<dyn SessionDao>) -> Self {
        Self { session_dao }
    }
}

#[async_trait]
impl SessionRepository for SessionRepositoryImpl {
    async fn save(&self, session: &OAuthToken, user: &User) -> ArcanaResult<bool> {
        self.session_dao.save(session, user).await
    }

    async fn rotate(&self, rotation: &TokenRotation) -> ArcanaResult<bool> {
        if self.session_dao.rotate(rotation).await? {
            return Ok(true);
        }
        // A token that was replaced a while ago has been copied, or the client
        // is broken. Which of the two holders is the user cannot be told.
        let late = Utc::now() - Duration::seconds(LATE_ARRIVAL_SECS);
        let ended = self
            .session_dao
            .revoke_unless_rotated_after(rotation.user_id, &rotation.session_id, late)
            .await?;
        if ended {
            warn!("Session {} ended: a replaced refresh token was used again", rotation.session_id);
        }
        Ok(false)
    }

    async fn revoke(&self, user_id: UserId, session_id: &str) -> ArcanaResult<u64> {
        self.session_dao.revoke(user_id, session_id).await
    }

    async fn revoke_all(&self, user_id: UserId) -> ArcanaResult<u64> {
        self.session_dao.revoke_all(user_id).await
    }
}

impl std::fmt::Debug for SessionRepositoryImpl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SessionRepositoryImpl").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use arcana_core::Email;
    use chrono::DateTime;
    use std::sync::Mutex;

    /// One session: the hash it accepts, when it was last refreshed, whether it is open.
    struct OneSession(Mutex<(String, Option<DateTime<Utc>>, bool)>);

    impl OneSession {
        fn new(hash: &str, refreshed: Option<DateTime<Utc>>) -> Arc<Self> {
            Arc::new(Self(Mutex::new((hash.to_string(), refreshed, true))))
        }
        fn is_open(&self) -> bool {
            self.0.lock().unwrap().2
        }
    }

    #[async_trait]
    impl SessionDao for OneSession {
        async fn save(&self, session: &OAuthToken, _: &User) -> ArcanaResult<bool> {
            *self.0.lock().unwrap() = (session.token_hash.clone(), None, true);
            Ok(true)
        }
        async fn rotate(&self, r: &TokenRotation) -> ArcanaResult<bool> {
            let mut row = self.0.lock().unwrap();
            let matches = row.2 && row.0 == r.presented_hash;
            if matches {
                row.0.clone_from(&r.next_hash);
                row.1 = Some(Utc::now());
            }
            Ok(matches)
        }
        async fn revoke_unless_rotated_after(&self, _: UserId, _: &str, after: DateTime<Utc>) -> ArcanaResult<bool> {
            let mut row = self.0.lock().unwrap();
            let ends = row.2 && row.1.is_none_or(|at| at < after);
            row.2 &= !ends;
            Ok(ends)
        }
        async fn revoke(&self, _: UserId, _: &str) -> ArcanaResult<u64> {
            Ok(u64::from(std::mem::replace(&mut self.0.lock().unwrap().2, false)))
        }
        async fn revoke_all(&self, user_id: UserId) -> ArcanaResult<u64> {
            self.revoke(user_id, "").await
        }
    }

    fn rotation(presented: &str, next: &str) -> TokenRotation {
        TokenRotation {
            user_id: UserId::new(),
            session_id: "s".into(),
            presented_hash: presented.into(),
            next_hash: next.into(),
            expires_at: Utc::now() + Duration::hours(1),
        }
    }

    #[tokio::test]
    async fn a_late_second_use_is_refused_and_leaves_the_session_open() {
        let dao = OneSession::new("one", None);
        let sessions = SessionRepositoryImpl::new(dao.clone());
        assert!(sessions.rotate(&rotation("one", "two")).await.unwrap());
        assert!(!sessions.rotate(&rotation("one", "three")).await.unwrap());
        assert!(dao.is_open());
        assert!(sessions.rotate(&rotation("two", "four")).await.unwrap());
    }

    #[tokio::test]
    async fn using_a_token_that_was_replaced_long_ago_ends_the_session() {
        let dao = OneSession::new("two", Some(Utc::now() - Duration::seconds(LATE_ARRIVAL_SECS + 5)));
        let sessions = SessionRepositoryImpl::new(dao.clone());
        assert!(!sessions.rotate(&rotation("one", "three")).await.unwrap());
        assert!(!dao.is_open());
        assert!(!sessions.rotate(&rotation("two", "four")).await.unwrap());
    }

    #[tokio::test]
    async fn sessions_are_saved_and_ended_through_the_dao() {
        let dao = OneSession::new("", None);
        let sessions = SessionRepositoryImpl::new(dao.clone());
        let user = User::new("ann".into(), Email::new_unchecked("ann@example.com".to_string()), "h".into(), None, None);
        let session =
            OAuthToken::new(user.id, "one".into(), "s".into(), Utc::now() + Duration::hours(1), None, None, None);

        assert!(sessions.save(&session, &user).await.unwrap());
        assert_eq!(sessions.revoke(user.id, "s").await.unwrap(), 1);
        assert_eq!(sessions.revoke_all(user.id).await.unwrap(), 0);
        assert!(!sessions.rotate(&rotation("one", "two")).await.unwrap());
        assert!(format!("{sessions:?}").contains("SessionRepositoryImpl"));
    }
}
