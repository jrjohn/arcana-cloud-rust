//! Plugin service trait definition.

use crate::dto::{PluginListResponse, PluginResponse};
use arcana_core::{ArcanaResult, Interface};
use async_trait::async_trait;
use serde_json::Value;

/// Manages and calls the WebAssembly plugins of this process.
#[async_trait]
pub trait PluginService: Interface + Send + Sync {
    /// Lists loaded plugins and the files that were refused.
    async fn list_plugins(&self) -> ArcanaResult<PluginListResponse>;

    /// Starts a plugin.
    async fn enable_plugin(&self, key: &str) -> ArcanaResult<PluginResponse>;

    /// Stops a plugin.
    async fn disable_plugin(&self, key: &str) -> ArcanaResult<PluginResponse>;

    /// Calls `method` of the plugin's service extension.
    async fn invoke_plugin(&self, key: &str, method: &str, params: Value) -> ArcanaResult<Value>;
}
