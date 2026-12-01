//! What an adapter may touch.
//!
//! The engine owns the IR, the clause grammar, the projector and the laws. An
//! adapter (TypeScript, Rust, Python) reads and writes source; it needs the
//! shared vocabulary and nothing else. This module is that vocabulary, in one
//! place, so a second and third adapter cost the same as the first and the
//! boundary is a compiler check rather than a convention.

pub use crate::block::{Expr, Stmt, block_statement, compound_update, place};
pub use crate::code_eval::{Value, evaluate};
pub use crate::code_phrase::{Language, translate};
pub use crate::code_source::{
    closes_char, code_mask, declares_unit, function_slice, has_block_brace, is_expression, library_function_names,
    normalize_code, opens_regex, skip_regex, strip_block_comments,
};
pub use crate::optimize::Lexicon;
pub use crate::prose::{
    Loop, arithmetic_sentence, arithmetic_sentence_right, clause_lead, filter_sentence_of, guard_block_sentence, harmonize, rsplit_outside_fences, threshold_sentence, composition_sentence, fence,
    filter_map_reduce_sentence, filter_reduce_sentence, filter_sentence, first_index_sentence,
    first_sentence, flatten, guard_sentence, guard_sentence_in, loop_clause, loop_sentence,
    map_reduce_sentence, map_sentence, reduce_sentence, render_sentence, split_outside_fences,
    split_statements, state_clause,
};
pub use crate::spec::{
    Effect, Generated, Span, Spec, bridge_relation, certify_mechanism, declared_signature, ident,
    literal_kind, normalize_mechanism, plain_ident, project_prose, project_request,
    project_request_with_signature, render_prose, request_clause, request_clause_declared,
    request_spec, slot_name, state_guard, state_name, type_kind, unfence_code,
};
pub use crate::sequence::compound_place_clause;
pub use crate::synth_body::{
    Body, Reduction, StateRelation, Transform, Type, from_spec, signature,
};
pub use crate::term::SpannedTerm;
