//! DAO (Data Access Object) layer.
//!
//! DAOs provide low-level, single-source data access abstractions.
//! Each DAO interface maps to one data source (`MySQL`, gRPC, REST, etc.).
//!
//! ## Structure
//!
//! ```text
//! dao/
//!   user_dao.rs              ← UserDao trait
//!   session_dao.rs           ← SessionDao trait
//!   impl/
//!     mod.rs                 ← pub use declarations
//!     mysql/
//!       user_dao_impl.rs     ← MySqlUserDaoImpl
//!       session_dao_impl.rs  ← MySqlSessionDaoImpl
//! ```
//!
//! Hierarchy:
//! ```text
//! Service → Repository (interface + impl) → DAO (interface + impl) → DB/API
//! ```

pub mod session_dao;
pub mod user_dao;
pub mod r#impl;

pub use session_dao::{SessionDao, TokenRotation};
pub use user_dao::UserDao;
pub use r#impl::{MySqlSessionDaoImpl, MySqlUserDaoImpl};
