//! Plugin manager: loads modules from a directory and tracks their lifecycle.

use crate::runtime::{InstalledPlugin, RejectedPlugin};
use crate::sandbox::{Sandbox, SandboxLimits, MAX_MODULE_BYTES, MAX_PAYLOAD_BYTES};
use crate::signature::SignatureVerifier;
use arcana_config::PluginConfig;
use arcana_core::{rules::valid_plugin_key, ArcanaError, ArcanaResult, PluginId};
use arcana_plugin_api::extensions::{ServiceReply, ServiceRequest};
use arcana_plugin_api::{abi, PluginDescriptor, PluginState};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock, Semaphore};
use tracing::{info, warn};
use wasmtime::Module;

/// A signature file is 128 hex digits; anything much larger is not one.
const MAX_SIGNATURE_BYTES: usize = 1024;

struct LoadedPlugin {
    descriptor: PluginDescriptor,
    state: PluginState,
    error: Option<String>,
    module: Module,
}

impl LoadedPlugin {
    fn info(&self) -> InstalledPlugin {
        InstalledPlugin {
            descriptor: self.descriptor.clone(),
            state: self.state,
            provides_service: self.provides_service(),
            error: self.error.clone(),
        }
    }

    fn provides_service(&self) -> bool {
        self.module.get_export(abi::SERVICE_INVOKE).is_some()
    }
}

/// Loads, starts, calls and stops WebAssembly plugins.
///
/// The exports a plugin must have are listed in [`arcana_plugin_api::abi`]; the
/// limits it runs under are described in [`crate::sandbox`]. State lives in
/// this process: enabling or disabling a plugin does not survive a restart and
/// does not reach other replicas.
pub struct PluginManager {
    plugins: RwLock<HashMap<PluginId, LoadedPlugin>>,
    rejected: RwLock<Vec<RejectedPlugin>>,
    /// Serialises start/stop, so hooks of one plugin never overlap.
    lifecycle: Mutex<()>,
    calls: Arc<Semaphore>,
    sandbox: Arc<Sandbox>,
    verifier: SignatureVerifier,
    directory: PathBuf,
}

impl PluginManager {
    /// Creates a manager with no plugins loaded.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::Configuration`] if signatures are required but the
    /// trusted keys are missing or malformed, or if the WebAssembly engine
    /// cannot run on this host.
    pub fn new(config: &PluginConfig) -> ArcanaResult<Self> {
        let verifier = SignatureVerifier::from_config(config)?;
        if config.hot_reload {
            warn!("plugins.hot_reload is not implemented; restart to pick up changed plugins");
        }
        let sandbox = Sandbox::new(SandboxLimits {
            fuel: config.fuel_per_call,
            timeout: config.execution_timeout(),
            max_memory_bytes: usize::try_from(config.max_memory_bytes).unwrap_or(usize::MAX),
        })?;
        Ok(Self {
            plugins: RwLock::new(HashMap::new()),
            rejected: RwLock::new(Vec::new()),
            lifecycle: Mutex::new(()),
            calls: Arc::new(Semaphore::new(config.max_concurrent_calls)),
            sandbox: Arc::new(sandbox),
            verifier,
            directory: PathBuf::from(&config.directory),
        })
    }

