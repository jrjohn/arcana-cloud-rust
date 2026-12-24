//! A real Redis for the tests: the one `ARCANA_TEST_REDIS_URL` points at (the
//! CI test lane provides it), otherwise a throwaway container. There is no
//! third option -- without either the tests fail, they are never skipped.

use testcontainers::{
    core::{IntoContainerPort, WaitFor},
    runners::AsyncRunner,
    ContainerAsync, GenericImage,
};

pub struct TestRedis {
    _container: Option<ContainerAsync<GenericImage>>,
    pub url: String,
    /// Unique per test, so tests can share one server.
    pub prefix: String,
}

impl TestRedis {
    pub async fn start() -> Self {
        let prefix = format!("test:{}", uuid::Uuid::new_v4());
        if let Ok(url) = std::env::var("ARCANA_TEST_REDIS_URL") {
            return Self { _container: None, url, prefix };
        }
        let container = GenericImage::new("redis", "8-alpine")
            .with_exposed_port(6379.tcp())
            .with_wait_for(WaitFor::message_on_stdout("Ready to accept connections"))
            .start()
            .await
            .expect("start a Redis container (or set ARCANA_TEST_REDIS_URL)");
        let port = container.get_host_port_ipv4(6379).await.expect("mapped Redis port");
        Self { _container: Some(container), url: format!("redis://127.0.0.1:{port}"), prefix }
    }
}
