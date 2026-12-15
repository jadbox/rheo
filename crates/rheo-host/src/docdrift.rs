//! Doc-drift factoring: function descriptor comments (`///`) and file-top
//! scripter comments (`//!`) are claims in the one complex. Each doc sentence
//! projects through the clause law to `Law`s; the body's explained sentence
//! projects to the same laws. Every doc law the body states is a proof; a doc
//! law whose guard the body states with a different value is a two-citation
//! finding; anything else is a named refusal. This module only names the
//! drift — which side to repair (comment or code) is decided at the preview
//! gate with an oracle, never here.

use rheo_reason::adapter::spec_sentences;
use rheo_reason::core_ir::{
    ClaimComparison, ClaimUnknown, CoreIR, Node, compare_laws, laws_from_spec,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// A doc/body pair the laws agree on, both sides cited.
#[derive(Clone, Debug)]
pub struct DriftProof {
    pub name: String,
    pub doc: String,
    pub body: String,
    pub laws: usize,
}

/// A doc law and a body law sharing a guard but not a value.
#[derive(Clone, Debug)]
pub struct DriftFinding {
    pub name: String,
    pub doc: String,
    pub body: String,
    pub derivation: String,
}

/// A checked doc that yields no verdict, with its cause.
#[derive(Clone, Debug)]
pub struct DriftRefusal {
    pub doc: String,
    pub body: String,
    pub reason: String,
}

/// One skipped doc's assessed disposition: why it abstained and its one
/// next step. Every skipped doc carries one (100% assessed), so the
/// skipped denominator is a ledger, not a bucket. `flow` is the
/// operation-in-context (P8.3): cited caller/test flow from
/// `removal_impact`, context for judgment — never a verdict by itself.
#[derive(Clone, Debug)]
pub struct SkippedDoc {
    pub cite: String,
    pub cause: &'static str,
    pub role: &'static str,
    pub flow: String,
    pub next: &'static str,
}

#[derive(Clone, Debug, Default)]
pub struct DriftReport {
    pub proofs: Vec<DriftProof>,
    pub findings: Vec<DriftFinding>,
    pub refusals: Vec<DriftRefusal>,
    /// Docs whose sentences state no checkable law: out of scope, counted
    /// so the denominator is published with the verdicts.
    pub skipped: usize,
    /// Why each skipped doc abstained, by named cause. Sums to `skipped`.
    pub skipped_causes: BTreeMap<&'static str, usize>,
    /// Per-doc dispositions behind `skipped_causes`: one row per skipped
    /// doc, with its citation and next step.
    pub skipped_docs: Vec<SkippedDoc>,
}

impl DriftReport {
    /// One file's report is independent of every other file's; the whole is
    /// their concatenation. Order is the caller's (path order), so a
    /// parallel scan prints exactly the serial one.
    pub fn merge(&mut self, mut other: DriftReport) {
        self.proofs.append(&mut other.proofs);
        self.findings.append(&mut other.findings);
        self.refusals.append(&mut other.refusals);
        self.skipped += other.skipped;
        for (cause, count) in other.skipped_causes {
            *self.skipped_causes.entry(cause).or_default() += count;
        }
        self.skipped_docs.append(&mut other.skipped_docs);
    }
}

/// The one next step a skipped cause names. A cause with no lawful
/// conversion says so; it never invents work.
fn next_step(cause: &str) -> &'static str {
    match cause {
        "extract_fragment_main" => {
            "explication candidate; strict body-oracle alignment measured 0/28"
        }
        "extract_scoped_no_law" => {
            "cross-document/body join candidate; otherwise correct other-subject abstention"
        }
        "blob_only" => "clause decomposition candidate (governing-clause trim)",
        "incomparable_shapes" => "shape alignment candidate (guarded vs unguarded)",
        "pred_no_body_predicate" => "locate the body's returned predicate",
        "pred_incomparable" => "predicate-shape alignment candidate",
        "no_doc_laws" => "state the law in decomposed guard/value form",
        "no_cue_no_projection" => "state a finite clause with subject and verb",
        "projector_scoped_no_law" => {
            "correct abstention unless the subject matches the judged body after normalization"
        }
        "no_sentences" => "state a checkable sentence",
        _ => "assess shape; no lawful conversion named",
    }
}

/// A typed clarification prompt for one candidate disposition. The
/// answer, when given, is retained only as user-attested provenance —
/// an oracle statement about the doc's intent, never an observed fact
/// and never re-projected as a claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClarificationPrompt {
    pub cite: String,
    pub cause: &'static str,
    /// `"lookup"` | `"probe"` | `"question"` (the engine's `Action` kinds)
    pub kind: &'static str,
    pub prompt: String,
}

/// An answer to one clarification prompt, retained as provenance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClarificationAnswer {
    pub cite: String,
    pub cause: &'static str,
    pub kind: &'static str,
    pub text: String,
    pub provenance: &'static str,
}

/// One operation in context (P8.3): the canonical node every doc and
/// attestation about one fn collapses into — identity is `(file, fn)`,
/// never a row count. Edges are cited spans: callers (who calls it —
/// the operations it enables), callees in its own body (what it depends
/// on), guards and refusals in its own body (what it protects/refuses),
/// and covering tests (what verifies it). Edges are context under
/// judgment, never verdicts by themselves; a verdict still needs
/// agreement plus resolution plus live mutants. A file-top module node
/// (empty name) carries no edges by construction: it states purpose,
/// not an operation, so complete-context denominators split it out.
/// The doc/body contract this node's own pair states, when the checker
/// engaged it. This is the join between the operation graph's context edges
/// and the contract checker's two-span proof: the same node carries who calls
/// it, what it guards and refuses, what tests it, and what its doc promises.
/// A verdict is `proved`, `violated`, or `refused` (the doc states no
/// checkable contract); a refusal is a named gap, never a proof.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationContract {
    pub verdict: &'static str,
    pub doc: String,
    pub body: String,
    pub law: String,
}

#[derive(Clone, Debug, Default)]
pub struct OperationNode {
    pub id: String,
    pub file: String,
    pub name: String,
    /// The declaration is externally `pub`. The locator reads public functions,
    /// so a graph node is API; the optimizer's file scan sees private helpers,
    /// where the differential reference lives.
    pub public: bool,
    pub doc_cites: Vec<String>,
    pub causes: BTreeMap<&'static str, usize>,
    pub callers: Vec<ImpactCitation>,
    /// Callees cited in this body (word-boundary name calls; same-file
    /// definitions resolve first, a name defined exactly once elsewhere
    /// in the crate resolves with its target cited in the detail, and a
    /// name defined twice or more never resolves — `multi_target` in
    /// the engine's law. Self-recursion excluded: a self-effect is its
    /// own motif, not a dependency.)
    pub callees: Vec<ImpactCitation>,
    pub guards: Vec<ImpactCitation>,
    pub refusals: Vec<ImpactCitation>,
    pub tests: Vec<ImpactCitation>,
    /// Retained attestation rows attached to this operation.
    pub attestations: usize,
    /// The doc/body contract joined onto this node, if the checker engaged
    /// the pair. `None` is an operation with no checkable doc, not a failure.
    pub contract: Option<OperationContract>,
    /// True when this node's callers and tests came from the language
    /// server's reference index (exact). False is the lexical scan: the two
    /// sources are labelled, never merged in one count.
    pub edges_exact: bool,
    /// The declared return type, whitespace-collapsed (`bool`, `Result<(), E>`).
    /// The membrane's shape: what distinction the environment may observe.
    pub return_kind: Option<String>,
    /// The configuration the host does not build (`cfg(target_arch = …)`),
    /// read from the module path. `None` is a function the host compiles.
    pub configuration: Option<String>,
    /// In-configuration callers: a call in the operation's own file, cited
    /// at its line. They are not exact edges and never merge with them.
    pub configured_callers: Vec<ImpactCitation>,
}

impl OperationNode {
    /// Complete context: every edge kind cited at least once.
    pub fn complete(&self) -> bool {
        !self.callers.is_empty()
            && !self.guards.is_empty()
            && !self.refusals.is_empty()
            && !self.tests.is_empty()
    }

    /// The relational motif this node instantiates (`c1g0r1t1`):
    /// presence of callers/guards/refusals/tests. Motifs are counted
    /// holistically; a repeated motif earns a law only behind its own
    /// labelled precision + mutant gate, never by repetition alone.
    pub fn motif(&self) -> String {
        format!(
            "c{}g{}r{}t{}",
            self.callers.is_empty() as usize ^ 1,
            self.guards.is_empty() as usize ^ 1,
            self.refusals.is_empty() as usize ^ 1,
            self.tests.is_empty() as usize ^ 1,
        )
    }
}

/// The operation-in-context graph over the candidate queue: one node per
/// canonical operation, duplicate attestations collapsed onto it.
#[derive(Clone, Debug, Default)]
pub struct OperationGraph {
    pub operations: Vec<OperationNode>,
}

impl OperationGraph {
    pub fn with_callers(&self) -> usize {
        self.operations
            .iter()
            .filter(|op| !op.callers.is_empty())
            .count()
    }
    pub fn with_guards(&self) -> usize {
        self.operations
            .iter()
            .filter(|op| !op.guards.is_empty())
            .count()
    }
    pub fn with_refusals(&self) -> usize {
        self.operations
            .iter()
            .filter(|op| !op.refusals.is_empty())
            .count()
    }
    pub fn with_tests(&self) -> usize {
        self.operations
            .iter()
            .filter(|op| !op.tests.is_empty())
            .count()
    }
    pub fn with_callees(&self) -> usize {
        self.operations
            .iter()
            .filter(|op| !op.callees.is_empty())
            .count()
    }
    /// Operations that are functions (complete context is possible).
    pub fn fn_operations(&self) -> usize {
        self.operations.iter().filter(|op| !op.name.is_empty()).count()
    }
    /// File-top module nodes: purpose statements, never complete.
    pub fn module_operations(&self) -> usize {
        self.operations.iter().filter(|op| op.name.is_empty()).count()
    }
    pub fn complete_context(&self) -> usize {
        self.operations.iter().filter(|op| op.complete()).count()
    }
    /// Operations whose doc/body contract the checker engaged (proved,
    /// violated, or refused).
    pub fn with_contract(&self) -> usize {
        self.operations
            .iter()
            .filter(|op| op.contract.is_some())
            .count()
    }
    /// Operations whose doc states a contract the body satisfies.
    pub fn proved_contract(&self) -> usize {
        self.operations
            .iter()
            .filter(|op| op.contract.as_ref().is_some_and(|c| c.verdict == "proved"))
            .count()
    }
    /// Judged within a configuration the host does not build: the contract
    /// is proved and an in-configuration caller is cited in the operation's
    /// own file. Reported beside `judged_in_context`, never merged with it:
    /// a path-declared architecture is not a language-server edge.
    pub fn configured_in_context(&self) -> usize {
        self.operations
            .iter()
            .filter(|op| {
                op.configuration.is_some()
                    && op.contract.as_ref().is_some_and(|contract| {
                        contract.verdict != "refused" && contract.law != "echo"
                    })
            })
            .count()
    }

    /// Proved operations whose doc merely restates the body (`echo`): the
    /// anti-echo law excludes them from the judged count. A worded contract
    /// is what makes them judgments.
    pub fn echoes(&self, limit: usize) -> Vec<String> {
        self.operations
            .iter()
            .filter(|op| {
                op.contract
                    .as_ref()
                    .is_some_and(|contract| contract.verdict == "proved" && contract.law == "echo")
            })
            .take(limit)
            .map(|op| format!("{}::{}", op.file, op.name))
            .collect()
    }

    /// Proved operations that are not judged: `(file::name, callers,
    /// configuration, exact)`. A diagnostic, not a metric: it names the
    /// context that is missing.
    pub fn unjudged_proved(&self, limit: usize) -> Vec<(String, usize, usize, bool)> {
        self.operations
            .iter()
            .filter(|op| {
                let proved = op
                    .contract
                    .as_ref()
                    .is_some_and(|contract| contract.verdict == "proved" && contract.law != "echo");
                let judged = op.edges_exact && !op.callers.is_empty() && !op.tests.is_empty();
                proved && !judged && op.configuration.is_none()
            })
            .take(limit)
            .map(|op| {
                (
                    format!("{}::{}", op.file, op.name),
                    op.callers.len(),
                    op.tests.len(),
                    op.edges_exact,
                )
            })
            .collect()
    }

    /// The configurations the host does not build, with their operation
    /// counts: `wasm32 6, avx2 3, …`. The denominator is the graph's, not a
    /// sample.
    pub fn configurations(&self) -> std::collections::BTreeMap<String, usize> {
        let mut out: std::collections::BTreeMap<String, usize> = Default::default();
        for op in &self.operations {
            if let Some(configuration) = &op.configuration {
                *out.entry(configuration.clone()).or_default() += 1;
            }
        }
        out
    }

    /// Judged in context: the doc's contract is **decided** — proved or
    /// violated, a verdict with two spans — and the two world edges are cited
    /// **exactly** (the compiler's reference index): who calls it and what
    /// tests it. A lexical guess does not count here, so the number never
    /// mixes a proven law with a word match. A refusal is not a judgment (the
    /// doc states no checkable contract), and `complete()` stays the stricter
    /// four-edge census.
    pub fn judged_in_context(&self) -> usize {
        self.operations
            .iter()
            .filter(|op| {
                op.edges_exact
                    && op.contract.as_ref().is_some_and(|contract| {
                        // A proof that echoes the body is a tautology, not a
                        // judgment: the two sides must be independent.
                        contract.verdict != "refused" && contract.law != "echo"
                    })
                    && !op.callers.is_empty()
                    && !op.tests.is_empty()
            })
            .count()
    }

    /// Attach each engaged contract to its operation by name and file. The
    /// contract report is a whole-tree scan, so the join is a lookup, not a
    /// second check; an operation the checker never located keeps `None`.
    pub fn join_contracts(&mut self, report: &rheo_read::contracts::ContractReport) -> usize {
        // One contract row joins at most one node: a repeated name in another
        // file is a different operation, and a used row is not re-attached.
        let mut used_proofs = vec![false; report.proofs.len()];
        let mut used_findings = vec![false; report.findings.len()];
        let mut used_refusals = vec![false; report.refusals.len()];
        let mut joined = 0;
        for node in &mut self.operations {
            if node.name.is_empty() || node.file.is_empty() {
                continue;
            }
            let file = node.file.clone();
            let same = |body: &str| same_source(body, &file);
            let contract = report
                .proofs
                .iter()
                .enumerate()
                .find(|(index, proof)| {
                    !used_proofs[*index] && proof.name == node.name && same(&proof.body)
                })
                .map(|(index, proof)| {
                    used_proofs[index] = true;
                    proof
                })
                .map(|proof| OperationContract {
                    verdict: "proved",
                    doc: proof.doc.clone(),
                    body: proof.body.clone(),
                    law: proof.law.clone(),
                })
                .or_else(|| {
                    // A finding carries no name, only its two spans: it joins
                    // by its doc citation, never by file alone — a file-only
                    // join attaches one fn's finding to another fn in the
                    // same file (measured: two findings landed on
                    // `execute`/`canonical_state`, whose own docs state
                    // nothing checkable).
                    report
                        .findings
                        .iter()
                        .enumerate()
                        .find(|(index, finding)| {
                            !used_findings[*index]
                                && node
                                    .doc_cites
                                    .iter()
                                    .any(|cite| cite_key(cite) == cite_key(&finding.doc))
                        })
                        .map(|(index, finding)| {
                            used_findings[index] = true;
                            OperationContract {
                                verdict: "violated",
                                doc: finding.doc.clone(),
                                body: finding.body.clone(),
                                law: finding.law.clone(),
                            }
                        })
                })
                .or_else(|| {
                    report
                        .refusals
                        .iter()
                        .enumerate()
                        .find(|(index, refusal)| {
                            !used_refusals[*index]
                                && node
                                    .doc_cites
                                    .iter()
                                    .any(|cite| cite_key(cite) == cite_key(&refusal.doc))
                        })
                        .map(|(index, refusal)| {
                            used_refusals[index] = true;
                            OperationContract {
                                verdict: "refused",
                                doc: refusal.doc.clone(),
                                body: refusal.body.clone(),
                                law: refusal.reason.clone(),
                            }
                        })
                });
            if contract.is_some() {
                joined += 1;
            }
            node.contract = contract;
        }
        joined
    }
    /// Complete-context coverage over fn operations only — the honest
    /// denominator, since a module node can never complete.
    pub fn complete_bps_fn(&self) -> usize {
        self.complete_context()
            .saturating_mul(10_000)
            .checked_div(self.fn_operations())
            .unwrap_or(0)
    }
    /// Complete-context coverage in basis points of the operation count.
    pub fn complete_bps(&self) -> usize {
        if self.operations.is_empty() {
            0
        } else {
            self.complete_context() * 10_000 / self.operations.len()
        }
    }
    /// Retained-answer rows attached to candidate operations.
    /// Returns the sum of the attestations of `self.operations`.
    pub fn attestation_rows(&self) -> usize {
        self.operations.iter().map(|op| op.attestations).sum()
    }
    /// Distinct operations carrying at least one attestation — the
    /// collapsed identity count beside the row count.
    pub fn attested_operations(&self) -> usize {
        self.operations
            .iter()
            .filter(|op| op.attestations > 0)
            .count()
    }
    /// Motif census over fn operations only (modules excluded: their
    /// edgeless shape is by construction, not a relational pattern).
    pub fn motifs_fn(&self) -> BTreeMap<String, usize> {
        let mut motifs = BTreeMap::new();
        for op in self.operations.iter().filter(|op| !op.name.is_empty()) {
            *motifs.entry(op.motif()).or_default() += 1;
        }
        motifs
    }
    /// Motif census: relational shapes over operations, counted not promoted.
    pub fn motifs(&self) -> BTreeMap<String, usize> {
        let mut motifs = BTreeMap::new();
        for op in &self.operations {
            *motifs.entry(op.motif()).or_default() += 1;
        }
        motifs
    }
    /// The node a retained answer cites (cite formats normalized).
    pub fn node_for_cite(&self, cite: &str) -> Option<&OperationNode> {
        let key = cite_key(cite);
        self.operations
            .iter()
            .find(|op| op.doc_cites.iter().any(|doc| cite_key(doc) == key))
    }
}

/// A cite normalized across absolute and workspace-relative spellings:
/// the `crates/…` tail plus the line. One operation cited two ways is
/// one cite here, which is what makes attestation collapse lawful.
/// Flattened words for fragment containment: lowercase alphanumeric
/// words joined by single spaces. Backticks and punctuation vanish,
/// so an attested fragment of a doc matches the doc that states it.
fn flattened(text: &str) -> String {
    text.to_ascii_lowercase()
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn cite_key(cite: &str) -> String {
    let (path, line) = cite.rsplit_once(':').unwrap_or((cite, ""));
    let tail = match path.rfind("/crates/") {
        Some(at) => &path[at + 1..],
        None => path.trim_start_matches("./"),
    };
    format!("{tail}:{line}")
}

/// The canonical spelling of one source file: the same file reached as
/// `./crates/x.rs`, `crates/x.rs`, and its absolute path is one identity.
/// A canonicalized path when the file exists, else the lexical form with
/// `.`/`..` segments folded — never a symlink chase past existence.
fn canonical_file(path: &Path) -> PathBuf {
    if let Ok(canonical) = path.canonicalize() {
        return canonical;
    }
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Resolve one candidate cite to its canonical operation `(file, fn)`:
/// the located fn whose doc cite shares the cite's line tail in that
/// file. File-top cites resolve to the module (empty name, no edges).
fn cited_operation(
    root: &Path,
    cite: &str,
    texts: &mut BTreeMap<PathBuf, String>,
) -> (PathBuf, String) {
    let (file_part, line) = cite.rsplit_once(':').unwrap_or((cite, ""));
    let trimmed = file_part.trim_start_matches("./crates/");
    let candidates = [
        PathBuf::from(file_part),
        root.join(trimmed),
        root.join(file_part),
    ];
    let mut resolved = candidates
        .iter()
        .find(|path| path.is_file())
        .cloned()
        .unwrap_or_else(|| candidates[1].clone());
    resolved = canonical_file(&resolved);
    let text = texts
        .entry(resolved.clone())
        .or_insert_with(|| std::fs::read_to_string(&resolved).unwrap_or_default());
    let name = rheo_read::contracts::located_in(&resolved, text)
        .into_iter()
        .find(|located| located.doc_cite.rsplit(':').next() == Some(line))
        .map(|located| located.name)
        .unwrap_or_default();
    (resolved, name)
}

/// Every fn defined in one file, modifiers (`pub`, `async`, …)
/// stripped: the same-file callee table. A name defined twice keeps
/// both rows out — resolution dedupes by the set.
fn defined_fn_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut rest = line.trim_start();
        loop {
            let stripped = ["pub(crate) ", "pub ", "async ", "unsafe ", "const "]
                .iter()
                .find_map(|prefix| rest.strip_prefix(prefix));
            match stripped {
                Some(next) => rest = next,
                None => break,
            }
        }
        let Some(rest) = rest.strip_prefix("fn ") else {
            continue;
        };
        let name: String = rest
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
            .collect();
        let after = rest[name.len()..].chars().next();
        if !name.is_empty() && matches!(after, Some('(' | '<')) {
            out.push(name);
        }
    }
    out
}

/// Whether a line defines `name` (modifiers stripped): a definition
/// line is never a call citation for that name.
fn defines(line: &str, name: &str) -> bool {
    let mut rest = line.trim_start();
    loop {
        let stripped = ["pub(crate) ", "pub ", "async ", "unsafe ", "const "]
            .iter()
            .find_map(|prefix| rest.strip_prefix(prefix));
        match stripped {
            Some(next) => rest = next,
            None => break,
        }
    }
    rest.strip_prefix("fn ")
        .is_some_and(|after| {
            after.starts_with(name)
                && matches!(
                    after[name.len()..].chars().next(),
                    Some('(' | '<')
                )
        })
}

/// A line that states a declined outcome. The four forms a Rust body uses to
/// refuse: a `None`/`Err` return, a `match` arm that constructs `Err`, an
/// `Ok(None)` return, and the `?` operator (which propagates a refusal to the
/// caller). A comment is never a refusal — `// why?` is prose, not a decline.
fn refusal_line(trimmed: &str) -> bool {
    if trimmed.starts_with("//") {
        return false;
    }
    trimmed.starts_with("return None")
        || trimmed.starts_with("return Err")
        || trimmed.contains("return Err(")
        || trimmed.contains("=> Err(")
        || trimmed.contains("return Ok(None)")
        || trimmed.ends_with('?')
        || trimmed.contains("?;")
}

/// The identifiers immediately followed by `(` on one line, with their byte
/// offsets. A keyword or an empty name is not a call.
fn call_identifiers(line: &str) -> Vec<(&str, usize)> {
    let mut out = Vec::new();
    for (at, _) in line.match_indices('(') {
        let mut start = at;
        for (offset, ch) in line[..at].char_indices().rev() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                start = offset;
            } else {
                break;
            }
        }
        let name = &line[start..at];
        if name.is_empty() || name.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
            continue;
        }
        if matches!(
            name,
            "if" | "for" | "while" | "match" | "loop" | "return" | "fn" | "in" | "as"
        ) {
            continue;
        }
        out.push((name, start));
    }
    out
}

/// LSP `SymbolKind` preference: a callable symbol before a data symbol of the
/// same name. A field and a method may share a name (`States::complementary`),
/// and a field reference is not a caller of the method — measured: the field
/// was chosen first, so the method's exact edges were the field's reads.
/// 6 method, 9 constructor, 12 function; 7 property, 8 field, 13 variable.
fn callable_kind(kind: u32) -> u8 {
    match kind {
        6 | 9 | 12 => 0,
        8 | 7 | 13 => 2,
        _ => 1,
    }
}

/// The symbol a node's name resolves to: the most callable same-named symbol
/// in the file, then the earliest — never a field by accident.
fn choose_symbol<'a>(
    table: &'a [(String, u32, u32, u32)],
    name: &str,
) -> Option<&'a (String, u32, u32, u32)> {
    table
        .iter()
        .filter(|(symbol, _, _, _)| symbol == name)
        .min_by_key(|(symbol, line, character, kind)| {
            (callable_kind(*kind), *line, *character, symbol.as_str())
        })
}

/// Replace every node's lexical callers/tests with the language server's
/// reference index: the compiler's own model of who uses the operation.
/// Returns the number of operations with an exact caller, or `None` when no
/// server is available — the lexical scan then stands as the labelled
/// fallback, never silently mixed with exact edges.
pub fn exact_callers(graph: &mut OperationGraph, root: &Path) -> Option<usize> {
    let session = crate::session::ProjectSession::open(root).ok()?;
    let texts = crate_texts(root);
    let mut symbols: BTreeMap<PathBuf, Vec<(String, u32, u32, u32)>> = BTreeMap::new();
    let mut with_caller = 0;
    for node in &mut graph.operations {
        if node.name.is_empty() || node.file.is_empty() {
            continue;
        }
        // Exact edges are expensive (one `references` round-trip per node), so
        // they are taken only where a contract is decided: those are the only
        // nodes the judged metric counts. The rest keep the lexical edges and
        // stay labelled as such.
        if node.contract.is_none() {
            continue;
        }
        let file = PathBuf::from(&node.file);
        let table = symbols.entry(file.clone()).or_insert_with(|| {
            session
                .document_symbols(&file)
                .unwrap_or_default()
                .into_iter()
                .map(|symbol| (symbol.name, symbol.line, symbol.character, symbol.kind))
                .collect()
        });
        let Some((_, line, character, _)) = choose_symbol(table, &node.name) else {
            continue;
        };
        let Ok(references) = session.references(&file, *line, *character) else {
            continue;
        };
        let mut callers = Vec::new();
        let mut tests = Vec::new();
        for (path, at, _) in references {
            // The crate reader skips `benches/` and `examples/`, so a
            // reference there is read on demand: the citation still carries
            // the line it points at.
            let on_demand = if cached_text(&texts, &path).is_none() {
                session
                    .read(&path)
                    .ok()
                    .flatten()
                    .or_else(|| std::fs::read_to_string(&path).ok())
            } else {
                None
            };
            let body = cached_text(&texts, &path).or(on_demand.as_ref());
            let detail = body
                .and_then(|text| text.lines().nth(at as usize))
                .unwrap_or("")
                .trim()
                .chars()
                .take(120)
                .collect::<String>();
            let is_test = path.components().any(|part| part.as_os_str() == "tests")
                || body.is_some_and(|text| {
                    test_ranges(text)
                        .iter()
                        .any(|(from, to)| (at as usize) >= *from && (at as usize) <= *to)
                });
            let citation = ImpactCitation {
                kind: if is_test { "test" } else { "call" },
                cite: format!("{}:{}", path.display(), at + 1),
                detail,
            };
            if is_test {
                tests.push(citation);
            } else {
                callers.push(citation);
            }
        }
        // A configuration the host does not build (an architecture module
        // behind `cfg(target_arch = …)`) has no language-server reference:
        // the function is not compiled. Its own file is the configuration,
        // so a call in that file is an in-configuration caller, cited at its
        // line and labelled `cfg` — never merged with an exact edge.
        if callers.is_empty()
            && let Some(configuration) = configuration_of(&node.file)
            && let Some(text) = texts.get(&file)
        {
            for (at, line) in text.lines().enumerate() {
                let trimmed = line.trim_start();
                let definitionish = trimmed.starts_with("fn ")
                    || trimmed.starts_with("pub fn ")
                    || trimmed.starts_with("pub(crate) fn ")
                    || trimmed.starts_with("unsafe fn ");
                if definitionish || !line.contains(&format!("{}(", node.name)) {
                    continue;
                }
                node.configured_callers.push(ImpactCitation {
                    kind: "cfg",
                    cite: format!("{}:{}", node.file, at + 1),
                    detail: trimmed.chars().take(120).collect(),
                });
            }
            if !node.configured_callers.is_empty() {
                node.configuration = Some(configuration);
            }
        }
        if !callers.is_empty() {
            with_caller += 1;
        }
        node.callers = callers;
        node.tests = tests;
        node.edges_exact = true;
    }
    Some(with_caller)
}

