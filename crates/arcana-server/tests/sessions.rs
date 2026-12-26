//! What logging out, refreshing, a password change and a disabled account do
//! to a session, checked on the real server with a real `MySQL` database.

mod common;
#[path = "common/mysql.rs"]
mod mysql;

use arcana_proto::auth::{auth_service_client::AuthServiceClient, LoginRequest, LogoutRequest, RefreshTokenRequest};
use arcana_proto::internal_auth::{AuthenticatedChannel, InternalAuth};
use common::{free_port, Server, SECRET};
use mysql::TestMySql;
use serde_json::{json, Value};
use tonic::transport::{Channel, Endpoint};
use tonic::Code;

const PASSWORD: &str = "First-Passw0rd!"; // safe-qube:allow(SQ002) test-only fixture, never used at runtime until=2027-06-01

/// The tokens one client holds.
#[derive(Clone, Debug)]
struct Session {
    access: String,
    refresh: String,
    user_id: String,
}

impl Session {
    fn of(answer: &Value) -> Self {
        let text = |value: &Value| value.as_str().unwrap_or_else(|| panic!("{answer}")).to_string();
        let data = &answer["data"];
        Self {
            access: text(&data["access_token"]),
            refresh: text(&data["refresh_token"]),
            user_id: text(&data["user"]["id"]),
        }
    }
}

async fn register(server: &Server, name: &str) -> Session {
    let body = json!({"username": name, "email": format!("{name}@example.com"), "password": PASSWORD});
    let (status, answer) = server.json("POST", "/api/v1/auth/register", None, &body.to_string()).await;
    assert_eq!(status, 200, "{answer}");
    Session::of(&answer)
}

async fn login(server: &Server, name: &str) -> Session {
    let body = json!({"username_or_email": name, "password": PASSWORD});
    let (status, answer) = server.json("POST", "/api/v1/auth/login", None, &body.to_string()).await;
    assert_eq!(status, 200, "{answer}");
    Session::of(&answer)
}

async fn try_refresh(server: &Server, session: &Session) -> (u16, Value) {
    let body = json!({"refresh_token": session.refresh});
    server.json("POST", "/api/v1/auth/refresh", None, &body.to_string()).await
}

async fn refresh(server: &Server, session: &Session) -> Session {
    let (status, answer) = try_refresh(server, session).await;
    assert_eq!(status, 200, "{answer}");
    Session::of(&answer)
}

async fn assert_refused(server: &Server, session: &Session, why: &str) {
    let (status, answer) = try_refresh(server, session).await;
    assert_eq!(status, 401, "{why}: {answer}");
    assert!(answer["data"].is_null(), "{why}: {answer}");
}

async fn logout(server: &Server, session: &Session) {
    let (status, answer) = server.json("POST", "/api/v1/auth/logout", Some(&session.access), "").await;
    assert_eq!(status, 200, "{answer}");
}

// ----------------------------------------------------------------------------
// Deployments
// ----------------------------------------------------------------------------

/// A running deployment: `rest` answers REST, `grpc` is its `AuthService`.
struct Deployment {
    rest: Server,
    grpc: AuthServiceClient<AuthenticatedChannel>,
    /// The service and repository tiers of a layered deployment.
    tiers: Vec<Server>,
}

async fn monolith(database: &TestMySql) -> Deployment {
    let port = free_port().to_string();
    let rest = Server::start(&[
        ("ARCANA_DATABASE__URL", database.url.as_str()),
        ("ARCANA_REDIS__ENABLED", "false"),
        ("ARCANA_SERVER__GRPC_PORT", port.as_str()),
    ])
    .await;
    Deployment { rest, grpc: auth_client(&port).await, tiers: Vec::new() }
}

