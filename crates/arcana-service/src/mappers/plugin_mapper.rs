//! Plugin runtime types to DTOs.

use crate::dto::{PluginResponse, PluginStatus, RejectedPluginResponse};
use arcana_plugin_api::PluginState;
use arcana_plugin_runtime::{InstalledPlugin, RejectedPlugin};

impl From<InstalledPlugin> for PluginResponse {
    fn from(plugin: InstalledPlugin) -> Self {
        Self {
            key: plugin.descriptor.key,
            name: plugin.descriptor.name,
            version: plugin.descriptor.version,
            description: plugin.descriptor.description,
            author: plugin.descriptor.author,
            status: if plugin.state == PluginState::Active {
                PluginStatus::Active
            } else {
                PluginStatus::Inactive
            },
            provides_service: plugin.provides_service,
            error: plugin.error,
        }
    }
}

impl From<RejectedPlugin> for RejectedPluginResponse {
    fn from(plugin: RejectedPlugin) -> Self {
        Self { file: plugin.file, reason: plugin.reason }
    }
}
