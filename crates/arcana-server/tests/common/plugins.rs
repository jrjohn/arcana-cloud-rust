//! A plugin directory with good, bad and hostile modules, and the checks every
//! deployment that serves plugins must pass.

use crate::common::{Server, SECRET};
use arcana_config::SecurityConfig;
use arcana_core::{UserId, UserRole};
use arcana_security::TokenProvider;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::json;
use std::sync::Arc;
use tempfile::TempDir;

const ECHO: &str = include_str!("../../../../plugins/examples/echo.wat");

/// The echo plugin under another key, with its service extension replaced.
fn hostile(key: &str, body: &str) -> String {
    // Same length, so the descriptor's address and size stay right.
    assert_eq!(key.len(), 4);
    let start = ECHO.find("(func (export \"arcana_service_invoke\")").unwrap();
    ECHO[..start].replace(r#"\"key\":\"echo\""#, &format!(r#"\"key\":\"{key}\""#))
        + &format!("(func (export \"arcana_service_invoke\") (param i32 i32) (result i64) {body}))")
}

pub struct PluginDir {
    dir: TempDir,
    key: SigningKey,
}

impl PluginDir {
    pub fn new() -> Self {
        let plugins = Self { dir: tempfile::tempdir().unwrap(), key: SigningKey::from_bytes(&[7; 32]) };
        plugins.add("echo", &wat::parse_str(ECHO).unwrap(), true);
        plugins.add("spin", &wat::parse_str(hostile("spin", "(loop (br 0)) (unreachable)")).unwrap(), true);
        plugins.add("trap", &wat::parse_str(hostile("trap", "(unreachable)")).unwrap(), true);
        plugins.add("broken", b"not a module", true);
        let nosy = r#"(module (import "wasi_snapshot_preview1" "environ_get" (func (param i32 i32) (result i32))))"#;
        plugins.add("nosy", &wat::parse_str(nosy).unwrap(), true);
        plugins.add("unsigned", &wat::parse_str(ECHO).unwrap(), false);
        plugins
    }

    fn add(&self, name: &str, module: &[u8], sign: bool) {
        let path = self.dir.path().join(format!("{name}.wasm"));
        std::fs::write(&path, module).unwrap();
        if sign {
            let signature = hex::encode(self.key.sign(module).to_bytes());
            std::fs::write(path.with_extension("wasm.sig"), signature).unwrap();
        }
    }

    pub fn path(&self) -> String {
        self.dir.path().display().to_string()
    }

    pub fn trusted_key(&self) -> String {
        hex::encode(self.key.verifying_key().to_bytes())
    }
}

pub fn token(role: UserRole) -> String {
    let config = SecurityConfig { jwt_secret: SECRET.to_string(), ..SecurityConfig::default() };
    TokenProvider::new(Arc::new(config))
        .unwrap()
        .generate_tokens(UserId::new(), "someone", "someone@example.com", role)
        .unwrap()
        .access_token
}

/// Loads, authorises, calls, survives and stops plugins through the REST API.
pub async fn check_plugins_end_to_end(mut server: Server) {
    let (admin, user) = (token(UserRole::Admin), token(UserRole::User));
    let (admin, user) = (Some(admin.as_str()), Some(user.as_str()));
    let list = "/api/v1/plugins";
    let echo = "/api/v1/plugins/echo/invoke/greet";

    // Management is for admins, calling is for any signed-in user.
    assert_eq!(server.request("GET", list, None, "").await.0, 401);
    assert_eq!(server.request("GET", list, user, "").await.0, 403);
    assert_eq!(server.request("POST", "/api/v1/plugins/echo/disable", None, "").await.0, 401);
    assert_eq!(server.request("POST", "/api/v1/plugins/echo/disable", user, "").await.0, 403);
    assert_eq!(server.request("POST", "/api/v1/plugins/echo/enable", user, "").await.0, 403);
    assert_eq!(server.request("POST", echo, None, "{}").await.0, 401);

    let (status, body) = server.json("GET", list, admin, "").await;
    assert_eq!(status, 200, "{body}");
    let plugins: Vec<_> = body["data"]["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["key"].as_str().unwrap(), p["status"].as_str().unwrap()))
        .collect();
    assert_eq!(plugins, [("echo", "active"), ("spin", "active"), ("trap", "active")]);
    let rejected = body["data"]["rejected"].as_array().unwrap();
    for (entry, (file, reason)) in rejected.iter().zip([
        ("broken.wasm", "not a valid WebAssembly module"),
        ("nosy.wasm", "wasi_snapshot_preview1.environ_get"),
        ("unsigned.wasm", "not signed"),
    ]) {
        assert_eq!(entry["file"], file);
        assert!(entry["reason"].as_str().unwrap().contains(reason), "{entry}");
    }
    assert_eq!(rejected.len(), 3);

    let (status, body) = server.json("POST", echo, user, r#"{"name":"Ada"}"#).await;
    assert_eq!((status, &body["data"]), (200, &json!({"method": "greet", "params": {"name": "Ada"}})));

    // Hostile plugins fail alone.
    for (key, reason) in [("trap", "trapped"), ("spin", "CPU budget exhausted")] {
        let (status, body) = server.json("POST", &format!("/api/v1/plugins/{key}/invoke/x"), user, "{}").await;
        assert_eq!(status, 502, "{body}");
        assert!(body["error"]["message"].as_str().unwrap().contains(reason), "{body}");
    }
    assert_eq!(server.request("GET", "/health", None, "").await.0, 200);
    assert_eq!(server.request("POST", echo, user, "{}").await.0, 200);

    // Stop and start.
    let (status, body) = server.json("POST", "/api/v1/plugins/echo/disable", admin, "").await;
    assert_eq!((status, &body["data"]["status"]), (200, &json!("inactive")));
    assert_eq!(server.request("POST", echo, user, "{}").await.0, 400);
    let (status, body) = server.json("POST", "/api/v1/plugins/echo/enable", admin, "").await;
    assert_eq!((status, &body["data"]["status"]), (200, &json!("active")));
    assert_eq!(server.request("POST", echo, user, "{}").await.0, 200);
    assert_eq!(server.request("POST", "/api/v1/plugins/ghost/enable", admin, "").await.0, 404);

    let before = server.log();
    assert!(!before.contains("Plugins stopped"));
    assert!(server.terminate().await.success(), "{}", server.log());
    let after = server.log();
    let shutdown = &after[before.len()..];
    assert_eq!(shutdown.matches("Plugin stopped").count(), 3, "{shutdown}");
    assert!(shutdown.contains("Plugins stopped"), "{shutdown}");
}
