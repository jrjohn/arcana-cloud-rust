//! The plugin manager runs real WebAssembly under real limits.
//!
//! Plugins are written in the WebAssembly text format and assembled here, so
//! there are no opaque binaries in the repository. Most of them are hostile.

use arcana_config::PluginConfig;
use arcana_core::{ArcanaError, ArcanaResult, PluginId};
use arcana_plugin_api::PluginState;
use arcana_plugin_runtime::PluginManager;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

const ECHO: &str = include_str!("../../../plugins/examples/echo.wat");

/// `() -> reply` for a service that ignores its input: the text at 2048.
const STATIC_REPLY: &str = r#"(data (i32.const 2048) "{\"ok\":1}")"#;
const RETURN_STATIC_REPLY: &str = "(i64.const 0x0000080000000008)";

fn wasm(text: &str) -> Vec<u8> {
    wat::parse_str(text).expect("test plugin assembles")
}

/// A plugin with a valid descriptor, one page of memory and `body`.
fn plugin_with(key: &str, memory: &str, body: &str) -> Vec<u8> {
    let descriptor = json!({
        "key": key, "name": key, "version": "1.0.0", "description": "", "author": "", "min_platform_version": "",
    })
    .to_string();
    wasm(&format!(
        r#"(module {memory}
             (data (i32.const 0) "{}")
             (func (export "arcana_descriptor_ptr") (result i32) (i32.const 0))
             (func (export "arcana_descriptor_len") (result i32) (i32.const {}))
             {body})"#,
        descriptor.replace('"', "\\\""),
        descriptor.len(),
    ))
}

/// A plugin whose service extension is `invoke` (a body returning `i64`).
fn service(key: &str, extra: &str, invoke: &str) -> Vec<u8> {
    plugin_with(
        key,
        r#"(memory (export "memory") 1)"#,
        &format!(
            r#"{extra}
               (func (export "arcana_alloc") (param i32) (result i32) (i32.const 4096))
               (func (export "arcana_service_invoke") (param i32 i32) (result i64) {invoke})"#
        ),
    )
}

fn config() -> PluginConfig {
    PluginConfig {
        enabled: true,
        verify_signatures: false,
        fuel_per_call: 1_000_000,
        ..PluginConfig::default()
    }
}

fn manager(config: &PluginConfig) -> PluginManager {
    PluginManager::new(config).unwrap()
}

async fn start(manager: &PluginManager, module: Vec<u8>) -> PluginId {
    let id = manager.install(module, None).await.unwrap();
    manager.enable(&id).await.unwrap();
    id
}

async fn call(manager: &PluginManager, id: &PluginId) -> ArcanaResult<Value> {
    manager.invoke(id, "m", json!({})).await
}

#[track_caller]
fn assert_execution_error(result: &ArcanaResult<Value>, expected: &str) {
    assert!(
        matches!(result, Err(ArcanaError::PluginExecution { message, .. }) if message.contains(expected)),
        "expected `{expected}`, got {result:?}"
    );
}

#[track_caller]
fn assert_refused<T: std::fmt::Debug>(result: &ArcanaResult<T>, expected: &str) {
    assert!(
        matches!(result, Err(ArcanaError::PluginLoading(message)) if message.contains(expected)),
        "expected `{expected}`, got {result:?}"
    );
}

// ---------------------------------------------------------------------------
// The happy path
// ---------------------------------------------------------------------------

#[tokio::test]
async fn wasm_plugin_is_compiled_described_and_executed() {
    let manager = manager(&config());
    let id = manager.install(wasm(ECHO), None).await.unwrap();

    // The descriptor came out of the module's memory.
    let plugin = &manager.installed().await[0];
    assert_eq!((id.as_str(), plugin.descriptor.name.as_str()), ("echo", "Echo"));
    assert_eq!(plugin.state, PluginState::Installed);
    assert!(plugin.provides_service);

    let inactive = call(&manager, &id).await;
    assert!(matches!(inactive, Err(ArcanaError::BusinessRule(_))), "{inactive:?}");

    manager.enable(&id).await.unwrap();
    let reply = manager.invoke(&id, "greet", json!({"name": "Ada \u{1f600}"})).await.unwrap();
    assert_eq!(reply, json!({"method": "greet", "params": {"name": "Ada \u{1f600}"}}));

    manager.disable(&id).await.unwrap();
    let stopped = call(&manager, &id).await;
    assert!(matches!(stopped, Err(ArcanaError::BusinessRule(_))), "{stopped:?}");
}