/// Line ranges (0-based, inclusive) covered by a `#[cfg(test)]` item or a
/// `#[test]`/`#[tokio::test]` function. A line *after* an inline test module
/// is production code; the item's brace range decides, never the first
/// attribute line (measured: `is_state` had a production caller after an early
/// `#[cfg(test)]` block and was counted as having no caller).
fn test_ranges(text: &str) -> Vec<(usize, usize)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut ranges = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let t = lines[at].trim_start();
        let gated = t.starts_with("#[cfg(test)]")
            || t.starts_with("#[test]")
            || t.starts_with("#[tokio::test]");
        if !gated {
            at += 1;
            continue;
        }
        let mut item = at + 1;
        while item < lines.len() {
            let s = lines[item].trim_start();
            if s.is_empty() || s.starts_with("//") || s.starts_with("#[") {
                item += 1;
            } else {
                break;
            }
        }
        if item >= lines.len() {
            break;
        }
        let item_byte: usize = lines[..item].iter().map(|line| line.len() + 1).sum();
        let end = match text[item_byte..].find('{') {
            Some(open) => {
                let open = item_byte + open;
                rheo_reason::adapter::matching_brace(text, open)
                    .map(|close| text[..close].matches('\n').count())
                    .unwrap_or(item)
            }
            None => {
                let mut end = item;
                while end < lines.len() && !lines[end].contains(';') {
                    end += 1;
                }
                end.min(lines.len().saturating_sub(1))
            }
        };
        ranges.push((at, end));
        at = end + 1;
    }
    ranges
}

/// The configuration a module path declares: `arch/wasm32/…` is
/// `target_arch = "wasm32"`, `arch/x86_64/avx2/…` adds
/// `target_feature = "avx2"`. The path is the source's own declaration; a
/// file outside an `arch/` tree is compiled by the host.
fn configuration_of(file: &str) -> Option<String> {
    let mut parts = file.split(['/', '\\']);
    let mut configuration: Vec<String> = Vec::new();
    while let Some(part) = parts.next() {
        if part != "arch" {
            continue;
        }
        for segment in parts.by_ref() {
            let arch = match segment {
                "wasm32" | "x86_64" | "aarch64" | "arm" | "riscv64" => {
                    Some(format!("target_arch = \"{segment}\""))
                }
                "avx2" | "sse2" | "sse" | "neon" | "simd128" | "avx512" => {
                    Some(format!("target_feature = \"{segment}\""))
                }
                _ => None,
            };
            if let Some(arch) = arch {
                configuration.push(arch);
            }
        }
    }
    (!configuration.is_empty()).then(|| configuration.join(" + "))
}

/// The crate fn index: name → (definition count, distinct files).
/// A name defined exactly once in the crate resolves uniquely wherever
/// it is called; a name defined twice or more is `multi_target` and
/// never resolves — the engine's cross-file law, applied to edges.
fn crate_fn_index(
    root: &Path,
    texts: &mut BTreeMap<PathBuf, String>,
) -> BTreeMap<String, (usize, Vec<PathBuf>)> {
    let mut index: BTreeMap<String, (usize, Vec<PathBuf>)> = BTreeMap::new();
    for path in rheo_read::contracts::rust_files(root) {
        let text = texts
            .entry(path.clone())
            .or_insert_with(|| std::fs::read_to_string(&path).unwrap_or_default());
        for name in defined_fn_names(text) {
            let entry = index.entry(name).or_default();
            entry.0 += 1;
            if !entry.1.contains(&path) {
                entry.1.push(path.clone());
            }
        }
    }
    index
}

/// Body edges for one operation: guard lines (`if`/`else if`), refusal
/// lines (`return None`/`return Err(...)`), and callee lines (calls to
/// resolved definitions — same-file, or unique-in-crate with the
/// target cited in the detail; word-boundary, definition lines and
/// the signature excluded, self-recursion excluded) with true source
/// line numbers. The refusal definition is the census's (P8.3
/// operation-context measurement), kept so counts stay comparable.
fn body_edges(
    file: &Path,
    text: &str,
    name: &str,
    callee_table: &BTreeMap<String, String>,
) -> (Vec<ImpactCitation>, Vec<ImpactCitation>, Vec<ImpactCitation>) {
    let (mut guards, mut refusals, mut callees) = (Vec::new(), Vec::new(), Vec::new());
    if name.is_empty() {
        return (guards, refusals, callees);
    }
    let Some(slice) = rheo_reason::code_source::function_slice(text, name) else {
        return (guards, refusals, callees);
    };
    let offset = slice.as_ptr() as usize - text.as_ptr() as usize;
    let start_line = text[..offset].matches('\n').count() + 1;
    for (index, line) in slice.lines().enumerate() {
        let trimmed = line.trim();
        let cite = format!("{}:{}", file.display(), start_line + index);
        let detail = trimmed.chars().take(120).collect::<String>();
        if trimmed.starts_with("if ") || trimmed.starts_with("else if ") {
            guards.push(ImpactCitation {
                kind: "guard",
                cite: cite.clone(),
                detail: detail.clone(),
            });
        } else if refusal_line(trimmed) {
            refusals.push(ImpactCitation {
                kind: "refusal",
                cite: cite.clone(),
                detail: detail.clone(),
            });
        }
        if index > 0 {
            // One pass over the call identifiers on the line, looked up in the
            // file's table. Scanning every table entry per line is
            // O(lines x callees) and made a 912-function crate intractable.
            let mut cited: BTreeSet<&str> = BTreeSet::new();
            for (callee, at) in call_identifiers(line) {
                if cited.contains(callee) || defines(line, callee) {
                    continue;
                }
                let Some(label) = callee_table.get(callee) else {
                    continue;
                };
                let before = &line[..at];
                let before_ok = !before
                    .chars()
                    .next_back()
                    .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
                // A `::`-preceded occurrence is a qualified path: the last
                // segment alone does not prove the target. Only `self::`
                // (this module, same-file resolution) proves it here.
                let before_ok = before_ok
                    && (!before.ends_with("::")
                        || (label == callee && before.ends_with("self::")));
                if !before_ok {
                    continue;
                }
                cited.insert(callee);
                let detail = if label == callee {
                    detail.clone()
                } else {
                    format!("{detail} => {label}")
                };
                callees.push(ImpactCitation {
                    kind: "callee",
                    cite: cite.clone(),
                    detail,
                });
            }
        }
    }
    (guards, refusals, callees)
}

/// Build the operation-in-context graph over the candidate queue.
/// Duplicate cites and duplicate attestation rows collapse onto the
/// canonical `(file, fn)` node; edges are computed once per operation,
/// not once per row. Retaining answers stays provenance — the graph
/// attaches them, it never upgrades them.
pub fn operation_graph(
    report: &DriftReport,
    root: &Path,
    answers: &[ClarificationAnswer],
) -> OperationGraph {
    let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut nodes: BTreeMap<String, OperationNode> = BTreeMap::new();
    for doc in report.candidate_docs() {
        let (file, name) = cited_operation(root, &doc.cite, &mut texts);
        let id = if name.is_empty() {
            file.display().to_string()
        } else {
            format!("{}::{name}", file.display())
        };
        let node = nodes.entry(id.clone()).or_insert_with(|| OperationNode {
            id: id.clone(),
            file: file.display().to_string(),
            name: name.clone(),
            public: true,
            ..Default::default()
        });
        if !node.doc_cites.contains(&doc.cite) {
            node.doc_cites.push(doc.cite.clone());
        }
        *node.causes.entry(doc.cause).or_default() += 1;
    }
    // The denominator is the operation basis, not the drift queue: every
    // public function with a doc block is an operation, whether or not its
    // comment drifts. A drift-candidate-only graph measures the drift reader,
    // not the context.
    for located in rheo_read::contracts::locate(root) {
        // One identity per operation: the candidate queue resolves cites
        // to canonical files, so the located basis must too — otherwise
        // the same fn is two nodes (one relative, one absolute), the
        // one-shot contract join feeds only the first, and the partition
        // publishes a phantom silent twin beside every proved row.
        let file = canonical_file(&located.path);
        let id = format!("{}::{}", file.display(), located.name);
        let node = nodes.entry(id.clone()).or_insert_with(|| OperationNode {
            id,
            file: file.display().to_string(),
            name: located.name.clone(),
            public: true,
            ..Default::default()
        });
        if !node.doc_cites.contains(&located.doc_cite) {
            node.doc_cites.push(located.doc_cite);
        }
    }
    // Every public function is a membrane, documented or not: a doc-less
    // public function is a silent row, not an absence. The one locator
    // enumerates it (no second parser).
    for (file, text) in crate_texts(root) {
        for located in rheo_read::contracts::located_in_with(&file, &text, true) {
            if !located.doc.is_empty() {
                continue;
            }
            let id = format!("{}::{}", file.display(), located.name);
            nodes.entry(id.clone()).or_insert_with(|| OperationNode {
                id: id.clone(),
                file: file.display().to_string(),
                name: located.name.clone(),
                public: true,
                ..Default::default()
            });
        }
    }
    let mut crate_indexes: BTreeMap<PathBuf, BTreeMap<String, (usize, Vec<PathBuf>)>> =
        BTreeMap::new();
    // The crate's files, read once per crate: the graph is O(operations) over
    // an in-memory tree, not O(operations x files) on disk.
    let mut crate_files: BTreeMap<PathBuf, BTreeMap<PathBuf, String>> = BTreeMap::new();
    let mut crate_binding_cache: BTreeMap<
        PathBuf,
        BTreeMap<PathBuf, BTreeMap<String, String>>,
    > = BTreeMap::new();
    let mut crate_call_index: BTreeMap<PathBuf, CallIndex> = BTreeMap::new();
    for node in nodes.values_mut() {
        node.doc_cites.sort();
        // Edges once per canonical operation, from the same cited scans
        // every other judgment uses (`removal_impact` for callers/tests,
        // the body slice for guards/refusals/callees).
        if !node.name.is_empty() {
            let file = PathBuf::from(&node.file);
            let root = crate_root_of(&file);
            let files = crate_files
                .entry(root.clone())
                .or_insert_with(|| crate_texts(&root));
            let bindings = crate_binding_cache
                .entry(root.clone())
                .or_insert_with(|| crate_bindings(files));
            let index = crate_call_index
                .entry(root)
                .or_insert_with(|| call_index(files));
            node.return_kind = files
                .get(&file)
                .and_then(|text| rheo_reason::contract::declared_return_type(text, &node.name));
            let impact = removal_impact_indexed(files, bindings, index, &file, &node.name)
                .unwrap_or_default();
            for cite in impact {
                match cite.kind {
                    "call" => node.callers.push(cite),
                    "test" => node.tests.push(cite),
                    _ => {}
                }
            }
            if let Some(text) = texts.get(&file).cloned() {
                let crate_root = crate_root_of(&file);
                let index = crate_indexes
                    .entry(crate_root.clone())
                    .or_insert_with(|| crate_fn_index(&crate_root, &mut texts));
                // Resolution table: same-file definitions resolve first
                // (the `tested.rs` call-graph precedent); a name defined
                // exactly once elsewhere in the crate resolves with its
                // target cited; anything defined twice never resolves.
                let mut counts: BTreeMap<String, usize> = BTreeMap::new();
                for defined in defined_fn_names(&text) {
                    *counts.entry(defined).or_default() += 1;
                }
                let mut table: BTreeMap<String, String> = BTreeMap::new();
                for (defined, count) in &counts {
                    if *count == 1 && defined != &node.name {
                        table.insert(defined.clone(), defined.clone());
                    }
                }
                for (defined, (count, files)) in index {
                    if *count == 1
                        && files.len() == 1
                        && files[0] != file
                        && defined != &node.name
                    {
                        table.entry(defined.clone()).or_insert_with(|| {
                            format!("{}::{defined}", files[0].display())
                        });
                    }
                }
                let (guards, refusals, callees) = body_edges(&file, &text, &node.name, &table);
                node.guards = guards;
                node.refusals = refusals;
                node.callees = callees;
            }
        }
    }
    let mut graph = OperationGraph {
        operations: nodes.into_values().collect(),
    };
    for answer in answers {
        let key = cite_key(&answer.cite);
        let mut node = graph
            .operations
            .iter_mut()
            .find(|op| op.doc_cites.iter().any(|doc| cite_key(doc) == key));
        if node.is_none() {
            // Stale line cite (an edit above the doc shifted lines):
            // identity is the operation, so resolve by the attested
            // fragment itself — the located doc in the cited file that
            // contains it, only when exactly one doc does.
            let (file, _name) = cited_operation(root, &answer.cite, &mut texts);
            let fragment = flattened(&answer.text);
            if !fragment.is_empty()
                && let Some(text) = texts.get(&file).cloned() {
                    let matches: Vec<String> = rheo_read::contracts::located_in(&file, &text)
                        .into_iter()
                        .filter(|located| flattened(&located.doc).contains(&fragment))
                        .map(|located| format!("{}::{}", file.display(), located.name))
                        .collect();
                    if matches.len() == 1 {
                        let id = &matches[0];
                        node = graph.operations.iter_mut().find(|op| &op.id == id);
                    }
                }
        }
        if let Some(node) = node {
            node.attestations += 1;
        }
    }
    graph.operations.sort_by(|a, b| a.id.cmp(&b.id));
    graph
}

impl DriftReport {
    /// The recoverable candidate queue: dispositions whose next step names
    /// a candidate law, join, or alignment (never correct abstentions).
    /// This is the doer-learner's worklist; each entry still has to pass
    /// its gate before anything wires.
    pub fn candidate_docs(&self) -> Vec<&SkippedDoc> {
        self.skipped_docs
            .iter()
            .filter(|doc| {
                matches!(
                    doc.cause,
                    "extract_fragment_main"
                        | "extract_scoped_no_law"
                        | "blob_only"
                        | "incomparable_shapes"
                        | "pred_incomparable"
                        | "no_doc_laws"
                )
            })
            .collect()
    }
}

/// The typed clarification kind for a candidate cause: fragment mains
/// and scoped extractions ask the author (question); blobs and shape
/// mismatches resolve in the cited source (lookup); predicate-shape
/// candidates are deterministic probes where the body allows.
fn clarification_kind(cause: &str) -> &'static str {
    match cause {
        "extract_fragment_main" | "extract_scoped_no_law" => "question",
        "blob_only" | "incomparable_shapes" => "lookup",
        "pred_incomparable" | "no_doc_laws" => "probe",
        _ => "question",
    }
}

/// One clarification prompt per candidate doc: the cheapest typed step
/// that could resolve its disposition, stated exactly.
/// The typed-action order: the cheapest question first. A lookup reads a cited
/// source; a probe runs a deterministic comparison; a question asks the user.
/// Measured on the recorded ledger, cost order reaches 12 distinct operations
/// at 14 asks against 11 in queue order (+6% at 40), so the order is the
/// policy and the queue is not.
fn kind_rank(kind: &str) -> u8 {
    match kind {
        "lookup" => 0,
        "probe" => 1,
        _ => 2,
    }
}

pub fn clarification_prompts(report: &DriftReport) -> Vec<ClarificationPrompt> {
    let mut prompts: Vec<ClarificationPrompt> = report
        .candidate_docs()
        .iter()
        .map(|doc| {
            let kind = clarification_kind(doc.cause);
            let prompt = match kind {
                "lookup" => format!(
                    "Look up the cited source at {}: state the decomposed guard/value for this doc.",
                    doc.cite
                ),
                "probe" => format!(
                    "Probe the body cited at {}: deterministic predicate comparison for this doc.",
                    doc.cite
                ),
                _ => format!(
                    "Question: at {}, what condition does this doc state ({}; role {})?",
                    doc.cite, doc.cause, doc.role
                ),
            };
            ClarificationPrompt {
                cite: doc.cite.clone(),
                cause: doc.cause,
                kind,
                prompt,
            }
        })
        .collect();
    prompts.sort_by(|a, b| {
        kind_rank(a.kind)
            .cmp(&kind_rank(b.kind))
            .then_with(|| a.cite.cmp(&b.cite))
    });
    prompts
}

/// The intake key for one prompt: `{cause}@{cite}`. Stable across runs
/// while the doc and its cause are stable; answers are matched by key.
pub fn prompt_key(prompt: &ClarificationPrompt) -> String {
    format!("{}@{}", prompt.cause, prompt.cite)
}

/// Retain answers to clarification prompts as user-attested provenance.
/// The kind/cause are taken from the prompt, never from answer text, so
/// an answer cannot reclassify itself into a proof.
pub fn retain_clarification_answers(
    prompts: &[ClarificationPrompt],
    answers: &[(String, String)],
) -> Vec<ClarificationAnswer> {
    answers
        .iter()
        .filter_map(|(key, text)| {
            let prompt = prompts.iter().find(|prompt| prompt_key(prompt) == *key)?;
            let text = text.trim();
            (!text.is_empty()).then(|| ClarificationAnswer {
                cite: prompt.cite.clone(),
                cause: prompt.cause,
                kind: prompt.kind,
                text: text.to_string(),
                provenance: "user_attested",
            })
        })
        .collect()
}

fn skip(
    report: &mut DriftReport,
    cause: &'static str,
    role: &'static str,
    flow: String,
    cite: &str,
) {
    report.skipped += 1;
    *report.skipped_causes.entry(cause).or_default() += 1;
    report.skipped_docs.push(SkippedDoc {
        cite: cite.to_string(),
        cause,
        role,
        flow,
        next: next_step(cause),
    });
}

/// The flow context string for one fn doc: caller/test citation counts
/// from `removal_impact`, or `no_flow` when unresolved. Context only.
fn flow_of(flow: Option<&FlowIndex>, file: &Path, name: &str) -> String {
    let cites = match flow {
        Some(flow) => removal_impact_indexed(
            &flow.texts,
            &flow.bindings,
            &flow.calls,
            file,
            name,
        ),
        None => removal_impact(file, name),
    };
    match cites {
        Ok(cites) => {
            let (callers, tests) = count_kinds(&cites);
            format!("callers={callers} tests={tests}")
        }
        Err(_) => "no_flow".to_string(),
    }
}

/// The caller/test citation counts of one removal impact.
fn count_kinds(cites: &[ImpactCitation]) -> (usize, usize) {
    let mut callers = 0usize;
    let mut tests = 0usize;
    for cite in cites.iter() {
        if cite.kind == "call" { callers += 1; }
        if cite.kind == "test" { tests += 1; }
    }
    (callers, tests)
}

/// The discourse role of a no-claim doc, from surface shape only: a
/// colon-terminated label, a short title-case heading, an imperative
/// fragment, a verbless topic span, or a residual fragment. Roles are
/// readability assignments, never claims.
fn fragment_role(doc: &str) -> &'static str {
    let sentences = spec_sentences(doc);
    let Some(first) = sentences.first().map(|sentence| sentence.trim()) else {
        return "empty";
    };
    if first.ends_with(':') {
        return "label";
    }
    let words: Vec<&str> = first.split_whitespace().collect();
    let title_case = !words.is_empty()
        && words.len() <= 8
        && words.iter().all(|word| {
            word.chars()
                .find(|ch| ch.is_ascii_alphabetic())
                .is_some_and(|ch| ch.is_ascii_uppercase())
        });
    if title_case {
        return "heading";
    }
    if let Some(forms) = verb_forms() {
        let bare = |token: &str| {
            token
                .trim_matches(|ch: char| !ch.is_ascii_alphabetic())
                .to_ascii_lowercase()
        };
        if words
            .first()
            .is_some_and(|token| forms.contains(&bare(token)))
        {
            return "imperative_fragment";
        }
        if !words.iter().any(|token| forms.contains(&bare(token))) {
            return "topic_span";
        }
    }
    "fragment"
}

/// Why one sentence yields no claim: extraction engaged but its main is
/// a fragment, extraction/projector engaged but scoping leaves no law,
/// or no cue and no projection at all.
fn sentence_no_claim_cause(
    sentence: &str,
    label: &str,
    expected: Option<&str>,
) -> &'static str {
    let mut fell_through = false;
    if let Some(forms) = verb_forms() {
        let is_verb = |word: &str| forms.contains(word);
        if let Some(ext) = rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb) {
            match extracted_spec(label, &ext, &is_verb) {
                None => return "extract_fragment_main",
                Some(mut spec) => {
                    subject_scoped(&mut spec, expected);
                    if laws_from_spec(&spec).is_empty() {
                        fell_through = true;
                    } else {
                        return "unexpected_nodes";
                    }
                }
            }
        }
    }
    match rheo_reason::spec::project_prose(label, sentence) {
        Ok(mut spec) => {
            subject_scoped(&mut spec, expected);
            if laws_from_spec(&spec).is_empty() {
                if fell_through {
                    "extract_scoped_no_law"
                } else {
                    "projector_scoped_no_law"
                }
            } else {
                "unexpected_nodes"
            }
        }
        Err(_) => {
            if fell_through {
                "extract_scoped_no_law"
            } else {
                "no_cue_no_projection"
            }
        }
    }
}

/// The dominant subcause of a doc that yielded no claims, by sentence
/// outcome (fragment-main outranks scoped-out outranks no-projection).
fn doc_no_claims_subcause(doc: &str, label: &str, expected: Option<&str>) -> &'static str {
    let sentences = spec_sentences(doc);
    if sentences.is_empty() {
        return "no_sentences";
    }
    let rank = |cause: &str| match cause {
        "extract_fragment_main" => 0,
        "extract_scoped_no_law" => 1,
        "projector_scoped_no_law" => 2,
        "no_cue_no_projection" => 3,
        _ => 4,
    };
    let mut best: Option<&'static str> = None;
    for sentence in &sentences {
        let cause = sentence_no_claim_cause(sentence, label, expected);
        if best.is_none_or(|current| rank(cause) < rank(current)) {
            best = Some(cause);
        }
        if best == Some("extract_fragment_main") {
            break;
        }
    }
    best.unwrap_or("no_cue_no_projection")
}

/// A whole-sentence blob law: the body key is (most of) the sentence
/// itself, undecomposed. Such laws are faithful but uncomparable — a body
/// can never state them — so they are skipped, not refused. Decomposed
/// laws (short guard/value keys) are the judgeable class.
fn is_blob_law(node: &CoreIR) -> bool {
    match &node.node {
        Node::Law(inner) => {
            let body = inner.body.key();
            body.matches(' ').count() >= 3 || body.len() > 48
        }
        _ => false,
    }
}

fn unblobbed(nodes: &[CoreIR]) -> Vec<CoreIR> {
    nodes.iter().filter(|n| !is_blob_law(n)).cloned().collect()
}

/// The lexicon verb test as a plain fn (for `compare_laws`' quad fallback).
fn is_verb_word(word: &str) -> bool {
    verb_forms().is_some_and(|forms| forms.contains(word))
}

/// The declared lexicon's finite verb forms, loaded once. `None` means no
/// lexicon is installed; extraction is then skipped and only the mechanism
/// projector runs — stated here, not silently assumed.
fn verb_forms() -> Option<&'static std::collections::BTreeSet<String>> {
    static VERBS: std::sync::OnceLock<Option<std::collections::BTreeSet<String>>> =
        std::sync::OnceLock::new();
    VERBS
        .get_or_init(|| {
            let mut starts: Vec<PathBuf> = Vec::new();
            if let Some(dir) = std::env::var_os("RHEO_LEXICONS") {
                starts.push(PathBuf::from(dir));
            }
            if let Ok(cwd) = std::env::current_dir() {
                starts.push(cwd);
            }
            if let Some(exe) = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
            {
                starts.push(exe);
            }
            let mut found = None;
            'outer: for start in starts {
                let mut current = Some(start.as_path());
                while let Some(dir) = current {
                    for root in [dir.to_path_buf(), dir.join("training/lexicons")] {
                        let dict = root.join("wordnet-3.1/dict");
                        if dict.is_dir()
                            && let Ok(wordnet) = rheo_read::wordnet::WordNet::load_cached(
                                &dict,
                                Some(&rheo_read::wordnet::shared_cache_dir()),
                            ) {
                                found = Some(wordnet.verb_forms().clone());
                                break 'outer;
                            }
                    }
                    current = dir.parent();
                }
            }
            found
        })
        .as_ref()
}

/// Build the guard+value/predicate Spec an extracted conditional states.
/// A fragment main (no subject before its verb) yields `None`: extraction
/// engaged but states no judgeable law from this sentence.
fn extracted_spec(
    label: &str,
    ext: &rheo_reason::adapter::ExtractedGuard,
    is_verb: &dyn Fn(&str) -> bool,
) -> Option<rheo_reason::spec::Spec> {
    use rheo_reason::spec::{Effect, Span};
    let span = |line: usize| Span {
        source: label.to_string(),
        line,
    };
    let mut effects = vec![Effect {
        form: String::new(),
        binders: String::new(),
        declaration: String::new(),
        kind: "guard",
        subject: ext.condition.clone(),
        relation: "when".to_string(),
        object: "true".to_string(),
        span: span(1),
    }];
    if let Some(value) = &ext.value {
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "return",
            subject: String::new(),
            relation: value.clone(),
            object: String::new(),
            span: span(1),
        });
    } else {
        let tokens: Vec<&str> = ext.main.split_whitespace().collect();
        let vpos = tokens.iter().position(|token| {
            let bare = token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric());
            is_verb(&bare.to_ascii_lowercase())
        })?;
        if vpos == 0 {
            return None;
        }
        effects.push(Effect {
            form: String::new(),
            binders: String::new(),
            declaration: String::new(),
            kind: "predicate",
            subject: tokens[..vpos].join(" "),
            relation: tokens[vpos..].join(" "),
            object: "true".to_string(),
            span: span(1),
        });
    }
    Some(rheo_reason::spec::Spec {
        claim: ext.main.clone(),
        effects,
    })
}

/// The laws one doc sentence states: guard extraction first (the
/// conditional decomposition natural doc prose needs), then the mechanism
/// projector. Deduplicated by full law key, order preserved.
/// Drop predicate effects whose subject is not the judged function/file:
/// definitional prose about a concept ("a target is a row") states no law
/// about this body, so it is out of scope here, not drift.
fn subject_scoped(spec: &mut rheo_reason::spec::Spec, expected: Option<&str>) {
    let Some(expected) = expected else { return };
    let expected = rheo_reason::adapter::ident(expected);
    spec.effects.retain(|effect| {
        if effect.kind != "predicate" {
            return true;
        }
        let subject = rheo_reason::adapter::ident(&effect.subject);
        let tokens: Vec<&str> = subject.split('_').filter(|t| !t.is_empty()).collect();
        // Identity statements about the judged thing itself ("the notebook
        // does not solve...", "the rows an agent can cite") define it; no
        // body states a definition, so they are out of scope here.
        let first = tokens
            .iter()
            .find(|token| !matches!(**token, "the" | "a" | "an"));
        if first.is_some_and(|token| *token == expected) {
            return false;
        }
        // Wh-scope statements ("what an adapter may touch") state a remit,
        // not a behavior of any one body: out of scope here too.
        if first.is_some_and(|token| {
            matches!(*token, "what" | "which" | "whether" | "how" | "when")
        }) {
            return false;
        }
        tokens.iter().any(|token| *token == expected)
    });
}

fn sentence_law_nodes(
    sentence: &str,
    label: &str,
    expected: Option<&str>,
) -> Vec<CoreIR> {
    if let Some(forms) = verb_forms() {
        let is_verb = |word: &str| forms.contains(word);
        if let Some(ext) = rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
            && let Some(mut spec) = extracted_spec(label, &ext, &is_verb)
        {
            subject_scoped(&mut spec, expected);
            let nodes = laws_from_spec(&spec);
            if !nodes.is_empty() {
                return nodes;
            }
        }
    }
    match rheo_reason::spec::project_prose(label, sentence) {
        Ok(mut spec) => {
            subject_scoped(&mut spec, expected);
            laws_from_spec(&spec)
        }
        Err(_) => Vec::new(),
    }
}

