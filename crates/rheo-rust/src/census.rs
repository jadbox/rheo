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

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rheo_reason::adapter::{
    CoreIR, CoreNode, EGraph, FusionGuards, Guards, Spec, apply_lgg, body_from_spec, code_mask,
    fusion_site, generalize_with, project_prose, site_term, skipped_dir,
};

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
    /// The body is a trait impl (`impl Trait for T`) or a trait default method:
    /// required scaffolding, never a hoistable free-standing operation.
    pub trait_impl: bool,
    /// The body reads or constructs private state (`self.field`, `Self { ... }`):
    /// a free function cannot reach another type's field, so this is per-type
    /// scaffolding, not a duplicate operation. A method call is not a field.
    pub touches_private: bool,
    /// The body reads as a finite boolean cascade (`if c { "A" } else ...`):
    /// a decision table the S4.2 driver can synthesize a smaller one from.
    pub cascade: Option<CoreIR>,
    /// The function slice's characters, for the surface measure.
    pub chars: usize,
    /// The `Spec` effect-kind sketch: spans, subjects, and literals dropped.
    pub kinds: Vec<&'static str>,
    /// The lowered body, when it built: the reduction receipt's LGG input.
    pub core: Option<CoreIR>,
    /// The e-graph site term when the body projects to a site (a
    /// `sort_by(...).first()` chain), with the obligations that prove it.
    pub site: Option<CoreIR>,
    pub guards: Guards,
    /// The two-scan count site: `pair(fold, fold)` over one collection, with
    /// the fusion obligations. The Banana-Split axiom proves the fused form.
    pub fusion: Option<CoreIR>,
    pub fusion_guards: FusionGuards,
    /// The function slice's source lines: the receipt's line measure.
    pub source_lines: usize,
    /// The names this body calls: the caller side of the co-reachability
    /// check. Two cluster members are one in-product operation only when a
    /// caller reaches both.
    pub callees: Vec<String>,
    /// The observable effects the body has beyond its value: a mutation of an
    /// input, an ordering it leaves behind, or a panic. Two bodies are one
    /// reusable operation only when they share this set; a cluster that hides
    /// a `sort` behind a shared helper changes the caller's data (the
    /// `site-pair` refusal).
    pub effects: Effects,
}

/// The observable effects of one body, read from its source slice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    /// It writes through a reference (`&mut`, `push`, `insert`, `remove`, …).
    pub mutates_input: bool,
    /// It leaves an order behind (`sort*`, `reverse`).
    pub orders: bool,
    /// It can panic (`unwrap`, `expect`, an index, an assertion).
    pub can_panic: bool,
}

