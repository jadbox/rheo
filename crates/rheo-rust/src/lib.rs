//! The Rust adapter: the clause-to-Rust emitter and its derived tests.
//!
//! The projector is the engine's; this crate spells the body it is handed.

pub mod census;
pub mod code_prose;
pub mod core_ast;
pub mod lexicon;
pub mod reader_seq;
pub mod spec_rust;
pub mod text_oracle;
pub use lexicon::*;
pub use spec_rust::*;
