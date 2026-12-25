//! # Arcana Server Library
//!
//! Core library for the Arcana Cloud Rust server application.
//!
//! This module provides dependency injection configuration and
//! server startup utilities for different deployment modes.

pub mod di;
pub mod app;
pub mod handler;
pub mod jobs_runtime;
pub mod plugins;
pub mod shutdown;
pub mod startup;

#[cfg(test)]
mod job_metrics_tests;

#[cfg(test)]
mod embedded_jobs_tests;