/// The names a body calls (`name(` where `name` is an identifier and not the
/// definition). A method call (`x.push(…)`) is the method's name; the census
/// compares names, not receivers.
fn called_names(slice: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = slice.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        if !(bytes[at].is_ascii_alphabetic() || bytes[at] == b'_') {
            at += 1;
            continue;
        }
        let start = at;
        while at < bytes.len() && (bytes[at].is_ascii_alphanumeric() || bytes[at] == b'_') {
            at += 1;
        }
        let name = &slice[start..at];
        let mut next = at;
        while next < bytes.len() && bytes[next].is_ascii_whitespace() {
            next += 1;
        }
        if next < bytes.len() && bytes[next] == b'(' {
            let before = &slice[..start];
            let definition = before.trim_end().ends_with("fn");
            if !definition && !out.iter().any(|seen: &String| seen == name) {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// The crate root of a source path: the ancestor above its first `src`.
fn crate_root(path: &std::path::Path) -> std::path::PathBuf {
    let mut root = path.to_path_buf();
    while let Some(parent) = root.parent() {
        if parent.file_name().is_some_and(|name| name == "src") {
            return parent.parent().unwrap_or(parent).to_path_buf();
        }
        root = parent.to_path_buf();
    }
    path.parent().map(|p| p.to_path_buf()).unwrap_or_default()
}

impl Effects {
    /// The effect set of one body slice.
    pub fn of(slice: &str) -> Self {
        let mutates_input = [
            "&mut ", "push(", "push_str(", "insert(", "remove(", "swap(", "sort", "clear()",
            "retain(", "extend(",
        ]
        .iter()
        .any(|needle| slice.contains(needle));
        let orders = ["sort", "reverse("]
            .iter()
            .any(|needle| slice.contains(needle));
        let can_panic = ["unwrap(", "expect(", "panic!", "assert", "[0]", "[1]"]
            .iter()
            .any(|needle| slice.contains(needle));
        Self {
            mutates_input,
            orders,
            can_panic,
        }
    }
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
    /// Bodies whose two-scan run projects to a fold pair: the Banana-Split
    /// axiom's live sites, not a quotient.
    pub fusions: usize,
}

impl Summary {
    /// The live fusion sites the census projected: each is a body where the
    /// e-graph can prove two scans are one traversal.
    pub fn fusion_count(&self) -> usize {
        self.fusions
    }
}

impl Summary {
    /// The number of operations, summed over the distinct keys.
    /// Returns the sum of `self.operations`.
    pub fn operation_count(&self) -> usize {
        self.operations.values().sum()
    }

    /// The distinct operation keys: the equivalence quotient of the operations.
    /// Returns the count of `self.operation_keys`.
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
            let Some(close) = matching(&text, &mask, open) else {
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
            if in_test_module(&text, &mask, at) {
                continue;
            }
            let slice = &text[at..=close];
            if slice.contains("use super::*") {
                continue;
            }
            let mut body_key = None;
            let mut core = None;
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
                        Ok(body) => {
                            core = Some(body.lower());
                            match body.operation() {
                                Ok(op) => {
                                    body_key = Some(body.key());
                                    Class::Operation(op)
                                }
                                Err(reason) => Class::NonOperation(reason),
                            }
                        }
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
                core = Some(body.lower());
                class = Class::Operation(op);
            }
            // Upgrade opaque `Atom::Lit` or unbuilt bodies to structured
            // `CoreIR::{Let, Loop, Branch, Seq}` via tree-sitter when `--ast`
            // is enabled, so LGG and the e-graph see real control flow.
            if ast
                && core
                    .as_ref()
                    .is_none_or(|ir| matches!(ir.node, CoreNode::Atom(_)))
                && let Ok(structured) = crate::core_ast::lower_block_ast(slice, &name)
            {
                core = Some(structured);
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
            // The owner types every built body, not only an operation: two
            // `new` constructors of different types must not merge.
            let (owner, trait_impl) = if core.is_some() {
                rheo_reason::adapter::enclosing_owner_and_trait_at(&text, at)
            } else {
                (None, false)
            };
            let touches_private = core.is_some() && touches_private_state(slice);
            let cascade = if slice.contains("if ") && slice.contains("else") {
                crate::core_ast::branch_cascade(slice, &name).ok()
            } else {
                None
            };
            let (site, guards) = match site_term(slice) {
                Some((term, guards)) => (Some(term), guards),
                None => (None, Default::default()),
            };
            let (fusion, fusion_guards) = match fusion_site(slice) {
                Some((term, guards)) => (Some(term), guards),
                None => (None, Default::default()),
            };
            out.push(BodyFact {
                file: file.clone(),
                name,
                class,
                key,
                ret,
                owner,
                trait_impl,
                touches_private,
                cascade,
                chars,
                kinds,
                core,
                site,
                guards,
                fusion,
                fusion_guards,
                source_lines: slice.lines().count(),
                effects: Effects::of(slice),
                callees: called_names(slice),
            });
        }
    }
    out
}

/// The reduction receipt the sketch scan owes: a cluster is a reusable-function
/// candidate only when the LGG restores every member **and** the shared
/// skeleton is a domain operation **and** the call sites shrink. A control
/// skeleton (`Seq`/`Branch`/`Let`) is glue: the lazy `guarded(...)` rewrite of
/// 34 such bodies measured **+92 net lines** (rule 224), so shape similarity is
/// not a reduction.
#[derive(Clone, Debug)]
pub struct ReductionReceipt {
    /// The LGG root: `fold`, `app`, `seq`, `branch`, `let`, `loop`, or `literal`.
    pub skeleton: &'static str,
    /// The skeleton's work is a collection operation (`fold`/`app`), not a
    /// statement run.
    pub domain: bool,
    /// The metavariables the LGG leaves: the reusable function's parameters.
    pub params: usize,
    /// Every member pair's specializations restore both originals.
    pub restores: bool,
    /// The typed subgroup's size: members with one declared return type.
    pub group: usize,
    /// The members' source lines, summed.
    pub source_lines: usize,
    /// The shared body's lines: the smallest member (the reusable body).
    pub shared_lines: usize,
    /// One line per call site: the target shape, re-checked on the real rewrite.
    pub call_lines: usize,
    /// `source_lines - (shared_lines + call_lines)`: the projected saving. It
    /// is a lower bound: a call site that rustfmt expands can shrink it, even
    /// past zero. The `filter,map` pair projected `saved=0` and the landed
    /// rewrite measured **+5** lines (rule 225); a projection is never a
    /// landing.
    pub saved_lines: isize,
    /// `((group - 1) - params) * 10_000 / group`: the distinctions the
    /// abstraction removes (the duplicate bodies) minus the parameters the
    /// LGG adds. A negative value is a net-negative abstraction; it introduces
    /// at least as many distinctions as it removes (rule 239).
    pub delta_r_dist_bps: i64,
    /// A member sorts a borrowed input: the ordering is the caller's data, so
    /// a shared helper that returns only the first element changes what the
    /// caller observes (the `site-pair` refusal).
    pub borrowed_order: bool,
    /// The members do not share one observable-effect set: hoisting them would
    /// change what a caller observes (an ordering, a mutation, a panic). A
    /// shared helper may only be introduced when every member has the same
    /// effects.
    pub effect_mismatch: bool,
    /// Callers (in the same crate) that call two or more cluster members:
    /// the members are one in-product operation, not copies in separate
    /// artifacts. Zero when the receipt was computed without the census.
    pub shared_callers: usize,
    /// `shared_callers > 0`, or the receipt was computed without a census.
    pub caller_overlap: bool,
    /// `restores && domain && saved_lines > 0 && delta_r_dist_bps >= 0 &&
    /// !effect_mismatch && !borrowed_order && caller_overlap`. A zero or
    /// negative line projection is refused, and so is a net-negative
    /// distinction abstraction, an effect change, or a copy with no shared
    /// caller.
    pub candidate: bool,
}

/// A near-duplicate cluster: bodies that share one effect-kind sketch and
/// differ only in the parameters the LGG can abstract.
#[derive(Clone, Debug)]
pub struct SketchCluster {
    pub sketch: String,
    /// A single-effect operation cluster, not a multi-clause glue skeleton.
    pub operation: bool,
    pub members: Vec<BodyFact>,
    /// The reduction receipt; `None` when fewer than two members built a core.
    pub receipt: Option<ReductionReceipt>,
}

/// One exact-duplicate group: bodies with the same lowered key, declared
/// return, and enclosing owner, within one artifact (crate). The artifact
/// boundary is rule 137: two apps that each carry a copy are not one
/// artifact's overcomplexity.
#[derive(Clone, Debug)]
pub struct DuplicateGroup {
    pub artifact: String,
    pub key: String,
    pub ret: String,
    pub owner: String,
    pub members: Vec<String>,
}

/// The typed exact quotient over **every** built body, not only classified
/// operations. The operation quotient (`--dups` historically) hid the
/// non-operation bodies; this is the honest per-artifact set.
pub fn duplicate_groups(facts: &[BodyFact]) -> Vec<DuplicateGroup> {
    let mut groups: BTreeMap<(String, String, String, String), Vec<String>> = BTreeMap::new();
    for fact in facts {
        let Some(core) = &fact.core else {
            continue;
        };
        groups
            .entry((
                artifact_of(&fact.file),
                core.key(),
                fact.ret.clone().unwrap_or_default(),
                fact.owner.clone().unwrap_or_default(),
            ))
            .or_default()
            .push(format!("{}:{}", fact.file.display(), fact.name));
    }
    let mut out: Vec<DuplicateGroup> = groups
        .into_iter()
        .filter(|(_, members)| members.len() > 1)
        .map(|((artifact, key, ret, owner), mut members)| {
            members.sort();
            DuplicateGroup {
                artifact,
                key,
                ret,
                owner,
                members,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.members
            .len()
            .cmp(&a.members.len())
            .then(a.artifact.cmp(&b.artifact))
    });
    out
}

/// A cross-crate duplicate free function: the exact same lowered body and
/// return type appearing across two or more crates, excluding trait impls,
/// private-state bodies, and owner methods.
#[derive(Clone, Debug)]
pub struct WorkspaceDuplicateGroup {
    pub key: String,
    pub ret: String,
    pub artifacts: Vec<String>,
    pub members: Vec<String>,
}

/// Pure free-function duplicates across distinct crates in the workspace.
pub fn workspace_duplicate_groups(facts: &[BodyFact]) -> Vec<WorkspaceDuplicateGroup> {
    let mut groups: BTreeMap<(String, String), Vec<&BodyFact>> = BTreeMap::new();
    for fact in facts {
        let Some(core) = &fact.core else {
            continue;
        };
        if fact.trait_impl
            || fact.touches_private
            || fact.owner.as_deref().is_some_and(|o| !o.is_empty())
        {
            continue;
        }
        groups
            .entry((core.key(), fact.ret.clone().unwrap_or_default()))
            .or_default()
            .push(fact);
    }
    let mut out: Vec<WorkspaceDuplicateGroup> = groups
        .into_iter()
        .filter_map(|((key, ret), members)| {
            let mut artifacts: Vec<String> =
                members.iter().map(|fact| artifact_of(&fact.file)).collect();
            artifacts.sort();
            artifacts.dedup();
            if artifacts.len() < 2 {
                return None;
            }
            let mut names: Vec<String> = members
                .iter()
                .map(|fact| format!("{}:{}", fact.file.display(), fact.name))
                .collect();
            names.sort();
            Some(WorkspaceDuplicateGroup {
                key,
                ret,
                artifacts,
                members: names,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.members
            .len()
            .cmp(&a.members.len())
            .then(a.artifacts.cmp(&b.artifacts))
    });
    out
}

/// A cross-owner duplicate: the same built body (same key and return) on two
/// or more **different** owners. The typed quotient keys on the owner, so it
/// reports these as separate size-1 groups; a true "one operation, many
/// names" body (three identical pure helpers on three types) is invisible
/// there. A trait impl and a body that touches private state are required
/// per-type scaffolding, not a hoist, so they are skipped.
#[derive(Clone, Debug)]
pub struct CrossOwnerGroup {
    pub artifact: String,
    pub key: String,
    pub ret: String,
    pub owners: Vec<String>,
    pub members: Vec<String>,
}

/// The same built body on two or more different owners, within one artifact.
pub fn cross_owner_groups(facts: &[BodyFact]) -> Vec<CrossOwnerGroup> {
    let mut groups: BTreeMap<(String, String, String), Vec<&BodyFact>> = BTreeMap::new();
    for fact in facts {
        let Some(core) = &fact.core else {
            continue;
        };
        if fact.trait_impl || fact.touches_private {
            continue;
        }
        groups
            .entry((
                artifact_of(&fact.file),
                core.key(),
                fact.ret.clone().unwrap_or_default(),
            ))
            .or_default()
            .push(fact);
    }
    let mut out: Vec<CrossOwnerGroup> = groups
        .into_iter()
        .filter_map(|((artifact, key, ret), members)| {
            let mut owners: Vec<String> = members
                .iter()
                .filter_map(|fact| fact.owner.clone())
                .filter(|owner| !owner.is_empty())
                .collect();
            owners.sort();
            owners.dedup();
            // Two bodies of the *same* owner are the typed quotient's job.
            (owners.len() >= 2).then(|| {
                let mut names: Vec<String> = members
                    .iter()
                    .map(|fact| format!("{}:{}", fact.file.display(), fact.name))
                    .collect();
                names.sort();
                CrossOwnerGroup {
                    artifact,
                    key,
                    ret,
                    owners,
                    members: names,
                }
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.members
            .len()
            .cmp(&a.members.len())
            .then(a.artifact.cmp(&b.artifact))
    });
    out
}

/// A body that reads as a finite boolean cascade whose optimized decision
/// needs fewer checks than the source order. The site is a projection; the
/// emitted `CoreIR` still needs a Rust writer and a covering test.
#[derive(Clone, Debug)]
pub struct CascadeSite {
    pub file: PathBuf,
    pub name: String,
    pub conditions: usize,
    pub checks_before: usize,
    pub checks_after: usize,
}

/// Every accepted body whose cascade the S4.2 table driver shrinks, ranked by
/// the checks it saves. A non-cascade or a cascade with no saving is absent.
pub fn cascade_sites(facts: &[BodyFact]) -> Vec<CascadeSite> {
    let mut out = Vec::new();
    for fact in facts {
        let Some(core) = &fact.cascade else {
            continue;
        };
        let Ok(certificate) = rheo_reason::adapter::synthesize_cascade(core, Default::default())
        else {
            continue;
        };
        if certificate.saves_checks() {
            out.push(CascadeSite {
                file: fact.file.clone(),
                name: fact.name.clone(),
                conditions: certificate.conditions.len(),
                checks_before: certificate.original_checks,
                checks_after: certificate.optimized_checks,
            });
        }
    }
    out.sort_by_key(|c| std::cmp::Reverse(c.checks_before as i64 - c.checks_after as i64));
    out
}

/// The crate (or app) a body lives in: the directory before `src`, else the
/// component after `crates`, else the file's parent.
fn artifact_of(path: &Path) -> String {
    let parts: Vec<String> = path
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    if let Some(index) = parts.iter().rposition(|part| part == "src")
        && index > 0
    {
        return parts[index - 1].clone();
    }
    if let Some(index) = parts.iter().rposition(|part| part == "crates")
        && let Some(next) = parts.get(index + 1)
    {
        return next.clone();
    }
    parts
        .get(parts.len().saturating_sub(2))
        .cloned()
        .unwrap_or_default()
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
        .map(|(sketch, members)| {
            let receipt = reduction_receipt_with(facts, &members, &sketch);
            SketchCluster {
                operation: sketch.split(',').count() == 1,
                sketch,
                members,
                receipt,
            }
        })
        .collect();
    // Rank the actionable receipts above the raw member count: a large control
    // cluster is not a larger reduction.
    out.sort_by(|a, b| {
        let key = |c: &SketchCluster| {
            let candidate = c.receipt.as_ref().is_some_and(|r| r.candidate);
            let saved = c.receipt.as_ref().map_or(0, |r| r.saved_lines);
            (candidate, saved, c.members.len())
        };
        key(b).cmp(&key(a))
    });
    out
}

/// The projected line delta of unifying a cluster into one reusable function.
/// The shared body is the smallest member; each call keeps its two-line
/// wrapper and a one-line call. The projection is optimistic by design: a
/// rewrite that does not shrink the call sites is refused on the real source,
/// not blessed by this estimate.
/// The e-class representative of a term under congruence closure only. The
/// axioms need the site's obligations; without them this is the sound
/// canonicalizer, and a non-App node keeps its own term (node-preserving
/// extraction).
fn egraph_canonical(term: &CoreIR, guards: Guards) -> CoreIR {
    let mut graph = EGraph::new();
    let root = graph.add(term);
    graph.saturate(guards, 8);
    graph.extract(root).unwrap_or_else(|| term.clone())
}

/// One typed group member: the term (site projection or body core), its
/// source lines, and the site obligations it proves.
type ReceiptEntry<'a> = (&'a CoreIR, usize, Guards);

fn and_guards(a: Guards, b: Guards) -> Guards {
    Guards {
        stable_sort: a.stable_sort && b.stable_sort,
        pure_key: a.pure_key && b.pure_key,
        order_unobserved: a.order_unobserved && b.order_unobserved,
        pure_source: a.pure_source && b.pure_source,
    }
}

pub fn reduction_receipt(members: &[BodyFact], sketch: &str) -> Option<ReductionReceipt> {
    reduction_receipt_with(&[], members, sketch)
}

/// The receipt with the whole census at hand: a cluster is an in-product
/// candidate only when a caller reaches two or more of its members. A copy of
/// one body in another artifact has no shared caller and is refused there
/// (rule 137), without a hand-written artifact list.
pub fn reduction_receipt_with(
    all: &[BodyFact],
    members: &[BodyFact],
    sketch: &str,
) -> Option<ReductionReceipt> {
    // The quotient is typed (rule 137): two bodies with different declared
    // returns are not one reusable function, whatever their shared shape.
    let mut groups: BTreeMap<(String, String), Vec<ReceiptEntry>> = BTreeMap::new();
    for fact in members {
        let Some(term) = fact.site.as_ref().or(fact.core.as_ref()) else {
            continue;
        };
        groups
            .entry((
                fact.ret.clone().unwrap_or_default(),
                fact.owner.clone().unwrap_or_default(),
            ))
            .or_default()
            .push((term, fact.source_lines, fact.guards));
    }
    let entries = groups
        .into_values()
        .filter(|group| group.len() >= 2)
        .max_by_key(|group| group.len())?;
    let mut params = 0usize;
    let mut skeleton = None;
    let mut restores = true;
    for (index, (left, _, left_guards)) in entries.iter().enumerate() {
        for (right, _, right_guards) in entries.iter().skip(index + 1) {
            let guards = and_guards(*left_guards, *right_guards);
            let canonical = |term: &CoreIR| egraph_canonical(term, guards);
            let Some(generalization) = generalize_with(left, right, &canonical) else {
                restores = false;
                continue;
            };
            params = params.max(generalization.left.0.len());
            skeleton.get_or_insert_with(|| skeleton_kind(&generalization.term));
            if apply_lgg(&generalization.term, &generalization.left) != canonical(left)
                || apply_lgg(&generalization.term, &generalization.right) != canonical(right)
            {
                restores = false;
            }
        }
    }
    let skeleton = skeleton?;
    // A bare std combinator is the reusable function already: `map`, `filter`,
    // and `first` do not need a wrapper (rule 131). A composition (`filter` +
    // `map`) or a reduction (`reduce`) does. A control skeleton (`Seq`/`Let`/
    // `Branch`) is glue, not a domain operation (rule 224).
    let std_combinator = matches!(sketch, "map" | "filter" | "first" | "empty_default");
    let source_lines: usize = entries.iter().map(|(_, lines, _)| *lines).sum();
    let shared_lines = entries
        .iter()
        .map(|(_, lines, _)| *lines)
        .min()
        .unwrap_or(0);
    // A caller keeps its signature and closing brace (+2) and pays one call.
    let call_lines = entries.len() * 3;
    let saved_lines = source_lines as isize - (shared_lines as isize + call_lines as isize);
    // Shallow `Seq` clusters (`bind,return`, `retif,return`) are glue (rule 224),
    // and high-parameter matches (`params > 2`) are coincidental shapes; a deep
    // multi-clause procedure (≥6 sketch clauses, ≥30 saved lines, ≤2 LGG
    // parameters, restoring LGG, non-negative ΔR_dist) is a real structural hoist.
    let deep_seq =
        skeleton == "seq" && sketch.split(',').count() >= 6 && saved_lines >= 30 && params <= 2;
    let domain = (matches!(skeleton, "fold" | "app") && !std_combinator) || deep_seq;
    let group = entries.len();
    let first_effects = members
        .iter()
        .find(|fact| fact.core.is_some())
        .map(|fact| fact.effects);
    let borrowed_order = members
        .iter()
        .filter(|fact| fact.core.is_some())
        .any(|fact| fact.effects.orders && fact.effects.mutates_input);
    let effect_mismatch = first_effects.is_some_and(|effects| {
        members
            .iter()
            .filter(|fact| fact.core.is_some())
            .any(|fact| fact.effects != effects)
    });
    let delta_r_dist_bps = if group == 0 {
        0
    } else {
        ((group as i64 - 1) - params as i64) * 10_000 / group as i64
    };
    let root = members.first().map(|fact| crate_root(&fact.file));
    let shared_callers = if all.is_empty() {
        0
    } else {
        all.iter()
            .filter(|caller| Some(crate_root(&caller.file)) == root)
            .filter(|caller| {
                members
                    .iter()
                    .filter(|member| {
                        caller.name != member.name && caller.callees.contains(&member.name)
                    })
                    .count()
                    >= 2
            })
            .count()
    };
    // Two members with one name in different crates are copies of one body,
    // not one artifact's repeated operation: a caller reaches the name, not
    // the body, so the name cannot prove co-reachability (rule 137).
    let mut roots_by_name: BTreeMap<&str, std::path::PathBuf> = BTreeMap::new();
    let mut copies = false;
    for member in members {
        let root = crate_root(&member.file);
        match roots_by_name.get(member.name.as_str()) {
            Some(seen) if *seen != root => copies = true,
            Some(_) => {}
            None => {
                roots_by_name.insert(member.name.as_str(), root);
            }
        }
    }
    // The in-product gate needs caller evidence: a cluster with no caller in
    // the census is a structural candidate (the synthetic fixtures), while a
    // real cluster must have one caller that reaches two or more members. An
    // empty census (`reduction_receipt`) is the same no-evidence case.
    let any_caller = all.iter().any(|caller| {
        members.iter().any(|member| {
            caller.name != member.name && caller.callees.contains(&member.name)
        })
    });
    let caller_overlap = !any_caller || (shared_callers > 0 && !copies);
    Some(ReductionReceipt {
        skeleton,
        domain,
        params,
        restores,
        group,
        source_lines,
        shared_lines,
        call_lines,
        saved_lines,
        delta_r_dist_bps,
        borrowed_order,
        effect_mismatch,
        shared_callers,
        caller_overlap,
        candidate: restores
            && domain
            && saved_lines > 0
            && delta_r_dist_bps >= 0
            && !effect_mismatch
            && !borrowed_order
            && caller_overlap,
    })
}

/// One repeated-subterm group: the Non-Cartesian fold's unit is a repeated
/// operation wherever it sits, not the whole body containing it. A group
/// is a candidate under the same gates as a reduction receipt (restores,
/// domain skeleton, at most two parameters, non-negative distinction
/// delta); `hot` marks subterms under a loop/fold, which qualify at a
/// lower size floor because they execute per element.
#[derive(Clone, Debug)]
pub struct SubtermGroup {
    /// The generalized subterm's root skeleton (`fold`/`app`/control…).
    pub skeleton: &'static str,
    /// The shared shape signature (truncated for display).
    pub signature: String,
    /// Distinct bodies containing the subterm.
    pub bodies: usize,
    /// `file:name` of each containing body, sorted.
    pub occurrences: Vec<String>,
    /// The most metavariables any sampled pair needed.
    pub params: usize,
    /// Every sampled pair's specializations restore the canonical forms.
    pub restores: bool,
    /// The shared skeleton is a domain operation, not glue.
    pub domain: bool,
    /// At least one occurrence sits under a loop/fold.
    pub hot: bool,
    /// At least one occurrence is the whole body.
    pub whole: bool,
    /// Artifacts the occurrences span (workspace-wide grouping).
    pub artifacts: Vec<String>,
    /// `((bodies - 1) - params) * 10_000 / bodies`.
    pub delta_r_dist_bps: i64,
    pub candidate: bool,
}

fn subterm_size(term: &CoreIR) -> usize {
    1 + match &term.node {
        CoreNode::Atom(_) => 0,
        CoreNode::App { args, .. } => args.iter().map(subterm_size).sum(),
        CoreNode::Let { value, body, .. } => subterm_size(value) + subterm_size(body),
        CoreNode::Branch { guard, then, other } => {
            subterm_size(guard) + subterm_size(then) + subterm_size(other)
        }
        CoreNode::Fold(fold) => {
            fold.init.as_deref().map_or(0, subterm_size)
                + subterm_size(&fold.source)
                + fold.params.iter().map(subterm_size).sum::<usize>()
                + fold.guard.as_deref().map_or(0, subterm_size)
        }
        CoreNode::Loop(loop_) => {
            subterm_size(&loop_.header)
                + subterm_size(&loop_.body)
                + loop_.completion.as_deref().map_or(0, subterm_size)
        }
        CoreNode::Seq(terms) => terms.iter().map(subterm_size).sum(),
        CoreNode::Law(law) => {
            law.guard.as_deref().map_or(0, subterm_size) + subterm_size(&law.body)
        }
    }
}

/// The shape signature: structure and operation names kept, atom payloads
/// (literals, names, places) abstracted to their kind.
fn subterm_signature(term: &CoreIR) -> String {
    let sig = subterm_signature;
    match &term.node {
        CoreNode::Atom(atom) => match atom {
            rheo_reason::adapter::Atom::Lit(_) => "lit".to_string(),
            rheo_reason::adapter::Atom::Var(_) => "var".to_string(),
            rheo_reason::adapter::Atom::Place(_) => "place".to_string(),
        },
        CoreNode::App { op, args } => format!(
            "app:{op}({})",
            args.iter().map(sig).collect::<Vec<_>>().join(",")
        ),
        CoreNode::Let { value, body, .. } => format!("let({},{})", sig(value), sig(body)),
        CoreNode::Branch { guard, then, other } => {
            format!("branch({},{},{})", sig(guard), sig(then), sig(other))
        }
        CoreNode::Fold(fold) => format!(
            "fold:{}({}{}{}{})",
            fold.step,
            fold.init.as_deref().map_or(String::new(), sig),
            sig(&fold.source),
            fold.params.iter().map(sig).collect::<Vec<_>>().join(","),
            fold.guard.as_deref().map_or(String::new(), sig),
        ),
        CoreNode::Loop(loop_) => format!(
            "loop({},{},{})",
            sig(&loop_.header),
            sig(&loop_.body),
            loop_.completion.as_deref().map_or(String::new(), sig),
        ),
        CoreNode::Seq(terms) => format!(
            "seq({})",
            terms.iter().map(sig).collect::<Vec<_>>().join(",")
        ),
        CoreNode::Law(law) => format!(
            "law({}{})",
            law.guard.as_deref().map_or(String::new(), sig),
            sig(&law.body)
        ),
    }
}

fn collect_subterms(term: &CoreIR, hot: bool, whole: bool, out: &mut Vec<(CoreIR, bool, bool)>) {
    let floor = if hot { 3 } else { 5 };
    if subterm_size(term) >= floor {
        out.push((term.clone(), hot, whole));
    }
    let child_hot = hot || matches!(term.node, CoreNode::Fold(_) | CoreNode::Loop(_));
    let mut walk = |child: &CoreIR| collect_subterms(child, child_hot, false, out);
    match &term.node {
        CoreNode::Atom(_) => {}
        CoreNode::App { args, .. } => args.iter().for_each(&mut walk),
        CoreNode::Let { value, body, .. } => {
            walk(value);
            walk(body);
        }
        CoreNode::Branch { guard, then, other } => {
            walk(guard);
            walk(then);
            walk(other);
        }
        CoreNode::Fold(fold) => {
            if let Some(init) = &fold.init {
                walk(init);
            }
            walk(&fold.source);
            fold.params.iter().for_each(&mut walk);
            if let Some(guard) = &fold.guard {
                walk(guard);
            }
        }
        CoreNode::Loop(loop_) => {
            walk(&loop_.header);
            walk(&loop_.body);
            if let Some(done) = &loop_.completion {
                walk(done);
            }
        }
        CoreNode::Seq(terms) => terms.iter().for_each(&mut walk),
        CoreNode::Law(law) => {
            if let Some(guard) = &law.guard {
                walk(guard);
            }
            walk(&law.body);
        }
    }
}

/// A domain operation, not a bare call: a fold, or an application with an
/// application/fold inside it. A single `app` over atoms is a standard
/// combinator call — the reusable function already exists (rule 131).
fn compound_domain(term: &CoreIR) -> bool {
    // A domain operation contains a fold (or an engine transform op)
    // somewhere. Quoted statement
    // clauses (`stmt.let(lit, code(lit))`) are the sentence reader's
    // fallback spelling of source text, not operations — a subterm made
    // only of those is prose about code, and folding it folds nothing.
    match &term.node {
        CoreNode::Fold(_) => true,
        CoreNode::App { op, args } => {
            // Engine transform ops are domain operations even over atoms;
            // quoted reader ops (`stmt.*`, `code`, `for`, `cond`) are
            // source spelling and never qualify on their own.
            const ENGINE_OPS: [&str; 12] = [
                "map",
                "filter",
                "filter_map",
                "reduce",
                "sum",
                "count",
                "product",
                "any",
                "all",
                "argmin",
                "first",
                "join",
            ];
            ENGINE_OPS.contains(&op.as_str()) || args.iter().any(compound_domain)
        }
        CoreNode::Let { value, body, .. } => compound_domain(value) || compound_domain(body),
        CoreNode::Branch { guard, then, other } => {
            compound_domain(guard) || compound_domain(then) || compound_domain(other)
        }
        CoreNode::Loop(loop_) => {
            compound_domain(&loop_.header)
                || compound_domain(&loop_.body)
                || loop_.completion.as_deref().is_some_and(compound_domain)
        }
        CoreNode::Seq(terms) => terms.iter().any(compound_domain),
        CoreNode::Law(law) => {
            compound_domain(&law.body) || law.guard.as_deref().is_some_and(compound_domain)
        }
        CoreNode::Atom(_) => false,
    }
}

/// The subterm fold scan: repeated `CoreIR` subterms across bodies,
/// grouped workspace-wide by shape signature and declared return.
/// Deterministic: occurrences sort by file/name, pairs sample the first
/// eight distinct bodies. A group is reported, never rewritten — the
/// receipt ranks; a landing measures the real delta (rule 227).
pub fn subterm_scan(facts: &[BodyFact]) -> Vec<SubtermGroup> {
    type Occurrence = (usize, CoreIR, bool, bool, Guards);
    let mut groups: BTreeMap<(String, String), Vec<Occurrence>> = BTreeMap::new();
    for (index, fact) in facts.iter().enumerate() {
        let Some(core) = &fact.core else {
            continue;
        };
        let mut mined = Vec::new();
        collect_subterms(core, false, true, &mut mined);
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for (term, hot, whole) in mined {
            let signature = subterm_signature(&term);
            if seen.insert(signature.clone()) {
                let key = (signature, fact.ret.clone().unwrap_or_default());
                groups
                    .entry(key)
                    .or_default()
                    .push((index, term, hot, whole, fact.guards));
            }
        }
    }
    let mut out: Vec<SubtermGroup> = Vec::new();
    for ((signature, _), mut occurrences) in groups {
        let mut bodies_seen: BTreeSet<usize> = BTreeSet::new();
        occurrences.retain(|(index, ..)| bodies_seen.insert(*index));
        if occurrences.len() < 2 {
            continue;
        }
        occurrences.sort_by(|a, b| {
            let fa = &facts[a.0];
            let fb = &facts[b.0];
            (fa.file.clone(), fa.name.clone()).cmp(&(fb.file.clone(), fb.name.clone()))
        });
        let bodies = occurrences.len();
        let hot = occurrences.iter().any(|(_, _, hot, _, _)| *hot);
        let whole = occurrences.iter().any(|(_, _, _, whole, _)| *whole);
        let mut artifacts: Vec<String> = occurrences
            .iter()
            .map(|(index, ..)| artifact_of(&facts[*index].file))
            .collect();
        artifacts.sort();
        artifacts.dedup();
        let sampled: Vec<&Occurrence> = occurrences.iter().take(8).collect();
        let mut params = 0usize;
        let mut restores = true;
        let mut skeleton: Option<&'static str> = None;
        for (left_pos, left) in sampled.iter().enumerate() {
            for right in sampled.iter().skip(left_pos + 1) {
                let guards = and_guards(left.4, right.4);
                let canonical = |term: &CoreIR| egraph_canonical(term, guards);
                let Some(generalization) = generalize_with(&left.1, &right.1, &canonical) else {
                    restores = false;
                    continue;
                };
                params = params.max(generalization.left.0.len());
                skeleton.get_or_insert_with(|| skeleton_kind(&generalization.term));
                if apply_lgg(&generalization.term, &generalization.left) != canonical(&left.1)
                    || apply_lgg(&generalization.term, &generalization.right) != canonical(&right.1)
                {
                    restores = false;
                }
            }
        }
        let Some(skeleton) = skeleton else {
            continue;
        };
        let domain = compound_domain(&sampled[0].1);
        let delta_r_dist_bps = ((bodies as i64 - 1) - params as i64) * 10_000 / bodies as i64;
        out.push(SubtermGroup {
            skeleton,
            signature: signature.chars().take(160).collect(),
            bodies,
            occurrences: occurrences
                .iter()
                .map(|(index, ..)| {
                    let fact = &facts[*index];
                    format!("{}:{}", fact.file.display(), fact.name)
                })
                .collect(),
            params,
            restores,
            domain,
            hot,
            whole,
            artifacts,
            delta_r_dist_bps,
            candidate: restores && domain && params <= 2 && delta_r_dist_bps >= 0,
        });
    }
    out.sort_by_key(|g| {
        (
            std::cmp::Reverse(g.candidate),
            std::cmp::Reverse(g.hot),
            std::cmp::Reverse(g.bodies),
        )
    });
    out
}

fn skeleton_kind(term: &CoreIR) -> &'static str {
    match &term.node {
        CoreNode::Fold(_) => "fold",
        CoreNode::App { .. } => "app",
        CoreNode::Seq(_) => "seq",
        CoreNode::Let { .. } => "let",
        CoreNode::Branch { .. } => "branch",
        CoreNode::Loop(_) => "loop",
        CoreNode::Law(_) => "law",
        CoreNode::Atom(_) => "literal",
    }
}

pub fn summarize(facts: &[BodyFact]) -> Summary {
    let mut out = Summary::default();
    for fact in facts {
        if fact.fusion.is_some() {
            out.fusions += 1;
        }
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
                .is_some_and(skipped_dir);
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

/// Whether the body reads or constructs private state (`self.field`,
/// `Self { ... }`, `Self(...)`). A free function cannot reach another type's
/// private field, so such a body is per-type scaffolding, not a hoistable
/// operation. A method call (`self.method()`, `self.method::<T>()`) is not a
/// field: its result can be a parameter. This is Rust syntax, so it lives in
/// the adapter (rule 13).
fn touches_private_state(source: &str) -> bool {
    let bytes = source.as_bytes();
    let mut from = 0usize;
    while let Some(found) = source[from..].find("self.") {
        let start = from + found + "self.".len();
        let mut end = start;
        while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
            end += 1;
        }
        if end > start {
            let next = bytes.get(end).copied().unwrap_or(b' ');
            // `(` is a call, `:` a turbofish, `!` a macro: none is a field.
            if !matches!(next, b'(' | b':' | b'!') {
                return true;
            }
        }
        from = start;
    }
    source.contains("Self {") || source.contains("Self{") || source.contains("Self(")
}

/// A body inside a `#[cfg(test)]` module is test scaffolding, not user code.
/// The census previously counted `mod tests` helpers (three byte-identical
/// `activate_all` bodies in `rheo-dzog-render`), inflating the denominator and
/// inventing a cluster.
fn in_test_module(text: &str, mask: &[bool], at: usize) -> bool {
    let mut from = 0usize;
    while from < at {
        let Some(found) = text[from..at].find("#[cfg(test)]") else {
            break;
        };
        let after = from + found + "#[cfg(test)]".len();
        let Some(relative) = text[after..at].find("mod ") else {
            break;
        };
        let module = after + relative;
        let Some(brace) = text[module..].find('{') else {
            break;
        };
        let open = module + brace;
        let Some(close) = matching(text, mask, open) else {
            break;
        };
        if open < at && at < close {
            return true;
        }
        from = close + 1;
    }
    false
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

/// The closing brace of the item opened at `open`, read through the file's
/// code mask. The mask is the caller's: one per file, never per function — a
/// per-function mask made the crawl O(functions x file bytes) and measured
/// 13.2% of a `report ./crates` profile in `code_mask_inner` alone.
fn matching(text: &str, mask: &[bool], open: usize) -> Option<usize> {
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

    /// The value contract `distinct_keys` (the typed quotient's size) is
    /// covered by a test that names it, so breaking the count fails here.
    #[test]
    fn distinct_keys_counts_the_typed_quotient_keys() {
        let mut summary = Summary::default();
        assert_eq!(summary.distinct_keys(), 0);
        summary
            .operation_keys
            .insert(("a".into(), "b".into(), "c".into()), 10);
        assert_eq!(summary.distinct_keys(), 1);
        summary
            .operation_keys
            .insert(("a".into(), "b".into(), "d".into()), 5);
        assert_eq!(summary.distinct_keys(), 2);
        // The same typed key inserted again is one distinction, not two.
        summary
            .operation_keys
            .insert(("a".into(), "b".into(), "c".into()), 10);
        assert_eq!(summary.distinct_keys(), 2);
    }

    #[test]
    fn a_named_non_operation_is_not_counted_as_an_operation() {
        let spec = project_prose("census", "returns `x`.").expect("quote");
        let body = body_from_spec(&spec).expect("body");
        assert_eq!(body.operation(), Err("quote"));
    }

    #[test]
    fn a_test_module_helper_is_not_a_body() {
        let text = "#[cfg(test)]\nmod tests {\n    fn helper() {}\n}\nfn real() {}\n";
        let mask = code_mask(text);
        assert!(in_test_module(text, &mask, text.find("helper").unwrap()));
        assert!(!in_test_module(text, &mask, text.find("real").unwrap()));
    }

    #[test]
    fn a_private_field_is_not_a_method_call() {
        // Per-type accessors read or construct private state: not hoistable.
        assert!(touches_private_state(
            "pub fn as_inner(&self) -> &T {\n    &self.inner\n}\n"
        ));
        assert!(touches_private_state(
            "pub fn into_inner(self) -> T {\n    self.inner\n}\n"
        ));
        assert!(touches_private_state(
            "pub fn new(inner: T) -> Self {\n    Self { inner }\n}\n"
        ));
        // A method call is free-standing: its results can be parameters.
        let geometric = "pub fn geometric_norm(&self) -> T {\n    let weight = self.weight_norm();\n    if weight < T::epsilon() {\n        T::zero()\n    } else {\n        self.bulk_norm() / weight\n    }\n}\n";
        assert!(!touches_private_state(geometric));
        // A turbofish call is a call, not a field.
        assert!(!touches_private_state(
            "pub fn f(&self) {\n    self.read::<u8>()\n}\n"
        ));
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
