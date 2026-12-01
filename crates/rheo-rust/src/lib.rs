//! The Rust adapter: the clause-to-Rust emitter and its derived tests.
//!
//! The projector is the engine's; this crate spells the body it is handed.

pub mod lexicon;
pub mod code_prose;
pub mod reader_seq;
pub mod spec_rust;
pub use lexicon::*;
pub use spec_rust::*;