#[tokio::test]
async fn payloads_up_to_the_limit_fit_and_larger_ones_are_refused() {
    let manager = manager(&config());
    let id = start(&manager, wasm(ECHO)).await;
    let half = "x".repeat(512 * 1024);
    assert_eq!(manager.invoke(&id, "m", json!(half)).await.unwrap()["params"], json!(half));

    let huge = manager.invoke(&id, "m", json!("x".repeat(1024 * 1024))).await;
    assert!(matches!(huge, Err(ArcanaError::Validation(_))), "{huge:?}");
}

#[tokio::test]
async fn an_error_reply_reaches_the_caller() {
    let manager = manager(&config());
    let id = start(
        &manager,
        service("picky", r#"(data (i32.const 2048) "{\"error\":\"no such method\"}")"#, "(i64.const 0x000008000000001a)"),
    )
    .await;
    let reply = call(&manager, &id).await;
    assert!(matches!(&reply, Err(ArcanaError::BusinessRule(m)) if m.contains("no such method")), "{reply:?}");
}

// ---------------------------------------------------------------------------
// CPU and time
// ---------------------------------------------------------------------------

#[tokio::test]
async fn runaway_plugin_is_stopped_by_its_fuel_budget() {
    let manager = manager(&config());
    let id = start(&manager, service("spin", "", "(loop (br 0)) (unreachable)")).await;
    assert_execution_error(&call(&manager, &id).await, "CPU budget exhausted");
}

#[tokio::test]
async fn runaway_plugin_is_stopped_by_the_time_limit_when_fuel_is_plentiful() {
    // Bulk memory is the case fuel misses: this budget lasts far longer than the
    // time limit. It is finite so that without a time limit the test fails
    // (`CPU budget exhausted`) instead of hanging.
    let manager = manager(&PluginConfig { fuel_per_call: 100_000_000, execution_timeout_secs: 1, ..config() });
    let fill = "(loop (memory.fill (i32.const 8192) (i32.const 0) (i32.const 50000)) (br 0)) (unreachable)";
    let id = start(&manager, service("spin", "", fill)).await;
    let started = Instant::now();
    assert_execution_error(&call(&manager, &id).await, "time limit exceeded");
    assert!(started.elapsed() < Duration::from_secs(10), "{:?}", started.elapsed());
}

#[tokio::test]
async fn a_start_function_that_never_returns_is_refused() {
    let manager = manager(&config());
    let module = plugin_with("boot", r#"(memory (export "memory") 1)"#, "(func $s (loop (br 0))) (start $s)");
    assert_refused(&manager.install(module, None).await, "CPU budget exhausted");
}

/// Single-threaded runtime: if a plugin ran on it, nothing else could.
#[tokio::test(flavor = "current_thread")]
async fn a_busy_plugin_does_not_stall_other_requests() {
    let manager = Arc::new(manager(&PluginConfig {
        fuel_per_call: 30_000_000_000,
        execution_timeout_secs: 2,
        max_concurrent_calls: 1,
        ..config()
    }));
    let spin = start(&manager, service("spin", "", "(loop (br 0)) (unreachable)")).await;
    let echo = start(&manager, wasm(ECHO)).await;

    let busy = tokio::spawn({
        let (manager, spin) = (Arc::clone(&manager), spin.clone());
        async move { call(&manager, &spin).await }
    });
    let started = Instant::now();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(started.elapsed() < Duration::from_secs(1), "the event loop was blocked");

    // The only slot is taken, so a second call is turned away, not queued.
    let refused = call(&manager, &echo).await;
    assert!(matches!(refused, Err(ArcanaError::RateLimitExceeded)), "{refused:?}");

    assert_execution_error(&busy.await.unwrap(), "time limit exceeded");
    call(&manager, &echo).await.expect("the slot is free again");
}

// ---------------------------------------------------------------------------
// Memory and stack
// ---------------------------------------------------------------------------

#[tokio::test]
async fn memory_growth_beyond_the_cap_fails_inside_the_plugin() {
    // 512 pages = 32 MiB on top of the first page; traps if it is denied.
    let grow = format!(
        "(if (i32.eq (memory.grow (i32.const 512)) (i32.const -1)) (then (unreachable))) {RETURN_STATIC_REPLY}"
    );
    let module = service("grow", STATIC_REPLY, &grow);

    let small = manager(&PluginConfig { max_memory_bytes: 16 * 1024 * 1024, ..config() });
    let id = start(&small, module.clone()).await;
    assert_execution_error(&call(&small, &id).await, "trapped");

    // Control: the same module works under a cap that allows it.
    let large = manager(&PluginConfig { max_memory_bytes: 64 * 1024 * 1024, ..config() });
    let id = start(&large, module).await;
    assert_eq!(call(&large, &id).await.unwrap(), json!(1));
}

#[tokio::test]
async fn modules_that_start_with_too_much_memory_or_table_are_refused() {
    let manager = manager(&config());
    let memory = plugin_with("fat", r#"(memory (export "memory") 60000)"#, "");
    assert_refused(&manager.install(memory, None).await, "memory");
    // A table is host memory too: 100 million entries would be ~800 MB.
    let table = plugin_with("wide", r#"(memory (export "memory") 1)"#, "(table 100000000 funcref)");
    assert_refused(&manager.install(table, None).await, "table");
}

#[tokio::test]
async fn endless_recursion_traps_instead_of_overflowing_the_host_stack() {
    let manager = manager(&PluginConfig { fuel_per_call: u64::MAX, ..config() });
    let id = start(&manager, service("deep", "(func $f (call $f) (call $f))", "(call $f) (unreachable)")).await;
    assert_execution_error(&call(&manager, &id).await, "call stack exhausted");
}

// ---------------------------------------------------------------------------
// Isolation and host access
// ---------------------------------------------------------------------------

#[tokio::test]
async fn a_trapping_plugin_leaves_the_others_working() {
    let manager = manager(&config());
    let echo = start(&manager, wasm(ECHO)).await;
    let crash = start(&manager, service("crash", "", "(unreachable)")).await;
    for _ in 0..3 {
        assert_execution_error(&call(&manager, &crash).await, "trapped");
        call(&manager, &echo).await.unwrap();
    }
}

#[tokio::test]
async fn nothing_survives_from_one_call_to_the_next() {
    let manager = manager(&config());
    // Traps when the global was already set by an earlier call.
    let once = format!(
        "(if (global.get $used) (then (unreachable))) (global.set $used (i32.const 1)) {RETURN_STATIC_REPLY}"
    );
    let extra = format!("(global $used (mut i32) (i32.const 0)) {STATIC_REPLY}");
    let id = start(&manager, service("once", &extra, &once)).await;
    for _ in 0..3 {
        assert_eq!(call(&manager, &id).await.unwrap(), json!(1));
    }
}

#[tokio::test]
async fn modules_that_ask_for_files_network_or_environment_are_refused() {
    let manager = manager(&config());
    for (module, name) in [
        ("wasi_snapshot_preview1", "path_open"),
        ("wasi_snapshot_preview1", "fd_write"),
        ("wasi_snapshot_preview1", "sock_send"),
        ("wasi_snapshot_preview1", "environ_get"),
        ("env", "anything"),
    ] {
        let text = format!(r#"(module (import "{module}" "{name}" (func)) (memory (export "memory") 1))"#);
        assert_refused(&manager.install(wasm(&text), None).await, &format!("{module}.{name}"));
    }
}

#[tokio::test]
async fn addresses_outside_plugin_memory_are_not_followed() {
    let manager = manager(&config());
    for (key, invoke, expected) in [
        ("far", "(i64.const 0x7fffffff00000008)", "outside its memory"),
        ("wrap", "(i64.const 0xffffffff000000ff)", "outside its memory"),
        ("long", "(i64.const 0x00000000ffffffff)", "the limit is"),
    ] {
        let id = start(&manager, service(key, "", invoke)).await;
        assert_execution_error(&call(&manager, &id).await, expected);
    }
    let bad_alloc = plugin_with(
        "alloc",
        r#"(memory (export "memory") 1)"#,
        r#"(func (export "arcana_alloc") (param i32) (result i32) (i32.const -8))
           (func (export "arcana_service_invoke") (param i32 i32) (result i64) (i64.const 0))"#,
    );
    let id = start(&manager, bad_alloc).await;
    assert_execution_error(&call(&manager, &id).await, "outside plugin memory");
}

#[tokio::test]
async fn a_reply_that_is_not_a_service_reply_is_an_error() {
    let manager = manager(&config());
    let id = start(&manager, service("noise", "", "(i64.const 0x0000100000000010)")).await;
    assert_execution_error(&call(&manager, &id).await, "not a service reply");
}

// ---------------------------------------------------------------------------
// What is loaded
// ---------------------------------------------------------------------------

#[tokio::test]
async fn invalid_modules_are_refused_with_the_reason() {
    let manager = manager(&config());
    let memory = r#"(memory (export "memory") 1)"#;

    assert_refused(&manager.install(b"not wasm".to_vec(), None).await, "not a valid WebAssembly module");
    // The text format is for tests; the server reads binaries only.
    assert_refused(&manager.install(ECHO.as_bytes().to_vec(), None).await, "not a valid WebAssembly module");
    assert_refused(&manager.install(wasm("(module)"), None).await, "does not export `memory`");
    assert_refused(
        &manager.install(wasm(&format!("(module {memory})")), None).await,
        "arcana_descriptor_ptr",
    );
    let not_json = format!(
        r#"(module {memory} (func (export "arcana_descriptor_ptr") (result i32) (i32.const 0))
                            (func (export "arcana_descriptor_len") (result i32) (i32.const 4)))"#
    );
    assert_refused(&manager.install(wasm(&not_json), None).await, "invalid descriptor");
    assert_refused(&manager.install(plugin_with("../up", memory, ""), None).await, "invalid descriptor key");

    let mistyped = r#"(func (export "arcana_service_invoke") (param i32 i32) (result i32) (i32.const 0))"#;
    assert_refused(&manager.install(plugin_with("typo", memory, mistyped), None).await, "arcana_service_invoke");
    let no_alloc = r#"(func (export "arcana_service_invoke") (param i32 i32) (result i64) (i64.const 0))"#;
    assert_refused(&manager.install(plugin_with("half", memory, no_alloc), None).await, "arcana_alloc");

    manager.install(wasm(ECHO), None).await.unwrap();
    assert_refused(&manager.install(wasm(ECHO), None).await, "already installed");
}

#[tokio::test]
async fn directory_is_loaded_and_started_and_bad_files_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, bytes: &[u8]| std::fs::write(dir.path().join(name), bytes).unwrap();
    write("a-echo.wasm", &wasm(ECHO));
    write("b-echo-again.wasm", &wasm(ECHO));
    write("c-broken.wasm", b"nope");
    write("d-huge.wasm", &vec![0; 16 * 1024 * 1024 + 1]);
    write("ignored.txt", b"nope");
    std::fs::create_dir(dir.path().join("e-directory.wasm")).unwrap();
    let refuses = r#"(func (export "arcana_on_enable") (result i32) (i32.const 7))"#;
    write("f-refuses.wasm", &plugin_with("refuses", r#"(memory (export "memory") 1)"#, refuses));

    let manager = manager(&PluginConfig { directory: dir.path().display().to_string(), ..config() });
    manager.load_directory().await.unwrap();

    let states: Vec<_> = manager
        .installed()
        .await
        .into_iter()
        .map(|p| (p.descriptor.key, p.state, p.error))
        .collect();
    assert_eq!(states[0], ("echo".to_string(), PluginState::Active, None));
    assert_eq!((states[1].0.as_str(), states[1].1), ("refuses", PluginState::Installed));
    assert!(states[1].2.as_ref().unwrap().contains("status 7"), "{states:?}");
    assert_eq!(states.len(), 2);

    let rejected = manager.rejected().await;
    let files: Vec<_> = rejected.iter().map(|r| r.file.as_str()).collect();
    assert_eq!(files, ["b-echo-again.wasm", "c-broken.wasm", "d-huge.wasm", "e-directory.wasm"]);
    for (rejection, reason) in rejected.iter().zip(["already installed", "not a valid", "larger than", "regular file"]) {
        assert!(rejection.reason.contains(reason), "{rejection:?}");
    }

    manager.shutdown().await;
    assert!(manager.installed().await.iter().all(|p| p.state != PluginState::Active));
}

#[tokio::test]
async fn unknown_plugins_are_not_found_and_plugins_without_a_service_cannot_be_invoked() {
    let manager = manager(&config());
    let ghost = PluginId::new("ghost");
    for result in [manager.enable(&ghost).await.map(|_| ()), call(&manager, &ghost).await.map(|_| ())] {
        assert!(matches!(result, Err(ArcanaError::PluginNotFound(_))), "{result:?}");
    }
    // A failing stop hook does not keep a plugin running.
    let body = r#"(func (export "arcana_on_disable") (result i32) (unreachable))"#;
    let id = start(&manager, plugin_with("mute", r#"(memory (export "memory") 1)"#, body)).await;
    let result = call(&manager, &id).await;
    assert!(matches!(&result, Err(ArcanaError::BusinessRule(m)) if m.contains("no service")), "{result:?}");
    assert_eq!(manager.disable(&id).await.unwrap().state, PluginState::Resolved);
}

// ---------------------------------------------------------------------------
// Signatures
// ---------------------------------------------------------------------------

fn signing(trusted: &SigningKey) -> PluginConfig {
    PluginConfig {
        verify_signatures: true,
        trusted_keys: vec![hex::encode(trusted.verifying_key().to_bytes())],
        ..config()
    }
}

#[tokio::test]
async fn only_modules_signed_by_a_trusted_key_are_loaded() {
    let trusted = SigningKey::from_bytes(&[1; 32]);
    let stranger = SigningKey::from_bytes(&[2; 32]);
    let sign = |key: &SigningKey, bytes: &[u8]| hex::encode(key.sign(bytes).to_bytes());
    let module = wasm(ECHO);
    let mut tampered = module.clone();
    *tampered.last_mut().unwrap() ^= 1;

    let manager = manager(&signing(&trusted));
    assert_refused(&manager.install(module.clone(), None).await, "not signed");
    assert_refused(&manager.install(module.clone(), Some("zz")).await, "not a hex-encoded");
    assert_refused(&manager.install(module.clone(), Some(&sign(&stranger, &module))).await, "does not match");
    assert_refused(&manager.install(tampered, Some(&sign(&trusted, &module))).await, "does not match");
    let id = manager.install(module.clone(), Some(&sign(&trusted, &module))).await.unwrap();
    assert_eq!(id.as_str(), "echo");
}

#[tokio::test]
async fn signature_files_are_read_from_the_directory() {
    let key = SigningKey::from_bytes(&[1; 32]);
    let dir = tempfile::tempdir().unwrap();
    let module = wasm(ECHO);
    std::fs::write(dir.path().join("signed.wasm"), &module).unwrap();
    let signature = hex::encode(key.sign(&module).to_bytes()) + "\n";
    std::fs::write(dir.path().join("signed.wasm.sig"), signature).unwrap();
    std::fs::write(dir.path().join("unsigned.wasm"), service("other", "", "(i64.const 0)")).unwrap();

    let manager = manager(&PluginConfig { directory: dir.path().display().to_string(), ..signing(&key) });
    manager.load_directory().await.unwrap();
    assert_eq!(manager.installed().await.len(), 1);
    let rejected = manager.rejected().await;
    assert_eq!(rejected[0].file, "unsigned.wasm");
    assert!(rejected[0].reason.contains("not signed"));
}

#[test]
fn requiring_signatures_without_usable_keys_is_a_configuration_error() {
    let weak = hex::encode([0u8; 32]);
    for trusted_keys in [vec![], vec!["abc".to_string()], vec![weak]] {
        let result = PluginManager::new(&PluginConfig { verify_signatures: true, trusted_keys, ..config() });
        assert!(matches!(result.err(), Some(ArcanaError::Configuration(_))));
    }
}
