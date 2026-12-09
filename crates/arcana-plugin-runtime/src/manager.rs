//! Plugin manager for loading and managing WASM plugins.

use arcana_config::PluginConfig;
use arcana_core::{ArcanaError, ArcanaResult, PluginId};
use arcana_plugin_api::{PluginDescriptor, PluginState};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};
use wasmtime::{Config, Engine, Instance, Module, Store, StoreLimits, StoreLimitsBuilder, Val};

/// Export a plugin uses to return the address of its JSON [`PluginDescriptor`].
pub const DESCRIPTOR_PTR_EXPORT: &str = "arcana_descriptor_ptr";
/// Export a plugin uses to return the length of its JSON [`PluginDescriptor`].
pub const DESCRIPTOR_LEN_EXPORT: &str = "arcana_descriptor_len";
/// Linear memory every plugin must export.
pub const MEMORY_EXPORT: &str = "memory";

/// Fuel granted to every plugin call (one unit is roughly one wasm instruction).
/// Bounds CPU time so a looping plugin traps instead of hanging the host.
pub const DEFAULT_FUEL_PER_CALL: u64 = 10_000_000;

/// Plugin manager for loading and managing WASM plugins.
///
/// Plugins are core WebAssembly modules compiled and executed with Wasmtime.
/// The ABI is deliberately small:
///
/// * export `memory` and two functions `arcana_descriptor_ptr() -> i32` /
///   `arcana_descriptor_len() -> i32` that point at a UTF-8 JSON
///   [`PluginDescriptor`] in that memory;
/// * no imports: a plugin cannot reach the file system, network or host
///   (modules that declare imports are rejected at install time);
/// * every call runs in a fresh store with a fuel budget
///   ([`DEFAULT_FUEL_PER_CALL`]) and a memory cap (`max_memory_bytes`).
pub struct PluginManager {
    plugins: Arc<RwLock<HashMap<PluginId, LoadedPlugin>>>,
    config: PluginConfig,
    engine: Engine,
    fuel_per_call: u64,
}

/// A loaded plugin instance.
pub struct LoadedPlugin {
    pub descriptor: PluginDescriptor,
    pub state: PluginState,
    module: Module,
}

impl PluginManager {
    /// Creates a new plugin manager.
    #[must_use]
    ///
    /// # Panics
    ///
    /// Panics if Wasmtime cannot build an engine for the host with fuel
    /// metering enabled (only on hosts Wasmtime does not support).
    pub fn new(config: PluginConfig) -> Self {
        let mut wasm_config = Config::new();
        wasm_config.consume_fuel(true);
        let engine = Engine::new(&wasm_config).expect("wasmtime engine with fuel metering");
        Self {
            plugins: Arc::new(RwLock::new(HashMap::new())),
            config,
            engine,
            fuel_per_call: DEFAULT_FUEL_PER_CALL,
        }
    }

    /// Overrides the fuel budget for each plugin call.
    #[must_use]
    pub fn with_fuel_per_call(mut self, fuel: u64) -> Self {
        self.fuel_per_call = fuel;
        self
    }

    fn new_store(&self) -> ArcanaResult<Store<StoreLimits>> {
        let max_memory = usize::try_from(self.config.max_memory_bytes).unwrap_or(usize::MAX);
        let limits = StoreLimitsBuilder::new().memory_size(max_memory).build();
        let mut store = Store::new(&self.engine, limits);
        store.limiter(|l| l);
        store
            .set_fuel(self.fuel_per_call)
            .map_err(|e| ArcanaError::Internal(format!("Failed to set plugin fuel: {e}")))?;
        Ok(store)
    }

    fn instantiate(&self, module: &Module) -> ArcanaResult<(Store<StoreLimits>, Instance)> {
        let mut store = self.new_store()?;
        let instance = Instance::new(&mut store, module, &[])
            .map_err(|e| ArcanaError::PluginLoading(format!("Failed to instantiate plugin: {e}")))?;
        Ok((store, instance))
    }

