//! What an adapter may touch.
//!
//! The engine owns the IR, the clause grammar, the projector and the laws. An
//! adapter (TypeScript, Rust, Python) reads and writes source; it needs the
//! shared vocabulary and nothing else. This module is that vocabulary, in one
//! place, so a second and third adapter cost the same as the first and the
//! boundary is a compiler check rather than a convention.

pub use crate::block::{block_statement, compound_update, place, Expr, Stmt};
pub use crate::optimize::Lexicon;
pub use crate::code_eval::{evaluate, Value};
pub use crate::code_source::{
    code_mask, function_slice, is_expression, library_function_names, normalize_code, opens_regex,
    skip_regex, strip_block_comments,
};
pub use crate::prose::{
    arithmetic_sentence, composition_sentence, fence, filter_sentence, flatten,
    first_index_sentence, first_sentence, guard_sentence, guard_sentence_in, loop_clause, loop_sentence,
    map_sentence, reduce_sentence, render_sentence, split_outside_fences, split_statements,
    state_clause, Loop,
};
pub use crate::code_phrase::{translate, Language};
pub use crate::code_prose::explain_function;
pub use crate::spec::{
    bridge_relation, certify_mechanism, declared_signature, ident, literal_kind,
    normalize_mechanism, plain_ident, project_request, project_request_with_signature,
    render_prose, request_clause, request_clause_declared, slot_name, state_guard, state_name, type_kind, Generated,
    project_prose, request_spec, Effect, Spec,
};
pub use crate::term::SpannedTerm;
pub use crate::synth_body::{
    from_spec, signature, Body, Reduction, StateRelation, Transform, Type,
};
