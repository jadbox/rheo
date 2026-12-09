//! The Rust adapter: the clause-to-Rust emitter and its derived tests.
//!
//! The projector is the engine's; this crate spells the body it is handed.

pub mod arm_table;
pub mod census;
pub mod code_prose;
pub mod dispatch;
pub mod boundaries;
pub mod core_ast;
pub mod core_emit;
pub mod join_apply;
pub mod lexicon;
pub mod oracle;
pub mod reader_seq;
pub mod rescan;
pub mod spec_rust;
pub mod subblock;
pub use lexicon::*;
pub use spec_rust::*;
