//! The Rust adapter's public surface.
//!
//! The implementation still lives in `rheo-reason::spec_rust` because one
//! engine module (`assemble`) calls it. This crate fixes the boundary callers
//! should use, so the file can move into it without touching a single caller:
//! the surface is already `rheo_rust::`.

pub use rheo_reason::spec_rust::*;
