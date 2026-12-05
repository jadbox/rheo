//! C7.2 — the operation-coverage census.
//!
//! A body the reader accepts is either a canonical `Body` operation or a named
//! reason it is not one (`quote`, `restate`, `control`, `state`, `loop`,
//! `compute`, `effect`, `sequence`), or the projection refused it by name. The
//! census reports the denominator, not only the successes: a fold gate without
//! this table is a claim about an unknown fragment.
//!
//! The harness is adapter syntax (file and function slicing) plus the shared
//! reader; the classification is the engine's `Body::operation()`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rheo_reason::adapter::{Spec, body_from_spec, code_mask, project_prose};

use crate::code_prose::{explain_function, guard_chain_effects};

/// One accepted body's classification, or the reader's refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Class {
    /// A canonical operation: `argmin`, `filter_join`, `reduce`, ...
    Operation(&'static str),
    /// A named reason the body is not an operation: `quote`, `restate`, ...
    NonOperation(&'static str),
    /// The sentence read but the body did not build; the reason is named.
    Unbuilt(String),
    /// The reader refused the source body; it is not an accepted body.
    Refused(String),
}

#[derive(Clone, Debug)]
pub struct BodyFact {
    pub file: PathBuf,
    pub name: String,
    pub class: Class,
    /// The canonical operation key, when the body is an operation.
    pub key: Option<String>,
    /// The declared return type and the enclosing owner: the identity is typed,
    /// so two constructors of different types never merge.
    pub ret: Option<String>,
    pub owner: Option<String>,
    /// The function slice's characters, for the surface measure.
    pub chars: usize,
    /// The `Spec` effect-kind sketch: spans, subjects, and literals dropped.
    pub kinds: Vec<&'static str>,
}

/// The census totals. `accepted` is the denominator: the bodies the reader
/// explained. `operations` counts the canonical operations; the named
/// non-operations and the unbuilt reasons are reported beside it.
#[derive(Default)]
pub struct Summary {
    pub accepted: usize,
    pub operations: BTreeMap<&'static str, usize>,
    pub non_operations: BTreeMap<&'static str, usize>,
    pub unbuilt: BTreeMap<String, usize>,
    pub refused: BTreeMap<String, usize>,
    /// Typed operation key -> the largest representative's characters.
    pub operation_keys: BTreeMap<(String, String, String), usize>,
    /// All operation bodies' characters.
    pub operation_chars: usize,
}

impl Summary {
    pub fn operation_count(&self) -> usize {
        self.operations.values().sum()
    }

    /// The distinct operation keys: the equivalence quotient of the operations.
    pub fn distinct_keys(&self) -> usize {
        self.operation_keys.len()
    }

    /// The duplicate-quotient distance: `1 - distinct keys / operations`.
    pub fn r_dist_bps(&self) -> u32 {
        let operations = self.operation_count();
        if operations == 0 {
            return 0;
        }
        ((operations - self.distinct_keys()) as u64 * 10_000 / operations as u64) as u32
    }

    /// The duplicate-quotient surface: `1 - kept chars / operation chars`,
    /// keeping the largest representative of each key. A capability measure,
    /// not a proof of a real cut.
    pub fn r_surf_bps(&self) -> u32 {
        if self.operation_chars == 0 {
            return 0;
        }
        let kept: usize = self.operation_keys.values().sum();
        ((self.operation_chars - kept) as u64 * 10_000 / self.operation_chars as u64) as u32
    }

    /// Basis points, so the floor is an integer and no float rounding hides a
    /// one-body regression.
    pub fn coverage_bps(&self) -> u32 {
        if self.accepted == 0 {
            return 0;
        }
        (self.operation_count() as u64 * 10_000 / self.accepted as u64) as u32
    }
}

/// Every `src` Rust body under `root`, classified. Test modules, templates,
/// writer bodies, and vendored/build directories are not user code.
pub fn bodies(root: &Path) -> Vec<BodyFact> {
    bodies_with(root, false)
}

/// The same census with the AST lens tried when the sentence path does not
/// name an operation. It is a diagnostic: the default stays sentence-first.
pub fn bodies_ast(root: &Path) -> Vec<BodyFact> {
    bodies_with(root, true)
}

fn bodies_with(root: &Path, ast: bool) -> Vec<BodyFact> {
    let mut files = Vec::new();
    collect(root, &mut files);
    files.sort();
    let mut out = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let mask = code_mask(&text);
        let mut from = 0usize;
        while let Some(at) = text[from..].find("fn ") {
            let at = from + at;
            from = at + 3;
            if !mask.get(at).copied().unwrap_or(false) || !function_item(&text, at) {
                continue;
            }
            let Some(brace) = text[at..].find('{') else {
                continue;
            };
            let open = at + brace;
            let ret = rheo_reason::adapter::declared_return(&text[at..open]);
            let Some(close) = matching(&text, open) else {
                continue;
            };
            if text[at..open].contains(';') {
                continue;
            }
            let Some(name_end) = text[at + 3..].find('(').map(|offset| at + 3 + offset) else {
                continue;
            };
            let name = text[at + 3..name_end].trim().to_string();
            if !name
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            {
                continue;
            }
            let mut preamble_start = at.saturating_sub(160);
            while preamble_start > 0 && !text.is_char_boundary(preamble_start) {
                preamble_start -= 1;
            }
            let preamble = &text[preamble_start..at];
            if preamble.contains("#[test]") || preamble.contains("#[tokio::test]") {
                continue;
            }
            let slice = &text[at..=close];
            if slice.contains("use super::*") {
                continue;
            }
            let mut body_key = None;
            let mut kinds: Vec<&'static str> = Vec::new();
            let mut class = match explain_function(slice) {
                Err(reason) => Class::Refused(first_reason(&reason)),
                Ok(explanation) => {
                    let spec = match guard_chain_effects(slice, "census") {
                        Some(effects) => Ok(Spec {
                            claim: explanation.clone(),
                            effects,
                        }),
                        None => project_prose("census", &explanation),
                    };
                    if let Ok(spec) = &spec {
                        kinds = spec.effects.iter().map(|effect| effect.kind).collect();
                    }
                    match spec.and_then(|spec| body_from_spec(&spec)) {
                        Ok(body) => match body.operation() {
                            Ok(op) => {
                                body_key = Some(body.key());
                                Class::Operation(op)
                            }
                            Err(reason) => Class::NonOperation(reason),
                        },
                        Err(reason) => Class::Unbuilt(first_reason(&reason)),
                    }
                }
            };
            if ast
                && !matches!(class, Class::Operation(_))
                && let Ok(body) = crate::core_ast::body_from_ast(&text, &name)
                && let Ok(op) = body.operation()
            {
                body_key = Some(body.key());
                class = Class::Operation(op);
            }
            let key = match &class {
                Class::Operation(_) => body_key,
                _ => None,
            };
            let chars = if key.is_some() {
                slice.chars().count()
            } else {
                0
            };
            let owner = if key.is_some() {
                rheo_reason::adapter::enclosing_owner_at(&text, at)
            } else {
                None
            };
            out.push(BodyFact {
                file: file.clone(),
                name,
                class,
                key,
                ret,
                owner,
                chars,
                kinds,
            });
        }
    }
    out
}