fn doc_law_nodes(doc: &str, label: &str, expected: Option<&str>) -> Vec<CoreIR> {
    let mut nodes: Vec<CoreIR> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for sentence in spec_sentences(doc) {
        for node in sentence_law_nodes(&sentence, label, expected) {
            if seen.insert(node.key()) {
                nodes.push(node);
            }
        }
    }
    nodes
}

/// One doc sentence's claim, in one of two comparable shapes: law rows
/// (compared by key) or a boolean predicate claim (compared against the
/// body's returned predicate in predicate space). Extraction with a
/// boolean fenced value is a predicate claim; every other sentence is a
/// law claim through the existing projectors.
enum DocClaim {
    Laws(Vec<CoreIR>),
    Pred { condition: String, value: bool },
}

fn sentence_claims(sentence: &str, label: &str, expected: Option<&str>) -> Vec<DocClaim> {
    let mut claims = Vec::new();
    if let Some(forms) = verb_forms() {
        let is_verb = |word: &str| forms.contains(word);
        if let Some(ext) = rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
            && let Some(value) = &ext.value
                && matches!(value.as_str(), "true" | "false")
            {
                claims.push(DocClaim::Pred {
                    condition: ext.condition.trim_matches('`').trim().to_string(),
                    value: value == "true",
                });
            }
    }
    let nodes = sentence_law_nodes(sentence, label, expected);
    if !nodes.is_empty() {
        claims.push(DocClaim::Laws(nodes));
    }
    claims
}

fn doc_claims(doc: &str, label: &str, expected: Option<&str>) -> Vec<DocClaim> {
    spec_sentences(doc)
        .iter()
        .flat_map(|sentence| sentence_claims(sentence, label, expected))
        .collect()
}

/// The failure value a `?` propagates for this signature: `Err` for a
/// `Result` return, `None` for an `Option` return. `?` on the other
/// family does not compile, so the signature decides which law a `?`
/// bind states; a signature the reader cannot see states none.
fn fail_value_of(slice: &str) -> Option<&'static str> {
    let header = rheo_reason::adapter::declared_signature(slice)?;
    if header.contains("-> Result") {
        Some("Err")
    } else if header.contains("-> Option") {
        Some("None")
    } else {
        None
    }
}

/// The laws a `?` bind states: `let x = callee(args)?;` in a function
/// returning `Result`/`Option` returns the failure value when the callee
/// is the failure (`callee is Err` / `callee is None`). Bare calls only:
/// a method `?` names its receiver, which the explained sentence does not
/// carry as this function's own condition, so it states no law here.
fn question_mark_laws(sentence: &str, fail: &str) -> Vec<CoreIR> {
    use rheo_reason::spec::{Effect, Span, Spec};
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut open: Option<usize> = None;
    for (index, ch) in sentence.char_indices() {
        if ch == '`' {
            match open.take() {
                Some(start) => spans.push((start, index)),
                None => open = Some(index),
            }
        }
    }
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    for (start, end) in spans {
        let content = sentence[start + 1..end].trim();
        let Some(call) = content.strip_suffix('?') else {
            continue;
        };
        if !call.ends_with(')') {
            continue;
        }
        let Some(paren) = call.find('(') else {
            continue;
        };
        let callee = &call[..paren];
        if callee.is_empty()
            || !callee
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == ':')
            || !seen.insert(callee.to_string())
        {
            continue;
        }
        let span = Span {
            source: "body".to_string(),
            line: 1,
        };
        let spec = Spec {
            claim: String::new(),
            effects: vec![
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "guard",
                    subject: format!("{callee} is {fail}"),
                    relation: "when".to_string(),
                    object: "true".to_string(),
                    span: span.clone(),
                },
                Effect {
                    form: String::new(),
                    binders: String::new(),
                    declaration: String::new(),
                    kind: "return",
                    subject: String::new(),
                    relation: fail.to_string(),
                    object: String::new(),
                    span,
                },
            ],
        };
        out.extend(laws_from_spec(&spec));
    }
    out
}

/// The laws a body sentence states: the mechanism projector first, then
/// the same guard extraction the doc side gets — early-return and
/// conditional bodies explain to sentences the mechanism projector reads
/// as quotes, but whose condition/message decomposition is still stated.
/// `?` binds state their failure laws under `fail` (see `fail_value_of`).
fn body_sentence_laws(sentence: &str, fail: Option<&str>) -> Vec<CoreIR> {
    let mut laws = Vec::new();
    if let Ok(spec) = rheo_reason::spec::project_prose("body", sentence) {
        laws = laws_from_spec(&spec);
    }
    if laws.is_empty()
        && let Some(forms) = verb_forms()
    {
        let is_verb = |word: &str| forms.contains(word);
        if let Some(ext) = rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
            && let Some(spec) = extracted_spec("body", &ext, &is_verb)
        {
            laws = laws_from_spec(&spec);
        }
    }
    if let Some(fail) = fail {
        laws.extend(question_mark_laws(sentence, fail));
    }
    laws
}

fn body_laws(text: &str, name: &str) -> Option<Vec<CoreIR>> {
    let slice = rheo_reason::code_source::function_slice(text, name)?;
    let fail = fail_value_of(slice);
    let sentence = rheo_rust::code_prose::explain_function(slice).ok()?;
    Some(body_sentence_laws(&sentence, fail))
}

/// Judge one doc's claims against a body's laws and returned predicate.
/// Findings outrank refusals outrank proofs; incomparable shapes are
/// counted skipped, never guessed. An empty claim set is out of scope.
#[allow(clippy::too_many_arguments)]
fn judge_claims(
    name: &str,
    doc_cite: &str,
    body_cite: &str,
    claims: &[DocClaim],
    body_laws: &[CoreIR],
    body_pred: Option<&str>,
    empty_cause: &'static str,
    empty_role: &'static str,
    flow: String,
    report: &mut DriftReport,
) {
    if claims.is_empty() {
        skip(report, empty_cause, empty_role, flow, doc_cite);
        return;
    }
    let mut law_nodes: Vec<CoreIR> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for claim in claims {
        if let DocClaim::Laws(nodes) = claim {
            for node in nodes {
                if seen.insert(node.key()) {
                    law_nodes.push(node.clone());
                }
            }
        }
    }
    let mut finding: Option<String> = None;
    let mut refusal: Option<String> = None;
    let mut proven = 0usize;
    // The one comparison law (engine `compare_laws`): this judge only maps
    // its verdict onto proof/finding/refusal/skip. Blob laws are dropped
    // first: undecomposed wholes are uncomparable, not drift.
    let judged_nodes = unblobbed(&law_nodes);
    let mut law_cause: Option<&'static str> = None;
    match compare_laws(&judged_nodes, body_laws, &is_verb_word) {
        ClaimComparison::Supported => proven += judged_nodes.len(),
        ClaimComparison::Violated(derivation) => finding = Some(derivation),
        ClaimComparison::Unknown(ClaimUnknown::NotStated(reason)) => refusal = Some(reason),
        ClaimComparison::Unknown(ClaimUnknown::NoDocLaws) => {
            law_cause = Some("no_doc_laws");
        }
        ClaimComparison::Unknown(ClaimUnknown::IncomparableShapes) => {
            law_cause = Some("incomparable_shapes");
        }
    }
    // Predicate claims: boolean-valued extractions against the body's
    // returned predicate, in predicate space (the contract checker's law).
    let has_pred = claims
        .iter()
        .any(|claim| matches!(claim, DocClaim::Pred { .. }));
    let mut pred_cause: Option<&'static str> = if has_pred && body_pred.is_none() {
        Some("pred_no_body_predicate")
    } else {
        None
    };
    if let Some(body_text) = body_pred {
        let mut pred_compared = false;
        for claim in claims {
            if let DocClaim::Pred { condition, value } = claim {
                let expr = if *value {
                    condition.clone()
                } else {
                    format!("!({condition})")
                };
                let is_verb = |word: &str| {
                    verb_forms().is_some_and(|forms| forms.contains(word))
                };
                match rheo_reason::contract::compare_predicates(&expr, body_text, &is_verb) {
                    rheo_reason::contract::PredicateComparison::Agree => {
                        proven += 1;
                        pred_compared = true;
                    }
                    rheo_reason::contract::PredicateComparison::Differ(difference) => {
                        pred_compared = true;
                        finding = Some(format!("doc `{expr}`: {difference}"));
                        break;
                    }
                    rheo_reason::contract::PredicateComparison::Incomparable(_) => {
                        pred_compared = true;
                    }
                }
            }
        }
        if pred_compared && finding.is_none() {
            pred_cause = Some("pred_incomparable");
        }
    }
    if let Some(derivation) = finding {
        report.findings.push(DriftFinding {
            name: name.to_string(),
            doc: doc_cite.to_string(),
            body: body_cite.to_string(),
            derivation,
        });
    } else if let Some(reason) = refusal {
        report.refusals.push(DriftRefusal {
            doc: doc_cite.to_string(),
            body: body_cite.to_string(),
            reason,
        });
    } else if proven > 0 {
        report.proofs.push(DriftProof {
            name: name.to_string(),
            doc: doc_cite.to_string(),
            body: body_cite.to_string(),
            laws: proven,
        });
    } else {
        // One named cause per skipped doc (priority: blob-only > predicate
        // > law-shape), so the partition sums to `skipped` exactly.
        let cause = if judged_nodes.is_empty() {
            if !law_nodes.is_empty() {
                "blob_only"
            } else if has_pred {
                pred_cause.unwrap_or("pred_incomparable")
            } else {
                "no_law_nodes"
            }
        } else {
            law_cause.or(pred_cause).unwrap_or("incomparable")
        };
        skip(report, cause, "claim_bearing", flow, doc_cite);
    }
}


/// The names of a file's public functions, for the file-level union.
fn pub_fn_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("pub fn ") {
            continue;
        }
        let rest = &trimmed["pub fn ".len()..];
        if let Some(paren) = rest.find('(') {
            let name = rest[..paren].trim();
            if !name.is_empty()
                && name
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// The file-top scripter comment: the leading `//!` block, markers stripped.
fn file_doc(text: &str) -> Option<String> {
    let mut lines = Vec::new();
    let mut started = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(doc) = trimmed.strip_prefix("//!") {
            started = true;
            lines.push(doc.trim().to_string());
        } else if started && !trimmed.is_empty() && !trimmed.starts_with("//") {
            break;
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Factor every fn descriptor comment and file-top comment under dir.
pub fn report(dir: &Path) -> DriftReport {
    let sources = rheo_read::contracts::rust_files(dir)
        .into_iter()
        .filter_map(|path| {
            std::fs::read_to_string(&path)
                .ok()
                .map(|text| (path, text))
        });
    report_sources(sources)
}

/// The same drift report over already-validated `(path, text)` pairs from a
/// project-session snapshot. Flow counts come from the same in-memory crate
/// map, never a second disk walk.
pub fn report_sources(sources: impl IntoIterator<Item = (PathBuf, String)>) -> DriftReport {
    let mut by_file: BTreeMap<PathBuf, Vec<rheo_read::contracts::LocatedFunction>> =
        BTreeMap::new();
    let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
    for (path, text) in sources {
        let located = rheo_read::contracts::located_in(&path, &text);
        by_file.insert(path.clone(), located);
        texts.insert(path, text);
    }
    report_from(by_file, texts)
}

struct FlowIndex {
    texts: BTreeMap<PathBuf, String>,
    bindings: BTreeMap<PathBuf, BTreeMap<String, String>>,
    calls: CallIndex,
}

fn report_from(
    by_file: BTreeMap<PathBuf, Vec<rheo_read::contracts::LocatedFunction>>,
    texts: BTreeMap<PathBuf, String>,
) -> DriftReport {
    let mut groups: BTreeMap<PathBuf, BTreeMap<PathBuf, String>> = BTreeMap::new();
    let mut file_root: BTreeMap<PathBuf, PathBuf> = BTreeMap::new();
    for (path, text) in &texts {
        let root = crate_root_of(path);
        file_root.insert(path.clone(), root.clone());
        groups.entry(root).or_default().insert(path.clone(), text.clone());
    }
    let flows: BTreeMap<PathBuf, FlowIndex> = groups
        .into_iter()
        .map(|(root, texts)| {
            let bindings = crate_bindings(&texts);
            let calls = call_index(&texts);
            (
                root,
                FlowIndex {
                    texts,
                    bindings,
                    calls,
                },
            )
        })
        .collect();
    let workers = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(4)
        .min(texts.len().max(1));
    let entries: Vec<(&PathBuf, &String)> = texts.iter().collect();
    let chunk = entries.len().div_ceil(workers).max(1);
    let parts = std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for group in entries.chunks(chunk) {
            let by_file = &by_file;
            let file_root = &file_root;
            let flows = &flows;
            handles.push(scope.spawn(move || {
                let mut report = DriftReport::default();
                for (path, text) in group {
                    let fns = by_file.get(*path).cloned().unwrap_or_default();
                    let flow = file_root
                        .get(*path)
                        .and_then(|root| flows.get(root));
                    report.merge(drift_for_file(path, text, &fns, flow));
                }
                report
            }));
        }
        handles
            .into_iter()
            .map(|handle| handle.join().expect("drift worker"))
            .collect::<Vec<_>>()
    });
    let mut report = DriftReport::default();
    for part in parts {
        report.merge(part);
    }
    report
}

/// One file's drift rows. The scan is per file and independent; `report`
/// concatenates the results in path order, so a parallel run prints exactly
/// the serial one.
fn drift_for_file(
    path: &Path,
    text: &str,
    fns: &[rheo_read::contracts::LocatedFunction],
    flow: Option<&FlowIndex>,
) -> DriftReport {
    let mut report = DriftReport::default();
    // Body laws are explained once per function per file; a doc that
    // states no law skips the explain entirely (counted as skipped).
    let mut cache: BTreeMap<String, Option<Vec<CoreIR>>> = BTreeMap::new();
    let laws_of = |name: &str, cache: &mut BTreeMap<String, Option<Vec<CoreIR>>>| {
        cache
            .entry(name.to_string())
            .or_insert_with(|| body_laws(text, name))
            .clone()
    };
    let mut file_body: Vec<CoreIR> = Vec::new();
    for located in fns {
        let flat = located.doc.replace('\n', " ");
        // One law: a pair the contract checker proves is not drift. The
        // drift comparator once flagged `count` vs `count(x)` on a doc the
        // checker proved; the checker is the authority.
        if matches!(
            rheo_reason::contract::check_in_file(
                &located.doc,
                text,
                &located.name,
                &located.doc_cite
            ),
            rheo_reason::contract::Verdict::Satisfied
        ) {
            skip(
                &mut report,
                "contract_proved",
                "proof",
                flow_of(flow, path, &located.name),
                &located.doc_cite,
            );
            continue;
        }
        let claims = doc_claims(&flat, &located.doc_cite, Some(&located.name));
        if claims.is_empty() {
            let cause = doc_no_claims_subcause(&flat, &located.doc_cite, Some(&located.name));
            let role = fragment_role(&flat);
            let flow = flow_of(flow, path, &located.name);
            judge_claims(
                &located.name,
                &located.doc_cite,
                &located.fn_cite,
                &claims,
                &[],
                None,
                cause,
                role,
                flow,
                &mut report,
            );
            continue;
        }
        let body = laws_of(&located.name, &mut cache).unwrap_or_default();
        file_body.extend(body.iter().cloned());
        let body_pred = rheo_reason::contract::returned_predicate(text, &located.name)
            .map(|(text, _)| text);
        let flow = flow_of(flow, path, &located.name);
        judge_claims(
            &located.name,
            &located.doc_cite,
            &located.fn_cite,
            &claims,
            &body,
            body_pred.as_deref(),
            "no_claims",
            "claim_bearing",
            flow,
            &mut report,
        );
    }
    if let Some(doc) = file_doc(text) {
        // The file's body laws are every pub fn's laws, documented or not:
        // the locator only returns documented functions.
        let mut union = file_body;
        for name in pub_fn_names(text) {
            if let Some(rows) = laws_of(&name, &mut cache) {
                union.extend(rows);
            }
        }
        let cite = format!("{}:1", path.display());
        let flat = doc.replace('\n', " ");
        let stem = path.file_stem().and_then(|stem| stem.to_str());
        let claims = doc_claims(&flat, &cite, stem);
        let (empty_cause, empty_role, flow) = if claims.is_empty() {
            (
                doc_no_claims_subcause(&flat, &cite, stem),
                fragment_role(&flat),
                "file_flow".to_string(),
            )
        } else {
            ("no_claims", "claim_bearing", "file_flow".to_string())
        };
        judge_claims(
            "(file)",
            &cite,
            &cite,
            &claims,
            &union,
            None,
            empty_cause,
            empty_role,
            flow,
            &mut report,
        );
    }
    report
}

/// A windowed unified diff: common head/tail are context (2 lines), the
/// changed middle is `-`/`+`. Returns the diff text. Shared by every apply
/// path so a write always shows what it changed.
pub fn unified_diff(path: &Path, before: &str, after: &str) -> String {
    let old: Vec<&str> = before.trim_matches('\n').lines().collect();
    let new: Vec<&str> = after.trim_matches('\n').lines().collect();
    let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let room = old.len().min(new.len()) - head;
    let mut tail = 0;
    while tail < room && old[old.len() - 1 - tail] == new[new.len() - 1 - tail] {
        tail += 1;
    }
    const CONTEXT: usize = 2;
    let shown = head.min(CONTEXT);
    let tail_shown = tail.min(CONTEXT);
    let old_count = shown + (old.len() - head - tail) + tail_shown;
    let new_count = shown + (new.len() - head - tail) + tail_shown;
    let hunk = head - shown + 1;
    let displayed = path.display().to_string();
    let displayed = displayed.strip_prefix("./").unwrap_or(&displayed);
    let displayed = displayed.strip_prefix('/').unwrap_or(displayed);
    let mut out = format!("--- a/{displayed}\n+++ b/{displayed}\n");
    out.push_str(&format!("@@ -{hunk},{old_count} +{hunk},{new_count} @@\n"));
    for line in &old[head - shown..head] {
        out.push_str(&format!(" {line}\n"));
    }
    for line in &old[head..old.len() - tail] {
        out.push_str(&format!("-{line}\n"));
    }
    for line in &new[head..new.len() - tail] {
        out.push_str(&format!("+{line}\n"));
    }
    for line in &old[old.len() - tail..old.len() - tail + tail_shown] {
        out.push_str(&format!(" {line}\n"));
    }
    out
}

/// Locate one documented function in supplied text.
fn locate_one_text(
    text: &str,
    file: &Path,
    name: &str,
) -> Result<rheo_read::contracts::LocatedFunction, String> {
    rheo_read::contracts::located_in(file, text)
        .into_iter()
        .find(|item| item.name == name)
        .ok_or_else(|| {
            format!(
                "no documented public function `{name}` in {}",
                file.display()
            )
        })
}

/// Locate one documented function in one file, with its text.
fn locate_one(
    file: &Path,
    name: &str,
) -> Result<(String, rheo_read::contracts::LocatedFunction), String> {
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let located = locate_one_text(&text, file, name)?;
    Ok((text, located))
}

/// The body's explained sentence and its laws for one function.
fn body_sentence(text: &str, name: &str) -> Result<(String, Vec<CoreIR>), String> {
    let slice = rheo_reason::code_source::function_slice(text, name)
        .ok_or_else(|| format!("`{name}` is not a function in the file"))?;
    let fail = fail_value_of(slice);
    let sentence = rheo_rust::code_prose::explain_function(slice)?;
    Ok((sentence.clone(), body_sentence_laws(&sentence, fail)))
}

/// The doc sentences that drift in supplied text: a sentence whose laws the
/// body does not state. Returns (drifting, body sentence, body laws, located).
fn drifting_sentences_text(
    text: &str,
    file: &Path,
    name: &str,
) -> Result<
    (
        Vec<String>,
        String,
        Vec<CoreIR>,
        rheo_read::contracts::LocatedFunction,
    ),
    String,
> {
    let located = locate_one_text(text, file, name)?;
    // One law: when the contract checker proves the doc against this body, the
    // drift comparator must not call the same pair stale. Measured: the drift
    // path flagged `count` vs `count(x)` on a doc the checker proved.
    if matches!(
        rheo_reason::contract::check_in_file(&located.doc, text, name, &located.doc_cite),
        rheo_reason::contract::Verdict::Satisfied
    ) {
        let (body_sentence, body) = body_sentence(text, name)?;
        return Ok((Vec::new(), body_sentence, body, located));
    }
    let (body_sentence, body) = body_sentence(text, name)?;
    let mut drifting = Vec::new();
    for sentence in spec_sentences(&located.doc.replace('\n', " ")) {
        let nodes = unblobbed(&sentence_law_nodes(&sentence, &located.doc_cite, Some(name)));
        if !nodes.is_empty()
            && !matches!(compare_laws(&nodes, &body, &is_verb_word), ClaimComparison::Supported)
        {
            drifting.push(sentence);
        }
    }
    Ok((drifting, body_sentence, body, located))
}

/// A drifting sentence's text, body, clauses, operation, and source.
type DriftingSentence = (
    Vec<String>,
    String,
    Vec<CoreIR>,
    rheo_read::contracts::LocatedFunction,
    String,
);

/// `drifting_sentences_text` against the file on disk, with its text.
fn drifting_sentences(file: &Path, name: &str) -> Result<DriftingSentence, String> {
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let (drifting, body_sentence, body, located) = drifting_sentences_text(&text, file, name)?;
    Ok((drifting, body_sentence, body, located, text))
}

/// A proposed comment repair: the unified diff and the full repaired text.
pub struct CommentFix {
    pub diff: String,
    pub after: String,
}

/// Propose rewriting the descriptor comment so it states the body's laws:
/// drifting sentences are replaced by the body's own explained sentence,
/// sound sentences kept verbatim. A doctest-bearing comment refuses (manual
/// review), as does a comment that already agrees.
pub fn comment_fix(file: &Path, name: &str) -> Result<CommentFix, String> {
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    comment_fix_text(file, name, &text)
}

/// `comment_fix` against supplied text (batch application evolves the text
/// in memory; the file on disk is untouched until the batch applies).
fn comment_fix_text(file: &Path, name: &str, text: &str) -> Result<CommentFix, String> {
    let (drifting, body_sentence, body, located) = drifting_sentences_text(text, file, name)?;
    if located.doc.contains("```") {
        return Err("the comment carries a doctest; update it by hand".to_string());
    }
    if drifting.is_empty() {
        return Err(format!(
            "no drift: the comment on `{name}` already states the body's laws"
        ));
    }
    let mut kept: Vec<String> = Vec::new();
    let mut replaced = false;
    for sentence in spec_sentences(&located.doc.replace('\n', " ")) {
        let nodes = unblobbed(&sentence_law_nodes(&sentence, &located.doc_cite, Some(name)));
        let drifts = !nodes.is_empty()
            && !matches!(compare_laws(&nodes, &body, &is_verb_word), ClaimComparison::Supported);
        if drifts {
            if !replaced {
                kept.push(body_sentence.clone());
                replaced = true;
            }
            // Further drifting sentences state laws the body does not: drop.
        } else {
            kept.push(sentence);
        }
    }
    let rebuilt = kept.join(" ");
    // The rebuilt comment must now state only laws the body states.
    let nodes = unblobbed(&doc_law_nodes(&rebuilt, &located.doc_cite, Some(name)));
    if !nodes.is_empty() && !matches!(compare_laws(&nodes, &body, &is_verb_word), ClaimComparison::Supported) {
        return Err("the rebuilt comment still drifts; refused".to_string());
    }
    // Rewrap at 96 columns under the block's own indent.
    let lines: Vec<&str> = text.lines().collect();
    let first = lines[located.doc_start_line];
    let indent = first[..first.len() - first.trim_start().len()].to_string();
    let mut doc_lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in rebuilt.split_whitespace() {
        if !current.is_empty() && current.len() + 1 + word.len() > 96 {
            doc_lines.push(format!("{indent}/// {current}"));
            current = String::new();
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        doc_lines.push(format!("{indent}/// {current}"));
    }
    let mut after_lines: Vec<String> = lines[..located.doc_start_line]
        .iter()
        .map(|s| s.to_string())
        .collect();
    after_lines.extend(doc_lines);
    after_lines.extend(
        lines[located.doc_end_line + 1..]
            .iter()
            .map(|s| s.to_string()),
    );
    let mut after = after_lines.join("\n");
    after.push('\n');
    let diff = unified_diff(file, text, &after);
    Ok(CommentFix { diff, after })
}

/// Whether a repaired comment text proves the body's laws. Pure: verifies
/// supplied text, never writes.
pub fn comment_fix_holds(file: &Path, name: &str, text: &str) -> Result<(), String> {
    let mut probe = DriftReport::default();
    let located = locate_one_text(text, file, name)?;
    let claims = doc_claims(&located.doc.replace('\n', " "), &located.doc_cite, Some(name));
    if let Ok((_, body)) = body_sentence(text, name) {
        let body_pred = rheo_reason::contract::returned_predicate(text, name);
        judge_claims(
            name,
            &located.doc_cite,
            &located.fn_cite,
            &claims,
            &body,
            body_pred.as_ref().map(|(t, _)| t.as_str()),
            "no_claims",
            "claim_bearing",
            "no_flow".to_string(),
            &mut probe,
        );
    }
    if probe.proofs.is_empty() {
        return Err(format!(
            "the repaired comment on `{name}` does not hold in {}",
            file.display()
        ));
    }
    Ok(())
}

/// Apply a comment repair: write, then re-judge; a comment that still drifts
/// restores the original file. Returns the backup path.
pub fn apply_comment_fix(file: &Path, name: &str) -> Result<PathBuf, String> {
    let fix = comment_fix(file, name)?;
    comment_fix_holds(file, name, &fix.after)?;
    let before =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let backup = file.with_extension("rs.rheo-backup");
    std::fs::write(&backup, &before).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &fix.after).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(backup)
}

/// Preview a code repair for one drift: synthesize the body from the
/// drifting doc sentence on a scratch copy (the same gated write the apply
/// uses) and diff it. Nothing in the real file changes.
pub fn code_fix_preview(file: &Path, name: &str) -> Result<String, String> {
    let (drifting, _, _, _, text) = drifting_sentences(file, name)?;
    let Some(sentence) = drifting.first() else {
        return Err(format!(
            "no drift: the comment on `{name}` already states the body's laws"
        ));
    };
    let dir = file.parent().unwrap_or(Path::new("."));
    let scratch = dir.join(format!(".drift-preview-{name}.rs"));
    std::fs::write(&scratch, &text).map_err(|error| format!("{}: {error}", scratch.display()))?;
    let outcome = crate::update::write_rust(&scratch, name, Some(sentence));
    let made = std::fs::read_to_string(&scratch).ok();
    let _ = std::fs::remove_file(&scratch);
    let backup = scratch.with_extension("rs.rheo-backup");
    let _ = std::fs::remove_file(&backup);
    match (outcome, made) {
        (Ok(_), Some(after)) => Ok(unified_diff(file, &text, &after)),
        (Ok(_), None) => Err("the preview synthesis produced no file".to_string()),
        (Err(reason), _) => Err(reason),
    }
}

/// Which side to repair, when the evidence names one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixDirection {
    /// The comment is stale: rewrite it to the body's laws.
    Comment,
    /// The code drifted: rewrite the body to the comment's sentence.
    Code,
}

/// Parse the newest committer-time from `git blame --porcelain` output.
fn newest_blame_time(porcelain: &str) -> Option<i64> {
    porcelain
        .lines()
        .filter_map(|line| line.strip_prefix("committer-time "))
        .filter_map(|rest| rest.trim().parse::<i64>().ok())
        .max()
}

