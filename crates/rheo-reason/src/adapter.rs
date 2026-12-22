//! What an adapter may touch.
//!
//! The engine owns the IR, the clause grammar, the projector and the laws. An
//! adapter (TypeScript, Rust, Python) reads and writes source; it needs the
//! shared vocabulary and nothing else. This module is that vocabulary, in one
//! place, so a second and third adapter cost the same as the first and the
//! boundary is a compiler check rather than a convention.

pub use crate::block::{
    Expr, Stmt, Terminator, UNTERMINATED, block_statement, compound_update, expression_block,
    identifier, place,
};
pub use crate::code_eval::{Value, evaluate};
pub use crate::code_phrase::{Language, TranslateError, element_predicate, translate};
pub use crate::code_source::{
    OwnerIndex, closes_char, code_mask, code_mask_without_templates, declares_unit,
    documented_contract, enclosing_owner_and_trait_at, enclosing_owner_at,
    function_range as rust_function_range, function_slice, has_block_brace, is_expression,
    library_function_names, library_function_slices, matching_brace, normalize_code, opens_regex,
    skip_regex, strip_block_comments, test_function_slices, tests_source, without_tests,
};
pub use crate::contract::Verdict as ContractVerdict;
pub use crate::contract::check_in_file as rust_contract_check;
pub use crate::contract_py as py_contract;
pub use crate::contract_ts as ts_contract;
pub use crate::optimize::Lexicon;
pub use crate::prose::{
    Loop, arithmetic_sentence, arithmetic_sentence_right, clause_lead, composition_sentence,
    empty_default_sentence, fallback_sentence, fence, filter_join_sentence,
    filter_map_join_sentence, filter_map_reduce_sentence, filter_reduce_sentence, filter_sentence,
    filter_sentence_of, first_index_sentence, first_reference_sentence, first_sentence, flatten,
    fold_sentence, guard_block_sentence, guard_sentence, guard_sentence_in, guarded_join_sentence,
    harmonize, join_sentence, json_pairs_sentence, last_segment_sentence, list_join_sentence,
    loop_clause, loop_sentence, map_reduce_sentence, map_sentence, quantify_sentence,
    reduce_sentence, render_sentence, rsplit_outside_fences, split_outside_fences,
    split_statements, state_clause, threshold_sentence, utf8_slice_sentence, with_binders,
};
pub use crate::sequence::compound_place_clause;
pub use crate::signature::{
    Declared, Signature, SignatureRefusal, declared, from_declared, from_header, from_source,
};
pub use crate::spec::{
    ComposedSpec, ConditionQuad, DeviceBody, DevicePlan, Effect, ExtractedGuard, Generated,
    PlanLit, Span, Spec, bridge_relation, certify_body, certify_mechanism, clause_subject,
    condition_quad, declared_signature, device_clause_plan, extract_guard_sentence,
    guard_clause_name, guard_operator, has_place_element, ident, is_binder_pattern,
    is_construction, is_name_product, is_target_pattern, is_value_product, literal_kind,
    normalize_mechanism, pascal_case, plain_ident, project_composed, project_composed_with_verbs,
    project_prose, project_request, project_request_with_signature, render_prose, request_clause,
    request_clause_declared, request_spec, slot_name, spec_sentences, state_guard, state_name,
    type_kind, unfence_code,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptimizeKind {
    Rust,
    TypeScript,
    Python,
    Wgsl,
    None,
}

#[derive(Clone, Copy, Debug)]
pub enum AbsentReturn {
    Nothing,
    Unknown,
}

/// One declaration's arity and return clause, shared by every adapter so the
/// wording and the empty-return rule cannot drift.
pub fn declaration_sentence(found: &Declared, absent: AbsentReturn) -> String {
    let arguments = match found.arity {
        0 => "no arguments".to_string(),
        1 => "1 argument".to_string(),
        count => format!("{count} arguments"),
    };
    let value = if found.ret_text.is_empty() {
        match absent {
            AbsentReturn::Nothing => "returns nothing".to_string(),
            AbsentReturn::Unknown => "no declared return".to_string(),
        }
    } else if found.ret_text.trim() == "()" {
        "returns nothing".to_string()
    } else {
        format!(
            "returns `{}`",
            found
                .ret_text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        )
    };
    format!("takes {arguments}; {value}")
}

/// The syntax surface every language adapter implements. The engine calls
/// these methods; a new language implements one adapter, not another match in
/// every engine function. Defaults are the honest refusal or the brace shape.
pub trait CodeAdapter: Sync {
    fn optimize_kind(&self) -> OptimizeKind {
        OptimizeKind::None
    }
    fn formatter(&self) -> Option<(&'static str, &'static [&'static str])> {
        None
    }
    fn test_command(&self, _root: &std::path::Path, _file: &std::path::Path) -> Option<String> {
        None
    }
    fn syntax_check(&self, _source: &str) -> Result<(), String> {
        Ok(())
    }
    fn doc_claim(&self, _source: &str, _name: &str) -> Option<(String, usize)> {
        None
    }
    fn name(&self) -> &'static str;
    fn function_names(&self, source: &str) -> Vec<String>;
    fn function_range(&self, source: &str, name: &str) -> Option<(usize, usize)>;
    /// Every named function's byte range in one pass. Adapters that can slice
    /// a source in one parse override this; the default preserves the
    /// per-name contract for smaller adapters.
    fn function_slices(&self, source: &str) -> Vec<(String, usize, usize)> {
        self.function_names(source)
            .into_iter()
            .filter_map(|name| {
                let (start, end) = self.function_range(source, &name)?;
                Some((name, start, end))
            })
            .collect()
    }
    /// Every callable symbol the read/edit surface may name, including inline
    /// tests and nested modules where the language has them. Defaults to the
    /// library function slices for adapters with no separate test scope.
    fn symbol_slices(&self, source: &str) -> Vec<(String, usize, usize)> {
        self.function_slices(source)
    }
    /// The first fallible call in a loop block. Rust overrides this with
    /// propagation (`?` / `try!`); other adapters scan calls.
    fn failure_call(&self, block: &str) -> Option<String> {
        for line in block.lines() {
            let text = line.trim();
            if text.is_empty()
                || [
                    "if ", "for ", "while ", "return ", "let ", "const ", "}", "{",
                ]
                .iter()
                .any(|cue| text.starts_with(cue))
            {
                continue;
            }
            if text.contains('(') {
                return Some(text.trim_end_matches(';').trim().to_string());
            }
        }
        None
    }

    fn function_source<'a>(&self, source: &'a str, name: &str) -> Option<&'a str> {
        let (start, end) = self.function_range(source, name)?;
        source.get(start..end)
    }

    fn defined(&self, source: &str, name: &str) -> bool {
        self.function_source(source, name).is_some()
    }

    fn function_line(&self, source: &str, name: &str) -> Option<usize> {
        let (start, _) = self.function_range(source, name)?;
        Some(
            source[..start]
                .bytes()
                .filter(|byte| *byte == b'\n')
                .count()
                + 1,
        )
    }

    fn function_line_range(&self, source: &str, name: &str) -> Option<(usize, usize)> {
        let (start, end) = self.function_range(source, name)?;
        if start >= source.len() || end <= start {
            return None;
        }
        let line_at = |offset: usize| {
            source[..offset.min(source.len())]
                .bytes()
                .filter(|byte| *byte == b'\n')
                .count()
                + 1
        };
        Some((line_at(start), line_at(end.saturating_sub(1))))
    }

    fn explain(&self, source: &str, name: &str) -> Result<String, String>;
    fn entry_point(&self, _source: &str, _name: &str) -> bool {
        false
    }
    fn cfg_gated(&self, _source: &str, _name: &str) -> bool {
        false
    }
    fn documented_contract(&self, _source: &str, _name: &str) -> Option<String> {
        None
    }
    fn contract_verdict(
        &self,
        _source: &str,
        _name: &str,
        _path: &std::path::Path,
    ) -> Option<ContractVerdict> {
        None
    }
    fn production_source(&self, source: &str) -> String {
        source.to_string()
    }
    fn is_test_path(&self, _path: &std::path::Path) -> bool {
        false
    }
    fn changed_tests(&self, _before: &str, _after: &str) -> Vec<String> {
        Vec::new()
    }
    fn function_body(&self, source: &str, name: &str) -> Option<String> {
        let slice = self.function_source(source, name)?;
        let open = slice.find('{')?;
        let close = matching_brace(slice, open)?;
        (open < close).then(|| slice[open + 1..close].to_string())
    }
    fn declaration_contract(&self, _source: &str, _name: &str) -> Result<String, String> {
        Err(format!("`{}` has no declaration contract yet", self.name()))
    }
    fn declaration_signature(
        &self,
        _source: &str,
        _name: &str,
    ) -> Result<(Signature, usize), String> {
        Err(format!("`{}` has no declaration contract yet", self.name()))
    }
}

