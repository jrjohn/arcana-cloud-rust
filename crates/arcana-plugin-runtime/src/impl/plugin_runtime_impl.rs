//! Shaku component that exposes a started [`PluginManager`].

use crate::manager::PluginManager;
use crate::runtime::{InstalledPlugin, PluginRuntime, RejectedPlugin};
use arcana_core::{ArcanaResult, PluginId};
use async_trait::async_trait;
use serde_json::Value;
use shaku::Component;
use std::sync::Arc;

/// [`PluginRuntime`] backed by the in-process [`PluginManager`].
#[derive(Component)]
#[shaku(interface = PluginRuntime)]
pub struct PluginRuntimeImpl {
    manager: Arc<PluginManager>,
}

#[async_trait]
impl PluginRuntime for PluginRuntimeImpl {
    async fn installed(&self) -> Vec<InstalledPlugin> {
        self.manager.installed().await
    }

    async fn rejected(&self) -> Vec<RejectedPlugin> {
        self.manager.rejected().await
    }

    async fn enable(&self, id: &PluginId) -> ArcanaResult<InstalledPlugin> {
        self.manager.enable(id).await
    }

    async fn disable(&self, id: &PluginId) -> ArcanaResult<InstalledPlugin> {
        self.manager.disable(id).await
    }

    async fn invoke(&self, id: &PluginId, method: &str, params: Value) -> ArcanaResult<Value> {
        self.manager.invoke(id, method, params).await
    }

    async fn shutdown(&self) {
        self.manager.shutdown().await;
    }
}