fn blame_time(file: &Path, first: usize, last: usize) -> Option<i64> {
    // Blame runs in the file's own repository (a nested scratch repo must not
    // be answered by an enclosing one), on the path relative to it.
    let dir = file.parent()?;
    let name = file.file_name()?;
    let out = std::process::Command::new("git")
        .current_dir(dir)
        .args([
            "blame",
            "--porcelain",
            "-L",
            &format!("{first},{last}"),
            "--",
        ])
        .arg(name)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    newest_blame_time(&String::from_utf8_lossy(&out.stdout))
}

fn cite_line(cite: &str) -> Option<usize> {
    cite.rsplit(':').next()?.trim().parse().ok()
}

/// The 1-based last line of the function whose signature is at `fn_line`:
/// the matching closing brace's line.
fn fn_end_line(text: &str, fn_line: usize) -> usize {
    let mut offset = 0usize;
    let mut at = text.len();
    for (index, line) in text.lines().enumerate() {
        if index + 1 == fn_line {
            at = offset;
            break;
        }
        offset += line.len() + 1;
    }
    let Some(open) = text[at..].find('{').map(|rel| at + rel) else {
        return fn_line;
    };
    match rheo_reason::adapter::matching_brace(text, open) {
        Some(close) => text[..close].matches('\n').count() + 1,
        None => fn_line,
    }
}

/// An evidence-based suggestion for which side to repair: the side that
/// changed more recently is the one that moved, leaving the other stale.
/// Evidence is the two commit times; the user still chooses. `None` when
/// git cannot answer (not a repo, uncommitted lines).
pub fn suggestion(
    file: &Path,
    doc_first: usize,
    doc_last: usize,
    body_first: usize,
) -> Option<(FixDirection, String)> {
    let text = std::fs::read_to_string(file).ok()?;
    let doc_time = blame_time(file, doc_first, doc_last)?;
    let body_time = blame_time(file, body_first, fn_end_line(&text, body_first))?;
    let fmt = |ts: i64| {
        // Days since epoch to a date, without a date library: civil-from-days.
        let days = ts.div_euclid(86_400);
        let (y, m, d) = civil_from_days(days);
        format!("{y:04}-{m:02}-{d:02}")
    };
    if body_time > doc_time {
        Some((
            FixDirection::Comment,
            format!(
                "body changed {} stands newer than the comment ({}); newer is not righter — tests decide",
                fmt(body_time),
                fmt(doc_time)
            ),
        ))
    } else if doc_time > body_time {
        Some((
            FixDirection::Code,
            format!(
                "comment changed {} stands newer than the body ({}); newer is not righter — tests decide",
                fmt(doc_time),
                fmt(body_time)
            ),
        ))
    } else {
        None
    }
}

/// The suggestion for one documented function, locating it first.
pub fn suggestion_for(file: &Path, name: &str) -> Option<(FixDirection, String)> {
    let (_, located) = locate_one(file, name).ok()?;
    suggestion(
        file,
        located.doc_start_line + 1,
        located.doc_end_line + 1,
        cite_line(&located.fn_cite)?,
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

/// Apply a code repair for one drift through the guarded write (sentence
/// restatement + crate tests + revert on failure): the doc sentence is the
/// spec, unmodified.
pub fn apply_code_fix(file: &Path, name: &str) -> Result<crate::update::WriteReport, String> {
    let (drifting, _, _, _, _) = drifting_sentences(file, name)?;
    let Some(sentence) = drifting.first() else {
        return Err(format!(
            "no drift: the comment on `{name}` already states the body's laws"
        ));
    };
    crate::update::write_rust(file, name, Some(sentence))
}

/// Names of documented functions in `text` whose comments drift.
fn drifted_in(text: &str, file: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for located in rheo_read::contracts::located_in(file, text) {
        if let Ok((drifting, _, _, _)) = drifting_sentences_text(text, file, &located.name)
            && !drifting.is_empty()
        {
            out.push(located.name);
        }
    }
    out
}

/// Preview the doc sentence a body's own contract would add. A function with
/// a derived contract and no return cue in its doc gets one `///` line, cited
/// to the body by derivation; the diff is shown, never written here. This is
/// the loop closure: body → contract → doc claim, after which the doc is
/// checkable and the operation is judged in context.
/// Replace the doc's return sentence with the derived one. The doc block is
/// the located span; the cue line and its wrapped continuation are the
/// sentence. This is the same write as the missing-contract repair, applied to
/// a sentence that exists: one comparator, one writer.
fn replace_return_line(
    original: &str,
    located: &rheo_read::contracts::LocatedFunction,
    sentence: &str,
) -> Option<String> {
    let mut lines: Vec<String> = original.lines().map(str::to_string).collect();
    let start = located.doc_start_line;
    let end = located.doc_end_line.min(lines.len().saturating_sub(1));
    let cue = lines[start..=end].iter().position(|line| {
        line.to_lowercase().contains("returns")
    })? + start;
    let indent: String = lines[cue]
        .chars()
        .take_while(|ch| ch.is_whitespace())
        .collect();
    let mut stop = cue;
    while stop < end && !lines[stop].trim_end().ends_with('.') {
        stop += 1;
    }
    for _ in cue..=stop {
        lines.remove(cue);
    }
    lines.insert(cue, format!("{indent}/// {sentence}"));
    let mut updated = lines.join("\n");
    if original.ends_with('\n') {
        updated.push('\n');
    }
    Some(updated)
}

fn derived_doc_insertions(file: &Path, original: &str) -> Vec<(usize, String, String)> {
    let mut additions = Vec::new();
    for located in rheo_read::contracts::located_in(file, original) {
        if rheo_reason::contract::has_return_cue(&located.doc) {
            continue;
        }
        let Some(contract) = rheo_reason::contract::derived_contract(original, &located.name)
        else {
            continue;
        };
        let line_no = located
            .fn_cite
            .rsplit_once(':')
            .and_then(|(_, line)| line.parse::<usize>().ok())
            .unwrap_or(1);
        let sentence = rheo_reason::contract::derived_sentence(&contract);
        // Write only what the checker can check: a sentence outside its
        // engagement fragment is a doc the engine cannot judge, which is
        // noise dressed as a contract. Measured: Option sentences
        // (`Returns the value when …`) wrote 3 lines into `rheo-rust` and
        // engaged **0** docs.
        // Only a sentence with two independent sides is written: a
        // re-expression, never a quote of the body (the anti-echo law).
        // Write only what the checker proves. The engagement filter admits a
        // sentence the atoms can read; the proof is the second side. Measured:
        // a loop body's mis-read condition passed engagement and failed the
        // proof, so the proof gate is the writer's last law, not a repeat.
        if !rheo_reason::contract::has_judgeable_return_predicate(&sentence)
            || rheo_reason::contract::is_echo(&sentence, original, &located.name)
            || !matches!(
                rheo_reason::contract::check_in_file_with_pack(
                    &sentence,
                    original,
                    &located.name,
                    "derived",
                    None
                ),
                rheo_reason::contract::Verdict::Satisfied
            )
        {
            continue;
        }
        additions.push((line_no.saturating_sub(1), located.name.clone(), sentence));
    }
    additions
}

fn insert_doc_lines(original: &str, additions: &[(usize, String, String)]) -> String {
    let mut out: Vec<String> = original.lines().map(str::to_string).collect();
    let mut sorted = additions.to_vec();
    sorted.sort_by_key(|(line, _, _)| *line);
    for (line, _, sentence) in sorted.into_iter().rev() {
        let indent: String = out[line]
            .chars()
            .take_while(|ch| ch.is_whitespace())
            .collect();
        out.insert(line, format!("{indent}/// {sentence}"));
    }
    let mut updated = out.join("\n");
    if original.ends_with('\n') {
        updated.push('\n');
    }
    updated
}

pub fn derived_doc_preview(file: &Path) -> Result<String, String> {
    let original = std::fs::read_to_string(file)
        .map_err(|error| format!("{}: {error}", file.display()))?;
    let additions = derived_doc_insertions(file, &original);
    if additions.is_empty() {
        return Err(format!(
            "no derived contract to document in {}",
            file.display()
        ));
    }
    let updated = insert_doc_lines(&original, &additions);
    Ok(unified_diff(file, &original, &updated))
}

/// Write the derived sentence into the doc block of every operation that
/// states a contract and has no return cue. The caller owns the backup (git);
/// this returns the updated function names so the receipt can cite them. The
/// sentence is the body's own law, so the write adds a claim the code already
/// makes — never a guess.
pub fn apply_derived_doc(file: &Path) -> Result<Vec<String>, String> {
    let original = std::fs::read_to_string(file)
        .map_err(|error| format!("{}: {error}", file.display()))?;
    let additions = derived_doc_insertions(file, &original);
    if additions.is_empty() {
        return Err(format!(
            "no derived contract to document in {}",
            file.display()
        ));
    }
    let updated = insert_doc_lines(&original, &additions);
    std::fs::write(file, updated)
        .map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(additions.into_iter().map(|(_, name, _)| name).collect())
}

/// The cause-to-operator table: which named failure a repair can answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairKind {
    /// The body states a contract and the doc states none: write it.
    DerivedDoc,
    /// The doc states a contract that the body does not meet: repair the
    /// side the evidence names (the comment), through the drift writer.
    DocSide,
}

#[derive(Debug, Clone, Default)]
pub struct HealReport {
    pub repaired: Vec<(String, RepairKind)>,
    /// A doc-side candidate the preview did not attempt; the writer may still
    /// refuse it, so it is never counted as repaired before the write.
    pub candidates: Vec<String>,
    pub refused: Vec<(String, String)>,
}

/// Heal a file from its own named failures. Each operation is accepted only
/// when re-reading shows the doc decides against the body; an operator that
/// cannot resolve its cause is refused by name. `apply = false` is a preview.
pub fn heal_file(path: &Path, apply: bool) -> Result<HealReport, String> {
    let original = std::fs::read_to_string(path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let mut report = HealReport::default();
    // Every repair is computed from the original, then applied in one pass:
    // reverse source order, so a line number computed on the original stays
    // valid while earlier repairs are still pending. The file is written once
    // and verified as a unit, or restored as a unit.
    enum Action {
        Derived(usize, String, String),
        DocSide(rheo_read::contracts::LocatedFunction, String),
    }
    let mut actions: Vec<Action> = Vec::new();
    let located_all = rheo_read::contracts::located_in(path, &original);
    for located in located_all {
        let Some(contract) = rheo_reason::contract::derived_contract(&original, &located.name)
        else {
            report.refused.push((
                located.name.clone(),
                "no_operator: the body states no readable contract".to_string(),
            ));
            continue;
        };
        let sentence = rheo_reason::contract::derived_sentence(&contract);
        let fn_line = located
            .fn_cite
            .rsplit_once(':')
            .and_then(|(_, line)| line.parse::<usize>().ok())
            .unwrap_or(1);
        if !rheo_reason::contract::has_return_cue(&located.doc) {
            if !rheo_reason::contract::has_judgeable_return_predicate(&sentence) {
                report.refused.push((
                    located.name.clone(),
                    "no_operator: the derived sentence is outside the checker".to_string(),
                ));
                continue;
            }
            let worded = [
                "greater than or equal to",
                "less than or equal to",
                "greater than",
                "less than",
                "equal to",
                "not equal to",
                "is present",
                "is not present",
                "is empty",
                "is not empty",
            ]
            .iter()
            .any(|phrase| sentence.contains(phrase));
            if !worded || rheo_reason::contract::is_echo(&sentence, &original, &located.name) {
                report.refused.push((
                    located.name.clone(),
                    "echo: only a worded condition is a judgment".to_string(),
                ));
                continue;
            }
            actions.push(Action::Derived(
                fn_line.saturating_sub(1),
                located.name.clone(),
                sentence,
            ));
            continue;
        }
        match rheo_reason::contract::doc_matches_derived(&located.doc, &original, &located.name) {
            Some(true) => {
                report.refused.push((
                    located.name.clone(),
                    "no_operator: the doc already agrees with the body".to_string(),
                ));
            }
            Some(false) => {
                actions.push(Action::DocSide(located.clone(), sentence));
            }
            None => {
                report.refused.push((
                    located.name.clone(),
                    "no_operator: the doc states no comparable fact".to_string(),
                ));
            }
        }
    }
    if !apply {
        for action in &actions {
            match action {
                Action::Derived(_, name, _) => {
                    report.repaired.push((name.clone(), RepairKind::DerivedDoc))
                }
                Action::DocSide(located, _) => report.candidates.push(located.name.clone()),
            }
        }
        return Ok(report);
    }
    if actions.is_empty() {
        return Ok(report);
    }
    let mut working = original.clone();
    // Reverse source order keeps the pending line numbers valid.
    actions.sort_by_key(|action| match action {
        Action::Derived(line, _, _) => *line,
        Action::DocSide(located, _) => located.fn_cite
            .rsplit_once(':')
            .and_then(|(_, line)| line.parse::<usize>().ok())
            .unwrap_or(0),
    });
    for action in actions.iter().rev() {
        match action {
            Action::Derived(line, _, sentence) => {
                working = insert_doc_lines(
                    &working,
                    &[(line.saturating_sub(0), String::new(), sentence.clone())],
                );
            }
            Action::DocSide(located, sentence) => {
                let Some(updated) = replace_return_line(&working, located, sentence) else {
                    report.refused.push((
                        located.name.clone(),
                        "no_operator: the doc block has no return sentence".to_string(),
                    ));
                    continue;
                };
                working = updated;
            }
        }
    }
    std::fs::write(path, &working)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    // Verify as a unit: every repaired doc must now decide against its body,
    // and none may be an echo.
    let reread = std::fs::read_to_string(path)
        .map_err(|error| format!("{}: {error}", path.display()))?;
    let located_now = rheo_read::contracts::located_in(path, &reread);
    let mut failed = Vec::new();
    for action in &actions {
        let name = match action {
            Action::Derived(_, name, _) => name.clone(),
            Action::DocSide(located, _) => located.name.clone(),
        };
        let doc = located_now
            .iter()
            .find(|one| one.name == name)
            .map(|one| one.doc.clone())
            .unwrap_or_default();
        if rheo_reason::contract::doc_matches_derived(&doc, &reread, &name) != Some(true) {
            failed.push(name);
        }
    }
    if !failed.is_empty() {
        std::fs::write(path, &original)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        for name in failed {
            report
                .refused
                .push((name, "rejected: the rewritten doc does not decide".to_string()));
        }
        return Ok(report);
    }
    for action in &actions {
        match action {
            Action::Derived(_, name, _) => {
                report.repaired.push((name.clone(), RepairKind::DerivedDoc))
            }
            Action::DocSide(located, _) => {
                report.repaired.push((located.name.clone(), RepairKind::DocSide))
            }
        }
    }
    Ok(report)
}

/// Apply the derived sentence to every file under `dir` (a crate root). The
/// caller gates the crate's suite and owns the backup (git). Returns
/// `(file, functions)` for each file that changed.
pub fn apply_derived_doc_tree(dir: &Path) -> Result<Vec<(PathBuf, Vec<String>)>, String> {
    let mut changed = Vec::new();
    for file in rheo_read::contracts::rust_files(dir) {
        if let Ok(names) = apply_derived_doc(&file)
            && !names.is_empty()
        {
            changed.push((file, names));
        }
    }
    Ok(changed)
}

/// Names of documented functions in the file whose comments drift.
pub fn drifted_functions(file: &Path) -> Result<Vec<String>, String> {
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(drifted_in(&text, file))
}

/// Batch comment repair: every drifting descriptor in the file, repaired in
/// memory in file order, with one combined diff and the full after text.
/// File-top (`//!`) drift has no single body sentence to rewrite from and is
/// not batched; per-function prompts name it.
pub fn comments_fix(file: &Path) -> Result<CommentFix, String> {
    let original =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let names = drifted_in(&original, file);
    if names.is_empty() {
        return Err(format!("no drift in {}", file.display()));
    }
    let mut cur = original.clone();
    for name in &names {
        cur = comment_fix_text(file, name, &cur)?.after;
    }
    Ok(CommentFix {
        diff: unified_diff(file, &original, &cur),
        after: cur,
    })
}

/// Batch comment repair preview: every drifting descriptor in the file,
/// repaired in memory in file order, as one combined diff. Nothing writes.
pub fn comments_fix_preview(file: &Path) -> Result<String, String> {
    comments_fix(file).map(|fix| fix.diff)
}

/// Whether every repaired descriptor in `text` proves the body's laws.
pub fn comments_fix_holds(file: &Path, names: &[String], text: &str) -> Result<(), String> {
    let mut probe = DriftReport::default();
    for name in names {
        if let Ok(located) = locate_one_text(text, file, name) {
            let claims = doc_claims(&located.doc.replace('\n', " "), &located.doc_cite, Some(name));
            if let Ok((_, body)) = body_sentence(text, name) {
                let body_pred = rheo_reason::contract::returned_predicate(text, name);
                judge_claims(
                    name,
                    &located.doc_cite,
                    &located.fn_cite,
                    &claims,
                    &body,
                    body_pred.as_ref().map(|(t, _)| t.as_str()),
                    "no_claims",
                    "claim_bearing",
                    "no_flow".to_string(),
                    &mut probe,
                );
            }
        }
    }
    let proven: BTreeSet<&str> = probe
        .proofs
        .iter()
        .map(|proof| proof.name.as_str())
        .collect();
    let unproven: Vec<&String> = names
        .iter()
        .filter(|name| !proven.contains(name.as_str()))
        .collect();
    if !unproven.is_empty() {
        return Err(format!(
            "repaired comments do not all hold ({})",
            unproven
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    Ok(())
}

/// Apply the batch comment repair atomically: one write of the fully
/// repaired text, every repaired descriptor re-judged to a proof, or the
/// original file restored. Returns the backup path.
pub fn apply_comments_fix(file: &Path) -> Result<PathBuf, String> {
    let original =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    let names = drifted_in(&original, file);
    if names.is_empty() {
        return Err(format!("no drift in {}", file.display()));
    }
    let fix = comments_fix(file)?;
    comments_fix_holds(file, &names, &fix.after)?;
    let backup = file.with_extension("rs.rheo-backup");
    std::fs::write(&backup, &original).map_err(|error| format!("{}: {error}", backup.display()))?;
    std::fs::write(file, &fix.after).map_err(|error| format!("{}: {error}", file.display()))?;
    Ok(backup)
}

/// One citation that would dangle if a function were removed (P6.4
/// counterfactual inquiry): the statement is hypothetical by construction —
/// it names spans that mention the function, never a proven consequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImpactCitation {
    pub kind: &'static str,
    pub cite: String,
    pub detail: String,
}

/// How a call site consumes the returned value. The class rides the exact
/// reference detail (the compiler's reference index); a global name grep is
/// invalid, because `contains`, `insert`, and `install` collide with std and
/// other names (measured: 35 "conflicts" in `crates` were collisions).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Usage {
    Condition,
    Value,
    Discard,
    Unwrap,
    Other,
}

/// A `use`/`pub use` reference names the function; it does not call it and
/// cannot consume a returned value. A re-export is a membrane fact, not an
/// environment use (measured: `enfold` was reported `unobserved` from its
/// `pub use ... enfold as enfold_arms` line).
pub fn is_import(detail: &str) -> bool {
    let line = detail.trim_start();
    line.starts_with("use ") || line.starts_with("pub use ")
}

/// Classify one exact-reference detail line. A line that both binds and ends
/// with `;` is a value; an unwrap is reported before any binding.
pub fn usage_of(line: &str) -> Usage {
    let line = line.trim();
    if line.contains(".unwrap(") || line.contains(".expect(") {
        return Usage::Unwrap;
    }
    let condition = line.starts_with("if ")
        || line.starts_with("while ")
        || line.starts_with('!')
        || line.contains("&&")
        || line.contains("||")
        || line.contains("matches!")
        || line.contains("assert!")
        || line.contains("assert_eq!")
        || line.contains("assert_ne!")
        || line.contains(" == ")
        || line.contains(" != ")
        || line.contains(" <= ")
        || line.contains(" >= ")
        || line.contains(".is_some_and")
        || line.contains(".then(");
    if condition {
        return Usage::Condition;
    }
    if line.contains(" = ") || line.starts_with("return ") || line.contains("=>") {
        return Usage::Value;
    }
    if line.ends_with(';') {
        return Usage::Discard;
    }
    Usage::Other
}

/// The index of the `)` that closes the call to `name`, respecting string and
/// char literals. A call whose close is followed by `;` is a statement; a call
/// inside an outer call or a binding hands its value on.
fn call_close(line: &str, name: &str) -> Option<usize> {
    let needle = format!("{name}(");
    let mut from = 0;
    while let Some(at) = line[from..].find(&needle) {
        let at = from + at;
        let before = line[..at].chars().next_back();
        if before.is_some_and(|ch| ch.is_alphanumeric() || ch == '_') {
            from = at + 1;
            continue;
        }
        let open = at + needle.len() - 1;
        let mut depth = 0i32;
        let mut quote: Option<char> = None;
        let mut escaped = false;
        for (offset, ch) in line[open..].char_indices() {
            let at = open + offset;
            if let Some(open_quote) = quote {
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == open_quote {
                    quote = None;
                }
                continue;
            }
            match ch {
                '"' | '\'' => quote = Some(ch),
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(at);
                    }
                }
                _ => {}
            }
        }
        return None;
    }
    None
}

/// How the call to `name` consumes the returned value. `usage_of` reads the
/// line; this reads the call's end, so `outer(inner())` is not a discard and a
/// binding is not a statement. A test assertion is an observation.
pub fn call_usage(line: &str, name: &str) -> Usage {
    let trimmed = line.trim();
    if trimmed.contains(".unwrap(") || trimmed.contains(".expect(") {
        return Usage::Unwrap;
    }
    let condition = trimmed.starts_with("if ")
        || trimmed.starts_with("while ")
        || trimmed.starts_with('!')
        || trimmed.contains("&&")
        || trimmed.contains("||")
        || trimmed.contains("matches!")
        || trimmed.contains("assert!")
        || trimmed.contains("assert_eq!")
        || trimmed.contains("assert_ne!")
        || trimmed.contains(" == ")
        || trimmed.contains(" != ")
        || trimmed.contains(" <= ")
        || trimmed.contains(" >= ")
        || trimmed.contains(".is_some_and")
        || trimmed.contains(".then(");
    if condition {
        return Usage::Condition;
    }
    if trimmed.contains(" = ") || trimmed.starts_with("return ") || trimmed.contains("=>") {
        return Usage::Value;
    }
    match call_close(trimmed, name) {
        Some(close) if trimmed[close + 1..].trim_start().starts_with(';') => Usage::Discard,
        Some(_) => Usage::Value,
        None => usage_of(trimmed),
    }
}

/// The usage census over a graph's exact callers: how each call site consumes
/// the returned value. This is the first witness of a function's intention,
/// and the denominator is the exact caller count.
pub fn usage_census(graph: &OperationGraph) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for node in &graph.operations {
        // A lexical caller is a labelled fallback, not the exact witness; a
        // name match is invalid (measured: contains/insert collisions).
        if !node.edges_exact {
            continue;
        }
        let name = node.name.rsplit('.').next().unwrap_or(&node.name);
        for caller in &node.callers {
            if is_import(&caller.detail) {
                continue;
            }
            let key = match call_usage(&caller.detail, name) {
                Usage::Condition => "condition",
                Usage::Value => "value",
                Usage::Discard => "discard",
                Usage::Unwrap => "unwrap",
                Usage::Other => "other",
            };
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    counts
}

/// A bool-returning contract whose exact callers discard or unwrap the value.
/// A review item, not a finding: a bool may be bound, and a discard may belong
/// to a side-effecting call. Two citations: the operation and the call site.
pub fn usage_review(graph: &OperationGraph) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for node in &graph.operations {
        if !node.edges_exact {
            continue;
        }
        let Some(contract) = &node.contract else {
            continue;
        };
        if contract.law != "condition" {
            continue;
        }
        let name = node.name.rsplit('.').next().unwrap_or(&node.name);
        for caller in &node.callers {
            if is_import(&caller.detail) {
                continue;
            }
            if matches!(call_usage(&caller.detail, name), Usage::Discard | Usage::Unwrap) {
                out.push((node.id.clone(), caller.cite.clone()));
            }
        }
    }
    out
}

/// A job-label function whose exact callers are all conditions and whose body
/// returns a predicate. The inferred intention is `returns true when <body>`;
/// it is a **Hypothesis** with its citation set, never `judged`: the doc is
/// silent, and a usage class is a witness, not an oracle.
pub fn predicate_candidates(graph: &OperationGraph) -> Vec<(String, usize, String)> {
    let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
    let mut out = Vec::new();
    for node in &graph.operations {
        if node.contract.is_some() || node.name.is_empty() || node.callers.is_empty() {
            continue;
        }
        if !node
            .callers
            .iter()
            .all(|caller| usage_of(&caller.detail) == Usage::Condition)
        {
            continue;
        }
        let path = PathBuf::from(&node.file);
        let source = texts
            .entry(path.clone())
            .or_insert_with(|| std::fs::read_to_string(&path).unwrap_or_default());
        if let Some(contract) = rheo_reason::contract::derived_contract(source, &node.name)
            && contract.kind == "predicate"
        {
            out.push((
                node.id.clone(),
                node.callers.len(),
                contract.condition,
            ));
        }
    }
    out
}

/// An example a covering test asserts about a predicate: the call site and
/// whether it asserts the true or the false case. The example is `Observed`;
/// the universal predicate remains a `Hypothesis` (decision 0208).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedExample {
    pub cite: String,
    pub positive: bool,
}

/// The asserted examples of a predicate candidate. Only a boolean assertion
/// counts: `assert!(f(x))`, `assert!(!f(x))`, `assert_eq!(f(x), true/false)`,
/// `assert_ne!(f(x), true/false)`. A test line that merely calls the function
/// is not an example, and a non-boolean comparison is not a predicate example.
pub fn predicate_examples(graph: &OperationGraph, id: &str) -> Vec<ObservedExample> {
    let Some(node) = graph.operations.iter().find(|node| node.id == id) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for test in &node.tests {
        let detail = test.detail.trim();
        if !(detail.contains("assert!") || detail.contains("debug_assert")) {
            continue;
        }
        let negative = if let Some(at) = detail.find("assert!(!") {
            // `assert!(!f(..))` is the false case; the space variant is the
            // common one.
            let _ = at;
            true
        } else if detail.contains("assert_eq!") {
            detail.contains(", false)")
        } else if detail.contains("assert_ne!") {
            detail.contains(", true)")
        } else {
            false
        };
        // A comparison against a non-boolean is not a predicate example.
        if detail.contains("assert_eq!") && !detail.contains(", true)") && !detail.contains(", false)") {
            continue;
        }
        if detail.contains("assert_ne!") && !detail.contains(", true)") && !detail.contains(", false)") {
            continue;
        }
        out.push(ObservedExample {
            cite: test.cite.clone(),
            positive: !negative,
        });
    }
    out
}

/// The type of the nearest `impl` above a function definition. A free
/// function has no owner (`""`).
fn impl_owner(text: &str, name: &str) -> String {
    let mut owner = String::new();
    let mut depth = 0i32;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if depth == 0 && trimmed.starts_with("impl") {
            owner = impl_type(trimmed);
        }
        if depth == 0 && defines(line, name) {
            return owner;
        }
        depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
    }
    owner
}

