//! One census fact for every adapter.
//!
//! The classification is the engine's `Body::operation()`; the fact, the
//! summary, and the duplicate quotients are language-neutral. The Rust reader,
//! the TS/Go lenses, and the host build the same type.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rheo_reason::adapter::{Body, CoreIR, FusionGuards, Guards};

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

/// The language-neutral fact for one body the adapter lowered. A language
/// adapter supplies only `(file, name, Body)`; the class and key are the
/// engine's.
impl BodyFact {
    pub fn from_body(file: PathBuf, name: String, body: &Body) -> Self {
        let (class, key) = match body.operation() {
            Ok(operation) => (Class::Operation(operation), Some(body.key())),
            Err(reason) => (Class::NonOperation(reason), None),
        };
        Self {
            file,
            name,
            class,
            key,
            ret: None,
            owner: None,
            trait_impl: false,
            touches_private: false,
            cascade: None,
            chars: 0,
            kinds: Vec::new(),
            core: Some(body.lower()),
            site: None,
            guards: Default::default(),
            fusion: None,
            fusion_guards: Default::default(),
            source_lines: 0,
            callees: Vec::new(),
            effects: Default::default(),
        }
    }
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

/// The crate root of a source path: the ancestor above its first `src`.
pub fn crate_root(path: &std::path::Path) -> std::path::PathBuf {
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

/// The crate (or app) a body lives in: the directory before `src`, else the
/// component after `crates`, else the file's parent.
pub fn artifact_of(path: &Path) -> String {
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

