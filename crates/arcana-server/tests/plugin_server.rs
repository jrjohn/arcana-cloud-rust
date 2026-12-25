//! WebAssembly plugins in the running server (controller layer, which needs no
//! database; the monolithic process is covered by `plugin_server_monolithic`).

mod common;
#[path = "common/plugins.rs"]
mod plugins;

use arcana_core::UserRole;
use common::Server;
use plugins::{check_plugins_end_to_end, token, PluginDir};

/// Something for the controller layer to connect to; never called here.
async fn service_layer() -> String {
    let address = format!("127.0.0.1:{}", common::free_port()).parse().unwrap();
    let health = arcana_proto::health::health_server::HealthServer::new(arcana_grpc::HealthServiceImpl::new());
    tokio::spawn(tonic::transport::Server::builder().add_service(health).serve(address));
    format!("http://{address}")
}

fn controller(service_url: &str) -> Vec<(&str, &str)> {
    vec![
        ("ARCANA_DEPLOYMENT__MODE", "layeredgrpc"),
        ("ARCANA_DEPLOYMENT__LAYER", "controller"),
        ("ARCANA_DEPLOYMENT__SERVICE_URL", service_url),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn controller_layer_serves_plugins_end_to_end() {
    let (service_url, dir) = (service_layer().await, PluginDir::new());
    let (path, key) = (dir.path(), dir.trusted_key());
    let mut settings = controller(&service_url);
    settings.extend([
        ("ARCANA_PLUGINS__ENABLED", "true"),
        ("ARCANA_PLUGINS__DIRECTORY", path.as_str()),
        ("ARCANA_PLUGINS__TRUSTED_KEYS", key.as_str()),
    ]);
    check_plugins_end_to_end(Server::start(&settings).await).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn plugins_are_off_by_default() {
    let (service_url, dir) = (service_layer().await, PluginDir::new());
    let (path, key) = (dir.path(), dir.trusted_key());
    let mut settings = controller(&service_url);
    settings.extend([
        ("ARCANA_PLUGINS__DIRECTORY", path.as_str()),
        ("ARCANA_PLUGINS__TRUSTED_KEYS", key.as_str()),
    ]);
    let server = Server::start(&settings).await;
    let admin = token(UserRole::Admin);
    let (status, body) = server.request("GET", "/api/v1/plugins", Some(&admin), "").await;
    assert_eq!(status, 404, "{body}");
    assert!(body.contains("plugins.enabled = false"), "{body}");
    assert!(!server.log().contains("Plugin started"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn enabling_plugins_without_deciding_whom_to_trust_does_not_start() {
    let service_url = service_layer().await;
    let mut settings = controller(&service_url);
    settings.push(("ARCANA_PLUGINS__ENABLED", "true"));
    let mut server = Server::spawn(&settings);
    assert!(!server.wait().await.success());
    assert!(server.log().contains("plugins.trusted_keys"), "{}", server.log());
}
