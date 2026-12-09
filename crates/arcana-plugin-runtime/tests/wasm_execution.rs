//! The plugin manager really compiles and runs WebAssembly with Wasmtime.
//!
//! Plugins here are written in the WebAssembly text format so the test needs
//! no wasm32 toolchain; Wasmtime compiles the text the same way it compiles a
//! `.wasm` binary.

use arcana_config::PluginConfig;
use arcana_core::ArcanaError;
use arcana_plugin_api::PluginState;
use arcana_plugin_runtime::PluginManager;

const DESCRIPTOR: &str = r#"{"key":"adder","name":"Adder","version":"1.0.0","description":"adds","author":"test","min_platform_version":"0.1.0"}"#;

fn adder_plugin() -> String {
    format!(
        r#"(module
  (memory (export "memory") 1)
  (data (i32.const 0) "{json}")
  (func (export "arcana_descriptor_ptr") (result i32) i32.const 0)
  (func (export "arcana_descriptor_len") (result i32) i32.const {len})
  (func (export "add") (param i32 i32) (result i32)
    local.get 0
    local.get 1
    i32.add)
  (func (export "spin") (loop br 0)))"#,
        json = DESCRIPTOR.replace('"', "\\\""),
        len = DESCRIPTOR.len()
    )
}

fn manager() -> PluginManager {
    PluginManager::new(PluginConfig {
        directory: std::env::temp_dir().join("arcana-plugin-test").display().to_string(),
        ..PluginConfig::default()
    })
    .with_fuel_per_call(1_000_000)
}

#[tokio::test]
async fn wasm_plugin_is_compiled_described_and_executed() {
    let mgr = manager();
    let id = mgr.install_plugin(adder_plugin().as_bytes()).await.unwrap();

    // Descriptor came out of the module's linear memory, not a placeholder.
    let (descriptor, state) = mgr.get_plugin(&id).await.unwrap();
    assert_eq!(id.as_str(), "adder");
    assert_eq!(descriptor.name, "Adder");
    assert_eq!(state, PluginState::Installed);

    // Inactive plugins cannot be called.
    let inactive = mgr.call_plugin(&id, "add", &[2, 3]).await;
    assert!(matches!(inactive, Err(ArcanaError::BusinessRule(_))), "{inactive:?}");

    mgr.enable_plugin(&id).await.unwrap();
    assert_eq!(mgr.call_plugin(&id, "add", &[2, 40]).await.unwrap(), vec![42]);
}

#[tokio::test]
async fn runaway_plugin_is_stopped_by_fuel_limit() {
    let mgr = manager();
    let id = mgr.install_plugin(adder_plugin().as_bytes()).await.unwrap();
    mgr.enable_plugin(&id).await.unwrap();

    let started = std::time::Instant::now();
    let result = mgr.call_plugin(&id, "spin", &[]).await;
    assert!(matches!(result, Err(ArcanaError::PluginLoading(ref m)) if m.contains("trapped")), "{result:?}");
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[tokio::test]
async fn invalid_or_importing_modules_are_rejected() {
    let mgr = manager();

    let garbage = mgr.install_plugin(b"not wasm").await;
    assert!(matches!(garbage, Err(ArcanaError::PluginLoading(_))), "{garbage:?}");

    let importing = r#"(module (import "env" "host" (func)) (memory (export "memory") 1))"#;
    let rejected = mgr.install_plugin(importing.as_bytes()).await;
    assert!(matches!(rejected, Err(ArcanaError::PluginLoading(ref m)) if m.contains("import")), "{rejected:?}");

    let no_descriptor = r#"(module (memory (export "memory") 1))"#;
    let rejected = mgr.install_plugin(no_descriptor.as_bytes()).await;
    assert!(matches!(rejected, Err(ArcanaError::PluginLoading(_))), "{rejected:?}");
}

#[tokio::test]
async fn initialize_loads_wasm_files_from_plugin_directory() {
    let dir = std::env::temp_dir().join(format!("arcana-plugin-dir-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("adder.wasm"), adder_plugin()).unwrap();
    std::fs::write(dir.join("broken.wasm"), b"nope").unwrap();

    let mgr = PluginManager::new(PluginConfig {
        directory: dir.display().to_string(),
        ..PluginConfig::default()
    });
    mgr.initialize().await.unwrap();

    let plugins = mgr.list_plugins().await;
    assert_eq!(plugins.len(), 1, "broken plugin must be skipped, adder loaded");
    assert_eq!(plugins[0].0.as_str(), "adder");
    std::fs::remove_dir_all(&dir).ok();
}
