//! Integration tests for the production session path against a real `MySQL`:
//! `SessionRepositoryImpl` → `MySqlSessionDaoImpl`, next to the user path that
//! ends sessions when an account changes.

mod common;

use arcana_core::{Email, OAuthToken, User, UserStatus};
use arcana_repository::{
    DatabasePoolInterface, MySqlSessionDaoImpl, MySqlUserDaoImpl, SessionRepository, SessionRepositoryImpl,
    TokenRotation, UserRepository, UserRepositoryImpl,
};
use chrono::{Duration, Utc};
use common::TestDatabase;
use std::sync::Arc;

fn repositories(db: &TestDatabase) -> (Arc<dyn UserRepository>, Arc<dyn SessionRepository>) {
    let pool: Arc<dyn DatabasePoolInterface> = db.pool();
    (
        Arc::new(UserRepositoryImpl::new(Arc::new(MySqlUserDaoImpl::new(pool.clone())))),
        Arc::new(SessionRepositoryImpl::new(Arc::new(MySqlSessionDaoImpl::new(pool)))),
    )
}

async fn new_user(users: &dyn UserRepository, name: &str) -> User {
    let email = Email::new_unchecked(format!("{name}@example.com"));
    let mut user = User::new(name.to_string(), email, "hash-0".to_string(), None, None);
    user.activate();
    users.save(&user).await.unwrap()
}

fn session(user: &User, name: &str) -> OAuthToken {
    let expires = Utc::now() + Duration::days(7);
    OAuthToken::new(user.id, format!("{name}-1"), name.to_string(), expires, None, None, None)
}

fn rotation(user: &User, name: &str, from: u32) -> TokenRotation {
    TokenRotation {
        user_id: user.id,
        session_id: name.to_string(),
        presented_hash: format!("{name}-{from}"),
        next_hash: format!("{name}-{}", from + 1),
        expires_at: Utc::now() + Duration::days(7),
    }
}

#[tokio::test]
async fn a_session_belongs_to_one_user_and_ends_on_its_own_or_with_all_others() {
    let db = TestDatabase::new().await;
    let (users, sessions) = repositories(&db);
    let (ann, ben) = (new_user(&*users, "ann").await, new_user(&*users, "ben").await);
    for name in ["phone", "laptop", "tablet"] {
        assert!(sessions.save(&session(&ann, name), &ann).await.unwrap());
    }

    assert!(sessions.rotate(&rotation(&ann, "phone", 1)).await.unwrap());
    assert!(!sessions.rotate(&rotation(&ben, "phone", 2)).await.unwrap(), "another user's session");
    assert_eq!(sessions.revoke(ben.id, "phone").await.unwrap(), 0, "another user's session");
    assert!(sessions.rotate(&rotation(&ann, "phone", 2)).await.unwrap());

    assert_eq!(sessions.revoke(ann.id, "phone").await.unwrap(), 1);
    assert_eq!(sessions.revoke(ann.id, "phone").await.unwrap(), 0);
    assert!(!sessions.rotate(&rotation(&ann, "phone", 3)).await.unwrap());
    assert_eq!(sessions.revoke_all(ann.id).await.unwrap(), 2);
    assert!(!sessions.rotate(&rotation(&ann, "laptop", 1)).await.unwrap());
}

#[tokio::test]
async fn an_account_change_ends_sessions_and_refuses_sign_ins_that_saw_the_old_account() {
    let db = TestDatabase::new().await;
    let (users, sessions) = repositories(&db);
    let ann = new_user(&*users, "ann").await;
    assert!(sessions.save(&session(&ann, "a"), &ann).await.unwrap());

    // An ordinary update leaves the session open.
    let mut named = ann.clone();
    named.update_profile(Some("Ann".into()), None, None);
    users.update(&named).await.unwrap();
    assert!(sessions.rotate(&rotation(&ann, "a", 1)).await.unwrap());

    let mut changed = named.clone();
    changed.update_password("hash-1".into());
    users.update(&changed).await.unwrap();
    assert!(!sessions.rotate(&rotation(&ann, "a", 2)).await.unwrap());
    assert!(!sessions.save(&session(&ann, "b"), &ann).await.unwrap(), "signed in with the old password");
    assert!(sessions.save(&session(&changed, "c"), &changed).await.unwrap());

    for status in [UserStatus::Suspended, UserStatus::Locked] {
        let mut disabled = changed.clone();
        disabled.status = status;
        let name = status.to_string();
        assert!(sessions.save(&session(&changed, &name), &changed).await.unwrap());
        users.update(&disabled).await.unwrap();
        assert!(!sessions.rotate(&rotation(&changed, &name, 1)).await.unwrap());
        assert!(!sessions.save(&session(&changed, "d"), &changed).await.unwrap());
        users.update(&changed).await.unwrap();
    }

    assert!(sessions.save(&session(&changed, "e"), &changed).await.unwrap());
    assert!(users.delete(changed.id).await.unwrap());
    assert!(!sessions.rotate(&rotation(&changed, "e", 1)).await.unwrap());
    assert!(!sessions.save(&session(&changed, "f"), &changed).await.unwrap());
}

/// Whichever of the two is first, no session of the old password stays open.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_sign_in_at_the_moment_of_a_password_change_leaves_no_open_session() {
    let db = TestDatabase::new().await;
    let (users, sessions) = repositories(&db);
    let mut user = new_user(&*users, "ann").await;
    for round in 0..40 {
        let name = format!("race-{round}");
        let mut changed = user.clone();
        changed.update_password(format!("hash-{}", round + 1));
        let (session, stale) = (session(&user, &name), user.clone());
        let (saved, updated) = tokio::join!(
            tokio::spawn({
                let sessions = sessions.clone();
                async move { sessions.save(&session, &stale).await }
            }),
            tokio::spawn({
                let (users, changed) = (users.clone(), changed.clone());
                async move { users.update(&changed).await }
            }),
        );
        saved.unwrap().expect("save");
        updated.unwrap().expect("update");
        assert!(!sessions.rotate(&rotation(&user, &name, 1)).await.unwrap(), "round {round}");
        user = changed;
    }
}