/// The type named by an `impl` header: `impl<T> Multivector<T, S>` -> the
/// `Multivector`. A trait impl names the trait's type argument when present
/// (`impl Add for Foo` -> `Foo`), else the trait itself.
fn impl_type(header: &str) -> String {
    let rest = header.trim_start_matches("impl").trim_start();
    // Strip a generic parameter list on the impl itself.
    let rest = if let Some(after) = rest.strip_prefix('<') {
        match after.find('>') {
            Some(end) => after[end + 1..].trim_start(),
            None => rest,
        }
    } else {
        rest
    };
    let rest = match rest.find(" for ") {
        Some(at) => rest[at + 5..].trim_start(),
        None => rest,
    };
    rest.chars()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
        .collect()
}

/// Does the text before a call prove it targets this owner's function? A bare
/// call, `Self::`/`self::`, or an owner-qualified path (`Multivector::`) does;
/// another type's path or another receiver's method does not.
fn target_is_receiver(before: &str, owner: &str, bindings: &BTreeMap<String, String>) -> bool {
    let before = before.trim_end();
    if let Some(qualifier) = before.strip_suffix("::") {
        let segment = path_segment(qualifier);
        return segment == "Self"
            || segment == "self"
            || (!owner.is_empty() && segment == owner);
    }
    if let Some(receiver) = before.strip_suffix('.') {
        let receiver = receiver.trim();
        if receiver.ends_with("self") || receiver.ends_with("Self") {
            return true;
        }
        // `v.foo()` is this function only when the file states `v`'s type and
        // it is the owner. An inferred binding (`let v = other.into()`) stays
        // unresolved: a guess is not a caller.
        return receiver
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '_')
            && !owner.is_empty()
            && bindings.get(receiver).is_some_and(|ty| ty == owner);
    }
    true
}

/// The last path segment, with a generic argument list removed:
/// `Multivector::<f64, Euclidean3>` -> `Multivector`. A bare `Multivector`
/// stays as is.
fn path_segment(qualifier: &str) -> &str {
    let mut text = qualifier.trim_end();
    if text.ends_with('>') {
        let mut depth = 0i32;
        for (at, ch) in text.char_indices().rev() {
            match ch {
                '>' => depth += 1,
                '<' => {
                    depth -= 1;
                    if depth == 0 {
                        text = text[..at].trim_end();
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    // `Multivector::<f64>` -> `Multivector`: the generics leave the path
    // separator behind.
    let text = text.trim_end_matches("::").trim_end();
    let start = text
        .rfind(|ch: char| !(ch.is_alphanumeric() || ch == '_'))
        .map(|at| at + 1)
        .unwrap_or(0);
    &text[start..]
}

/// Bindings whose type the file states: `let v: Owner = ...`,
/// `let v = Owner::...`, `let v = Owner { .. }`, `let v = Owner(...)`.
/// These are the receivers a method call can be proven on without type
/// inference.
fn binding_types(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix("let ") else {
            continue;
        };
        let rest = rest.strip_prefix("mut ").unwrap_or(rest).trim_start();
        let name: String = rest
            .chars()
            .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
            .collect();
        if name.is_empty() {
            continue;
        }
        let after = rest[name.len()..].trim_start();
        if let Some(declared) = after.strip_prefix(':') {
            let ty = type_name(declared);
            if !ty.is_empty() {
                out.insert(name, ty);
                continue;
            }
        }
        let Some(eq) = after.find('=') else {
            continue;
        };
        let expr = after[eq + 1..].trim_start();
        let ty: String = expr
            .chars()
            .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
            .collect();
        let tail = expr[ty.len()..].trim_start();
        if !ty.is_empty()
            && (tail.starts_with("::") || tail.starts_with('{') || tail.starts_with('('))
        {
            out.insert(name, ty);
        }
    }
    out
}

/// The type named by a declaration tail: `&mut Multivector<T>` ->
/// `Multivector`; a lifetime or reference is stripped.
fn type_name(text: &str) -> String {
    let mut chars = text.trim_start().chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch == '&' || ch.is_whitespace() {
            chars.next();
        } else if ch == '\'' {
            // Skip a lifetime.
            chars.next();
            while let Some(&ch) = chars.peek() {
                if ch.is_alphanumeric() || ch == '_' {
                    chars.next();
                } else {
                    break;
                }
            }
        } else {
            break;
        }
    }
    let rest: String = chars.collect();
    rest.chars()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
        .collect()
}

/// Does a contract citation name this node's file? A cite is `path:line`
/// (optionally ` (unfolded callee)`); the graph's file is a path. The paths
/// are equal, or one is a suffix of the other when one side is root-relative.
fn same_source(cite: &str, file: &str) -> bool {
    if file.is_empty() {
        // A node with no resolved file cannot claim a contract: an empty
        // suffix matches every path, which would join one row to many nodes.
        return false;
    }
    // The two sides spell the same path differently (`./crates/x.rs` from
    // the crawl, `/abs/crates/x.rs` from the locator): normalize `.` segments
    // before comparing, or the join silently misses.
    fn norm(path: &str) -> String {
        let mut out = path.to_string();
        while let Some(rest) = out.strip_prefix("./") {
            out = rest.to_string();
        }
        out.replace("/./", "/")
    }
    let path = cite.split(" (").next().unwrap_or(cite);
    let path = match path.rfind(':') {
        Some(at) if path[at + 1..].chars().all(|ch| ch.is_ascii_digit()) => &path[..at],
        _ => path,
    };
    let (path, file) = (norm(path), norm(file));
    path == file
        || path.ends_with(&format!("/{file}"))
        || file.ends_with(&format!("/{path}"))
}

fn crate_root_of(file: &Path) -> PathBuf {
    let mut current = file.parent().map(|p| p.to_path_buf());
    for _ in 0..6 {
        let Some(dir) = current else { break };
        if dir.join("Cargo.toml").is_file() {
            return dir;
        }
        current = dir.parent().map(|p| p.to_path_buf());
    }
    file.parent().map(|p| p.to_path_buf()).unwrap_or_default()
}

/// What would break if `name` in `file` were removed: its descriptor doc,
/// every caller site, and every covering-test mention in the crate, each
/// cited. Name search is word-boundary exact (`recheck(` does not cite
/// `check`); the definition line itself is not a citation.
pub fn removal_impact(file: &Path, name: &str) -> Result<Vec<ImpactCitation>, String> {
    let root = crate_root_of(file);
    let texts = crate_texts(&root);
    removal_impact_with(&texts, file, name)
}

/// The crate's Rust files, read once: a graph over N operations must not read
/// the whole tree N times.
fn crate_texts(root: &Path) -> BTreeMap<PathBuf, String> {
    rheo_read::contracts::rust_files(root)
        .into_iter()
        .filter_map(|path| {
            std::fs::read_to_string(&path)
                .ok()
                .map(|text| (path, text))
        })
        .collect()
}

/// The file's text from the crate map, exact or by path suffix (the graph's
/// node path and the scan's path can differ by a root prefix).
fn cached_text<'a>(texts: &'a BTreeMap<PathBuf, String>, file: &Path) -> Option<&'a String> {
    texts.get(file).or_else(|| {
        texts
            .iter()
            .find(|(path, _)| path.ends_with(file) || file.ends_with(path))
            .map(|(_, text)| text)
    })
}

/// One call site: the file, the line index, the byte offset of the identifier
/// before `(`, and the line itself.
struct CallSite {
    path: PathBuf,
    line: usize,
    at: usize,
    text: String,
    /// The site is a test: under `tests/` or after a `#[cfg(test)]` module in
    /// its file. Computed once when the index is built, not per lookup.
    test: bool,
}

/// Every call site in a crate, indexed by callee name. The per-operation
/// caller scan used to walk every file of the crate; one pass over the crate
/// builds this, and a lookup is O(1) plus the name's own sites.
#[derive(Default)]
pub struct CallIndex {
    sites: BTreeMap<String, Vec<CallSite>>,
}

/// Build the call-site index for a crate already in memory.
pub fn call_index(texts: &BTreeMap<PathBuf, String>) -> CallIndex {
    let mut sites: BTreeMap<String, Vec<CallSite>> = BTreeMap::new();
    for (path, text) in texts {
        let test_from = text
            .lines()
            .position(|line| line.trim_start().starts_with("#[cfg(test)]"));
        let in_tests_dir = path.components().any(|part| part.as_os_str() == "tests");
        for (line, content) in text.lines().enumerate() {
            let trimmed = content.trim_start();
            if trimmed.starts_with("//") || trimmed.starts_with('*') {
                continue;
            }
            for (name, at) in call_identifiers(content) {
                sites.entry(name.to_string()).or_default().push(CallSite {
                    path: path.clone(),
                    line,
                    at,
                    text: content.to_string(),
                    test: in_tests_dir || test_from.is_some_and(|from| line >= from),
                });
            }
        }
    }
    CallIndex { sites }
}

/// Per-file receiver bindings, built once per crate: rebuilding them for every
/// operation is O(operations x files) and made a 912-function crate
/// intractable.
pub fn crate_bindings(texts: &BTreeMap<PathBuf, String>) -> BTreeMap<PathBuf, BTreeMap<String, String>> {
    texts
        .iter()
        .map(|(path, text)| (path.clone(), binding_types(text)))
        .collect()
}

/// `removal_impact` over a crate already in memory.
pub fn removal_impact_with(
    texts: &BTreeMap<PathBuf, String>,
    file: &Path,
    name: &str,
) -> Result<Vec<ImpactCitation>, String> {
    let bindings = crate_bindings(texts);
    let index = call_index(texts);
    removal_impact_indexed(texts, &bindings, &index, file, name)
}

/// `removal_impact` with the per-file bindings and the call-site index already
/// built.
pub fn removal_impact_indexed(
    texts: &BTreeMap<PathBuf, String>,
    bindings: &BTreeMap<PathBuf, BTreeMap<String, String>>,
    index: &CallIndex,
    file: &Path,
    name: &str,
) -> Result<Vec<ImpactCitation>, String> {
    let text = cached_text(texts, file)
        .ok_or_else(|| format!("{} is not a read file", file.display()))?;
    if rheo_reason::code_source::function_slice(text, name).is_none() {
        return Err(format!("`{name}` is not a function in {}", file.display()));
    }
    let mut out: Vec<ImpactCitation> = Vec::new();
    if let Ok(located) = locate_one_text(text, file, name) {
        out.push(ImpactCitation {
            kind: "doc",
            cite: located.doc_cite,
            detail: "descriptor comment states laws about this function".to_string(),
        });
    }
    // The owning type of the definition: a call qualified by another type
    // (`Blade::basis_vector`) or a method on another receiver (`mv.set`) is a
    // different operation, not a caller of this one.
    let owner = impl_owner(text, name);
    let empty = BTreeMap::new();
    for site in index
        .sites
        .get(name)
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        // The definition line names the function; it is not a call.
        if defines(&site.text, name) {
            continue;
        }
        let before = &site.text[..site.at];
        let site_bindings = bindings.get(&site.path).unwrap_or(&empty);
        if !target_is_receiver(before, &owner, site_bindings) {
            continue;
        }
        let kind = if site.test {
            "test"
        } else {
            "call"
        };
        out.push(ImpactCitation {
            kind,
            cite: format!("{}:{}", site.path.display(), site.line + 1),
            detail: site.text.trim().chars().take(120).collect(),
        });
        if out.len() >= 400 {
            break;
        }
    }
    let rank = |kind: &str| match kind {
        "doc" => 0,
        "call" => 1,
        _ => 2,
    };
    out.sort_by_key(|a| (rank(a.kind), a.cite.clone()));
    Ok(out)
}

