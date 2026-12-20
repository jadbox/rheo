//! Program assembly: dispatch across the adapters.
//!
//! A program is assembled from prose mechanisms and declared signatures, and it
//! may be Rust or TypeScript, so it belongs above the adapters — not in the
//! engine and not in one language's crate. This is the first resident of the
//! `rheo-code` layer the split planned.

pub mod assemble;
pub mod acceptance;
pub mod code_reader;
pub mod construction;
pub mod feature_spec;
pub mod fidelity;
pub mod form_heal;
pub mod form_contract;
pub mod generator;
pub mod heal;
pub mod obligations;
pub mod proposal;
pub mod realization;
pub mod sqlite_kv;
pub mod surface;
pub mod test_plan;
pub mod test_planner;
pub mod transform;