    /// Loads every `*.wasm` file in the plugin directory and starts it.
    ///
    /// A file that is refused or fails to start does not stop the others, or
    /// the server; it is logged and reported by [`Self::rejected`] or
    /// [`InstalledPlugin::error`].
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::PluginLoading`] if the directory cannot be created
    /// or read.
    pub async fn load_directory(&self) -> ArcanaResult<()> {
        let directory = self.directory.display();
        std::fs::create_dir_all(&self.directory)
            .map_err(|e| ArcanaError::PluginLoading(format!("cannot create {directory}: {e}")))?;
        let entries = std::fs::read_dir(&self.directory)
            .map_err(|e| ArcanaError::PluginLoading(format!("cannot read {directory}: {e}")))?;
        // Sorted, so which of two files with the same key wins is not random.
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "wasm"))
            .collect();
        files.sort();

        for file in files {
            match self.load_file(&file).await {
                Ok(id) => {
                    if let Err(e) = self.enable(&id).await {
                        warn!(plugin = %id, error = %e, "Plugin loaded but did not start");
                    }
                }
                Err(e) => {
                    warn!(file = %file.display(), error = %e, "Refused plugin");
                    self.rejected.write().await.push(RejectedPlugin {
                        file: file.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                        reason: e.to_string(),
                    });
                }
            }
        }

        let plugins = self.plugins.read().await;
        info!(
            directory = %directory,
            loaded = plugins.len(),
            active = plugins.values().filter(|p| p.state == PluginState::Active).count(),
            refused = self.rejected.read().await.len(),
            "Plugins loaded"
        );
        Ok(())
    }

    async fn load_file(&self, path: &Path) -> ArcanaResult<PluginId> {
        let module = read_limited(path, MAX_MODULE_BYTES)?;
        let mut signature_path = path.as_os_str().to_owned();
        signature_path.push(".sig");
        let signature_path = PathBuf::from(signature_path);
        let signature = if signature_path.exists() {
            let bytes = read_limited(&signature_path, MAX_SIGNATURE_BYTES)?;
            Some(String::from_utf8_lossy(&bytes).into_owned())
        } else {
            None
        };
        self.install(module, signature.as_deref()).await
    }

    /// Verifies, compiles and registers a module without starting it.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::PluginLoading`] if the signature check fails, the
    /// module is not valid WebAssembly, declares imports, lacks the required
    /// exports, has an invalid descriptor, or its key is already taken.
    pub async fn install(&self, module: Vec<u8>, signature: Option<&str>) -> ArcanaResult<PluginId> {
        self.verifier.verify(&module, signature)?;
        let (module, descriptor) = self
            .in_sandbox(move |sandbox| {
                let module = sandbox.compile(&module)?;
                let descriptor = sandbox.read_descriptor(&module).map_err(ArcanaError::PluginLoading)?;
                Ok::<_, ArcanaError>((module, descriptor))
            })
            .await??;
        let descriptor: PluginDescriptor = serde_json::from_slice(&descriptor)
            .map_err(|e| ArcanaError::PluginLoading(format!("invalid descriptor: {e}")))?;
        valid_plugin_key(&descriptor.key)
            .map_err(|e| ArcanaError::PluginLoading(format!("invalid descriptor key: {e}")))?;

        let id = PluginId::new(descriptor.key.clone());
        let mut plugins = self.plugins.write().await;
        if plugins.contains_key(&id) {
            return Err(ArcanaError::PluginLoading(format!("plugin `{id}` is already installed")));
        }
        let loaded = LoadedPlugin { descriptor, state: PluginState::Installed, error: None, module };
        plugins.insert(id.clone(), loaded);
        Ok(id)
    }

    /// Runs the start hook and, if it succeeds, accepts calls to the plugin.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::PluginNotFound`] if it is not installed, or
    /// [`ArcanaError::PluginExecution`] if the start hook fails.
    pub async fn enable(&self, id: &PluginId) -> ArcanaResult<InstalledPlugin> {
        let _lifecycle = self.lifecycle.lock().await;
        let (state, module) = self.lookup(id, |p| (p.state, p.module.clone())).await?;
        if state != PluginState::Active {
            let outcome = self
                .in_sandbox(move |sandbox| sandbox.run_hook(&module, abi::ON_ENABLE))
                .await?;
            let mut plugins = self.plugins.write().await;
            let plugin = plugins.get_mut(id).ok_or_else(|| not_found(id))?;
            plugin.error = outcome.as_ref().err().cloned();
            outcome.map_err(|message| execution_error(id, message))?;
            plugin.state = PluginState::Active;
            info!(plugin = %id, "Plugin started");
        }
        self.lookup(id, LoadedPlugin::info).await
    }

    /// Refuses further calls to the plugin, then runs its stop hook. A failing
    /// stop hook is logged; the plugin is stopped regardless.
    ///
    /// # Errors
    ///
    /// Returns [`ArcanaError::PluginNotFound`] if it is not installed.
    pub async fn disable(&self, id: &PluginId) -> ArcanaResult<InstalledPlugin> {
        let _lifecycle = self.lifecycle.lock().await;
        let (state, module) = self.lookup(id, |p| (p.state, p.module.clone())).await?;
        if state == PluginState::Active {
            if let Some(plugin) = self.plugins.write().await.get_mut(id) {
                plugin.state = PluginState::Resolved;
            }
            let outcome = self
                .in_sandbox(move |sandbox| sandbox.run_hook(&module, abi::ON_DISABLE))
                .await?;
            if let Err(message) = outcome {
                warn!(plugin = %id, error = %message, "Plugin stop hook failed");
            }
            info!(plugin = %id, "Plugin stopped");
        }
        self.lookup(id, LoadedPlugin::info).await
    }

    /// Calls the service extension of an active plugin.
    ///
    /// # Errors
    ///
    /// * [`ArcanaError::PluginNotFound`] if it is not installed;
    /// * [`ArcanaError::BusinessRule`] if it is not active, provides no service
    ///   extension, or itself answers with an error;
    /// * [`ArcanaError::Validation`] if the request is too large;
    /// * [`ArcanaError::RateLimitExceeded`] if `max_concurrent_calls` are running;
    /// * [`ArcanaError::PluginExecution`] if the plugin traps, exceeds a limit or
    ///   returns something that is not a service reply.
    pub async fn invoke(&self, id: &PluginId, method: &str, params: Value) -> ArcanaResult<Value> {
        let (state, provides_service, module) =
            self.lookup(id, |p| (p.state, p.provides_service(), p.module.clone())).await?;
        if state != PluginState::Active {
            return Err(ArcanaError::BusinessRule(format!("plugin `{id}` is not active")));
        }
        if !provides_service {
            return Err(ArcanaError::BusinessRule(format!("plugin `{id}` provides no service")));
        }
        let request = serde_json::to_vec(&ServiceRequest { method: method.to_string(), params })?;
        if request.len() > MAX_PAYLOAD_BYTES {
            return Err(ArcanaError::Validation(format!(
                "plugin request is {} bytes, the limit is {MAX_PAYLOAD_BYTES}",
                request.len()
            )));
        }

        // Each running call can hold max_memory_bytes and a thread. The permit
        // moves into the call: a client that disconnects does not free it early.
        let permit = Arc::clone(&self.calls)
            .try_acquire_owned()
            .map_err(|_| ArcanaError::RateLimitExceeded)?;
        let reply = self
            .in_sandbox(move |sandbox| {
                let _permit = permit;
                sandbox.exchange(&module, &request)
            })
            .await?
            .map_err(|message| execution_error(id, message))?;

        match serde_json::from_slice(&reply) {
            Ok(ServiceReply::Ok(value)) => Ok(value),
            Ok(ServiceReply::Error(message)) => {
                Err(ArcanaError::BusinessRule(format!("plugin `{id}`: {message}")))
            }
            Err(e) => Err(execution_error(id, format!("reply is not a service reply: {e}"))),
        }
    }

    /// Stops every active plugin.
    pub async fn shutdown(&self) {
        for plugin in self.installed().await {
            let id = PluginId::new(plugin.descriptor.key);
            if let Err(e) = self.disable(&id).await {
                warn!(plugin = %id, error = %e, "Failed to stop plugin");
            }
        }
        info!("Plugins stopped");
    }

    /// Loaded plugins, ordered by key.
    pub async fn installed(&self) -> Vec<InstalledPlugin> {
        let mut plugins: Vec<_> = self.plugins.read().await.values().map(LoadedPlugin::info).collect();
        plugins.sort_by(|a, b| a.descriptor.key.cmp(&b.descriptor.key));
        plugins
    }

    /// Files refused by [`Self::load_directory`].
    pub async fn rejected(&self) -> Vec<RejectedPlugin> {
        self.rejected.read().await.clone()
    }

    async fn lookup<T>(&self, id: &PluginId, read: impl FnOnce(&LoadedPlugin) -> T) -> ArcanaResult<T> {
        self.plugins.read().await.get(id).map(read).ok_or_else(|| not_found(id))
    }

    /// Runs plugin code on a blocking thread, so that a slow plugin never
    /// occupies a thread that serves other requests.
    async fn in_sandbox<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Sandbox) -> T + Send + 'static,
    ) -> ArcanaResult<T> {
        let sandbox = Arc::clone(&self.sandbox);
        tokio::task::spawn_blocking(move || work(&sandbox))
            .await
            .map_err(|e| ArcanaError::Internal(format!("plugin task: {e}")))
    }
}

fn not_found(id: &PluginId) -> ArcanaError {
    ArcanaError::PluginNotFound(id.to_string())
}

fn execution_error(id: &PluginId, message: String) -> ArcanaError {
    ArcanaError::PluginExecution { plugin_key: id.to_string(), message }
}

/// Reads a regular file of at most `limit` bytes.
fn read_limited(path: &Path, limit: usize) -> ArcanaResult<Vec<u8>> {
    let failed = |e: std::io::Error| ArcanaError::PluginLoading(format!("cannot read file: {e}"));
    if !std::fs::metadata(path).map_err(failed)?.is_file() {
        return Err(ArcanaError::PluginLoading("not a regular file".to_string()));
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(failed)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() > limit {
        return Err(ArcanaError::PluginLoading(format!("file is larger than {limit} bytes")));
    }
    Ok(bytes)
}
