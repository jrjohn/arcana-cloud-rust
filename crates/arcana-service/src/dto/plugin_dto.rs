//! Plugin DTOs.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Where a loaded plugin is in its lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PluginStatus {
    /// Started; calls are accepted.
    Active,
    /// Loaded but not started, or stopped.
    Inactive,
}

/// A loaded plugin.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PluginResponse {
    /// Unique key, used in the URL.
    pub key: String,
    /// Human-readable name.
    pub name: String,
    /// Version the plugin declares.
    pub version: String,
    /// Description the plugin declares.
    pub description: String,
    /// Author the plugin declares.
    pub author: String,
    /// Lifecycle status in this process.
    pub status: PluginStatus,
    /// Whether the plugin can be invoked.
    pub provides_service: bool,
    /// Why the plugin last failed to start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// A file in the plugin directory that was not loaded.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RejectedPluginResponse {
    /// File name.
    pub file: String,
    /// Why it was refused.
    pub reason: String,
}

/// Plugins of the process that answered.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PluginListResponse {
    /// Loaded plugins, ordered by key.
    pub plugins: Vec<PluginResponse>,
    /// Files refused at startup.
    pub rejected: Vec<RejectedPluginResponse>,
}
