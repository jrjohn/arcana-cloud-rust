//! The real server as one process or as three tiers, on a real `MySQL`.
#![allow(dead_code, reason = "each test binary uses a part of these helpers")]

use crate::common::{free_port, Server, SECRET};
use crate::mysql::TestMySql;
use arcana_proto::auth::auth_service_client::AuthServiceClient;
use arcana_proto::internal_auth::{AuthenticatedChannel, InternalAuth};
use tonic::transport::{Channel, Endpoint};

/// A running deployment: `rest` answers REST, `grpc` is its `AuthService`.
pub struct Deployment {
    pub rest: Server,
    pub grpc: AuthServiceClient<AuthenticatedChannel>,
    /// The service and repository tiers of a layered deployment.
    pub tiers: Vec<Server>,
}

pub async fn monolith(database: &TestMySql) -> Deployment {
    monolith_with(database, &[]).await
}

/// A single process, with further `ARCANA_*` settings.
pub async fn monolith_with(database: &TestMySql, settings: &[(&str, &str)]) -> Deployment {
    let port = free_port().to_string();
    let own = [
        ("ARCANA_DATABASE__URL", database.url.as_str()),
        ("ARCANA_REDIS__ENABLED", "false"),
        ("ARCANA_SERVER__GRPC_PORT", port.as_str()),
    ];
    let rest = Server::start(&[&own, settings].concat()).await;
    Deployment { rest, grpc: auth_client(&port).await, tiers: Vec::new() }
}

/// Controller, service and repository tier, each its own process.
pub async fn layered(database: &TestMySql) -> Deployment {
    layered_with(database, &[]).await
}

/// Three tiers; `settings` go to the two that take calls from clients, controller and service.
pub async fn layered_with(database: &TestMySql, settings: &[(&str, &str)]) -> Deployment {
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
    let own = [
        mode,
        no_redis,
        ("ARCANA_DEPLOYMENT__LAYER", "service"),
        ("ARCANA_DEPLOYMENT__REPOSITORY_URL", repository_url.as_str()),
        ("ARCANA_SERVER__GRPC_PORT", service_port.as_str()),
    ];
    let service = Server::spawn(&[&own, settings].concat());
    let grpc = auth_client(&service_port).await;
    let own = [
        mode,
        no_redis,
        ("ARCANA_DEPLOYMENT__LAYER", "controller"),
        ("ARCANA_DEPLOYMENT__SERVICE_URL", service_url.as_str()),
    ];
    let rest = Server::start(&[&own, settings].concat()).await;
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