/// A near-duplicate cluster: bodies that share one effect-kind sketch and
/// differ only in the parameters the LGG can abstract.
#[derive(Clone, Debug)]
pub struct SketchCluster {
    pub sketch: String,
    /// A single-effect operation cluster, not a multi-clause glue skeleton.
    pub operation: bool,
    pub members: Vec<BodyFact>,
}

/// Group the accepted bodies by their `Spec` effect-kind sketch. The exact
/// duplicate quotient is separate; this is the near-duplicate signal S2.2a
/// reads: bodies that share a clause shape and differ in 1-3 parameters.
pub fn sketch_scan(facts: &[BodyFact]) -> Vec<SketchCluster> {
    let mut groups: BTreeMap<String, Vec<BodyFact>> = BTreeMap::new();
    for fact in facts {
        let key = fact.kinds.join(",");
        if key.is_empty() || key == "quote" {
            continue;
        }
        let operation = fact.kinds.len() == 1
            && matches!(
                key.as_str(),
                "reduce"
                    | "transform"
                    | "map"
                    | "filter"
                    | "quantify"
                    | "render"
                    | "first"
                    | "empty_default"
            );
        if fact.kinds.len() < 2 && !operation {
            continue;
        }
        groups.entry(key).or_default().push(fact.clone());
    }
    let mut out: Vec<SketchCluster> = groups
        .into_iter()
        .filter(|(_, members)| members.len() >= 2)
        .map(|(sketch, members)| SketchCluster {
            operation: sketch.split(',').count() == 1,
            sketch,
            members,
        })
        .collect();
    out.sort_by_key(|cluster| std::cmp::Reverse(cluster.members.len()));
    out
}

