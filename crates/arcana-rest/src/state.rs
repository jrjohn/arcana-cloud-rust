//! Application state for Axum handlers.
//!
//! This module provides the application state used by Axum handlers.
//! Services are resolved from a Shaku module and stored in the state.

use arcana_service::{AuthService, JobService, PluginService, UserService};
use shaku::{HasComponent, Module};
use std::sync::Arc;

/// Shared application state holding resolved services.
///
/// This state is created by resolving services from a Shaku module,
/// then passed to Axum handlers via the State extractor.
#[derive(Clone)]
pub struct AppState {
    /// User management service.
    pub user_service: Arc<dyn UserService>,
    /// Authentication service.
    pub auth_service: Arc<dyn AuthService>,
    /// Job management (`None` unless this process connects its job queue).
    pub job_service: Option<Arc<dyn JobService>>,
    /// Plugin service (`None` while `plugins.enabled` is false).
    pub plugin_service: Option<Arc<dyn PluginService>>,
}

impl AppState {
    /// Creates a new application state with the given services.
    pub fn new(
        user_service: Arc<dyn UserService>,
        auth_service: Arc<dyn AuthService>,
    ) -> Self {
        Self {
            user_service,
            auth_service,
            job_service: None,
            plugin_service: None,
        }
    }

    /// Creates a new application state with job management.
    pub fn with_jobs(
        user_service: Arc<dyn UserService>,
        auth_service: Arc<dyn AuthService>,
        job_service: Arc<dyn JobService>,
    ) -> Self {
        Self {
            user_service,
            auth_service,
            job_service: Some(job_service),
            plugin_service: None,
        }
    }

    /// Creates application state by resolving services from a Shaku module.
    ///
    /// This is the preferred way to create `AppState`, as it ensures
    /// services are properly wired through dependency injection.
    pub fn from_module<M>(module: &M) -> Self
    where
        M: Module + HasComponent<dyn UserService> + HasComponent<dyn AuthService>,
    {
        Self {
            user_service: module.resolve(),
            auth_service: module.resolve(),
            job_service: None,
            plugin_service: None,
        }
    }

    /// Creates application state with job management from a Shaku module.
    pub fn from_module_with_jobs<M>(module: &M, job_service: Arc<dyn JobService>) -> Self
    where
        M: Module + HasComponent<dyn UserService> + HasComponent<dyn AuthService>,
    {
        Self {
            user_service: module.resolve(),
            auth_service: module.resolve(),
            job_service: Some(job_service),
            plugin_service: None,
        }
    }

    /// Sets the plugin service; `None` leaves the plugin endpoints answering `404`.
    #[must_use]
    pub fn with_plugins(mut self, plugin_service: Option<Arc<dyn PluginService>>) -> Self {
        self.plugin_service = plugin_service;
        self
    }
}
