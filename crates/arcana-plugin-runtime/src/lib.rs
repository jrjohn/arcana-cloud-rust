//! # Arcana Plugin Runtime
//!
//! Plugin runtime for Arcana Cloud Rust using Wasmtime.
//!
//! - [`sandbox`]: compiles and calls modules under fuel, time and memory limits
//! - [`signature`]: Ed25519 verification of module files
//! - [`manager`]: loads a directory, tracks plugin state, calls plugins
//! - [`runtime`]: the [`PluginRuntime`] trait the service layer depends on

pub mod r#impl;
pub mod manager;
pub mod runtime;
pub mod sandbox;
pub mod signature;

pub use manager::PluginManager;
pub use r#impl::PluginRuntimeImpl;
pub use r#impl::PluginRuntimeImplParameters;
pub use runtime::{InstalledPlugin, PluginRuntime, RejectedPlugin};