/// Controller, service and repository tier, each its own process.
async fn layered(database: &TestMySql) -> Deployment {
    let (repository_port, service_port) = (free_port().to_string(), free_port().to_string());
    let repository_url = format!("http://127.0.0.1:{repository_port}");
    let service_url = format!("http://127.0.0.1:{service_port}");
    let mode = ("ARCANA_DEPLOYMENT__MODE", "layeredgrpc");
    let no_redis = ("ARCANA_REDIS__ENABLED", "false");

    let repository = Server::spawn(&[
        mode,
        no_redis,
        ("ARCANA_DEPLOYMENT__LAYER", "repository"),
        ("ARCANA_DATABASE__URL", database.url.as_str()),
        ("ARCANA_SERVER__GRPC_PORT", repository_port.as_str()),
    ]);
    channel(&repository_port).await;
    let service = Server::spawn(&[
        mode,
        no_redis,
        ("ARCANA_DEPLOYMENT__LAYER", "service"),
        ("ARCANA_DEPLOYMENT__REPOSITORY_URL", repository_url.as_str()),
        ("ARCANA_SERVER__GRPC_PORT", service_port.as_str()),
    ]);
    let grpc = auth_client(&service_port).await;
    let rest = Server::start(&[
        mode,
        no_redis,
        ("ARCANA_DEPLOYMENT__LAYER", "controller"),
        ("ARCANA_DEPLOYMENT__SERVICE_URL", service_url.as_str()),
    ])
    .await;
    Deployment { rest, grpc, tiers: vec![service, repository] }
}