pub fn summarize(facts: &[BodyFact]) -> Summary {
    let mut out = Summary::default();
    for fact in facts {
        match &fact.class {
            Class::Operation(op) => {
                out.accepted += 1;
                *out.operations.entry(op).or_default() += 1;
                if let Some(key) = &fact.key {
                    out.operation_chars += fact.chars;
                    let typed = (
                        key.clone(),
                        fact.ret.clone().unwrap_or_default(),
                        fact.owner.clone().unwrap_or_default(),
                    );
                    let kept = out.operation_keys.entry(typed).or_insert(0);
                    *kept = (*kept).max(fact.chars);
                }
            }
            Class::NonOperation(reason) => {
                out.accepted += 1;
                *out.non_operations.entry(reason).or_default() += 1;
            }
            Class::Unbuilt(reason) => {
                out.accepted += 1;
                *out.unbuilt.entry(reason.clone()).or_default() += 1;
            }
            Class::Refused(reason) => {
                *out.refused.entry(reason.clone()).or_default() += 1;
            }
        }
    }
    out
}

fn first_reason(reason: &str) -> String {
    let head = reason.split(';').next().unwrap_or(reason).trim();
    let head = head.split(':').next().unwrap_or(head).trim();
    if head.is_empty() {
        return "unnamed".to_string();
    }
    head.chars().take(80).collect()
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let skip = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    matches!(
                        name,
                        "target"
                            | ".git"
                            | "tests"
                            | "templates"
                            | "examples"
                            | "benches"
                            | "archive"
                    )
                });
            if !skip {
                collect(&path, out);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    !matches!(
                        name,
                        "code_prose.rs"
                            | "code_ts.rs"
                            | "update.rs"
                            | "paired_spec.rs"
                            | "census.rs"
                            | "op_coverage.rs"
                    )
                })
        {
            out.push(path);
        }
    }
}

fn function_item(text: &str, at: usize) -> bool {
    let line_start = text[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let prefix = text[line_start..at].trim();
    prefix.is_empty()
        || prefix.split_whitespace().all(|word| {
            matches!(
                word,
                "pub"
                    | "pub(crate)"
                    | "pub(super)"
                    | "async"
                    | "const"
                    | "unsafe"
                    | "extern"
                    | "default"
            )
        })
}

fn matching(text: &str, open: usize) -> Option<usize> {
    let mask = code_mask(text);
    let mut depth = 0usize;
    for (offset, ch) in text[open..].char_indices() {
        if !mask.get(open + offset).copied().unwrap_or(false) {
            continue;
        }
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_non_operation_is_not_counted_as_an_operation() {
        let spec = project_prose("census", "returns `x`.").expect("quote");
        let body = body_from_spec(&spec).expect("body");
        assert_eq!(body.operation(), Err("quote"));
    }

    #[test]
    fn a_sequence_body_is_its_tail_operation() {
        let spec = project_prose(
            "census",
            "returns whether any `x` in `xs` satisfies `*x > 0`.",
        )
        .expect("quantifier");
        let body = body_from_spec(&spec).expect("body");
        assert_eq!(body.operation(), Ok("quantify"));
    }
}
