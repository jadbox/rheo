//! The TypeScript adapter.
//!
//! Phase 0 of the crate split: the module still lives in `rheo-reason`, and this
//! crate is its one public door. Callers name `rheo_ts`, never
//! `rheo_reason::code_ts`, so the physical move is a file move and not a change
//! of every call site. `tests/adapter_ratchet.rs` in the engine asserts the door
//! is the only entrance.

pub mod code_ts;

pub use code_ts::*;
