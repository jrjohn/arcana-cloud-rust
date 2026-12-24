//! WebAssembly plugins of the process that serves the REST API (monolithic, or
//! the controller layer).

use crate::di::{build_plugin_module, PluginModule, PluginResolver};
use arcana_config::PluginConfig;
use arcana_core::ArcanaResult;
use arcana_service::PluginService;
use std::sync::Arc;
use tracing::info;

/// Plugins started with the server, to be stopped with it.
pub struct PluginHost {
    /// `None` when plugins are disabled.
    module: Option<Arc<PluginModule>>,
}

impl PluginHost {
    /// Loads and starts the plugins if `plugins.enabled` is set. Otherwise
    /// neither the directory nor the WebAssembly engine is touched.
    ///
    /// # Errors
    ///
    /// See [`build_plugin_module`].
    pub async fn start(config: &PluginConfig) -> ArcanaResult<Self> {
        if !config.enabled {
            info!("Plugins disabled (plugins.enabled = false)");
            return Ok(Self { module: None });
        }
        Ok(Self { module: Some(build_plugin_module(config).await?) })
    }

    /// The service the REST API calls.
    #[must_use]
    pub fn service(&self) -> Option<Arc<dyn PluginService>> {
        self.module.as_ref().map(|module| module.plugin_service())
    }

    /// Stops every plugin, running their stop hooks.
    pub async fn shutdown(self) {
        if let Some(module) = self.module {
            module.plugin_runtime().shutdown().await;
        }
    }
}
