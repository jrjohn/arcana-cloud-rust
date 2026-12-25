//! Runs the real `arcana-server` binary, configured the way a deployment
//! configures it: the shipped `config/` plus `ARCANA_*` variables.
#![allow(dead_code, reason = "each test binary uses a part of these helpers")]

use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use testcontainers::{
    core::{IntoContainerPort, WaitFor},
    runners::AsyncRunner,
    ContainerAsync, GenericImage,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub const SECRET: &str = "test-secret-that-is-at-least-32-characters"; // safe-qube:allow(SQ002) test-only fixture, never used at runtime until=2027-06-01

pub fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

/// A running server process; killed when dropped.
pub struct Server {
    child: Child,
    port: u16,
    log: Arc<Mutex<String>>,
}

impl Server {
    /// Spawns the binary without waiting for it to come up.
    pub fn spawn(settings: &[(&str, &str)]) -> Self {
        let port = free_port();
        let mut command = Command::new(env!("CARGO_BIN_EXE_arcana-server"));
        for (name, _) in std::env::vars().filter(|(name, _)| name.starts_with("ARCANA_")) {
            command.env_remove(name);
        }
        let mut child = command
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .env("RUST_LOG", "info")
            .env("NO_COLOR", "1")
            .env("GRPC_SHARED_SECRET", SECRET)
            .env("ARCANA_SECURITY__JWT_SECRET", SECRET)
            .env("ARCANA_OBSERVABILITY__TRACING_ENABLED", "false")
            .env("ARCANA_SERVER__REST_HOST", "127.0.0.1")
            .env("ARCANA_SERVER__REST_PORT", port.to_string())
            .env("ARCANA_SERVER__GRPC_HOST", "127.0.0.1")
            .env("ARCANA_SERVER__GRPC_PORT", free_port().to_string())
            .envs(settings.iter().copied())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start arcana-server");

        let log = Arc::new(Mutex::new(String::new()));
        let outputs: [Box<dyn std::io::Read + Send>; 2] =
            [Box::new(child.stdout.take().unwrap()), Box::new(child.stderr.take().unwrap())];
        for output in outputs {
            let log = Arc::clone(&log);
            std::thread::spawn(move || {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    let mut log = log.lock().unwrap();
                    log.push_str(&line);
                    log.push('\n');
                }
            });
        }
        Self { child, port, log }
    }

    /// Spawns the binary and waits until `/health` answers.
    pub async fn start(settings: &[(&str, &str)]) -> Self {
        let mut server = Self::spawn(settings);
        for _ in 0..600 {
            if let Some(status) = server.child.try_wait().unwrap() {
                panic!("server exited with {status}:\n{}", server.log());
            }
            if matches!(server.try_request("GET", "/health", None, "").await, Ok((200, _))) {
                return server;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("server did not become healthy:\n{}", server.log());
    }

    pub fn log(&self) -> String {
        self.log.lock().unwrap().clone()
    }

    pub async fn request(&self, method: &str, path: &str, token: Option<&str>, body: &str) -> (u16, String) {
        self.try_request(method, path, token, body)
            .await
            .unwrap_or_else(|e| panic!("{method} {path}: {e}\n{}", self.log()))
    }

    /// Like [`Self::request`], for JSON answers.
    pub async fn json(&self, method: &str, path: &str, token: Option<&str>, body: &str) -> (u16, Value) {
        let (status, text) = self.request(method, path, token, body).await;
        (status, serde_json::from_str(&text).unwrap_or(Value::Null))
    }

    async fn try_request(
        &self,
        method: &str,
        path: &str,
        token: Option<&str>,
        body: &str,
    ) -> std::io::Result<(u16, String)> {
        let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", self.port)).await?;
        let auth = token.map_or_else(String::new, |t| format!("Authorization: Bearer {t}\r\n"));
        let request = format!(
            "{method} {path} HTTP/1.0\r\nHost: localhost\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).await?;
        let mut response = String::new();
        stream.read_to_string(&mut response).await?;
        let (head, body) = response.split_once("\r\n\r\n").unwrap_or((&response, ""));
        let status = head.split(' ').nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        Ok((status, body.to_string()))
    }

    /// Sends SIGKILL: no cleanup of any kind runs.
    pub fn kill(&mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }

    /// Sends SIGTERM, as Kubernetes and Docker do, and waits for the exit.
    pub async fn terminate(&mut self) -> ExitStatus {
        let pid = self.child.id().to_string();
        assert!(Command::new("kill").args(["-TERM", &pid]).status().unwrap().success());
        self.wait().await
    }

    pub async fn wait(&mut self) -> ExitStatus {
        for _ in 0..600 {
            if let Some(status) = self.child.try_wait().unwrap() {
                // Let the reader threads drain what is left in the pipes.
                tokio::time::sleep(Duration::from_millis(200)).await;
                return status;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("server did not exit:\n{}", self.log());
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A real Redis: the one `ARCANA_TEST_REDIS_URL` points at (the CI test lane
/// provides it), otherwise a throwaway container.
pub struct TestRedis {
    _container: Option<ContainerAsync<GenericImage>>,
    pub url: String,
    pub prefix: String,
}

impl TestRedis {
    pub async fn start() -> Self {
        let prefix = format!("test:{}", arcana_core::UserId::new());
        if let Ok(url) = std::env::var("ARCANA_TEST_REDIS_URL") {
            return Self { _container: None, url, prefix };
        }
        let container = GenericImage::new("redis", "8-alpine")
            .with_exposed_port(6379.tcp())
            .with_wait_for(WaitFor::message_on_stdout("Ready to accept connections"))
            .start()
            .await
            .expect("start a Redis container (or set ARCANA_TEST_REDIS_URL)");
        let port = container.get_host_port_ipv4(6379).await.unwrap();
        Self { _container: Some(container), url: format!("redis://127.0.0.1:{port}"), prefix }
    }
}