    fn read_descriptor(&self, module: &Module) -> ArcanaResult<PluginDescriptor> {
        let (mut store, instance) = self.instantiate(module)?;
        let mut read_i32 = |name: &str| -> ArcanaResult<i32> {
            instance
                .get_typed_func::<(), i32>(&mut store, name)
                .and_then(|f| f.call(&mut store, ()))
                .map_err(|e| ArcanaError::PluginLoading(format!("Plugin export `{name}` failed: {e}")))
        };
        let ptr = usize::try_from(read_i32(DESCRIPTOR_PTR_EXPORT)?)
            .map_err(|_| ArcanaError::PluginLoading("Negative descriptor pointer".into()))?;
        let len = usize::try_from(read_i32(DESCRIPTOR_LEN_EXPORT)?)
            .map_err(|_| ArcanaError::PluginLoading("Negative descriptor length".into()))?;
        let memory = instance
            .get_memory(&mut store, MEMORY_EXPORT)
            .ok_or_else(|| ArcanaError::PluginLoading("Plugin does not export `memory`".into()))?;
        let bytes = memory
            .data(&store)
            .get(ptr..ptr.saturating_add(len))
            .ok_or_else(|| ArcanaError::PluginLoading("Descriptor lies outside plugin memory".into()))?;
        serde_json::from_slice(bytes)
            .map_err(|e| ArcanaError::PluginLoading(format!("Invalid plugin descriptor JSON: {e}")))
    }

    /// Initializes the plugin manager and loads plugins from the configured directory.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::PluginLoading`] if the plugin directory does not exist
    /// and cannot be created, or if it exists but cannot be read.
    pub async fn initialize(&self) -> ArcanaResult<()> {
        if !self.config.enabled {
            info!("Plugin system is disabled");
            return Ok(());
        }

        let plugin_dir = Path::new(&self.config.directory);
        if !plugin_dir.exists() {
            info!("Plugin directory does not exist, creating: {}", self.config.directory);
            std::fs::create_dir_all(plugin_dir).map_err(|e| {
                ArcanaError::PluginLoading(format!("Failed to create plugin directory: {e}"))
            })?;
        }

        // Scan for plugins
        self.scan_plugins().await?;

        info!("Plugin manager initialized");
        Ok(())
    }

