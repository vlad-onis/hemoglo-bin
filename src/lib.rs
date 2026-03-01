//! `hemoglo-bin` — medical health-metric aggregator backend.
//!
//! Provides a library crate used by both the HTTP server (`src/bin/server.rs`)
//! and the command-line tool (`src/bin/cli.rs`).  The public surface is split
//! into four modules:
//!
//! - [`errors`]  — shared `AppError` type returned by every fallible function.
//! - [`models`]  — request/response data structures and query-filter types.
//! - [`repository`] — raw-SQL database access (insert, list, delete).
//! - [`handlers`] — axum HTTP handler functions that wire routes to the
//!   repository layer.

pub mod errors;
pub mod handlers;
pub mod models;
pub mod repository;
