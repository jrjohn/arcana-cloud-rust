//! # Arcana Service
//!
//! Business logic service layer for Arcana Cloud Rust.
//! Contains use cases and application services.
//!
//! ## Structure
//!
//! ```text
//! src/
//!   user_service.rs          ← UserService trait
//!   auth_service.rs          ← AuthService trait
//!   job_service.rs           ← JobService trait
//!   plugin_service.rs        ← PluginService trait
//!   impl/
//!     mod.rs                 ← pub use declarations
//!     user_service_impl.rs   ← UserServiceComponent
//!     auth_service_impl.rs   ← AuthServiceImpl + AuthServiceComponent
//!     session_impl.rs        ← opens, renews and ends sessions
//!     job_service_impl.rs    ← JobServiceImpl
//!     plugin_service_impl.rs ← PluginServiceImpl
//! ```

pub mod cache;
pub mod dto;
pub mod mappers;
pub mod user_service;
pub mod auth_service;
pub mod job_service;
pub mod plugin_service;
pub mod r#impl;

pub use cache::*;
pub use dto::*;
pub use user_service::*;
pub use auth_service::*;
pub use job_service::*;
pub use plugin_service::*;
pub use r#impl::{UserServiceComponent, AuthServiceComponent, AuthServiceImpl, JobServiceImpl, PluginServiceImpl};
