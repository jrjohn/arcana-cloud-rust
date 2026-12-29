//! `[rate_limit]` on the running server: REST and gRPC, as one process and as
//! separate tiers. Each start-up path in `main.rs` attaches the limiter itself.

mod common;
#[path = "common/deployment.rs"]
mod deployment;
#[path = "common/mysql.rs"]
mod mysql;

use arcana_proto::auth::RefreshTokenRequest;
use deployment::{layered_with, monolith_with, Deployment};
use mysql::TestMySql;
use tonic::Code;

const BURST: usize = 3;
/// Far more than the burst plus what a slow run regains at one call per second.
const CALLS: usize = 200;
const LIMIT: [(&str, &str); 3] = [
    ("ARCANA_RATE_LIMIT__ENABLED", "true"),
    ("ARCANA_RATE_LIMIT__REQUESTS_PER_SECOND", "1"),
    ("ARCANA_RATE_LIMIT__BURST", "3"),
];

/// The burst is answered, a flood is refused, probes are not limited.
async fn check_limits(mut deployment: Deployment) {
    let rest = &deployment.rest;
    let mut refused = 0;
    for call in 0..CALLS {
        let (status, body) = rest.request("GET", "/api/v1/auth/me", None, "").await;
        match status {
            401 => {}
            429 if call >= BURST => refused += 1,
            other => panic!("REST call {call}: {other} {body}"),
        }
    }
    assert!(refused > 0, "{CALLS} REST calls and none was refused");
    assert_eq!(rest.request("GET", "/health", None, "").await.0, 200);

    // gRPC has its own bucket, on the tier that serves `AuthService`.
    let mut refused = 0;
    for call in 0..CALLS {
        let request = RefreshTokenRequest { refresh_token: "not a token".into() };
        match deployment.grpc.refresh_token(request).await.unwrap_err().code() {
            Code::Unauthenticated => {}
            Code::ResourceExhausted if call >= BURST => refused += 1,
            other => panic!("gRPC call {call}: {other:?}"),
        }
    }
    assert!(refused > 0, "{CALLS} gRPC calls and none was refused");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_process_limits_rest_and_grpc() {
    let database = TestMySql::start().await;
    check_limits(monolith_with(&database, &LIMIT).await).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn separate_tiers_limit_rest_and_grpc() {
    let database = TestMySql::start().await;
    check_limits(layered_with(&database, &LIMIT).await).await;
}
