//! What the rest of the application may ask of the plugin system.

use arcana_core::{ArcanaResult, Interface, PluginId};
use arcana_plugin_api::{PluginDescriptor, PluginState};
use async_trait::async_trait;
use serde_json::Value;

/// A plugin that was loaded.
#[derive(Debug, Clone)]
pub struct InstalledPlugin {
    pub descriptor: PluginDescriptor,
    pub state: PluginState,
    /// Whether it exports the service extension, i.e. can be invoked.
    pub provides_service: bool,
    /// Why it last failed to start, if it did.
    pub error: Option<String>,
}

/// A file in the plugin directory that was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedPlugin {
    pub file: String,
    pub reason: String,
}

/// Running plugins of this process.
#[async_trait]
pub trait PluginRuntime: Interface + Send + Sync {
    /// Loaded plugins, ordered by key.
    async fn installed(&self) -> Vec<InstalledPlugin>;

    /// Files that were refused at startup.
    async fn rejected(&self) -> Vec<RejectedPlugin>;

    /// Starts a plugin. Starting an active plugin does nothing.
    async fn enable(&self, id: &PluginId) -> ArcanaResult<InstalledPlugin>;

    /// Stops a plugin; calls are refused from then on.
    async fn disable(&self, id: &PluginId) -> ArcanaResult<InstalledPlugin>;

    /// Calls the service extension of an active plugin.
    async fn invoke(&self, id: &PluginId, method: &str, params: Value) -> ArcanaResult<Value>;

    /// Stops every active plugin.
    async fn shutdown(&self);
}