/// The declared return type after the parameter list. A `where` clause bounds
/// the generics; it is not the type, and one parser decides both.
pub fn declared_return(header: &str) -> Option<String> {
    crate::contract::return_text(header).map(str::to_string)
}
pub use crate::anti_unify::{apply as apply_lgg, generalize_with};
pub use crate::arm_table::{ArmRow, ArmTable, enfold as enfold_arms};
pub use crate::cegis::{
    Certificate as CegisCertificate, CostDelta, Guard, GuardJoin, GuardOp, JoinBody, JoinGuards,
    JoinShape, MathShape, Obligation, Shape, Synthesis, Theory, apply_synthesis, egraph_site,
    guard_implies, join_site, math_site, satisfies as guard_satisfied, synthesize,
    table as synthesize_table,
};
pub use crate::core_ir::{Atom, CoreIR, Loop as CoreLoop, Node as CoreNode};
pub use crate::egraph::{EGraph, FusionGuards, Guards};
pub use crate::optimize::{fold_pair_site, fusion_site, site_term};
pub use crate::synth_body::{
    ArgTarget, Body, Filter, FoldBy, KeyDomain, KeyOrder, Leaf, LeafArg, LeafOp, NoWinner,
    Reduction, StateRelation, Tie, Transform, Type, body_from_spec, from_spec, signature,
};
pub use crate::synthesis::{
    CascadeError, Certificate as CascadeCertificate, MAX_CONDITIONS, synthesize_cascade,
};
pub use crate::table::Options as CascadeOptions;
pub use crate::term::SpannedTerm;
pub use crate::text_oracle::{
    Differential as OracleDifferential, DifferentialOracle, OracleKind, Verdict as OracleVerdict,
    install as install_oracle, judge as judge_oracle,
};

