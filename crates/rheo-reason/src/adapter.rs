//! What an adapter may touch.
//!
//! The engine owns the IR, the clause grammar, the projector and the laws. An
//! adapter (TypeScript, Rust, Python) reads and writes source; it needs the
//! shared vocabulary and nothing else. This module is that vocabulary, in one
//! place, so a second and third adapter cost the same as the first and the
//! boundary is a compiler check rather than a convention.

pub use crate::block::{block_statement, compound_update, place, Expr, Stmt};
pub use crate::code_source::{
    function_slice, is_expression, library_function_names, opens_regex, skip_regex,
    strip_block_comments,
};
pub use crate::prose::{
    arithmetic_sentence, composition_sentence, fence, filter_sentence, flatten,
    guard_sentence, guard_sentence_in, loop_clause, loop_sentence, map_sentence,
    reduce_sentence, render_sentence, state_clause, split_outside_fences, Loop,
};
pub use crate::spec::{project_prose, request_spec, Effect, Spec};
pub use crate::synth_body::{
    from_spec, signature, Body, Reduction, StateRelation, Transform, Type,
};