/// Connects to a gRPC port, waiting for the process behind it to come up.
async fn channel(port: &str) -> Channel {
    let endpoint = Endpoint::from_shared(format!("http://127.0.0.1:{port}")).unwrap();
    for _ in 0..600 {
        if let Ok(channel) = endpoint.connect().await {
            return channel;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("nothing is listening on port {port}");
}

async fn auth_client(port: &str) -> AuthServiceClient<AuthenticatedChannel> {
    let secret = InternalAuth::new(SECRET).unwrap();
    AuthServiceClient::with_interceptor(channel(port).await, secret.client_interceptor())
}

async fn grpc_refresh(deployment: &Deployment, session: &Session) -> Result<Session, Code> {
    let request = RefreshTokenRequest { refresh_token: session.refresh.clone() };
    let answer = deployment.grpc.clone().refresh_token(request).await.map_err(|e| e.code())?.into_inner();
    Ok(Session { access: answer.access_token, refresh: answer.refresh_token, user_id: session.user_id.clone() })
}

// ----------------------------------------------------------------------------
// Logging out
// ----------------------------------------------------------------------------

/// Logging out ends that session and no other, over REST and gRPC.
async fn check_logout(deployment: &Deployment) {
    let rest = &deployment.rest;
    let phone = register(rest, "alice").await;
    let laptop = login(rest, "alice").await;
    let phone = refresh(rest, &phone).await;

    logout(rest, &phone).await;
    assert_refused(rest, &phone, "refresh token after logout").await;
    assert_eq!(grpc_refresh(deployment, &phone).await.unwrap_err(), Code::Unauthenticated);
    // The access token is not looked up anywhere: it ends when it expires.
    assert_eq!(rest.json("GET", "/api/v1/auth/me", Some(&phone.access), "").await.0, 200);
    // Logging out twice is not an error.
    logout(rest, &phone).await;

    let laptop = refresh(rest, &laptop).await;
    let laptop = grpc_refresh(deployment, &laptop).await.unwrap();

    // One session, over gRPC.
    let mut grpc = deployment.grpc.clone();
    let request = LoginRequest { username_or_email: "alice".into(), password: PASSWORD.into(), device_id: None };
    let signed_in = grpc.login(request).await.unwrap().into_inner();
    let tablet =
        Session { access: signed_in.access_token, refresh: signed_in.refresh_token, user_id: laptop.user_id.clone() };
    let tablet = refresh(rest, &tablet).await;
    let one = LogoutRequest {
        all_sessions: false,
        user_id: tablet.user_id.clone(),
        session_id: Some(session_id(&tablet.access)),
    };
    grpc.logout(one).await.unwrap();
    assert_refused(rest, &tablet, "refresh token after gRPC logout").await;
    let laptop = refresh(rest, &laptop).await;

    // Every session of the user, and only of that user.
    let bob = register(rest, "bob").await;
    let desktop = login(rest, "alice").await;
    let all = LogoutRequest { all_sessions: true, user_id: laptop.user_id.clone(), session_id: None };
    grpc.logout(all).await.unwrap();
    for session in [&laptop, &desktop] {
        assert_refused(rest, session, "refresh token after logging out everywhere").await;
    }
    refresh(rest, &bob).await;
    refresh(rest, &login(rest, "alice").await).await;

    // A logout that names nobody is an error, not a success that did nothing.
    assert_eq!(grpc.logout(LogoutRequest::default()).await.unwrap_err().code(), Code::InvalidArgument);
}

/// The `session_id` claim of a token, read the way a controller tier reads it.
fn session_id(token: &str) -> String {
    let security = arcana_config::SecurityConfig { jwt_secret: SECRET.into(), ..Default::default() };
    arcana_security::TokenProvider::new(std::sync::Arc::new(security))
        .unwrap()
        .decode_without_validation(token)
        .unwrap()
        .session_id
        .expect("an access token names its session")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn logout_ends_that_session_and_no_other() {
    let database = TestMySql::start().await;
    check_logout(&monolith(&database).await).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn logout_works_the_same_across_separate_tiers() {
    let database = TestMySql::start().await;
    let mut deployment = layered(&database).await;
    check_logout(&deployment).await;
    check_refresh(&deployment, &database, "carol").await;

    // The tier that holds the sessions is gone: nobody gets new tokens, and a
    // logout that did not happen is not reported as one.
    let session = login(&deployment.rest, "alice").await;
    deployment.tiers[1].kill();
    let (status, answer) = try_refresh(&deployment.rest, &session).await;
    assert!(status >= 500 && answer["data"].is_null(), "{status} {answer}");
    let (status, answer) = deployment.rest.json("POST", "/api/v1/auth/logout", Some(&session.access), "").await;
    assert!(status >= 500, "{status} {answer}");
    assert!(answer["error"]["message"].as_str().unwrap().contains("still active"), "{answer}");
}

// ----------------------------------------------------------------------------
// Refreshing
// ----------------------------------------------------------------------------

/// A refresh token works once, also when it is sent many times at once.
async fn check_refresh(deployment: &Deployment, database: &TestMySql, name: &str) {
    let server = &deployment.rest;
    let first = register(server, name).await;
    let stored: Vec<String> = sqlx::query_scalar("SELECT token_hash FROM oauth_tokens WHERE user_id = ?")
        .bind(&first.user_id)
        .fetch_all(&database.pool)
        .await
        .unwrap();
    assert_eq!(stored, [arcana_security::hash_token(&first.refresh)]);

    let attempts = (0..12).map(|_| try_refresh(server, &first));
    let answers = futures::future::join_all(attempts).await;
    let (won, lost): (Vec<_>, Vec<_>) = answers.into_iter().partition(|(status, _)| *status == 200);
    assert_eq!(won.len(), 1, "exactly one of the simultaneous refreshes succeeds");
    assert!(lost.iter().all(|(status, _)| *status == 401), "{lost:?}");
    // The late ones did not cost the client its session.
    let second = refresh(server, &Session::of(&won[0].1)).await;

    // Much later the replaced token turns up again: somebody has a copy.
    sqlx::query("UPDATE oauth_tokens SET last_used_at = last_used_at - INTERVAL 1 HOUR WHERE user_id = ?")
        .bind(&first.user_id)
        .execute(&database.pool)
        .await
        .unwrap();
    assert_refused(server, &first, "replaced refresh token").await;
    assert_refused(server, &second, "session whose replaced token was used again").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refresh_token_works_once() {
    let database = TestMySql::start().await;
    let deployment = monolith(&database).await;
    check_refresh(&deployment, &database, "alice").await;

    // One row per session, however often it is refreshed; expired ones go at the next sign-in.
    let mut session = register(&deployment.rest, "bob").await;
    for _ in 0..3 {
        session = refresh(&deployment.rest, &session).await;
    }
    sqlx::query("UPDATE oauth_tokens SET expires_at = NOW() - INTERVAL 1 DAY WHERE user_id = ?")
        .bind(&session.user_id)
        .execute(&database.pool)
        .await
        .unwrap();
    assert_refused(&deployment.rest, &session, "expired session").await;
    login(&deployment.rest, "bob").await;
    let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM oauth_tokens WHERE user_id = ?")
        .bind(&session.user_id)
        .fetch_one(&database.pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refresh_token_from_before_sessions_were_stored_is_refused() {
    let database = TestMySql::start().await;
    let server = monolith(&database).await.rest;
    let session = register(&server, "alice").await;
    // What an upgrade looks like: a valid token and no stored session.
    sqlx::query("DELETE FROM oauth_tokens").execute(&database.pool).await.unwrap();
    assert_refused(&server, &session, "refresh token from before the upgrade").await;
    assert_eq!(server.json("GET", "/api/v1/auth/me", Some(&session.access), "").await.0, 200);
    refresh(&server, &login(&server, "alice").await).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn without_the_session_table_nothing_is_refreshed_and_logout_fails_clearly() {
    let database = TestMySql::start().await;
    let server = monolith(&database).await.rest;
    let session = register(&server, "alice").await;
    sqlx::query("RENAME TABLE oauth_tokens TO away").execute(&database.pool).await.unwrap();

    let (status, answer) = try_refresh(&server, &session).await;
    assert!(status == 500 && answer["data"].is_null(), "{status} {answer}");
    let (status, answer) = server.json("POST", "/api/v1/auth/logout", Some(&session.access), "").await;
    assert_eq!(status, 500, "{answer}");
    assert!(answer["error"]["message"].as_str().unwrap().contains("still active"), "{answer}");

    sqlx::query("RENAME TABLE away TO oauth_tokens").execute(&database.pool).await.unwrap();
    refresh(&server, &session).await;
}

// ----------------------------------------------------------------------------
// Changes to the account
// ----------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_changed_password_or_a_disabled_or_deleted_account_ends_every_session() {
    let database = TestMySql::start().await;
    let server = monolith(&database).await.rest;
    let admin = register(&server, "admin").await;
    sqlx::query("UPDATE users SET role = 'admin' WHERE id = ?")
        .bind(&admin.user_id)
        .execute(&database.pool)
        .await
        .unwrap();
    let admin = login(&server, "admin").await;

    // Password.
    let here = register(&server, "alice").await;
    let elsewhere = login(&server, "alice").await;
    let user = format!("/api/v1/users/{}", here.user_id);
    let names = json!({"first_name": "Alice"}).to_string();
    let (status, answer) = server.json("PUT", &user, Some(&admin.access), &names).await;
    assert_eq!(status, 200, "{answer}");
    let here = refresh(&server, &here).await; // an ordinary change leaves sessions alone
    let change = json!({"current_password": PASSWORD, "new_password": "Second-Passw0rd!"}).to_string();
    let (status, answer) = server.request("PUT", &format!("{user}/password"), Some(&here.access), &change).await;
    assert_eq!(status, 204, "{answer}");
    for session in [&here, &elsewhere] {
        assert_refused(&server, session, "refresh token after a password change").await;
    }

    // Suspended, and not back when the account is.
    let bob = register(&server, "bob").await;
    let user = format!("/api/v1/users/{}", bob.user_id);
    let set_status = async |status: &str| {
        let body = json!({"status": status}).to_string();
        let (code, answer) = server.json("PATCH", &format!("{user}/status"), Some(&admin.access), &body).await;
        assert_eq!(code, 200, "{answer}");
    };
    set_status("suspended").await;
    let (status, answer) = try_refresh(&server, &bob).await;
    assert!(status == 403 && answer["data"].is_null(), "{status} {answer}");
    set_status("active").await;
    assert_refused(&server, &bob, "refresh token from before the suspension").await;

    // Deleted.
    let bob = login(&server, "bob").await;
    let (status, answer) = server.request("DELETE", &user, Some(&admin.access), "").await;
    assert!(status < 300, "{status} {answer}");
    assert_refused(&server, &bob, "refresh token of a deleted user").await;
    let open: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM oauth_tokens WHERE user_id = ? AND revoked = FALSE")
        .bind(&bob.user_id)
        .fetch_one(&database.pool)
        .await
        .unwrap();
    assert_eq!(open, 0);
}
