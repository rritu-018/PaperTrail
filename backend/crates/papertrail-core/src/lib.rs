//! Domain and deterministic business logic for PaperTrail.
//!
//! This crate has no dependency on Axum, SQLx, or an AI vendor. It owns the
//! canonical extraction schema, state transitions, validation, duplicate
//! scoring, and CSV safety rules.

pub mod csv;
pub mod duplicates;
pub mod error;
pub mod extraction;
pub mod models;
pub mod validation;
