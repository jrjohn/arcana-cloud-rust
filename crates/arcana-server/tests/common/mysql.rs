//! A migrated-by-the-server `MySQL` database for tests that run the real binary.
#![allow(dead_code, reason = "each test binary uses a part of these helpers")]

use sqlx::MySqlPool;
use testcontainers::{
    core::{IntoContainerPort, WaitFor},
    runners::AsyncRunner,
    ContainerAsync, GenericImage, ImageExt,
};

/// An empty database, on the server named by `ARCANA_TEST_MYSQL_URL`
/// (`mysql://root:password@host:port`) or, without it, on a new container.
pub struct TestMySql {
    pub url: String,
    pub pool: MySqlPool,
    _container: Option<ContainerAsync<GenericImage>>,
}

impl TestMySql {
    pub async fn start() -> Self {
        let (server, container) = match std::env::var("ARCANA_TEST_MYSQL_URL") {
            Ok(url) => (url, None),
            Err(_) => {
                let container = start_container().await;
                let port = container.get_host_port_ipv4(3306).await.unwrap();
                (format!("mysql://root:testpass@127.0.0.1:{port}"), Some(container))
            }
        };
        let name = format!("arcana_test_{}", uuid::Uuid::new_v4().simple());
        let admin = MySqlPool::connect(&server).await.expect("connect to MySQL");
        // The name is generated above, never input.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}"))).execute(&admin).await.unwrap();
        admin.close().await;
        let url = format!("{}/{name}", server.trim_end_matches('/'));
        let pool = MySqlPool::connect(&url).await.unwrap();
        Self { url, pool, _container: container }
    }
}

async fn start_container() -> ContainerAsync<GenericImage> {
    GenericImage::new("mysql", "8.1")
        .with_exposed_port(3306.tcp())
        .with_wait_for(WaitFor::message_on_stderr("X Plugin ready for connections. Bind-address"))
        .with_wait_for(WaitFor::message_on_stderr("/usr/sbin/mysqld: ready for connections."))
        // The first start initialises the data directory; slow on a busy machine.
        .with_startup_timeout(std::time::Duration::from_secs(300))
        .with_env_var("MYSQL_ROOT_PASSWORD", "testpass")
        .start()
        .await
        .expect("start a MySQL container")
}
