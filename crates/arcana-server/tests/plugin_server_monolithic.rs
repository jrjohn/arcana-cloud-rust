//! WebAssembly plugins in the default, monolithic process. Needs Docker for
//! MySQL, like `arcana-repository/tests/user_repository_test.rs`.

mod common;
#[path = "common/plugins.rs"]
mod plugins;

use common::Server;
use plugins::{check_plugins_end_to_end, PluginDir};
use testcontainers::{
    core::{IntoContainerPort, WaitFor},
    runners::AsyncRunner,
    GenericImage, ImageExt,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn monolithic_server_serves_plugins_end_to_end() {
    let mysql = GenericImage::new("mysql", "8.1")
        .with_exposed_port(3306.tcp())
        .with_wait_for(WaitFor::message_on_stderr("X Plugin ready for connections. Bind-address"))
        .with_wait_for(WaitFor::message_on_stderr("/usr/sbin/mysqld: ready for connections."))
        // The first start initialises the data directory; slow on a busy machine.
        .with_startup_timeout(std::time::Duration::from_secs(300))
        .with_env_var("MYSQL_ROOT_PASSWORD", "testpass")
        .with_env_var("MYSQL_DATABASE", "arcana_test")
        .with_env_var("MYSQL_USER", "arcana")
        .with_env_var("MYSQL_PASSWORD", "arcana")
        .start()
        .await
        .expect("start a MySQL container");
    let port = mysql.get_host_port_ipv4(3306).await.unwrap();
    let database = format!("mysql://arcana:arcana@127.0.0.1:{port}/arcana_test");

    let dir = PluginDir::new();
    let (path, key) = (dir.path(), dir.trusted_key());
    let server = Server::start(&[
        ("ARCANA_DATABASE__URL", database.as_str()),
        ("ARCANA_REDIS__ENABLED", "false"),
        ("ARCANA_PLUGINS__ENABLED", "true"),
        ("ARCANA_PLUGINS__DIRECTORY", path.as_str()),
        ("ARCANA_PLUGINS__TRUSTED_KEYS", key.as_str()),
    ])
    .await;
    check_plugins_end_to_end(server).await;
}
