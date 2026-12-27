//! WebAssembly plugins in the default, monolithic process, on a real `MySQL`.

mod common;
#[path = "common/mysql.rs"]
mod mysql;
#[path = "common/plugins.rs"]
mod plugins;

use common::Server;
use mysql::TestMySql;
use plugins::{check_plugins_end_to_end, PluginDir};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn monolithic_server_serves_plugins_end_to_end() {
    let database = TestMySql::start().await;

    let dir = PluginDir::new();
    let (path, key) = (dir.path(), dir.trusted_key());
    let server = Server::start(&[
        ("ARCANA_DATABASE__URL", database.url.as_str()),
        ("ARCANA_REDIS__ENABLED", "false"),
        ("ARCANA_PLUGINS__ENABLED", "true"),
        ("ARCANA_PLUGINS__DIRECTORY", path.as_str()),
        ("ARCANA_PLUGINS__TRUSTED_KEYS", key.as_str()),
    ])
    .await;
    check_plugins_end_to_end(server).await;
}