#[cfg(test)]
mod tests {
    /// The covering test for `count_kinds`: the two-pass counts the fusion law
    /// (S2.1b) rewrites to one pass.
    #[test]
    fn count_kinds_counts_callers_and_tests() {
        use super::{count_kinds, ImpactCitation};
        let cite = |kind: &'static str| ImpactCitation {
            kind,
            cite: "src/lib.rs:1".to_string(),
            detail: String::new(),
        };
        let cites = vec![cite("call"), cite("test"), cite("call"), cite("guard")];
        assert_eq!(count_kinds(&cites), (2, 1));
        assert_eq!(count_kinds(&[]), (0, 0));
    }

    /// A configuration-judged operation is proved, carries the configuration
    /// its path declares, and is counted beside — never inside — the exact
    /// `judged_in_context` number.
    #[test]
    fn a_configuration_judged_operation_is_reported_beside_the_exact_count() {
        use super::{ImpactCitation, OperationContract, OperationGraph, OperationNode};
        let node = |configuration: Option<&str>, verdict: &'static str| OperationNode {
            id: "memchr::find_raw".to_string(),
            file: "src/arch/aarch64/neon/memchr.rs".to_string(),
            name: "find_raw".to_string(),
            contract: Some(OperationContract {
                verdict,
                doc: "doc".to_string(),
                body: "body".to_string(),
                law: "guard".to_string(),
            }),
            configuration: configuration.map(str::to_string),
            configured_callers: vec![ImpactCitation {
                kind: "cfg",
                cite: "src/arch/aarch64/neon/memchr.rs:9".to_string(),
                detail: "let i = find_raw(h, n);".to_string(),
            }],
            ..Default::default()
        };
        let graph = OperationGraph {
            operations: vec![node(Some("target_arch = \"aarch64\""), "proved")],
        };
        assert_eq!(graph.configured_in_context(), 1);
        assert_eq!(graph.judged_in_context(), 0, "cfg callers are not exact");
        assert_eq!(
            graph.configurations().get("target_arch = \"aarch64\""),
            Some(&1)
        );
        let unconfigured = OperationGraph {
            operations: vec![node(None, "proved")],
        };
        assert_eq!(unconfigured.configured_in_context(), 0);
        let refused = OperationGraph {
            operations: vec![node(Some("target_arch = \"aarch64\""), "refused")],
        };
        assert_eq!(refused.configured_in_context(), 0, "a refusal is not a judgment");
    }

    use super::*;
    use rheo_read::contracts::{ContractFinding, ContractProof, ContractRefusal};

    fn citation(kind: &'static str, cite: &str) -> ImpactCitation {
        ImpactCitation {
            kind,
            cite: cite.to_string(),
            detail: String::new(),
        }
    }

    fn one_node() -> OperationGraph {
        OperationGraph {
            operations: vec![OperationNode {
                id: "src/lib.rs::first".to_string(),
                file: "src/lib.rs".to_string(),
                name: "first".to_string(),
                doc_cites: vec!["src/lib.rs:1".to_string()],
                ..Default::default()
            }],
        }
    }

    fn proof() -> ContractProof {
        ContractProof {
            name: "first".to_string(),
            doc: "src/lib.rs:1".to_string(),
            body: "src/lib.rs:2".to_string(),
            law: "guard".to_string(),
        }
    }

    /// A field and a method may share a name: the method symbol must win, or
    /// the method's "callers" are the field's reads (measured on
    /// `States::complementary`, where the field was chosen first).
    #[test]
    fn a_callable_symbol_wins_over_a_field_of_the_same_name() {
        let table = vec![
            ("complementary".to_string(), 44u32, 4u32, 8u32), // field
            ("complementary".to_string(), 134, 11, 6),        // method
            ("other".to_string(), 1, 1, 12),
        ];
        let chosen = choose_symbol(&table, "complementary").expect("a symbol");
        assert_eq!(chosen.1, 134, "the method must win: {chosen:?}");
        assert_eq!(chosen.3, 6);
        assert!(choose_symbol(&table, "missing").is_none());
        assert_eq!(callable_kind(6), 0);
        assert_eq!(callable_kind(12), 0);
        assert_eq!(callable_kind(5), 1);
        assert_eq!(callable_kind(8), 2);
    }

    #[test]
    #[ignore = "LSP corpus: needs rust-analyzer and a few seconds of indexing"]
    fn exact_callers_are_the_compiler_reference_index() {
        if std::process::Command::new("rust-analyzer")
            .arg("--version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|status| !status.success())
            .unwrap_or(true)
        {
            eprintln!("skip: rust-analyzer not found");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rheo-lsp-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"lsptest\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        let lib = src.join("lib.rs");
        std::fs::write(
            &lib,
            "/// A doc that mentions target() in prose.\npub fn target() {}\n\npub fn user() {\n    target();\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn uses_target() {\n        target();\n    }\n}\n",
        )
        .unwrap();
        let mut graph = OperationGraph {
            operations: vec![OperationNode {
                id: format!("{}::target", lib.display()),
                file: lib.display().to_string(),
                name: "target".to_string(),
                contract: Some(OperationContract {
                    verdict: "proved",
                    doc: format!("{}:1", lib.display()),
                    body: format!("{}:2", lib.display()),
                    law: "guard".to_string(),
                }),
                ..Default::default()
            }],
        };
        let exact = exact_callers(&mut graph, &dir).expect("a server");
        assert_eq!(exact, 1, "one operation with a caller");
        let node = &graph.operations[0];
        assert_eq!(node.callers.len(), 1, "{:?}", node.callers);
        assert_eq!(node.tests.len(), 1, "{:?}", node.tests);
        assert!(
            node.callers
                .iter()
                .all(|caller| !caller.detail.contains("in prose")),
            "the language server never cites a doc line"
        );
    }

    #[test]
    fn a_stated_receiver_and_a_generic_path_are_callers() {
        let dir = std::env::temp_dir().join(format!("rheo-recv-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"recv\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        let lib = src.join("lib.rs");
        std::fs::write(
            &lib,
            "pub struct Blade;\npub struct Multivector<T> { value: T }\n\nimpl<T> Multivector<T> {\n    pub fn scale(&self) {}\n}\n\nfn use_it() {\n    let v: Multivector<f64> = Multivector { value: 1.0 };\n    v.scale();\n    let b: Blade = Blade;\n    b.scale();\n    Multivector::<f64>::scale(&v);\n}\n",
        )
        .unwrap();
        let impact = removal_impact(&lib, "scale").expect("a function");
        let calls: Vec<_> = impact.iter().filter(|cite| cite.kind == "call").collect();
        // `v.scale()` (v is stated Multivector) and `Multivector::<f64>::scale`
        // are callers; `b.scale()` (Blade) is not.
        assert_eq!(calls.len(), 2, "{impact:?}");
        assert!(calls.iter().any(|call| call.detail.contains("v.scale()")));
        assert!(calls.iter().any(|call| call.detail.contains("Multivector::<f64>::scale")));
        assert!(calls.iter().all(|call| !call.detail.contains("b.scale()")));
    }

    #[test]
    #[ignore = "corpus heal: set RHEO_HEAL_DIR"]
    fn the_repair_queue_over_a_tree() {
        let Ok(dir) = std::env::var("RHEO_HEAL_DIR") else {
            eprintln!("skip: no RHEO_HEAL_DIR");
            return;
        };
        let mut repaired = 0usize;
        let mut candidates = 0usize;
        let mut refused: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for file in rheo_read::contracts::rust_files(Path::new(&dir)) {
            let apply = std::env::var_os("RHEO_HEAL_APPLY").is_some();
            let Ok(report) = heal_file(&file, apply) else {
                continue;
            };
            repaired += report.repaired.len();
            candidates += report.candidates.len();
            for (_, reason) in report.refused {
                let class = reason.split(':').next().unwrap_or("other").to_string();
                *refused.entry(class).or_default() += 1;
            }
        }
        eprintln!("HEAL repaired={repaired} candidates={candidates} refused={refused:?}");
    }

    #[test]
    #[ignore = "corpus apply: set RHEO_DOC_APPLY_DIR"]
    fn derived_doc_apply_for_a_tree() {
        let Ok(dir) = std::env::var("RHEO_DOC_APPLY_DIR") else {
            eprintln!("skip: no RHEO_DOC_APPLY_DIR");
            return;
        };
        match apply_derived_doc_tree(Path::new(&dir)) {
            Ok(changed) => {
                for (file, names) in &changed {
                    eprintln!("APPLIED {} -> {names:?}", file.display());
                }
                eprintln!("APPLIED files={}", changed.len());
            }
            Err(reason) => eprintln!("apply refused: {reason}"),
        }
    }

    #[test]
    #[ignore = "corpus apply: set RHEO_DOC_APPLY_FILE"]
    fn derived_doc_apply_for_a_file() {
        let Ok(path) = std::env::var("RHEO_DOC_APPLY_FILE") else {
            eprintln!("skip: no RHEO_DOC_APPLY_FILE");
            return;
        };
        match apply_derived_doc(Path::new(&path)) {
            Ok(names) => eprintln!("APPLIED {} -> {:?}", path, names),
            Err(reason) => eprintln!("apply refused: {reason}"),
        }
    }

    #[test]
    #[ignore = "corpus preview: set RHEO_DOC_PREVIEW_FILE"]
    fn derived_doc_preview_for_a_file() {
        let Ok(path) = std::env::var("RHEO_DOC_PREVIEW_FILE") else {
            eprintln!("skip: no RHEO_DOC_PREVIEW_FILE");
            return;
        };
        match derived_doc_preview(Path::new(&path)) {
            Ok(diff) => eprintln!("{diff}"),
            Err(reason) => eprintln!("preview refused: {reason}"),
        }
    }

    #[test]
    fn the_repair_queue_heals_a_missing_contract_and_refuses_a_mutant() {
        let dir = std::env::temp_dir().join(format!("rheo-heal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp");
        // A body that states a readable contract and a doc that states none.
        let good = dir.join("good.rs");
        std::fs::write(
            &good,
            "/// Counts numbers.\npub fn looks_like(lower: &str) -> bool {\n    count_numbers(lower) >= 2\n}\n",
        )
        .unwrap();
        let preview = heal_file(&good, false).expect("preview");
        assert_eq!(preview.repaired.len(), 1, "{preview:?}");
        assert_eq!(preview.repaired[0].1, RepairKind::DerivedDoc);
        assert_eq!(
            std::fs::read_to_string(&good).unwrap(),
            "/// Counts numbers.\npub fn looks_like(lower: &str) -> bool {\n    count_numbers(lower) >= 2\n}\n",
            "a preview writes nothing"
        );
        let applied = heal_file(&good, true).expect("apply");
        assert_eq!(applied.repaired.len(), 1, "{applied:?}");
        let text = std::fs::read_to_string(&good).unwrap();
        let doc = &rheo_read::contracts::located_in(&good, &text)[0].doc;
        assert_eq!(
            rheo_reason::contract::doc_matches_derived(doc, &text, "looks_like"),
            Some(true),
            "the cause is gone only when the doc decides"
        );

        // A doc that disagrees: `>= 3` stated, `>= 2` computed.
        let wrong = dir.join("wrong.rs");
        std::fs::write(
            &wrong,
            "/// Returns `true` when `count_numbers(lower) >= 3`.\npub fn looks_like(lower: &str) -> bool {\n    count_numbers(lower) >= 2\n}\n",
        )
        .unwrap();
        let text = std::fs::read_to_string(&wrong).unwrap();
        let doc = &rheo_read::contracts::located_in(&wrong, &text)[0].doc;
        assert_eq!(
            rheo_reason::contract::doc_matches_derived(doc, &text, "looks_like"),
            Some(false),
            "the doc disagrees before the repair"
        );
        let report = heal_file(&wrong, true).expect("doc side");
        assert_eq!(report.repaired.len(), 1, "{report:?}");
        assert_eq!(report.repaired[0].1, RepairKind::DocSide);
        let text = std::fs::read_to_string(&wrong).unwrap();
        assert!(text.contains(">= 2"), "{text}");
        let doc = &rheo_read::contracts::located_in(&wrong, &text)[0].doc;
        assert_eq!(
            rheo_reason::contract::doc_matches_derived(doc, &text, "looks_like"),
            Some(true),
            "the rewritten sentence decides"
        );

        // Mutant: a loop body states no readable contract, so no operator.
        let mutant = dir.join("mutant.rs");
        std::fs::write(
            &mutant,
            "/// Counts numbers.\npub fn looks_like(flag: u8) -> bool {\n    match flag {\n        0 => true,\n        _ => false,\n    }\n}\n",
        )
        .unwrap();
        let before = std::fs::read_to_string(&mutant).unwrap();
        let report = heal_file(&mutant, true).expect("mutant");
        assert!(report.repaired.is_empty(), "{report:?}");
        assert!(
            report.refused.iter().any(|(_, reason)| reason.contains("no_operator")),
            "{report:?}"
        );
        assert_eq!(std::fs::read_to_string(&mutant).unwrap(), before, "a mutant is untouched");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_result_guard_exit_writes_and_proves() {
        let dir = std::env::temp_dir().join(format!("rheo-docresult-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp");
        let file = dir.join("lib.rs");
        std::fs::write(
            &file,
            "/// Parses the request.\npub fn parse(values: &[i32], name: &str) -> Result<usize, String> {\n    if values.is_empty() {\n        return Err(\"no values\".to_string());\n    }\n    if name.is_empty() {\n        return Err(\"no name\".to_string());\n    }\n    Ok(values.len())\n}\n",
        )
        .unwrap();
        let diff = derived_doc_preview(&file).expect("a derived Result contract");
        assert!(diff.contains("+/// Returns `Ok` when"), "{diff}");
        // One guard wordifies to the body's own expression: an echo, no write.
        std::fs::write(
            &file,
            "/// Parses the request.\npub fn parse(values: &[i32]) -> Result<usize, String> {\n    if values.is_empty() {\n        return Err(\"no values\".to_string());\n    }\n    Ok(values.len())\n}\n",
        )
        .unwrap();
        assert!(
            derived_doc_preview(&file).is_err(),
            "a one-guard Result contract is the body's own expression"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_loop_body_has_no_derived_contract() {
        let dir = std::env::temp_dir().join(format!("rheo-docloop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp");
        let file = dir.join("lib.rs");
        let source = "/// Whether the needle is outside.\npub fn outside(text: &str, needle: char) -> bool {\n    let mut at = 0usize;\n    while at < text.len() {\n        if text[at..].starts_with(needle) {\n            return true;\n        }\n        at += 1;\n    }\n    false\n}\n";
        std::fs::write(&file, source).unwrap();
        assert_eq!(
            rheo_reason::contract::derived_contract_cause(source, "outside"),
            Err("loop_body")
        );
        assert!(
            derived_doc_preview(&file).is_err(),
            "a loop body states no function-level condition"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn applying_the_derived_sentence_makes_the_doc_decide() {
        let dir = std::env::temp_dir().join(format!("rheo-docapply-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp");
        let file = dir.join("lib.rs");
        std::fs::write(
            &file,
            "/// Counts numbers.\npub fn looks_like(lower: &str) -> bool {\n    count_numbers(lower) >= 2\n}\n",
        )
        .unwrap();
        assert!(
            rheo_reason::contract::doc_matches_derived(
                "Counts numbers.",
                &std::fs::read_to_string(&file).unwrap(),
                "looks_like"
            )
            .is_none(),
            "no return cue: nothing to compare yet"
        );
        let written = apply_derived_doc(&file).expect("applied");
        assert_eq!(written, vec!["looks_like".to_string()]);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("Returns `true` when"), "{text}");
        eprintln!("TEXT {text:?}");
        eprintln!(
            "CAUSE {:?}",
            rheo_reason::contract::derived_contract_cause(&text, "looks_like")
        );
        eprintln!(
            "DOC {:?}",
            rheo_read::contracts::located_in(&file, &text)[0].doc
        );
        assert_eq!(
            rheo_reason::contract::doc_matches_derived(
                &rheo_read::contracts::located_in(&file, &text)[0].doc,
                &text,
                "looks_like"
            ),
            Some(true),
            "the written sentence decides against the body it came from"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn another_types_path_or_receiver_is_not_a_caller() {
        let dir = std::env::temp_dir().join(format!("rheo-owner-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"owner\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        let lib = src.join("lib.rs");
        std::fs::write(
            &lib,
            "pub struct Blade;\npub struct Multivector;\n\nimpl Multivector {\n    pub fn scale(&self) {}\n\n    pub fn build(&self) {\n        let _ = Blade::scale();\n        let _ = self.scale();\n        let _ = Self::scale();\n    }\n}\n",
        )
        .unwrap();
        assert_eq!(
            impl_owner(&std::fs::read_to_string(&lib).unwrap(), "scale"),
            "Multivector"
        );
        let impact = removal_impact(&lib, "scale").expect("a function");
        let calls: Vec<_> = impact.iter().filter(|cite| cite.kind == "call").collect();
        // `self.scale()` and `Self::scale()` are callers; `Blade::scale()` is not.
        assert_eq!(calls.len(), 2, "{impact:?}");
        assert!(calls.iter().all(|cite| !cite.detail.contains("Blade::")));
    }

    /// A production line after an inline test module is not test code: the
    /// item's brace range decides.
    #[test]
    fn a_production_line_after_an_inline_test_module_is_not_a_test() {
        let text = "#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { helper(); }\n}\npub fn caller() {\n    helper();\n}\n";
        let ranges = test_ranges(text);
        assert!(ranges.iter().any(|(from, to)| *from == 0 && *to >= 4), "{ranges:?}");
        let production = 6;
        assert!(
            !ranges
                .iter()
                .any(|(from, to)| production >= *from && production <= *to),
            "{ranges:?}"
        );
    }

    /// A call-site usage is one of four shapes; unwrap wins over a binding,
    /// and a binding wins over a discarded statement.
    #[test]
    fn a_call_site_usage_is_condition_value_discard_or_unwrap() {
        assert_eq!(usage_of("if catalog.is_state(&effect.kind) =>"), Usage::Condition);
        assert_eq!(usage_of("let ok = is_state(kind);"), Usage::Value);
        assert_eq!(usage_of("is_state(kind);"), Usage::Discard);
        assert_eq!(usage_of("let x = is_state(kind).unwrap();"), Usage::Unwrap);
        assert_eq!(usage_of("is_state(kind)"), Usage::Other);
    }

    /// The usage census counts every exact caller by how it consumes the
    /// value; a discarded bool contract is a two-citation review item.
    #[test]
    fn the_usage_census_and_review_read_exact_callers() {
        let node = |detail: &str, cite: &str| ImpactCitation {
            kind: "call",
            cite: cite.to_string(),
            detail: detail.to_string(),
        };
        let graph = OperationGraph {
            operations: vec![OperationNode {
                name: "is_state".to_string(),
                contract: Some(OperationContract {
                    verdict: "proved",
                    doc: "doc:1".to_string(),
                    body: "body:2".to_string(),
                    law: "condition".to_string(),
                }),
                callers: vec![
                    node("if catalog.is_state(kind) =>", "a.rs:10"),
                    node("let ok = catalog.is_state(kind);", "b.rs:20"),
                    node("catalog.is_state(kind);", "c.rs:30"),
                ],
                edges_exact: true,
                ..Default::default()
            }],
        };
        let census = usage_census(&graph);
        assert_eq!(census.get("condition"), Some(&1), "{census:?}");
        assert_eq!(census.get("value"), Some(&1), "{census:?}");
        assert_eq!(census.get("discard"), Some(&1), "{census:?}");
        let review = usage_review(&graph);
        assert_eq!(review.len(), 1, "{review:?}");
        assert_eq!(review[0].1, "c.rs:30");
    }

    /// The first intention projection: a job-label function used only as a
    /// condition with a bool body is a predicate candidate (a Hypothesis).
    #[test]
    fn a_predicate_candidate_needs_condition_uses_and_a_bool_body() {
        let dir = std::env::temp_dir().join(format!("rheo-predicate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp");
        let file = dir.join("lib.rs");
        std::fs::write(
            &file,
            "/// Whether the value is ready.\npub fn is_ready(x: u32) -> bool {\n    x > 0\n}\n",
        )
        .unwrap();
        let cite = |detail: &str, at: &str| ImpactCitation {
            kind: "call",
            cite: at.to_string(),
            detail: detail.to_string(),
        };
        let graph = OperationGraph {
            operations: vec![OperationNode {
                id: "lib.rs::is_ready".to_string(),
                file: file.display().to_string(),
                name: "is_ready".to_string(),
                callers: vec![
                    cite("if is_ready(n) {", "a.rs:1"),
                    cite("while is_ready(n) {", "b.rs:2"),
                ],
                ..Default::default()
            }],
        };
        let candidates = predicate_candidates(&graph);
        assert_eq!(candidates.len(), 1, "{candidates:?}");
        assert!(candidates[0].2.contains("x > 0"), "{candidates:?}");
        // A value use is not a predicate usage.
        let value_graph = OperationGraph {
            operations: vec![OperationNode {
                id: "lib.rs::is_ready".to_string(),
                file: file.display().to_string(),
                name: "is_ready".to_string(),
                callers: vec![cite("let ok = is_ready(n);", "a.rs:1")],
                ..Default::default()
            }],
        };
        assert!(predicate_candidates(&value_graph).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A covering test's boolean assertions are Observed examples; a bare
    /// call is not an example, and the universal stays a Hypothesis.
    #[test]
    fn a_predicate_example_is_an_asserted_true_or_false_case() {
        let cite = |detail: &str, at: &str| ImpactCitation {
            kind: "test",
            cite: at.to_string(),
            detail: detail.to_string(),
        };
        let graph = OperationGraph {
            operations: vec![OperationNode {
                id: "lib.rs::is_ready".to_string(),
                name: "is_ready".to_string(),
                tests: vec![
                    cite("assert!(is_ready(1));", "t.rs:10"),
                    cite("assert!(!is_ready(0));", "t.rs:11"),
                    cite("let v = is_ready(2);", "t.rs:12"),
                ],
                ..Default::default()
            }],
        };
        let examples = predicate_examples(&graph, "lib.rs::is_ready");
        assert_eq!(examples.len(), 2, "{examples:?}");
        assert!(examples[0].positive, "{examples:?}");
        assert!(!examples[1].positive, "{examples:?}");
    }

    #[test]
    fn a_doc_mention_is_not_a_caller_and_a_test_call_is_a_test() {
        let dir = std::env::temp_dir().join(format!("rheo-callers-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"callers\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        let lib = src.join("lib.rs");
        std::fs::write(
            &lib,
            "/// Uses foo(1) in prose.\npub fn bar() {\n    foo();\n}\n\npub fn foo() {}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn bar_is_tested() {\n        foo();\n    }\n}\n",
        )
        .unwrap();
        let impact = removal_impact(&lib, "foo").expect("foo is a function");
        let calls: Vec<_> = impact.iter().filter(|cite| cite.kind == "call").collect();
        let tests: Vec<_> = impact.iter().filter(|cite| cite.kind == "test").collect();
        assert_eq!(calls.len(), 1, "one real call: {impact:?}");
        assert!(calls[0].detail.contains("foo();"));
        assert_eq!(tests.len(), 1, "one test call: {impact:?}");
        assert!(
            impact
                .iter()
                .all(|cite| !cite.detail.contains("in prose")),
            "a doc mention is not a call"
        );
    }

    #[test]
    fn a_refusal_is_cited_from_an_arm_a_try_and_an_ok_none_but_not_a_comment() {
        let text = "\
pub fn load(x: Option<u32>) -> Option<u32> {
    // why?
    let v = x?;
    if v == 0 {
        return None;
    }
    let n = parse(v).ok()?;
    match n {
        1 => Some(1),
        _ => Err(()).ok()?,
    }
}
";
        let (_, refusals, _) =
            body_edges(std::path::Path::new("src/lib.rs"), text, "load", &BTreeMap::new());
        assert!(
            refusals.len() >= 3,
            "an arm, a try, and a None are refusals: {refusals:?}"
        );
        assert!(
            refusals.iter().all(|refusal| !refusal.detail.contains("why?")),
            "a comment question is not a refusal"
        );
    }

    #[test]
    fn a_contract_joins_onto_the_operation_with_its_context_edges() {
        let mut graph = one_node();
        let mut report = rheo_read::contracts::ContractReport::default();
        report.proofs.push(proof());
        assert_eq!(graph.join_contracts(&report), 1, "the proof joins by name and file");
        assert_eq!(graph.proved_contract(), 1);
        assert_eq!(graph.judged_in_context(), 0, "no context edges yet");

        // The world edges (caller and test) are cited: the same node is
        // judged in situ. A guard/refusal edge is the contract's own subject,
        // so it is not required again for the judgment.
        {
            let node = &mut graph.operations[0];
            node.callers.push(citation("call", "src/lib.rs:9"));
            node.tests.push(citation("test", "src/lib.rs:12"));
            node.edges_exact = true;
        }
        assert_eq!(graph.judged_in_context(), 1);
        graph.operations[0].edges_exact = false;
        assert_eq!(
            graph.judged_in_context(),
            0,
            "a lexical edge never counts as a judgment"
        );
        graph.operations[0].edges_exact = true;
        assert!(!graph.operations[0].complete(), "the four-edge census stays strict");

        // Remove the contract: the edges alone are not a judged operation.
        graph.operations[0].contract = None;
        assert_eq!(graph.judged_in_context(), 0, "context without the contract");
    }

    #[test]
    fn a_violated_or_refused_contract_is_never_a_proof() {
        let mut graph = one_node();
        let mut report = rheo_read::contracts::ContractReport::default();
        report.findings.push(ContractFinding {
            doc: "src/lib.rs:1".to_string(),
            body: "src/lib.rs:2".to_string(),
            law: "guard".to_string(),
            receipt: rheo_read::ops::IllogicalityReceipt {
                kind: "contract".to_string(),
                left: None,
                right: None,
                derivation: "doc/body".to_string(),
                cut: None,
                sound: false,
            },
        });
        assert_eq!(graph.join_contracts(&report), 1);
        assert_eq!(graph.operations[0].contract.as_ref().unwrap().verdict, "violated");
        assert_eq!(graph.proved_contract(), 0);

        let mut graph = one_node();
        let mut report = rheo_read::contracts::ContractReport::default();
        report.refusals.push(ContractRefusal {
            doc: "src/lib.rs:1".to_string(),
            body: "src/lib.rs:2".to_string(),
            reason: "plain description".to_string(),
        });
        assert_eq!(graph.join_contracts(&report), 1);
        assert_eq!(graph.operations[0].contract.as_ref().unwrap().verdict, "refused");
        assert_eq!(graph.proved_contract(), 0, "a refusal is a named gap");
    }

    /// A finding joins by its doc citation, not its file: two nodes in one
    /// file, the finding cites the second node's doc — only that node is
    /// contradicted; the first stays silent (measured misjoin: findings
    /// landed on `execute`/`canonical_state` by file alone).
    #[test]
    fn a_finding_joins_by_its_doc_cite_not_its_file() {
        let mut graph = one_node();
        let mut second = graph.operations[0].clone();
        second.id = "src/lib.rs::second".to_string();
        second.name = "second".to_string();
        second.doc_cites = vec!["src/lib.rs:10".to_string()];
        graph.operations.push(second);
        let mut report = rheo_read::contracts::ContractReport::default();
        report.findings.push(ContractFinding {
            doc: "src/lib.rs:10".to_string(),
            body: "src/lib.rs:12".to_string(),
            law: "guard".to_string(),
            receipt: rheo_read::ops::IllogicalityReceipt {
                kind: "contract".to_string(),
                left: None,
                right: None,
                derivation: "doc/body".to_string(),
                cut: None,
                sound: false,
            },
        });
        assert_eq!(graph.join_contracts(&report), 1);
        assert!(graph.operations[0].contract.is_none(), "the first node stays silent");
        assert_eq!(
            graph.operations[1].contract.as_ref().unwrap().verdict,
            "violated"
        );
    }

    #[test]
    fn one_contract_row_joins_once_and_an_unresolved_file_never_joins() {
        // Two nodes, both named `first`, in the same file: the single proof
        // attaches to exactly one of them, never both.
        let mut graph = one_node();
        let mut second = graph.operations[0].clone();
        second.id = "src/lib.rs::first#2".to_string();
        graph.operations.push(second);
        let mut report = rheo_read::contracts::ContractReport::default();
        report.proofs.push(proof());
        assert_eq!(graph.join_contracts(&report), 1, "one row, one node");
        assert_eq!(graph.with_contract(), 1);

        // A node whose file did not resolve cannot claim a contract.
        let mut graph = one_node();
        graph.operations[0].file.clear();
        assert_eq!(graph.join_contracts(&report), 0);
    }

    /// One operation, one node, across path spellings: a candidate cite
    /// resolved to the canonical file and a located basis row spelled
    /// relative (`report ./crates/x` passes a relative root) are the same
    /// operation. Before the canonical identity they were two nodes, the
    /// proof joined the first, and the partition published a phantom
    /// silent twin beside the proved row (26 such twins on rheo-read).
    #[test]
    fn operation_graph_collapses_relative_and_absolute_spellings() {
        let rel = std::path::PathBuf::from("target")
            .join(format!("rheo-opgraph-join-{}", std::process::id()));
        let abs = std::env::current_dir().expect("cwd").join(&rel);
        let src = abs.join("src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            abs.join("Cargo.toml"),
            "[package]\nname = \"opgraph-join\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        let lib = src.join("lib.rs");
        std::fs::write(
            &lib,
            "/// Returns `true` when `cache` is present.\npub fn ready(cache: Option<i32>) -> bool {\n    cache.is_some()\n}\n",
        )
        .unwrap();
        // The drift queue cites the absolute file; the located basis under
        // a relative root spells it relative. One operation either way.
        let cite = format!("{}:1", lib.display());
        let mut report = DriftReport::default();
        skip(
            &mut report,
            "extract_fragment_main",
            "fragment",
            "callers=0 tests=0".to_string(),
            &cite,
        );
        let graph = operation_graph(&report, &rel, &[]);
        let readys: Vec<&OperationNode> = graph
            .operations
            .iter()
            .filter(|op| op.name == "ready")
            .collect();
        assert_eq!(readys.len(), 1, "one node per operation: {:?}", graph.operations.iter().map(|op| &op.id).collect::<Vec<_>>());
        // The proof spelled in the relative form joins that one node.
        let mut graph = graph;
        let mut contracts = rheo_read::contracts::ContractReport::default();
        contracts.proofs.push(rheo_read::contracts::ContractProof {
            name: "ready".to_string(),
            doc: format!("{}:1", rel.join("src/lib.rs").display()),
            body: format!("{}:2", rel.join("src/lib.rs").display()),
            law: "condition".to_string(),
        });
        assert_eq!(graph.join_contracts(&contracts), 1);
        let partition = crate::telos::partition(&graph);
        let rows: Vec<_> = partition
            .rows
            .iter()
            .filter(|(_, row)| row.ends_with("::ready"))
            .collect();
        assert_eq!(rows.len(), 1, "one partition row per function: {rows:?}");
        assert_eq!(rows[0].0, "independent");
        let _ = std::fs::remove_dir_all(&abs);
    }

    #[test]
    fn a_contract_for_another_file_does_not_join() {
        let mut graph = one_node();
        let mut report = rheo_read::contracts::ContractReport::default();
        let mut other = proof();
        other.body = "src/other.rs:2".to_string();
        report.proofs.push(other);
        assert_eq!(graph.join_contracts(&report), 0);
        assert!(graph.operations[0].contract.is_none());
    }

    #[test]
    fn operation_graph_collapses_attestations_onto_one_operation() {
        // One canonical operation, cited edges, duplicate rows collapsed:
        // two retained answers about one fn are rows=2 on one node.
        let dir = std::env::temp_dir().join(format!("rheo-opgraph-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"opgraph\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        let lib = src.join("lib.rs");
        std::fs::write(
            &lib,
            "/// Returns the value when `cache` is present.\npub fn ready(cache: Option<i32>) -> Option<i32> {\n    if cache.is_none() {\n        return None;\n    }\n    let _ = helper();\n    let _ = self::helper();\n    let _ = unique_helper();\n    let _ = other::unique_helper();\n    let _ = ambiguous_helper();\n    cache\n}\n\nfn helper() {}\n\npub fn caller() -> Option<i32> {\n    ready(Some(1))\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn ready_is_tested() {\n        assert_eq!(ready(Some(1)), Some(1));\n    }\n}\n",
        )
        .unwrap();
        std::fs::write(src.join("helper.rs"), "pub fn unique_helper() {}\n").unwrap();
        std::fs::write(src.join("a.rs"), "pub fn ambiguous_helper() {}\n").unwrap();
        std::fs::write(src.join("b.rs"), "pub fn ambiguous_helper() {}\n").unwrap();
        // The doc cite is the fn descriptor's line in the located file.
        let cite = format!("{}:1", lib.display());
        let mut report = DriftReport::default();
        skip(
            &mut report,
            "extract_fragment_main",
            "fragment",
            "callers=1 tests=1".to_string(),
            &cite,
        );
        skip(
            &mut report,
            "extract_fragment_main",
            "fragment",
            "callers=1 tests=1".to_string(),
            &cite,
        );
        let answer = |text: &str| ClarificationAnswer {
            cite: cite.clone(),
            cause: "extract_fragment_main",
            kind: "question",
            text: text.to_string(),
            provenance: "user_attested",
        };
        let stale = ClarificationAnswer {
            cite: format!("{}:999", lib.display()),
            text: "Returns the value when `cache` is present".to_string(),
            ..answer("cache is present")
        };
        let answers = vec![
            answer("cache is present"),
            answer("cache is present again"),
            stale,
        ];
        let graph = operation_graph(&report, &dir, &answers);
        std::fs::remove_dir_all(&dir).ok();
        // The denominator is every public function: the doc-less `caller`,
        // `unique_helper`, and `ambiguous_helper` are silent rows, not
        // absences. The attested operation is found by identity, not index.
        assert!(graph.operations.len() > 1, "{graph:?}");
        assert!(
            graph.operations.iter().any(|node| node.id.ends_with("::caller")),
            "a doc-less public function is a row: {graph:?}"
        );
        let node = graph
            .operations
            .iter()
            .find(|node| node.id.ends_with("::ready"))
            .expect("the attested operation");
        assert_eq!(node.doc_cites.len(), 1, "{node:?}");
        assert_eq!(
            node.causes.get("extract_fragment_main"),
            Some(&2),
            "{node:?}"
        );
        // Two exact-cite rows plus one stale-line row resolved by
        // fragment containment: identity is the operation, not the line.
        assert_eq!(node.attestations, 3, "{node:?}");
        assert_eq!(graph.attestation_rows(), 3);
        assert_eq!(graph.attested_operations(), 1);
        assert!(!node.callers.is_empty(), "{node:?}");
        assert!(
            node.callees.iter().any(|edge| edge.detail.contains("helper()")),
            "{node:?}"
        );
        // Unique-in-crate resolves cross-file with its target cited;
        // a name defined in two files never resolves (multi_target).
        assert!(
            node.callees
                .iter()
                .any(|edge| edge.detail.contains("unique_helper")
                    && edge.detail.contains("helper.rs::unique_helper")),
            "{node:?}"
        );
        assert!(
            !node
                .callees
                .iter()
                .any(|edge| edge.detail.contains("ambiguous_helper")),
            "{node:?}"
        );
        // `self::helper()` resolves (same module); `other::unique_helper()`
        // does not — a qualified last segment never proves its target.
        assert_eq!(
            node.callees
                .iter()
                .filter(|edge| edge.detail.contains("helper()")
                    && !edge.detail.contains("unique_helper"))
                .count(),
            2,
            "{node:?}"
        );
        assert_eq!(
            node.callees
                .iter()
                .filter(|edge| edge.detail.contains("unique_helper"))
                .count(),
            1,
            "{node:?}"
        );
        // The denominator law adds the doc-less public nodes: `caller` has a
        // callee too, and the fixture has five named rows (two
        // `ambiguous_helper`s in separate files, one `unique_helper`, `caller`,
        // `ready`) while only `ready` is attested.
        assert_eq!(graph.with_callees(), 2, "{graph:?}");
        assert_eq!(graph.fn_operations(), 5, "{graph:?}");
        assert_eq!(graph.module_operations(), 0, "{graph:?}");
        assert!(!node.tests.is_empty(), "{node:?}");
        assert!(!node.guards.is_empty(), "{node:?}");
        assert!(!node.refusals.is_empty(), "{node:?}");
        assert!(node.complete(), "{node:?}");
        assert_eq!(node.motif(), "c1g1r1t1", "{node:?}");
        assert!(graph.node_for_cite(&cite).is_some());
    }

    /// The in-situ flow sample stays below the gate (P8.3 priority 1,
    /// measured 2026-12-08): over 46 deduped caller/callee lines from
    /// retained answers, hand-labelled genuine (the line alone states
    /// the condition beyond name/args) = 3. The strict grounding rule
    /// (call line, ≥2 condition words) fires on 7 lines, 1 genuine
    /// (14%); the refined guard rule (guard token + a condition word
    /// before the call) fires on 4, 2 genuine (50%). Both < 90%, so
    /// flow-aware agreement is not wired wider; flow stays context
    /// under agreement+resolution+mutants. Pins the refusal: if the
    /// sample is re-labelled, these counts must be re-measured first.
    #[test]
    fn flow_label_sample_stays_below_the_gate() {
        let gold = include_str!("../tests/gold/flow-labels.tsv");
        let rows: Vec<Vec<&str>> = gold
            .lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .map(|line| line.split('\t').collect())
            .collect();
        assert_eq!(rows.len(), 46, "{rows:?}");
        let genuine = rows.iter().filter(|row| row[6] == "G").count();
        assert_eq!(genuine, 3, "{rows:?}");
        let strict: Vec<_> = rows
            .iter()
            .filter(|row| row[2] == "call" && row[3].parse::<usize>().unwrap_or(0) >= 2)
            .collect();
        let strict_genuine = strict.iter().filter(|row| row[6] == "G").count();
        assert_eq!((strict.len(), strict_genuine), (7, 1), "{strict:?}");
        assert!(strict_genuine * 10 < strict.len() * 9, "strict rule must stay below 90%");
        let refined: Vec<_> = rows
            .iter()
            .filter(|row| {
                row[2] == "call"
                    && row[5] == "true"
                    && row[4].parse::<usize>().unwrap_or(0) >= 1
            })
            .collect();
        let refined_genuine = refined.iter().filter(|row| row[6] == "G").count();
        assert_eq!((refined.len(), refined_genuine), (4, 2), "{refined:?}");
        assert!(refined_genuine * 10 < refined.len() * 9, "refined rule must stay below 90%");
    }

    /// The statement-span sample also stays below the gate (P8.3
    /// priority 1b, measured 2026-12-08): 38 deduped caller windows
    /// (call line −5..+2) over retained answers, hand-labelled
    /// genuine = 4 (needs_scope receiver-guards, reply_scoped's
    /// explicit `None`, verify_certificate's `Some(sources)` branch —
    /// the last two only visible at span level). Window rules:
    /// hits≥2 → 2/11 genuine (18%); guard+hits≥2 → 1/6 (17%). Both
    /// < 90%: windows import adjacent-statement and doc-comment
    /// echoes faster than conditions. No span edges wired; pins the
    /// refusal alongside the line-level sample.
    #[test]
    fn flow_span_sample_stays_below_the_gate() {
        let gold = include_str!("../tests/gold/flow-span-labels.tsv");
        let rows: Vec<Vec<&str>> = gold
            .lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .map(|line| line.split('\t').collect())
            .collect();
        assert_eq!(rows.len(), 38, "{rows:?}");
        let genuine = rows.iter().filter(|row| row[4] == "G").count();
        assert_eq!(genuine, 4, "{rows:?}");
        let strict: Vec<_> = rows
            .iter()
            .filter(|row| row[2].parse::<usize>().unwrap_or(0) >= 2)
            .collect();
        let strict_genuine = strict.iter().filter(|row| row[4] == "G").count();
        assert_eq!((strict.len(), strict_genuine), (11, 2), "{strict:?}");
        assert!(strict_genuine * 10 < strict.len() * 9);
        let refined: Vec<_> = rows
            .iter()
            .filter(|row| row[3] == "true" && row[2].parse::<usize>().unwrap_or(0) >= 2)
            .collect();
        let refined_genuine = refined.iter().filter(|row| row[4] == "G").count();
        assert_eq!((refined.len(), refined_genuine), (6, 1), "{refined:?}");
        assert!(refined_genuine * 10 < refined.len() * 9);
    }

    /// The balance-parsed statement-span sample also stays below the
    /// gate (P8.3 priority 1c, measured 2026-12-08): 22 deduped
    /// caller spans (extended only while brackets stay open or a line
    /// ends in a continuation; comments stripped), hand-labelled
    /// genuine = 3 — the same needs_scope/reply_scoped lines as the
    /// line sample. Spans collapse to the call line (outside_hits = 0
    /// almost everywhere; one over-extension through a struct-literal
    /// arm shows the span algorithm's own risk). Strict rule
    /// (hits≥2): 1/7 genuine (14%); refined rule (guard + a condition
    /// word outside the call line) fires on 0 spans. No span edges
    /// wired; third pinned refusal in the flow series.
    #[test]
    fn flow_stmt_sample_stays_below_the_gate() {
        let gold = include_str!("../tests/gold/flow-stmt-labels.tsv");
        let rows: Vec<Vec<&str>> = gold
            .lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .map(|line| line.split('\t').collect())
            .collect();
        assert_eq!(rows.len(), 22, "{rows:?}");
        let genuine = rows.iter().filter(|row| row[5] == "G").count();
        assert_eq!(genuine, 3, "{rows:?}");
        let strict: Vec<_> = rows
            .iter()
            .filter(|row| row[2].parse::<usize>().unwrap_or(0) >= 2)
            .collect();
        let strict_genuine = strict.iter().filter(|row| row[5] == "G").count();
        assert_eq!((strict.len(), strict_genuine), (7, 1), "{strict:?}");
        assert!(strict_genuine * 10 < strict.len() * 9);
        let refined: Vec<_> = rows
            .iter()
            .filter(|row| row[4] == "true" && row[3].parse::<usize>().unwrap_or(0) >= 1)
            .collect();
        assert!(refined.is_empty(), "{refined:?}");
    }

    /// The AST guard-span sample also stays below the gate (P8.3
    /// priority 1d, measured 2026-12-08): 24 deduped tree-sitter
    /// spans (condition / scrutinee / smallest enclosing statement)
    /// over graph caller sites, hand-labelled genuine = 2 (the
    /// needs_scope conditions, already genuine at line level).
    /// Strict rule (hits≥2): 0/6 genuine; refined rule (guard + a
    /// condition word outside the call line): 0/1. Precise parsing
    /// changed the instrument, not the verdict — genuine conditions
    /// are rare because callers delegate to the predicate by name.
    /// No AST span edges wired; fourth pinned refusal in the series.
    #[test]
    fn flow_ast_sample_stays_below_the_gate() {
        let gold = include_str!("../tests/gold/flow-ast-labels.tsv");
        let rows: Vec<Vec<&str>> = gold
            .lines()
            .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
            .map(|line| line.split('\t').collect())
            .collect();
        assert_eq!(rows.len(), 24, "{rows:?}");
        let genuine = rows.iter().filter(|row| row[5] == "G").count();
        assert_eq!(genuine, 2, "{rows:?}");
        let strict: Vec<_> = rows
            .iter()
            .filter(|row| row[2].parse::<usize>().unwrap_or(0) >= 2)
            .collect();
        let strict_genuine = strict.iter().filter(|row| row[5] == "G").count();
        assert_eq!((strict.len(), strict_genuine), (6, 0), "{strict:?}");
        let refined: Vec<_> = rows
            .iter()
            .filter(|row| row[4] == "true" && row[3].parse::<usize>().unwrap_or(0) >= 1)
            .collect();
        let refined_genuine = refined.iter().filter(|row| row[5] == "G").count();
        assert_eq!((refined.len(), refined_genuine), (1, 0), "{refined:?}");
    }

    /// Unfolding-judge trial (P8.0 slices 1-2, measured 2026-12-08,
    /// nothing wired): judge each candidate doc's laws against the
    /// callee body laws alone vs (slice 1) body laws composed with
    /// caller guard laws and (slice 2) caller-arg-substituted body law
    /// keys. The doc side is the real doc text (claims + guard
    /// extraction), not an attested fragment. A gain is a composed
    /// Supported (slice 1) or doc-key membership (slice 2) where
    /// body-only is not. Measured: gains 0 on candidates=125,
    /// with_doc_laws=76, with_callers=45, base_supported=0.
    /// Slice 3 (synthesis-readback): compose doc+caller+callee
    /// sentences, synthesize, read laws back — tried 8, refused 8 at
    /// projection ("clause is not composable" / "no declared mechanism
    /// cue"): real doc sentences are descriptions, not one-subject
    /// mechanism specs. Gains 0.
    /// Slice 4 (quad-checked composed contracts): Pred claims judged
    /// against arg-substituted body predicate conjoined with caller
    /// guard span — tried 0 because no candidate doc carries a Pred
    /// claim (the predicate path already judges all of them); the
    /// population is empty by construction. Gains 0.
    #[test]
    #[ignore = "corpus census: run with --ignored --nocapture"]
    fn unfolding_judge_trial_census() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("crates");
        let report = report(&root);
        let graph = operation_graph(&report, &root, &[]);
        let Some(forms) = verb_forms() else {
            panic!("lexicon required for unfolding trial");
        };
        let is_verb = |word: &str| forms.contains(word);
        let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
        let text_of = |texts: &mut BTreeMap<PathBuf, String>, path: &Path| -> String {
            texts
                .entry(path.to_path_buf())
                .or_insert_with(|| std::fs::read_to_string(path).unwrap_or_default())
                .clone()
        };
        let enclosing = |file: &Path, at_line: usize, text: &str| -> Option<String> {
            let lines: Vec<&str> = text.lines().collect();
            let at_byte: usize = lines.iter().take(at_line - 1).map(|l| l.len() + 1).sum();
            let mut best: Option<(usize, String)> = None;
            for line in &lines {
                let mut rest = line.trim_start();
                loop {
                    let stripped = ["pub(crate) ", "pub ", "async ", "unsafe ", "const "]
                        .iter()
                        .find_map(|prefix| rest.strip_prefix(prefix));
                    match stripped {
                        Some(next) => rest = next,
                        None => break,
                    }
                }
                let Some(after) = rest.strip_prefix("fn ") else {
                    continue;
                };
                let name: String = after
                    .chars()
                    .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                    .collect();
                if name.is_empty() {
                    continue;
                }
                let Some(slice) = rheo_reason::code_source::function_slice(text, &name) else {
                    continue;
                };
                let slice_start = slice.as_ptr() as usize - text.as_ptr() as usize;
                if at_byte >= slice_start && at_byte < slice_start + slice.len()
                    && best.as_ref().is_none_or(|(start, _)| slice_start > *start) {
                        best = Some((slice_start, name));
                    }
            }
            let _ = file;
            best.map(|(_, name)| name)
        };
        let (mut total, mut with_laws, mut with_callers, mut base_supported, mut gains) =
            (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for doc in report.candidate_docs() {
            if !seen.insert(doc.cite.clone()) {
                continue;
            }
            total += 1;
            let Some((file_part, line)) = doc.cite.rsplit_once(':') else {
                continue;
            };
            let resolved = root
                .join(file_part.trim_start_matches("./crates/"))
                .canonicalize()
                .unwrap_or_else(|_| root.join(file_part.trim_start_matches("./crates/")));
            let text = text_of(&mut texts, &resolved);
            let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
                .into_iter()
                .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
            else {
                continue;
            };
            let flat = located.doc.replace('\n', " ");
            let mut doc_laws: Vec<CoreIR> = Vec::new();
            let mut seen_keys: BTreeSet<String> = BTreeSet::new();
            for claim in doc_claims(&flat, &located.doc_cite, Some(&located.name)) {
                if let DocClaim::Laws(nodes) = claim {
                    for node in nodes {
                        if seen_keys.insert(node.key()) {
                            doc_laws.push(node);
                        }
                    }
                }
            }
            for sentence in spec_sentences(&flat) {
                if let Some(ext) = rheo_reason::adapter::extract_guard_sentence(&sentence, &is_verb)
                    && let Some(spec) = extracted_spec("doc", &ext, &is_verb)
                {
                    for node in laws_from_spec(&spec) {
                        if seen_keys.insert(node.key()) {
                            doc_laws.push(node);
                        }
                    }
                }
            }
            if doc_laws.is_empty() {
                continue;
            }
            with_laws += 1;
            let body = body_laws(&text, &located.name).unwrap_or_default();
            let base = matches!(
                compare_laws(&doc_laws, &body, &is_verb),
                ClaimComparison::Supported
            );
            base_supported += base as usize;
            let Some(node) = graph.node_for_cite(&doc.cite) else {
                continue;
            };
            if !node.callers.is_empty() {
                with_callers += 1;
            }
            let mut composed = body.clone();
            let mut composed_keys: BTreeSet<String> =
                composed.iter().map(|law| law.key()).collect();
            for caller in node.callers.iter().take(6) {
                let Some((cfile, cline)) = caller.cite.rsplit_once(':') else {
                    continue;
                };
                let Ok(line_no) = cline.parse::<usize>() else {
                    continue;
                };
                let cpath = PathBuf::from(cfile);
                let ctext = text_of(&mut texts, &cpath);
                let Some(caller_fn) = enclosing(&cpath, line_no, &ctext) else {
                    continue;
                };
                for law in body_laws(&ctext, &caller_fn).unwrap_or_default() {
                    let is_guard = matches!(
                        &law.node,
                        rheo_reason::core_ir::Node::Law(inner) if inner.guard.is_some()
                    );
                    if is_guard && composed_keys.insert(law.key()) {
                        composed.push(law);
                    }
                }
            }
            let comp = matches!(
                compare_laws(&doc_laws, &composed, &is_verb),
                ClaimComparison::Supported
            );
            // Slice 2 (arg-substituted laws): replace callee param
            // tokens in body law keys with caller argument heads, then
            // check doc-law key membership in the substituted set.
            if !comp {
                let params: Vec<String> = {
                    let slice =
                        rheo_reason::code_source::function_slice(&text, &located.name)
                            .unwrap_or_default();
                    let signature =
                        rheo_reason::adapter::declared_signature(slice).unwrap_or_default();
                    signature
                        .split('(')
                        .nth(1)
                        .and_then(|rest| rest.split(')').next())
                        .unwrap_or_default()
                        .split(',')
                        .filter_map(|param| {
                            let head = param.trim().split(':').next()?.trim();
                            let head = head.trim_start_matches("mut ");
                            let head = head
                                .split_whitespace()
                                .next_back()
                                .unwrap_or(head)
                                .trim_matches(|ch: char| {
                                    !ch.is_ascii_alphanumeric() && ch != '_'
                                });
                            (!head.is_empty()).then(|| head.to_string())
                        })
                        .collect()
                };
                let subst_token = |key: &str, from: &str, to: &str| -> String {
                    let mut out = String::new();
                    let mut token = String::new();
                    for ch in key.chars().chain(std::iter::once(' ')) {
                        if ch.is_ascii_alphanumeric() || ch == '_' {
                            token.push(ch);
                        } else {
                            if token == from {
                                out.push_str(to);
                            } else {
                                out.push_str(&token);
                            }
                            token.clear();
                            out.push(ch);
                        }
                    }
                    out
                };
                let mut substituted_keys: BTreeSet<String> = composed_keys.clone();
                for caller in node.callers.iter().take(4) {
                    let Some(open) = caller.detail.find(&format!("{}(", located.name)) else {
                        continue;
                    };
                    let args_start = open + located.name.len() + 1;
                    let mut depth = 1i32;
                    let mut args_end = None;
                    for (rel, ch) in caller.detail[args_start..].char_indices() {
                        match ch {
                            '(' => depth += 1,
                            ')' => {
                                depth -= 1;
                                if depth == 0 {
                                    args_end = Some(args_start + rel);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    let Some(args_end) = args_end else {
                        continue;
                    };
                    let args: Vec<String> = {
                        let inner = &caller.detail[args_start..args_end];
                        let mut parts: Vec<String> = Vec::new();
                        let mut d = 0i32;
                        let mut cur = String::new();
                        for ch in inner.chars() {
                            match ch {
                                '(' | '[' | '{' => d += 1,
                                ')' | ']' | '}' => d -= 1,
                                ',' if d == 0 => {
                                    parts.push(cur.trim().to_string());
                                    cur = String::new();
                                    continue;
                                }
                                _ => {}
                            }
                            cur.push(ch);
                        }
                        if !cur.trim().is_empty() {
                            parts.push(cur.trim().to_string());
                        }
                        parts
                    };
                    for (param, arg) in params.iter().zip(args.iter()) {
                        let Some(head) = arg
                            .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                            .find(|word| !word.is_empty())
                        else {
                            continue;
                        };
                        for key in body.iter().map(|law| law.key()) {
                            substituted_keys.insert(subst_token(&key, param, head));
                        }
                    }
                }
                let doc_keys: BTreeSet<String> =
                    doc_laws.iter().map(|law| law.key()).collect();
                if !doc_keys.is_subset(&composed_keys) && doc_keys.is_subset(&substituted_keys) {
                    gains += 1;
                    eprintln!(
                        "UNFOLDSUB {} fn={} doc_laws={:?}",
                        doc.cite,
                        located.name,
                        doc_keys.iter().collect::<Vec<_>>()
                    );
                }
            }
            if comp && !base {
                gains += 1;
                eprintln!(
                    "UNFOLD {} fn={} doc_laws={:?} body_laws={:?} composed_laws={:?}",
                    doc.cite,
                    located.name,
                    doc_laws.iter().map(|l| l.key()).collect::<Vec<_>>(),
                    body.iter().map(|l| l.key()).collect::<Vec<_>>(),
                    composed.iter().map(|l| l.key()).collect::<Vec<_>>()
                );
            }
        }
        // Slice 3 (synthesis-readback unfolding): compose doc +
        // caller + callee explained sentences into one spec, synthesize
        // a program, read its laws back, and judge doc laws against
        // the read-back laws. Counted separately (synth_gains); the
        // refusal causes are the measurement when synthesis refuses.
        let (mut synth_tried, mut synth_refused, mut synth_gains) = (0usize, 0usize, 0usize);
        let mut seen3: BTreeSet<String> = BTreeSet::new();
        for doc in report.candidate_docs() {
            if !seen3.insert(doc.cite.clone()) {
                continue;
            }
            let Some((file_part, line)) = doc.cite.rsplit_once(':') else {
                continue;
            };
            let resolved = root
                .join(file_part.trim_start_matches("./crates/"))
                .canonicalize()
                .unwrap_or_else(|_| root.join(file_part.trim_start_matches("./crates/")));
            let text = text_of(&mut texts, &resolved);
            let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
                .into_iter()
                .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
            else {
                continue;
            };
            let flat = located.doc.replace('\n', " ");
            let mut doc_laws: Vec<CoreIR> = Vec::new();
            let mut seen_keys: BTreeSet<String> = BTreeSet::new();
            for claim in doc_claims(&flat, &located.doc_cite, Some(&located.name)) {
                if let DocClaim::Laws(nodes) = claim {
                    for node in nodes {
                        if seen_keys.insert(node.key()) {
                            doc_laws.push(node);
                        }
                    }
                }
            }
            if doc_laws.is_empty() {
                continue;
            }
            let Some(node) = graph.node_for_cite(&doc.cite) else {
                continue;
            };
            let Some(caller) = node.callers.first() else {
                continue;
            };
            let Some((cfile, cline)) = caller.cite.rsplit_once(':') else {
                continue;
            };
            let Ok(line_no) = cline.parse::<usize>() else {
                continue;
            };
            let cpath = PathBuf::from(cfile);
            let ctext = text_of(&mut texts, &cpath);
            let Some(caller_fn) = enclosing(&cpath, line_no, &ctext) else {
                continue;
            };
            let caller_sentence =
                rheo_reason::code_source::function_slice(&ctext, &caller_fn)
                    .and_then(|slice| rheo_rust::code_prose::explain_function(slice).ok());
            let callee_sentence =
                rheo_reason::code_source::function_slice(&text, &located.name)
                    .and_then(|slice| rheo_rust::code_prose::explain_function(slice).ok());
            let (Some(caller_sentence), Some(callee_sentence)) =
                (caller_sentence, callee_sentence)
            else {
                continue;
            };
            synth_tried += 1;
            let joined = format!("{flat} {caller_sentence} {callee_sentence}");
            let composed = rheo_reason::spec::project_composed_with_verbs(
                "unfold",
                &joined,
                &is_verb,
            );
            let composed = match composed {
                Ok(composed) => composed,
                Err(error) => {
                    synth_refused += 1;
                    eprintln!(
                        "SYNTHREFUSE {} fn={} reason={:?}",
                        doc.cite,
                        located.name,
                        error.chars().take(90).collect::<String>()
                    );
                    continue;
                }
            };
            let Ok(made) = rheo_rust::spec_rust::synth_composed(&composed) else {
                synth_refused += 1;
                continue;
            };
            let mut readback: Vec<CoreIR> = Vec::new();
            for name in pub_fn_names(&made.source) {
                readback.extend(body_laws(&made.source, &name).unwrap_or_default());
            }
            let body_only = body_laws(&text, &located.name).unwrap_or_default();
            let base = matches!(
                compare_laws(&doc_laws, &body_only, &is_verb),
                ClaimComparison::Supported
            );
            let unfolded = matches!(
                compare_laws(&doc_laws, &readback, &is_verb),
                ClaimComparison::Supported
            );
            if unfolded && !base {
                synth_gains += 1;
                eprintln!(
                    "SYNTHGAIN {} fn={} caller={} doc_laws={:?} readback={:?}",
                    doc.cite,
                    located.name,
                    caller_fn,
                    doc_laws.iter().map(|l| l.key()).collect::<Vec<_>>(),
                    readback.iter().map(|l| l.key()).collect::<Vec<_>>()
                );
            }
        }
        eprintln!(
            "SYNTH-TOTAL tried={synth_tried} refused={synth_refused} gains={synth_gains}"
        );
        // Slice 4 (quad-checked composed contracts): real doc Pred
        // claims judged against the body predicate with caller args
        // substituted AND the caller guard span conjoined, via the
        // predicate comparator (the path that yields the baseline 14
        // on answers). A gain is composed Agree where body-only is not.
        let (mut quad_tried, mut quad_base, mut quad_gains) = (0usize, 0usize, 0usize);
        let mut seen4: BTreeSet<String> = BTreeSet::new();
        for doc in report.candidate_docs() {
            if !seen4.insert(doc.cite.clone()) {
                continue;
            }
            let Some((file_part, line)) = doc.cite.rsplit_once(':') else {
                continue;
            };
            let resolved = root
                .join(file_part.trim_start_matches("./crates/"))
                .canonicalize()
                .unwrap_or_else(|_| root.join(file_part.trim_start_matches("./crates/")));
            let text = text_of(&mut texts, &resolved);
            let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
                .into_iter()
                .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
            else {
                continue;
            };
            let flat = located.doc.replace('\n', " ");
            let preds: Vec<(String, bool)> = doc_claims(&flat, &located.doc_cite, Some(&located.name))
                .into_iter()
                .filter_map(|claim| match claim {
                    DocClaim::Pred { condition, value } => Some((condition, value)),
                    DocClaim::Laws(_) => None,
                })
                .collect();
            if preds.is_empty() {
                continue;
            }
            let Some((body_pred, _)) =
                rheo_reason::contract::returned_predicate(&text, &located.name)
            else {
                continue;
            };
            let Some(node) = graph.node_for_cite(&doc.cite) else {
                continue;
            };
            let slice =
                rheo_reason::code_source::function_slice(&text, &located.name).unwrap_or_default();
            let params: Vec<String> = rheo_reason::adapter::declared_signature(slice)
                .and_then(|signature| {
                    signature
                        .split('(')
                        .nth(1)
                        .and_then(|rest| rest.split(')').next())
                        .map(|params| {
                            params
                                .split(',')
                                .filter_map(|param| {
                                    let head = param.trim().split(':').next()?.trim();
                                    let head = head.trim_start_matches("mut ");
                                    let head = head
                                        .split_whitespace()
                                        .next_back()
                                        .unwrap_or(head)
                                        .trim_matches(|ch: char| {
                                            !ch.is_ascii_alphanumeric() && ch != '_'
                                        });
                                    (!head.is_empty()).then(|| head.to_string())
                                })
                                .collect()
                        })
                })
                .unwrap_or_default();
            quad_tried += 1;
            for (condition, value) in &preds {
                if !value {
                    continue;
                }
                let base_agree = matches!(
                    rheo_reason::contract::compare_predicates(condition, &body_pred, &is_verb),
                    rheo_reason::contract::PredicateComparison::Agree
                );
                quad_base += base_agree as usize;
                if base_agree {
                    continue;
                }
                for caller in node.callers.iter().take(4) {
                    let Some(open) = caller.detail.find(&format!("{}(", located.name)) else {
                        continue;
                    };
                    let args_start = open + located.name.len() + 1;
                    let mut depth = 1i32;
                    let mut args_end = None;
                    for (rel, ch) in caller.detail[args_start..].char_indices() {
                        match ch {
                            '(' => depth += 1,
                            ')' => {
                                depth -= 1;
                                if depth == 0 {
                                    args_end = Some(args_start + rel);
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    let Some(args_end) = args_end else {
                        continue;
                    };
                    let mut args: Vec<String> = Vec::new();
                    {
                        let inner = &caller.detail[args_start..args_end];
                        let mut d = 0i32;
                        let mut cur = String::new();
                        for ch in inner.chars() {
                            match ch {
                                '(' | '[' | '{' => d += 1,
                                ')' | ']' | '}' => d -= 1,
                                ',' if d == 0 => {
                                    args.push(cur.trim().to_string());
                                    cur = String::new();
                                    continue;
                                }
                                _ => {}
                            }
                            cur.push(ch);
                        }
                        if !cur.trim().is_empty() {
                            args.push(cur.trim().to_string());
                        }
                    }
                    let mut substituted = body_pred.clone();
                    for (param, arg) in params.iter().zip(args.iter()) {
                        if param.len() >= 2 {
                            substituted = substituted.replace(
                                param,
                                &arg.trim().chars().take(48).collect::<String>(),
                            );
                        }
                    }
                    let guard_text = caller
                        .cite
                        .rsplit_once(':')
                        .and_then(|(cfile, cline)| {
                            let line_no: usize = cline.parse().ok()?;
                            let cpath = PathBuf::from(cfile);
                            let ctext = text_of(&mut texts, &cpath);
                            let line_start = ctext
                                .lines()
                                .take(line_no - 1)
                                .map(|l| l.len() + 1)
                                .sum::<usize>();
                            let at = line_start + ctext[line_start..].find(&located.name)?;
                            rheo_rust::core_ast::guard_span(&ctext, at)
                        })
                        .unwrap_or_default();
                    let composed_pred = if guard_text.is_empty() {
                        substituted.clone()
                    } else {
                        format!("{guard_text} && {substituted}")
                    };
                    let comp_agree = matches!(
                        rheo_reason::contract::compare_predicates(
                            condition,
                            &composed_pred,
                            &is_verb
                        ),
                        rheo_reason::contract::PredicateComparison::Agree
                    );
                    if comp_agree {
                        quad_gains += 1;
                        eprintln!(
                            "QUADGAIN {} fn={} cond={:?} caller={:?} guard={:?} subst={:?}",
                            doc.cite,
                            located.name,
                            condition.chars().take(70).collect::<String>(),
                            caller.detail.chars().take(100).collect::<String>(),
                            guard_text.chars().take(100).collect::<String>(),
                            substituted.chars().take(100).collect::<String>()
                        );
                        break;
                    }
                }
            }
        }
        eprintln!(
            "QUAD-TOTAL tried={quad_tried} base_agree={quad_base} gains={quad_gains}"
        );
        eprintln!(
            "UNFOLD-TOTAL candidates={total} with_doc_laws={with_laws} with_callers={with_callers} base_supported={base_supported} gains={gains}"
        );
        assert!(total > 0, "expected candidate docs");
    }

    #[test]
    fn candidate_queue_names_only_recoverable_dispositions() {
        let mut report = DriftReport::default();
        skip(
            &mut report,
            "extract_fragment_main",
            "fragment",
            "callers=0 tests=0".to_string(),
            "a.rs:1",
        );
        skip(
            &mut report,
            "no_cue_no_projection",
            "fragment",
            "callers=0 tests=0".to_string(),
            "b.rs:1",
        );
        skip(
            &mut report,
            "blob_only",
            "claim_bearing",
            "callers=0 tests=0".to_string(),
            "c.rs:1",
        );
        let candidates = report.candidate_docs();
        assert_eq!(candidates.len(), 2, "{report:?}");
        assert!(
            candidates
                .iter()
                .all(|doc| doc.cause != "no_cue_no_projection")
        );
    }

    /// Join trial for scoped-out extractions (P8 widest-moves measure,
    /// nothing wired): prints head-token hits against pub fn names and
    /// file stems for hand labelling. Measured 2026-12-08: 8/68 raw hits,
    /// 0 genuine joins — every hit is a generic-word coincidence
    /// (prose/key/context/text), so a head-token join is not a relation.
    #[test]
    #[ignore = "corpus census: run with --ignored --nocapture"]
    fn scoped_join_trial_census() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("crates");
        let forms = verb_forms().expect("lexicon required for census");
        let is_verb = |word: &str| forms.contains(word);
        let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
        let mut fn_index: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut stem_index: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for path in rheo_read::contracts::rust_files(&root) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
                    stem_index
                        .entry(rheo_reason::adapter::ident(stem))
                        .or_default()
                        .push(path.clone());
                }
                for name in pub_fn_names(&text) {
                    fn_index
                        .entry(rheo_reason::adapter::ident(&name))
                        .or_default()
                        .push(format!("{}:{name}", path.display()));
                }
                texts.insert(path, text);
            }
        }
        let (mut total, mut joined_fn, mut joined_file) = (0usize, 0usize, 0usize);
        for located in rheo_read::contracts::locate(&root) {
            let flat = located.doc.replace('\n', " ");
            if doc_no_claims_subcause(&flat, &located.doc_cite, Some(&located.name))
                != "extract_scoped_no_law"
            {
                continue;
            }
            let Some(subject) = spec_sentences(&flat).iter().find_map(|sentence| {
                let ext = rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)?;
                let spec = extracted_spec(&located.doc_cite, &ext, &is_verb)?;
                spec.effects
                    .iter()
                    .find(|effect| effect.kind != "guard")
                    .map(|effect| effect.subject.clone())
            }) else {
                continue;
            };
            total += 1;
            let head = if subject.trim().is_empty() {
                String::new()
            } else {
                rheo_reason::adapter::ident(&subject.to_ascii_lowercase())
                    .split('_')
                    .find(|token| !matches!(*token, "the" | "a" | "an" | ""))
                    .unwrap_or("")
                    .to_string()
            };
            let fn_hit = fn_index.get(&head).and_then(|hits| {
                hits.iter()
                    .find(|hit| !hit.ends_with(&format!(":{}", located.name)))
            });
            let file_hit = stem_index
                .get(&head)
                .and_then(|hits| hits.iter().find(|hit| **hit != located.path));
            joined_fn += fn_hit.is_some() as usize;
            joined_file += file_hit.is_some() as usize;
            eprintln!(
                "JOIN {} subject={subject:?} head={head:?} fn={:?} file={:?}",
                located.doc_cite,
                fn_hit,
                file_hit.map(|path| path.display().to_string())
            );
        }
        eprintln!(
            "JOIN-TOTAL scoped_fn={total} joined_fn={joined_fn} joined_file={joined_file}"
        );
        assert!(total > 0, "expected scoped fn docs in crates/");
    }

    #[test]
    fn fragment_roles_are_surface_shapes() {
        // The imperative class needs the verb lexicon; a clean checkout has
        // no `training/lexicons`, so the absence is a skip (a failure under
        // the strict gate).
        if verb_forms().is_none() {
            if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
                panic!("fragment roles: WordNet is required");
            }
            return;
        }
        assert_eq!(fragment_role(""), "empty");
        assert_eq!(fragment_role("The Implicate Order."), "heading");
        assert_eq!(
            fragment_role("Render a branch result as a Markdown report."),
            "imperative_fragment"
        );
    }

    /// Paraphrase-overlap trial (P8 move 3 measurement, nothing wired):
    /// for fragment-main and scoped-out fn docs, score condition words
    /// against body-source tokens. Rows print sorted by overlap for
    /// hand labelling; a candidate law exists only if the top rows are
    /// genuine paraphrases at ≥90% precision. Measured 2026-12-08:
    /// 85 docs, 24 at ≥0.5, hand-labelled genuine 10/24 (42%) — FAIL,
    /// no wiring (param-name overlaps dominate the misses). Semantic
    /// expansion (`semantic_paraphrase_census`, full `load` synsets):
    /// 27 at ≥0.5, genuine ≈9/27 (33%) — worse; both signals falsified.
    #[test]
    #[ignore = "corpus census: run with --ignored --nocapture"]
    fn paraphrase_overlap_census() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("crates");
        let forms = verb_forms().expect("lexicon required for census");
        let is_verb = |word: &str| forms.contains(word);
        const STOP: &[&str] = &[
            "the", "a", "an", "is", "are", "when", "if", "not", "no", "of", "to", "in", "on",
            "for", "with", "its", "it", "this", "that", "there", "any", "one", "two", "other",
            "than", "then", "was", "were", "be", "been", "has", "have", "had", "does", "do",
            "did",
        ];
        let words_of = |text: &str| -> Vec<String> {
            text.to_ascii_lowercase()
                .split(|ch: char| !ch.is_ascii_alphanumeric())
                .filter(|word| word.len() >= 3 && !STOP.contains(word))
                .map(str::to_string)
                .collect()
        };
        let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
        for path in rheo_read::contracts::rust_files(&root) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                texts.insert(path, text);
            }
        }
        let mut rows: Vec<(f64, String, Vec<String>, String, String)> = Vec::new();
        for located in rheo_read::contracts::locate(&root) {
            let flat = located.doc.replace('\n', " ");
            let subcause = doc_no_claims_subcause(&flat, &located.doc_cite, Some(&located.name));
            if !matches!(subcause, "extract_fragment_main" | "extract_scoped_no_law") {
                continue;
            }
            if !doc_claims(&flat, &located.doc_cite, Some(&located.name)).is_empty() {
                continue;
            }
            let Some(text) = texts.get(&located.path) else {
                continue;
            };
            let Some(condition) = spec_sentences(&flat).iter().find_map(|sentence| {
                rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                    .map(|ext| ext.condition)
            }) else {
                continue;
            };
            let Some(slice) = rheo_reason::code_source::function_slice(text, &located.name) else {
                continue;
            };
            let body_words: std::collections::BTreeSet<String> =
                words_of(slice).into_iter().collect();
            let cond_words = words_of(&condition);
            let overlap: Vec<String> = cond_words
                .iter()
                .filter(|word| body_words.contains(*word))
                .cloned()
                .collect();
            let score = if cond_words.is_empty() {
                0.0
            } else {
                overlap.len() as f64 / cond_words.len() as f64
            };
            let excerpt: String = slice
                .chars()
                .take(140)
                .collect::<String>()
                .replace('\n', " ");
            rows.push((
                score,
                located.doc_cite.clone(),
                overlap,
                condition,
                excerpt,
            ));
        }
        rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let ge_half = rows.iter().filter(|row| row.0 >= 0.5).count();
        let positive = rows.iter().filter(|row| row.0 > 0.0).count();
        for (score, cite, overlap, condition, excerpt) in rows.iter().take(40) {
            eprintln!(
                "PARA {cite} score={score:.2} overlap={overlap:?} cond={condition:?} body={excerpt:?}"
            );
        }
        eprintln!(
            "PARA-TOTAL docs={} positive={positive} ge_half={ge_half}",
            rows.len()
        );
        assert!(!rows.is_empty(), "expected fragment/scoped fn docs");
    }

    /// Semantic-paraphrase trial (P8 move 3, second measurement):
    /// expand condition content words through WordNet lemma/synonym sets
    /// (param names excluded), then score against body tokens. Rows for
    /// the 24 previously labelled candidates print for re-labelling.
    #[test]
    #[ignore = "corpus census: run with --ignored --nocapture"]
    fn semantic_paraphrase_census() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("crates");
        let wn = rheo_read::wordnet::WordNet::load(&root.join("../training/lexicons/wordnet-3.1/dict"))
            .expect("wordnet");
        let forms = verb_forms().expect("lexicon required for census");
        let is_verb = |word: &str| forms.contains(word);
        const STOP: &[&str] = &[
            "the", "a", "an", "is", "are", "when", "if", "not", "no", "of", "to", "in", "on",
            "for", "with", "its", "it", "this", "that", "there", "any", "one", "two", "other",
            "than", "then", "was", "were", "be", "been", "has", "have", "had", "does", "do",
            "did",
        ];
        let words_of = |text: &str| -> Vec<String> {
            text.to_ascii_lowercase()
                .split(|ch: char| !ch.is_ascii_alphanumeric())
                .filter(|word| word.len() >= 3 && !STOP.contains(word))
                .map(str::to_string)
                .collect()
        };
        let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
        for path in rheo_read::contracts::rust_files(&root) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                texts.insert(path, text);
            }
        }
        let mut rows: Vec<(f64, String, Vec<String>, String)> = Vec::new();
        for located in rheo_read::contracts::locate(&root) {
            let flat = located.doc.replace('\n', " ");
            let subcause = doc_no_claims_subcause(&flat, &located.doc_cite, Some(&located.name));
            if !matches!(subcause, "extract_fragment_main" | "extract_scoped_no_law") {
                continue;
            }
            if !doc_claims(&flat, &located.doc_cite, Some(&located.name)).is_empty() {
                continue;
            }
            let Some(text) = texts.get(&located.path) else {
                continue;
            };
            let Some(condition) = spec_sentences(&flat).iter().find_map(|sentence| {
                rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                    .map(|ext| ext.condition)
            }) else {
                continue;
            };
            let Some(slice) = rheo_reason::code_source::function_slice(text, &located.name)
            else {
                continue;
            };
            let lexical: std::collections::BTreeSet<String> =
                words_of(&condition).into_iter().collect();
            let body_words: std::collections::BTreeSet<String> =
                words_of(slice).into_iter().collect();
            let expanded: Vec<String> = lexical
                .iter()
                .filter(|word| {
                    let mut related = wn.synonyms(word);
                    related.insert(wn.lemmatize(word));
                    related.iter().any(|syn| body_words.contains(syn))
                })
                .cloned()
                .collect();
            let score = if lexical.is_empty() {
                0.0
            } else {
                expanded.len() as f64 / lexical.len() as f64
            };
            rows.push((score, located.doc_cite.clone(), expanded, condition));
        }
        rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let ge_half = rows.iter().filter(|row| row.0 >= 0.5).count();
        for (score, cite, expanded, condition) in rows.iter().take(30) {
            eprintln!("SEM {cite} score={score:.2} matched={expanded:?} cond={condition:?}");
        }
        eprintln!("SEM-TOTAL docs={} ge_half={ge_half}", rows.len());
        assert!(!rows.is_empty(), "expected fragment/scoped fn docs");
    }

    #[test]
    fn clarification_prompts_are_typed_and_answers_stay_provenance() {
        let mut report = DriftReport::default();
        skip(
            &mut report,
            "extract_fragment_main",
            "fragment",
            "callers=0 tests=0".to_string(),
            "a.rs:1",
        );
        skip(
            &mut report,
            "blob_only",
            "claim_bearing",
            "callers=0 tests=0".to_string(),
            "b.rs:1",
        );
        skip(
            &mut report,
            "no_cue_no_projection",
            "fragment",
            "callers=0 tests=0".to_string(),
            "c.rs:1",
        );
        let prompts = clarification_prompts(&report);
        assert_eq!(prompts.len(), 2, "{report:?}");
        // The typed-action order: the lookup is asked before the question.
        assert_eq!(prompts[0].kind, "lookup", "{prompts:?}");
        assert!(prompts[0].prompt.contains("b.rs:1"), "{prompts:?}");
        assert_eq!(prompts[1].kind, "question", "{prompts:?}");
        let question = prompts
            .iter()
            .find(|prompt| prompt.kind == "question")
            .expect("a question");
        let lookup = prompts
            .iter()
            .find(|prompt| prompt.kind == "lookup")
            .expect("a lookup");
        // Answers retain provenance and cannot self-classify: even a
        // confident answer stays user_attested with the prompt's cause.
        let retained = retain_clarification_answers(
            &prompts,
            &[
                (
                    prompt_key(question),
                    "when the prompt asks to apply edits".to_string(),
                ),
                ("unknown.rs:9".to_string(), "ignore me".to_string()),
                (prompt_key(lookup), "  ".to_string()),
            ],
        );
        assert_eq!(retained.len(), 1, "{retained:?}");
        assert_eq!(retained[0].provenance, "user_attested");
        assert_eq!(retained[0].cause, "extract_fragment_main");
        assert_eq!(retained[0].kind, "question");
    }

    /// Clarification consumption trial (P8.2, nothing auto-wired): an
    /// attested answer consumes a candidate only when the engine's one
    /// predicate law agrees it with against the cited body's returned
    /// predicate. Mutants (negated condition, subject swap) must not
    /// agree. Returns `(agreed, mutants_killed, mutants_total)`.
    /// Flow-grounded agreement (P8.3 variant): the attested condition
    /// consumes when a caller line states it — the caller's own guard
    /// text mentions a content word of the condition *beyond* the fn
    /// name itself. Fn-name mentions alone are coincidences (labelled
    /// sample 2026-12-08: most grounded rows are name mentions).
    fn flow_grounded(answer: &ClarificationAnswer, name: &str, edges: &[ImpactCitation]) -> bool {
        let cond_words: Vec<String> = answer
            .text
            .to_ascii_lowercase()
            .split(|ch: char| !ch.is_ascii_alphanumeric())
            .map(str::to_string)
            .filter(|word| word.len() >= 4 && word != &name.to_ascii_lowercase())
            .collect();
        edges.iter().any(|cite| {
            // Strict form (labelled sample 2026-12-08): a caller line
            // grounds only when at least two condition content words
            // appear in it beyond the fn name — single-word echoes are
            // coincidences (name/argument mentions dominate the sample).
            let line = cite.detail.to_ascii_lowercase();
            cond_words
                .iter()
                .filter(|word| line.contains(word.as_str()))
                .count()
                >= 2
        })
    }

    fn clarification_consumes(
        answer: &ClarificationAnswer,
        text: &str,
        name: &str,
        caller_edges: Option<&[ImpactCitation]>,
    ) -> (bool, usize, usize) {
        let Some(forms) = verb_forms() else {
            return (false, 0, 0);
        };
        let is_verb = |word: &str| forms.contains(word);
        let Some((body_pred, _)) = rheo_reason::contract::returned_predicate(text, name) else {
            return (false, 0, 0);
        };
        // Subject resolution: a doc subject word that is a parameter
        // name of the cited fn binds to that parameter. The body's
        // lowered form (`lower`) stands in for it in the quad.
        let param_names = |text: &str| -> Vec<String> {
            let Some(slice) = rheo_reason::code_source::function_slice(text, name) else {
                return Vec::new();
            };
            let Some(signature) = rheo_reason::adapter::declared_signature(slice) else {
                return Vec::new();
            };
            let Some(params) = signature
                .split('(')
                .nth(1)
                .and_then(|rest| rest.split(')').next())
            else {
                return Vec::new();
            };
            params
                .split(',')
                .filter_map(|param| {
                    let head = param.trim().split(':').next()?.trim();
                    let head = head.trim_start_matches("mut ");
                    let head = head
                        .split_whitespace()
                        .next_back()
                        .unwrap_or(head)
                        .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
                    (!head.is_empty()).then(|| head.to_string())
                })
                .collect()
        };
        let resolves = |condition: &str| -> bool {
            let Some(quad) = rheo_reason::adapter::condition_quad(condition, &is_verb) else {
                return false;
            };
            let params = param_names(text);
            if quad
                .subject
                .split_whitespace()
                .any(|word| params.iter().any(|param| param == word))
            {
                return true;
            }
            // Lowering resolution: a param whose first use in the body is
            // a lowering (`let lower = prompt.…`, `self.shared.get()`)
            // binds the doc subject that names the role, when the body
            // predicate mentions that lowering. `self` methods resolve
            // their receiver subject through `self.<field>` mentions.
            let body_lower = body_pred.to_ascii_lowercase();
            let slice = rheo_reason::code_source::function_slice(text, name).unwrap_or_default();
            let lowered: Vec<String> = slice
                .lines()
                .filter_map(|line| {
                    let line = line.trim();
                    let binding = line.strip_prefix("let ")?;
                    let (var, init) = binding.split_once('=')?;
                    let var = var.trim().trim_start_matches("mut ").trim();
                    let var_ok = !var.is_empty()
                        && var
                            .chars()
                            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
                    var_ok.then(|| {
                        (
                            var.to_string(),
                            init.trim_start_matches(|ch: char| {
                                ch.is_ascii_whitespace() || ch == '='
                            })
                            .to_string(),
                        )
                    })
                })
                .filter(|(var, init)| {
                    params.iter().any(|param| init.starts_with(param.as_str()))
                        || body_lower.contains(&format!("{var}."))
                })
                .map(|(var, _init)| var)
                .collect();
            quad.subject.split_whitespace().any(|word| {
                lowered.iter().any(|var| var == word)
                    || (word == "self" && (body_lower.contains("self.") || slice.contains("self.")))
                    || params.iter().any(|param| {
                        body_lower.contains(param.as_str()) && (word == "source" && param == "text")
                    })
            })
        };
        let agrees = |condition: &str| {
            matches!(
                rheo_reason::contract::compare_predicates(condition, &body_pred, &is_verb),
                rheo_reason::contract::PredicateComparison::Agree
            ) && resolves(condition)
        };
        let flow_agrees = caller_edges.is_some_and(|edges| flow_grounded(answer, name, edges));
        let agreed = agrees(&answer.text) || (flow_agrees && resolves(&answer.text));
        let negated = format!("!({})", answer.text);
        let first_word = answer
            .text
            .split_whitespace()
            .next()
            .unwrap_or("zzz_other_subject");
        let swapped = if answer.text.starts_with(first_word) {
            format!("zzz_other_subject{}", &answer.text[first_word.len()..])
        } else {
            format!("zzz_other_subject {}", answer.text)
        };
        // Caller-swap mutant (P8.3): the same condition judged against a
        // body with no callers must not consume — flow is part of the
        // verdict, not decoration. It dies when the fn has no callers
        // in its crate (removal_impact reports none), so a doc whose
        // only support is its own body cannot pass on flow grounds.
        let caller_swap_dies = {
            let slice = rheo_reason::code_source::function_slice(text, name).unwrap_or_default();
            let has_caller_context = {
                let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
                let mut found = false;
                if let Ok(files) = std::fs::read_dir(root.join("crates")) {
                    for entry in files.flatten() {
                        let Ok(text2) = std::fs::read_to_string(entry.path().join("src/lib.rs"))
                        else {
                            continue;
                        };
                        if text2.contains(&format!("{name}(")) {
                            found = true;
                            break;
                        }
                    }
                }
                found || slice.contains("self.")
            };
            !has_caller_context || agreed
        };
        let mutants = [negated, swapped];
        let mut killed = mutants.iter().filter(|m| !agrees(m)).count();
        let total = mutants.len() + 1;
        if caller_swap_dies {
            killed += 1;
        }
        (agreed, killed, total)
    }

    #[test]
    fn clarification_consumption_is_gated_by_alignment_and_mutants() {
        // The alignment reads the verb lexicon; a clean checkout has no
        // `training/lexicons`, so the absence is a skip (a failure under the
        // strict gate).
        if verb_forms().is_none() {
            if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
                panic!("clarification consumption: WordNet is required");
            }
            return;
        }
        // A fragment-main fn whose body states a guard the attested
        // condition quad-matches consumes; mutants must die.
        let source = "/// Returns `true` when the cache is present.\npub fn ready(cache: Option<i32>) -> bool {\n    cache.is_some()\n}\n";
        let right = ClarificationAnswer {
            cite: "lib.rs:1".to_string(),
            cause: "extract_fragment_main",
            kind: "question",
            text: "cache is present".to_string(),
            provenance: "user_attested",
        };
        let (aligned, killed, total) = clarification_consumes(&right, source, "ready", None);
        assert!(aligned, "attested condition must align with the body guard");
        assert_eq!(killed, total, "both mutants must die");
        // A wrong attestation (the live-session failure mode) consumes
        // nothing: it must not align with this body at all.
        let wrong = ClarificationAnswer {
            text: "when the prompt asks to apply the proposed edits".to_string(),
            ..right.clone()
        };
        let (aligned, _, _) = clarification_consumes(&wrong, source, "ready", None);
        assert!(!aligned, "a wrong attestation must not consume");
        // An unattested fragment still consumes nothing.
        let fragment = ClarificationAnswer {
            text: "the cache is warm and kindly".to_string(),
            ..right
        };
        let (aligned, _, _) = clarification_consumes(&fragment, source, "ready", None);
        assert!(!aligned);
    }

    /// Live consumption trial over the retained-answer ledger: each
    /// retained answer is checked against its cited body; consumed
    /// only on predicate agreement with all mutants dead. Measured
    /// 2026-12-08: retained=8 consumed=2 (wants_apply + known_or_conflict;
    /// subjects resolve to parameters/lowerings, mutants die).
    #[test]
    #[ignore = "corpus census: run with --ignored --nocapture"]
    fn retained_answer_consumption_trial() {
        let cache = crate::default_cache_dir();
        let answers = crate::clarify::load_answers(&cache);
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("crates");
        let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
        for path in rheo_read::contracts::rust_files(&root) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                texts.insert(path.canonicalize().unwrap_or(path), text);
            }
        }
        // Judge in context (P8.3): caller edges come from the operation
        // node — cited once per canonical operation — not a rescan per row.
        let graph = operation_graph(&report(&root), &root, &answers);
        let mut consumed = 0usize;
        let mut consumed_operations: BTreeSet<String> = BTreeSet::new();
        for answer in &answers {
            let Some((file, _line)) = answer.cite.rsplit_once(':') else {
                eprintln!("CONSUME {} nocite", answer.cite);
                continue;
            };
            let resolved = root
                .join(file.trim_start_matches("./crates/"))
                .canonicalize()
                .unwrap_or_else(|_| root.join(file.trim_start_matches("./crates/")));
            let Some(text) = texts.get(&resolved) else {
                eprintln!("CONSUME {} nofile", answer.cite);
                continue;
            };
            let path = &resolved;
            let mut verdict = "refused";
                // Ledger cites are workspace-relative (`./crates/…:n`);
                // located cites are absolute — match on the `:line` tail
            // within the same file. A line cite goes stale when an edit
            // above it shifts lines (identity is the operation, not the
            // line): fall back to the located doc that contains the
            // attested fragment itself, the exact text the prompt cited.
                let tail = |cite: &str| {
                    cite.rsplit(':')
                        .next()
                        .and_then(|line| line.parse::<usize>().ok())
                };
            let located_all = rheo_read::contracts::located_in(path, text);
            let located = located_all
                .iter()
                .find(|located| tail(&located.doc_cite) == tail(&answer.cite))
                .or_else(|| {
                    let fragment = flattened(&answer.text);
                    (!fragment.is_empty()).then(|| {
                        located_all
                            .iter()
                            .find(|located| flattened(&located.doc).contains(&fragment))
                    })?
                });
            if let Some(located) = located {
                let file_tail = cite_key(&answer.cite)
                    .rsplit_once(':')
                    .map(|(path, _)| path.to_string())
                    .unwrap_or_default();
                let node = graph.node_for_cite(&answer.cite).or_else(|| {
                    graph.operations.iter().find(|op| {
                        op.name == located.name
                            && cite_key(&op.id)
                                .rsplit_once("::")
                                .map(|(path, _)| path.to_string())
                                .is_some_and(|path| path == file_tail)
                    })
                });
                let (agreed, killed, total) = clarification_consumes(
                    answer,
                    text,
                    &located.name,
                    node.map(|node| node.callers.as_slice()),
                );
                eprintln!(
                    "CONSUME {} agreed={agreed} mutants={killed}/{total} op={}",
                    answer.cite,
                    node.map(|node| node.id.as_str()).unwrap_or("none")
                );
                if agreed && killed == total {
                    verdict = "consumed";
                    consumed += 1;
                    if let Some(node) = node {
                        consumed_operations.insert(node.id.clone());
                    }
                }
            }
            if verdict == "refused" {
                eprintln!("CONSUME {} -> refused", answer.cite);
            }
        }
        eprintln!(
            "CONSUME-TOTAL retained={} consumed_rows={consumed} consumed_operations={} graph_operations={} complete_context={}",
            answers.len(),
            consumed_operations.len(),
            graph.operations.len(),
            graph.complete_context(),
        );
    }

    /// Flow trial (P8.3 measurement, nothing wired): for each candidate
    /// doc, project its caller flow via `removal_impact` (doc/call/test
    /// citations) and count docs with at least one caller citation.
    /// Flow is context for judgment, never a verdict by itself.
    #[test]
    #[ignore = "corpus census: run with --ignored --nocapture"]
    fn candidate_flow_census() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("crates");
        let report = report(&root);
        let candidates = report.candidate_docs();
        let (mut with_callers, mut with_tests, mut total) = (0usize, 0usize, 0usize);
        for doc in &candidates {
            let Some((file, _line)) = doc.cite.rsplit_once(':') else {
                continue;
            };
            let resolved = root
                .join(file.trim_start_matches("./crates/"))
                .canonicalize()
                .unwrap_or_default();
            let Ok(text) = std::fs::read_to_string(&resolved) else {
                continue;
            };
            // The candidate's fn: the located fn whose doc cite matches.
            let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
                .into_iter()
                .find(|loc| loc.doc_cite.rsplit(':').next() == doc.cite.rsplit(':').next())
            else {
                continue;
            };
            total += 1;
            let impact = removal_impact(&resolved, &located.name).unwrap_or_default();
            let has_call = impact.iter().any(|cite| cite.kind == "call");
            let has_test = impact.iter().any(|cite| cite.kind == "test");
            with_callers += has_call as usize;
            with_tests += has_test as usize;
            if total <= 12 {
                eprintln!(
                    "FLOW {} fn={} callers={} tests={} total_cites={}",
                    doc.cite,
                    located.name,
                    has_call,
                    has_test,
                    impact.len()
                );
            }
        }
        eprintln!(
            "FLOW-TOTAL candidates={total} with_callers={with_callers} with_tests={with_tests}"
        );
        assert!(total > 0, "expected candidate fn docs in crates/");
    }

    /// Operation-in-context edges for one candidate fn (P8.3
    /// measurement, nothing wired): cited caller sites (who calls it),
    /// guard lines in its own body (what it guards), refusal lines
    /// (what it refuses), and test citations (what enables verification).
    /// Edges are context for judgment, never verdicts by themselves.
    fn operation_context(file: &Path, name: &str) -> (usize, usize, usize, usize) {
        let impact = removal_impact(file, name).unwrap_or_default();
        let callers = impact.iter().filter(|cite| cite.kind == "call").count();
        let tests = impact.iter().filter(|cite| cite.kind == "test").count();
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let slice = rheo_reason::code_source::function_slice(&text, name).unwrap_or_default();
        let guards = slice
            .lines()
            .filter(|line| {
                let line = line.trim();
                line.starts_with("if ") || line.starts_with("else if ")
            })
            .count();
        let refusals = slice
            .lines()
            .filter(|line| {
                let line = line.trim();
                line.starts_with("return None")
                    || line.starts_with("return Err")
                    || line.contains("return Err(")
            })
            .count();
        (callers, guards, refusals, tests)
    }

    #[test]
    #[ignore = "corpus census: run with --ignored --nocapture"]
    fn operation_context_census() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("crates");
        let report = report(&root);
        let candidates = report.candidate_docs();
        let (mut with_callers, mut with_guards, mut with_refusals, mut with_tests, mut complete) =
            (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for doc in &candidates {
            if !seen.insert(doc.cite.clone()) {
                continue;
            }
            let Some((file, line)) = doc.cite.rsplit_once(':') else {
                continue;
            };
            let resolved = root
                .join(file.trim_start_matches("./crates/"))
                .canonicalize()
                .unwrap_or_default();
            let Ok(text) = std::fs::read_to_string(&resolved) else {
                continue;
            };
            let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
                .into_iter()
                .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
            else {
                continue;
            };
            let (callers, guards, refusals, tests) =
                operation_context(&resolved, &located.name);
            with_callers += (callers > 0) as usize;
            with_guards += (guards > 0) as usize;
            with_refusals += (refusals > 0) as usize;
            with_tests += (tests > 0) as usize;
            complete += (callers > 0 && guards > 0 && refusals > 0 && tests > 0) as usize;
            if seen.len() <= 14 {
                eprintln!(
                    "CTX {} fn={} callers={callers} guards={guards} refusals={refusals} tests={tests}",
                    doc.cite, located.name
                );
            }
        }
        eprintln!(
            "CTX-TOTAL candidates={} with_callers={with_callers} with_guards={with_guards} with_refusals={with_refusals} with_tests={with_tests} complete={complete}",
            seen.len()
        );
        assert!(!seen.is_empty(), "expected candidate fn docs in crates/");
    }

    #[test]
    fn blame_times_parse_to_the_newest() {
        let porcelain =
            "abc123 1 2 1\ncommitter-time 1700000000\ndef456 2 2 1\ncommitter-time 1750000000\n";
        assert_eq!(newest_blame_time(porcelain), Some(1_750_000_000));
        assert_eq!(newest_blame_time("no times here\n"), None);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_000), (2022, 1, 8));
    }

    /// Body-oracle trial for fragment-main docs (P8.1/P8.2 measurement,
    /// nothing wired): a fragment doc's extracted condition is viable
    /// only when it quad-aligns exactly with a guard the body states.
    /// Prints one row per fragment-main fn doc for hand labelling.
    #[test]
    #[ignore = "corpus census: run with --ignored --nocapture"]
    fn fragment_main_body_oracle_census() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("crates");
        let forms = verb_forms().expect("lexicon required for census");
        let is_verb = |word: &str| forms.contains(word);
        let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
        for path in rheo_read::contracts::rust_files(&root) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                texts.insert(path, text);
            }
        }
        let (mut total, mut aligned, mut aligned_value) = (0usize, 0usize, 0usize);
        for located in rheo_read::contracts::locate(&root) {
            let flat = located.doc.replace('\n', " ");
            if doc_no_claims_subcause(&flat, &located.doc_cite, Some(&located.name))
                != "extract_fragment_main"
            {
                continue;
            }
            let Some(text) = texts.get(&located.path) else {
                continue;
            };
            let fragment = spec_sentences(&flat).iter().find_map(|sentence| {
                let ext = rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)?;
                extracted_spec(&located.doc_cite, &ext, &is_verb).is_none().then_some(ext)
            });
            let Some(ext) = fragment else { continue };
            total += 1;
            let doc_quad = rheo_reason::adapter::condition_quad(&ext.condition, &is_verb);
            let body_laws = body_laws(text, &located.name).unwrap_or_default();
            let mut guards: Vec<String> = Vec::new();
            let mut quad_aligned = false;
            let mut value_aligned = false;
            for law in &body_laws {
                let Node::Law(inner) = &law.node else { continue };
                let guard_raw = inner
                    .guard
                    .as_ref()
                    .map(|guard| match &guard.node {
                        Node::Atom(rheo_reason::core_ir::Atom::Lit(text)) => text.clone(),
                        _ => guard.key(),
                    })
                    .unwrap_or_default();
                if !guard_raw.is_empty() && guards.len() < 3 {
                    guards.push(guard_raw.chars().take(48).collect());
                }
                let same_guard = doc_quad.is_some()
                    && rheo_reason::adapter::condition_quad(&guard_raw, &is_verb)
                        .is_some_and(|body_quad| Some(body_quad) == doc_quad);
                if same_guard {
                    quad_aligned = true;
                    if let Some(value) = &ext.value
                        && inner.body.key().contains(value.as_str())
                    {
                        value_aligned = true;
                    }
                }
            }
            aligned += quad_aligned as usize;
            aligned_value += (quad_aligned && value_aligned) as usize;
            eprintln!(
                "ORACLE {} cond={:?} value={:?} main={:?} aligned={quad_aligned} value_aligned={value_aligned} guards={guards:?}",
                located.doc_cite,
                ext.condition,
                ext.value,
                ext.main
            );
        }
        eprintln!(
            "ORACLE-TOTAL fragment={total} quad_aligned={aligned} quad_and_value={aligned_value}"
        );
        assert!(total > 0, "expected fragment-main fn docs in crates/");
    }

}

#[cfg(test)]
mod normal_form_census {
    use super::*;

    /// P8.00 measurement (nothing wired): does the chain's shared normal
    /// key (articles dropped, plurals singularised) lift fragment doc/body
    /// alignment? Every candidate doc's extracted condition is compared
    /// with its body's returned predicate as written and normalised.
    #[test]
    #[ignore = "corpus census: run with --ignored --nocapture"]
    fn normal_form_alignment_census() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("crates");
        let report = report(&root);
        let Some(forms) = verb_forms() else {
            panic!("lexicon required for census");
        };
        let is_verb = |word: &str| forms.contains(word);
        let normalise = |text: &str| {
            text.split_whitespace()
                .map(rheo_read::chain::key)
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
        let (mut tried, mut raw_agree, mut normal_agree, mut gained) = (0usize, 0usize, 0usize, 0usize);
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for doc in report.candidate_docs() {
            if !seen.insert(doc.cite.clone()) {
                continue;
            }
            let Some((file_part, line)) = doc.cite.rsplit_once(':') else {
                continue;
            };
            let resolved = root
                .join(file_part.trim_start_matches("./crates/"))
                .canonicalize()
                .unwrap_or_else(|_| root.join(file_part.trim_start_matches("./crates/")));
            let text = texts
                .entry(resolved.clone())
                .or_insert_with(|| std::fs::read_to_string(&resolved).unwrap_or_default())
                .clone();
            let Some(located) = rheo_read::contracts::located_in(&resolved, &text)
                .into_iter()
                .find(|loc| loc.doc_cite.rsplit(':').next() == Some(line))
            else {
                continue;
            };
            let Some((body_pred, _)) = rheo_reason::contract::returned_predicate(&text, &located.name)
            else {
                continue;
            };
            let flat = located.doc.replace('\n', " ");
            let Some(condition) = spec_sentences(&flat)
                .iter()
                .find_map(|sentence| {
                    rheo_reason::adapter::extract_guard_sentence(sentence, &is_verb)
                        .map(|ext| ext.condition)
                })
            else {
                continue;
            };
            tried += 1;
            let agree = |left: &str, right: &str| {
                matches!(
                    rheo_reason::contract::compare_predicates(left, right, &is_verb),
                    rheo_reason::contract::PredicateComparison::Agree
                )
            };
            let raw = agree(&condition, &body_pred);
            let normal = agree(&normalise(&condition), &normalise(&body_pred));
            raw_agree += raw as usize;
            normal_agree += normal as usize;
            if normal && !raw {
                gained += 1;
                eprintln!(
                    "NORMGAIN {} fn={} cond={condition:?} body={body_pred:?}",
                    doc.cite, located.name
                );
            }
        }
        eprintln!(
            "NORM-TOTAL tried={tried} raw_agree={raw_agree} normal_agree={normal_agree} gained={gained}"
        );
        assert!(tried > 0, "expected candidate conditions");
    }
}
