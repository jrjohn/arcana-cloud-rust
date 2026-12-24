//! Plugin service implementation.

use crate::dto::{PluginListResponse, PluginResponse};
use crate::plugin_service::PluginService;
use arcana_core::{ArcanaResult, PluginId};
use arcana_plugin_runtime::PluginRuntime;
use async_trait::async_trait;
use serde_json::Value;
use shaku::Component;
use std::sync::Arc;

/// [`PluginService`] on top of the process's [`PluginRuntime`].
#[derive(Component)]
#[shaku(interface = PluginService)]
pub struct PluginServiceImpl {
    #[shaku(inject)]
    runtime: Arc<dyn PluginRuntime>,
}

#[async_trait]
impl PluginService for PluginServiceImpl {
    async fn list_plugins(&self) -> ArcanaResult<PluginListResponse> {
        Ok(PluginListResponse {
            plugins: self.runtime.installed().await.into_iter().map(Into::into).collect(),
            rejected: self.runtime.rejected().await.into_iter().map(Into::into).collect(),
        })
    }

    async fn enable_plugin(&self, key: &str) -> ArcanaResult<PluginResponse> {
        Ok(self.runtime.enable(&PluginId::new(key)).await?.into())
    }

    async fn disable_plugin(&self, key: &str) -> ArcanaResult<PluginResponse> {
        Ok(self.runtime.disable(&PluginId::new(key)).await?.into())
    }

    async fn invoke_plugin(&self, key: &str, method: &str, params: Value) -> ArcanaResult<Value> {
        self.runtime.invoke(&PluginId::new(key), method, params).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dto::PluginStatus;
    use arcana_core::ArcanaError;
    use arcana_plugin_api::{PluginDescriptor, PluginState};
    use arcana_plugin_runtime::{InstalledPlugin, RejectedPlugin};
    use parking_lot::Mutex;
    use serde_json::json;

    /// One plugin, `known`, that echoes what it is called with.
    struct FakeRuntime {
        state: Mutex<PluginState>,
    }

    impl FakeRuntime {
        fn plugin(&self) -> InstalledPlugin {
            InstalledPlugin {
                descriptor: PluginDescriptor {
                    key: "known".into(),
                    name: "Known".into(),
                    version: "1.0.0".into(),
                    description: "d".into(),
                    author: "a".into(),
                    min_platform_version: "0".into(),
                },
                state: *self.state.lock(),
                provides_service: true,
                error: None,
            }
        }

        fn switch(&self, id: &PluginId, state: PluginState) -> ArcanaResult<InstalledPlugin> {
            if id.as_str() != "known" {
                return Err(ArcanaError::PluginNotFound(id.to_string()));
            }
            *self.state.lock() = state;
            Ok(self.plugin())
        }
    }

    #[async_trait]
    impl PluginRuntime for FakeRuntime {
        async fn installed(&self) -> Vec<InstalledPlugin> {
            vec![self.plugin()]
        }
        async fn rejected(&self) -> Vec<RejectedPlugin> {
            vec![RejectedPlugin { file: "bad.wasm".into(), reason: "why".into() }]
        }
        async fn enable(&self, id: &PluginId) -> ArcanaResult<InstalledPlugin> {
            self.switch(id, PluginState::Active)
        }
        async fn disable(&self, id: &PluginId) -> ArcanaResult<InstalledPlugin> {
            self.switch(id, PluginState::Resolved)
        }
        async fn invoke(&self, id: &PluginId, method: &str, params: Value) -> ArcanaResult<Value> {
            Ok(json!([id.as_str(), method, params]))
        }
        async fn shutdown(&self) {}
    }

    fn service() -> PluginServiceImpl {
        PluginServiceImpl { runtime: Arc::new(FakeRuntime { state: Mutex::new(PluginState::Installed) }) }
    }

    #[tokio::test]
    async fn list_maps_loaded_and_refused_plugins() {
        let list = service().list_plugins().await.unwrap();
        assert_eq!(list.plugins[0].key, "known");
        assert_eq!(list.plugins[0].status, PluginStatus::Inactive);
        assert!(list.plugins[0].provides_service);
        assert_eq!((list.rejected[0].file.as_str(), list.rejected[0].reason.as_str()), ("bad.wasm", "why"));
    }

    #[tokio::test]
    async fn enable_and_disable_report_the_new_status() {
        let service = service();
        assert_eq!(service.enable_plugin("known").await.unwrap().status, PluginStatus::Active);
        assert_eq!(service.disable_plugin("known").await.unwrap().status, PluginStatus::Inactive);
        assert!(matches!(service.enable_plugin("other").await, Err(ArcanaError::PluginNotFound(_))));
    }

    #[tokio::test]
    async fn invoke_passes_key_method_and_params_through() {
        let reply = service().invoke_plugin("known", "greet", json!({"n": 1})).await.unwrap();
        assert_eq!(reply, json!(["known", "greet", {"n": 1}]));
    }
}