    /// Installs every `*.wasm` file in the plugin directory. A file that fails
    /// to load is logged and skipped so one bad plugin cannot stop startup.
    async fn scan_plugins(&self) -> ArcanaResult<()> {
        let plugin_dir = Path::new(&self.config.directory);

        if !plugin_dir.is_dir() {
            return Ok(());
        }

        let entries = std::fs::read_dir(plugin_dir).map_err(|e| {
            ArcanaError::PluginLoading(format!("Failed to read plugin directory: {e}"))
        })?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "wasm") {
                debug!("Found plugin: {:?}", path);
                match std::fs::read(&path) {
                    Ok(bytes) => match self.install_plugin(&bytes).await {
                        Ok(id) => info!("Loaded plugin {} from {:?}", id, path),
                        Err(e) => warn!("Skipping plugin {:?}: {}", path, e),
                    },
                    Err(e) => warn!("Cannot read plugin {:?}: {}", path, e),
                }
            }
        }

        Ok(())
    }

    /// Installs a plugin from WASM bytes (binary or text format).
    ///
    /// The module is compiled, instantiated once without imports, and its
    /// descriptor is read through the ABI described on [`PluginManager`].
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::PluginLoading`] if the bytes are not valid
    /// WebAssembly, the module declares imports, the descriptor exports are
    /// missing or the descriptor is not valid JSON, or a plugin with the same
    /// key is already installed.
    #[allow(
        clippy::unused_async,
        reason = "public async API kept stable for callers; compilation itself is synchronous"
    )]
    pub async fn install_plugin(&self, wasm_bytes: &[u8]) -> ArcanaResult<PluginId> {
        info!("Installing plugin from WASM bytes ({} bytes)", wasm_bytes.len());

        let module = Module::new(&self.engine, wasm_bytes)
            .map_err(|e| ArcanaError::PluginLoading(format!("Invalid WASM module: {e}")))?;
        if module.imports().len() > 0 {
            return Err(ArcanaError::PluginLoading(
                "Plugins may not import host functions".to_string(),
            ));
        }
        let descriptor = self.read_descriptor(&module)?;
        let plugin_id = PluginId::new(descriptor.key.clone());

        let mut plugins = self.plugins.write().await;
        if plugins.contains_key(&plugin_id) {
            return Err(ArcanaError::PluginLoading(format!(
                "Plugin `{plugin_id}` is already installed"
            )));
        }
        plugins.insert(
            plugin_id.clone(),
            LoadedPlugin {
                descriptor,
                state: PluginState::Installed,
                module,
            },
        );

        Ok(plugin_id)
    }

    /// Calls an exported function of an active plugin with `i32` arguments.
    ///
    /// Each call runs in a fresh, isolated store with the fuel and memory
    /// limits described on [`PluginManager`].
    ///
    /// # Errors
    ///
    /// * [`ArcanaError::PluginNotFound`] if the plugin is not installed;
    /// * [`ArcanaError::BusinessRule`] if the plugin is not active;
    /// * [`ArcanaError::PluginLoading`] if the export is missing, or the call
    ///   traps (including running out of fuel or exceeding the memory cap).
    pub async fn call_plugin(
        &self,
        plugin_id: &PluginId,
        export: &str,
        args: &[i32],
    ) -> ArcanaResult<Vec<i32>> {
        let module = {
            let plugins = self.plugins.read().await;
            let plugin = plugins
                .get(plugin_id)
                .ok_or_else(|| ArcanaError::PluginNotFound(plugin_id.as_str().to_string()))?;
            if plugin.state != PluginState::Active {
                return Err(ArcanaError::BusinessRule(format!(
                    "Plugin `{plugin_id}` is not active"
                )));
            }
            plugin.module.clone()
        };

        let (mut store, instance) = self.instantiate(&module)?;
        let func = instance.get_func(&mut store, export).ok_or_else(|| {
            ArcanaError::PluginLoading(format!("Plugin `{plugin_id}` has no export `{export}`"))
        })?;
        let params: Vec<Val> = args.iter().map(|a| Val::I32(*a)).collect();
        let mut results = vec![Val::I32(0); func.ty(&store).results().len()];
        func.call(&mut store, &params, &mut results).map_err(|e| {
            ArcanaError::PluginLoading(format!("Plugin `{plugin_id}` call `{export}` trapped: {e}"))
        })?;
        Ok(results.iter().filter_map(Val::i32).collect())
    }

    /// Enables a plugin.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::PluginNotFound`] if no plugin with `plugin_id` is installed.
    pub async fn enable_plugin(&self, plugin_id: &PluginId) -> ArcanaResult<()> {
        let mut plugins = self.plugins.write().await;
        let plugin = plugins.get_mut(plugin_id).ok_or_else(|| {
            ArcanaError::PluginNotFound(plugin_id.as_str().to_string())
        })?;

        info!("Enabling plugin: {}", plugin_id);
        plugin.state = PluginState::Active;

        Ok(())
    }

    /// Disables a plugin.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::PluginNotFound`] if no plugin with `plugin_id` is installed.
    pub async fn disable_plugin(&self, plugin_id: &PluginId) -> ArcanaResult<()> {
        let mut plugins = self.plugins.write().await;
        let plugin = plugins.get_mut(plugin_id).ok_or_else(|| {
            ArcanaError::PluginNotFound(plugin_id.as_str().to_string())
        })?;

        info!("Disabling plugin: {}", plugin_id);
        plugin.state = PluginState::Resolved;

        Ok(())
    }

    /// Uninstalls a plugin.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::PluginNotFound`] if no plugin with `plugin_id` is installed.
    pub async fn uninstall_plugin(&self, plugin_id: &PluginId) -> ArcanaResult<()> {
        let mut plugins = self.plugins.write().await;

        if plugins.remove(plugin_id).is_none() {
            return Err(ArcanaError::PluginNotFound(plugin_id.as_str().to_string()));
        }

        info!("Uninstalled plugin: {}", plugin_id);
        Ok(())
    }

    /// Lists all installed plugins.
    pub async fn list_plugins(&self) -> Vec<(PluginId, PluginDescriptor, PluginState)> {
        let plugins = self.plugins.read().await;
        plugins
            .iter()
            .map(|(id, p)| (id.clone(), p.descriptor.clone(), p.state))
            .collect()
    }

    /// Gets a plugin by ID.
    pub async fn get_plugin(&self, plugin_id: &PluginId) -> Option<(PluginDescriptor, PluginState)> {
        let plugins = self.plugins.read().await;
        plugins.get(plugin_id).map(|p| (p.descriptor.clone(), p.state))
    }
}

impl std::fmt::Debug for PluginManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginManager")
            .field("enabled", &self.config.enabled)
            .field("directory", &self.config.directory)
            .finish_non_exhaustive()
    }
}
