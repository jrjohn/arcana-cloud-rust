//! In-process job queue backend (`jobs.backend = "memory"`).
//!
//! For a single-container deployment that has no Redis: jobs live in this
//! process and are lost on restart, and every scheduler is trivially the
//! leader. Semantics (priority, delay, deduplication, retry, DLQ) match the
//! Redis backend.

mod queue;
mod scheduler_store;

pub use queue::InMemoryJobQueue;
pub use scheduler_store::InMemorySchedulerStore;
