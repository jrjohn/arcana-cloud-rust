//! # Arcana Plugin API
//!
//! Plugin API for Arcana Cloud Rust.
//! Defines the interface for WASM plugins to interact with the platform.
//!
//! This crate can be compiled for both host (native) and WASM targets.

pub mod extensions;

/// Names of the WebAssembly exports the host looks for.
///
/// Plugins are core modules without imports. Pointers and lengths are `i32`
/// offsets into the exported `memory`.
pub mod abi {
    /// Linear memory. Required.
    pub const MEMORY: &str = "memory";
    /// `() -> i32`: address of the UTF-8 JSON `PluginDescriptor`. Required.
    pub const DESCRIPTOR_PTR: &str = "arcana_descriptor_ptr";
    /// `() -> i32`: length of the descriptor in bytes. Required.
    pub const DESCRIPTOR_LEN: &str = "arcana_descriptor_len";
    /// `() -> i32`: optional start hook; non-zero refuses to start.
    pub const ON_ENABLE: &str = "arcana_on_enable";
    /// `() -> i32`: optional stop hook; non-zero is logged.
    pub const ON_DISABLE: &str = "arcana_on_disable";
    /// `(len: i32) -> i32`: address of `len` writable bytes for the request.
    /// Required together with [`SERVICE_INVOKE`].
    pub const ALLOC: &str = "arcana_alloc";
    /// `(ptr: i32, len: i32) -> i64`: service extension. Takes a JSON
    /// `ServiceRequest`, returns `ptr << 32 | len` of a JSON `ServiceReply`.
    /// Optional.
    pub const SERVICE_INVOKE: &str = "arcana_service_invoke";
}

use serde::{Deserialize, Serialize};

/// Plugin descriptor containing metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginDescriptor {
    /// Unique plugin key.
    pub key: String,
    /// Human-readable plugin name.
    pub name: String,
    /// Plugin version (semver).
    pub version: String,
    /// Plugin description.
    pub description: String,
    /// Plugin author.
    pub author: String,
    /// Minimum platform version required.
    pub min_platform_version: String,
}

/// Plugin lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginState {
    /// Plugin is installed but not resolved.
    Installed,
    /// Plugin dependencies are resolved.
    Resolved,
    /// Plugin is starting.
    Starting,
    /// Plugin is active and running.
    Active,
    /// Plugin is stopping.
    Stopping,
    /// Plugin is uninstalled.
    Uninstalled,
}

/// Plugin trait that all plugins must implement.
pub trait Plugin: Send + Sync {
    /// Returns the plugin descriptor.
    fn descriptor(&self) -> &PluginDescriptor;

    /// Called when the plugin is installed.
    ///
    /// # Errors
    ///
    /// Returns `Err` with a human-readable message when the plugin cannot
    /// complete installation; the platform treats this as a failed lifecycle transition.
    fn on_install(&mut self) -> Result<(), String>;

    /// Called when the plugin is enabled.
    ///
    /// # Errors
    ///
    /// Returns `Err` with a human-readable message when the plugin cannot
    /// complete enabling; the platform treats this as a failed lifecycle transition.
    fn on_enable(&mut self) -> Result<(), String>;

    /// Called when the plugin is disabled.
    ///
    /// # Errors
    ///
    /// Returns `Err` with a human-readable message when the plugin cannot
    /// complete disabling; the platform treats this as a failed lifecycle transition.
    fn on_disable(&mut self) -> Result<(), String>;

    /// Called when the plugin is uninstalled.
    ///
    /// # Errors
    ///
    /// Returns `Err` with a human-readable message when the plugin cannot
    /// complete uninstallation; the platform treats this as a failed lifecycle transition.
    fn on_uninstall(&mut self) -> Result<(), String>;
}
