//! Conversions between protobuf messages and the DTOs of the layers below.
//!
//! The gRPC services (server side) and the remote clients (client side) use
//! the same functions, so the two ends of a call cannot drift apart. Enums,
//! timestamps and paging shared with the repository tier live in
//! [`arcana_proto::convert`].

mod auth_mapper;
mod jobs_mapper;
mod status_mapper;
mod user_mapper;

pub use auth_mapper::*;
pub use jobs_mapper::*;
pub use status_mapper::*;
pub use user_mapper::*;

/// Protobuf clients may send an empty string for "not given".
fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|s| !s.is_empty())
}