/// Directories a project scan never proposes a rewrite for. A vendored or
/// third-party tree is read for an interface; a generated file is a projection
/// of its generator, so the generator is the target; a test is the oracle.
/// One list for the crawl, the census, and the crate context.
pub const SKIP_DIRS: &[&str] = &[
    "target",
    "node_modules",
    "tests",
    "test",
    "__pycache__",
    "dist",
    "build",
    "out",
    "vendor",
    "third_party",
    "third-party",
    "external",
    "deps",
    "generated",
    "autogen",
    "bower_components",
    ".venv",
    "venv",
    "site-packages",
    "coverage",
    "tmpagent",
    "tmpagents",
    ".next",
    ".nuxt",
    "Pods",
    "DerivedData",
    "examples",
    "benches",
    "templates",
    "archive",
];

/// FNV-1a 64-bit hash over a UTF-8 string.
pub fn fnv_str(text: &str) -> u64 {
    crate::canonical::fnv1a64(text.as_bytes())
}

/// Collapse runs of whitespace into single spaces.
pub fn collapse_whitespace(text: &str) -> String {
    crate::block::collapse_whitespace(text)
}

/// Split on top-level commas outside quotes and brackets (and optionally
/// backtick fences). Thin adapter utility shared with `rheo-py`.
pub fn split_commas(text: &str, backticks: bool) -> Vec<&str> {
    crate::sequence::split_commas(text, backticks)
}

/// Strip one balanced pair of outer parentheses and trim the result. A closing
/// parenthesis before the end means the pair does not wrap the whole text, so
/// `(a) + (b)` is left intact.
pub fn strip_outer_parens(text: &str) -> &str {
    let text = text.trim();
    if let Some(inner) = text
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let mut depth = 0i32;
        for (at, ch) in text.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 && at + 1 < text.len() {
                        return text;
                    }
                }
                _ => {}
            }
        }
        return inner.trim();
    }
    text
}

/// A key's arithmetic method in the adapter's own spelling. The shared
/// sentence is Rust-shaped (`(x).abs()`); a method outside this closed set
/// refuses rather than emitting one language's syntax into another.
pub fn spell_argmin_key(expression: &str, language: &str) -> Result<String, String> {
    if let Some(at) = expression.find(".abs()") {
        let rest = &expression[at + ".abs()".len()..];
        let receiver = strip_outer_parens(expression[..at].trim());
        if !rest.trim().is_empty() || expression[..at].contains(".abs()") || receiver.is_empty() {
            return Err(format!("the key method is not declared for {language}"));
        }
        return Ok(match language {
            "TypeScript" => format!("Math.abs({receiver})"),
            "Python" => format!("abs({receiver})"),
            _ => expression.to_string(),
        });
    }
    if expression.contains(".(") {
        return Err(format!("the key method is not declared for {language}"));
    }
    Ok(expression.to_string())
}

/// The owner named by a digit-count clause: `returns how many digits `n` has`
/// yields `n`. Adapters add only their own declared-type check and spelling.
pub fn digit_count_owner(clause: &str) -> Option<&str> {
    let rest = clause.trim().strip_prefix("returns how many digits ")?;
    let owner = rest
        .trim()
        .strip_suffix(" has")?
        .trim()
        .trim_matches('`')
        .trim();
    (!owner.is_empty()).then_some(owner)
}

/// Whether a directory name is outside the project's own source. A dot
/// directory (`.git`, `.venv`) is skipped by the same rule.
/// Returns `true` when `name` starts with `.` or `SKIP_DIRS` contains `name`.
pub fn skipped_dir(name: &str) -> bool {
    name.starts_with('.') || SKIP_DIRS.contains(&name)
}

#[cfg(test)]
mod tests {
    use super::{digit_count_owner, spell_argmin_key, strip_outer_parens};

    #[test]
    fn strip_outer_parens_strips_one_balanced_outer_pair() {
        assert_eq!(strip_outer_parens("(sample - time)"), "sample - time");
        assert_eq!(strip_outer_parens("  ( sample - time )  "), "sample - time");
        assert_eq!(strip_outer_parens("((sample - time))"), "(sample - time)");
        assert_eq!(strip_outer_parens("(a) + (b)"), "(a) + (b)");
        assert_eq!(strip_outer_parens("(a)(b)"), "(a)(b)");
        assert_eq!(strip_outer_parens("sample - time"), "sample - time");
    }

    #[test]
    fn spell_argmin_key_renders_abs_in_each_language() {
        assert_eq!(
            spell_argmin_key("(sample - time).abs()", "TypeScript").unwrap(),
            "Math.abs(sample - time)"
        );
        assert_eq!(
            spell_argmin_key("(sample - time).abs()", "Python").unwrap(),
            "abs(sample - time)"
        );
        assert_eq!(
            spell_argmin_key("x.abs()", "TypeScript").unwrap(),
            "Math.abs(x)"
        );
        assert_eq!(
            spell_argmin_key("((sample - time)).abs()", "Python").unwrap(),
            "abs((sample - time))"
        );
    }

    #[test]
    fn spell_argmin_key_passes_through_plain_and_refuses_undeclared_methods() {
        assert_eq!(
            spell_argmin_key("(sample - time)", "TypeScript").unwrap(),
            "(sample - time)"
        );
        assert_eq!(
            spell_argmin_key("item.score", "Python").unwrap(),
            "item.score"
        );
        for expression in ["x.abs().abs()", "x.abs() + y", ".abs()", "x.(y)"] {
            assert!(
                spell_argmin_key(expression, "Python").is_err(),
                "expected refusal for {expression}"
            );
        }
        assert_eq!(spell_argmin_key("(x).abs()", "Rust").unwrap(), "(x).abs()");
    }

    #[test]
    fn digit_count_owner_parses_only_the_declared_clause() {
        assert_eq!(
            digit_count_owner("returns how many digits `n` has"),
            Some("n")
        );
        assert_eq!(
            digit_count_owner(" returns how many digits value has "),
            Some("value")
        );
        assert_eq!(digit_count_owner("returns how many digits  has"), None);
        assert_eq!(digit_count_owner("returns the length of `n`"), None);
    }
}
