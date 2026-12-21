//! The telos ledger: what a function is for, in the whole.
//!
//! A body does not define its own telos. The contract is stated by the
//! witnesses (tests), the callers and the doc; the **role** is the function's
//! place in the call graph. The verdict then says whether the realization is
//! already minimal for that telos, whether a cheaper one is admitted, or
//! whether the fold is forbidden because it would delete the witness.
//!
//! The first role law is `differential_reference`: a function with no
//! production caller whose tests compare it, by an equality assertion, with the
//! **public** implementation. `mean_iou_reference` is the measured witness — the
//! same operation as the optimized `mean_iou`, and the wrong place to fold. In
//! the operation graph (public functions only) the public twin is the node with
//! a production caller; the measured site is a private helper, which the
//! optimizer's file scan sees.

use crate::docdrift::{OperationGraph, OperationNode, Usage, call_usage};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A function's place in the whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Production,
    /// The slow side of a differential: its only callers are tests that
    /// compare it with a production implementation.
    Oracle,
    /// A program entry (`main`), never folded into a caller.
    Entry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DifferentialReference {
    /// The production implementation the witness compares against.
    pub compared_with: String,
    /// The test citation that performs the comparison.
    pub witness: String,
}

/// The bare name a citation line would spell: a method's owner is not part of
/// the call text (`Owner.method` is called as `.method(`).
fn bare(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// Whether the line *compares* two results: an equality assertion or an
/// explicit equality. A call on the same line is not a comparison — `let x =
/// f(a, Path::new(...))` names `new` without comparing anything (measured: the
/// loose test reported 38 false oracles).
fn is_comparison(line: &str) -> bool {
    [
        "assert_eq!(",
        "assert_ne!(",
        "debug_assert_eq!(",
        "debug_assert_ne!(",
    ]
    .iter()
    .any(|marker| line.contains(marker))
        || line.contains(" == ")
        || line.contains(" != ")
}

/// Whether `line` calls `name`, at an identifier boundary. A plain substring
/// test is wrong: `edit_plan(` contains `plan(`, so a call to one function was
/// read as a call to its suffix (measured: 38 false oracles in one report).
fn calls(line: &str, name: &str) -> bool {
    let needle = format!("{name}(");
    let mut from = 0;
    while let Some(at) = line[from..].find(&needle) {
        let at = from + at;
        let before = line[..at].chars().next_back();
        if !before.is_some_and(|ch| ch.is_alphanumeric() || ch == '_') {
            return true;
        }
        from = at + 1;
    }
    false
}

/// The differential reference, when the evidence is exactly that: no production
/// caller, at least one test, and every test call is an equality assertion that
/// also calls the public implementation. `None` for any other shape (a
/// test-only helper, a function with a production caller, a test that merely
/// calls it, a name that is a suffix of another).
pub fn differential_reference(
    op: &OperationNode,
    graph: &OperationGraph,
) -> Option<DifferentialReference> {
    // A public function is API, never a reference; a test-only public function
    // is unused API, not an oracle (the measured 38 false positives were all
    // public). The reference is a private helper.
    if op.public || !op.callers.is_empty() || op.tests.is_empty() || op.name.is_empty() {
        return None;
    }
    let name = bare(&op.name);
    if name.len() < 3 {
        return None;
    }
    let mut compared = None;
    for test in &op.tests {
        if !is_comparison(&test.detail) || !calls(&test.detail, name) {
            return None;
        }
        let twin = graph.operations.iter().find(|other| {
            let other_name = bare(&other.name);
            other.name != op.name
                && other_name.len() >= 3
                && (other.public || !other.callers.is_empty())
                && calls(&test.detail, other_name)
        })?;
        compared = Some((bare(&twin.name).to_string(), test.cite.clone()));
    }
    let (compared_with, witness) = compared?;
    Some(DifferentialReference {
        compared_with,
        witness,
    })
}

/// The function's role: oracle and entry are read from the whole; everything
/// else is production (a seam/planned-deletion role is a later slice).
pub fn role(op: &OperationNode, graph: &OperationGraph) -> Role {
    if differential_reference(op, graph).is_some() {
        return Role::Oracle;
    }
    if op.name == "main" {
        return Role::Entry;
    }
    Role::Production
}

/// What the whole says about one function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// A two-sided proof with an exact caller and a test.
    Judged,
    /// Proved, independent of the body, but missing a context edge.
    Independent,
    /// Proved only by restating the body.
    Echo,
    /// Two mirrors disagree (the contract finding).
    Contradicted,
    /// A differential reference: do not fold.
    OracleRefused,
    /// A contract the engine will not read.
    Refused,
    /// No checkable contract: not a failure, a gap.
    Silent,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Judged => "judged",
            Status::Independent => "independent",
            Status::Echo => "echo",
            Status::Contradicted => "contradicted",
            Status::OracleRefused => "oracle-refused",
            Status::Refused => "refused",
            Status::Silent => "silent",
        }
    }
}

/// The status of one row. `OracleRefused` outranks the contract classes: the
/// role is a fact about the place, not about the doc.
pub fn status(op: &OperationNode, graph: &OperationGraph) -> Status {
    if differential_reference(op, graph).is_some() {
        return Status::OracleRefused;
    }
    let Some(contract) = &op.contract else {
        return Status::Silent;
    };
    match contract.verdict {
        "refused" => Status::Refused,
        "violated" => Status::Contradicted,
        _ if contract.law == "echo" => Status::Echo,
        _ if op.edges_exact && !op.callers.is_empty() && !op.tests.is_empty() => Status::Judged,
        _ => Status::Independent,
    }
}

/// The shape of the interaction a membrane actually supports. The telos of a
/// function is not its body's text; it is the distinction the environment can
/// observe. A discriminating return (`bool`, `Option`, `Result`, `Ordering`)
/// that every exact caller discards is a distinction computed and never read;
/// a fallible return that every caller unwraps is a branch advertised and
/// collapsed. Both are morphological mismatches with two citations, not
/// verdicts about the body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Morphology {
    /// A discriminating answer reaches a condition, a binding, or a match.
    Observed,
    /// A discriminating answer is discarded at every exact use.
    Unobserved,
    /// A fallible answer (`Option`/`Result`) is unwrapped at every exact use.
    Collapsed,
    /// A command (unit) or plain data: no decision is the membrane's job.
    Data,
    /// No exact caller in the scanned corpus: the environment is absent.
    Absent,
    /// The declared return could not be read.
    Unknown,
}

impl Morphology {
    pub fn label(self) -> &'static str {
        match self {
            Morphology::Observed => "observed",
            Morphology::Unobserved => "unobserved",
            Morphology::Collapsed => "collapsed",
            Morphology::Data => "data",
            Morphology::Absent => "absent",
            Morphology::Unknown => "unknown",
        }
    }
}

/// The bare return head (`io::Result<()>` -> `Result`).
fn return_head(ret: &str) -> &str {
    let head = ret.split('<').next().unwrap_or(ret).trim();
    head.rsplit("::").next().unwrap_or(head).trim()
}

fn discriminating(ret: &str) -> bool {
    matches!(
        return_head(ret),
        "bool" | "Option" | "Result" | "Ordering" | "ControlFlow"
    )
}

fn fallible(ret: &str) -> bool {
    matches!(return_head(ret), "Option" | "Result")
}

/// The membrane/environment coherence for one function.
pub fn morphology(op: &OperationNode) -> Morphology {
    let Some(ret) = op.return_kind.as_deref() else {
        return Morphology::Unknown;
    };
    if !discriminating(ret) {
        return Morphology::Data;
    }
    let callers: Vec<_> = op
        .callers
        .iter()
        .filter(|c| !crate::docdrift::is_import(&c.detail))
        .collect();
    if !op.edges_exact || callers.is_empty() {
        return Morphology::Absent;
    }
    let name = op.name.rsplit('.').next().unwrap_or(&op.name);
    let uses: Vec<Usage> = callers
        .iter()
        .map(|c| call_usage(&c.detail, name))
        .chain(
            op.tests
                .iter()
                .filter(|c| !crate::docdrift::is_import(&c.detail))
                .map(|c| call_usage(&c.detail, name)),
        )
        .collect();
    if fallible(ret) && uses.iter().all(|u| *u == Usage::Unwrap) {
        return Morphology::Collapsed;
    }
    if uses.iter().all(|u| *u == Usage::Discard) {
        return Morphology::Unobserved;
    }
    Morphology::Observed
}

/// A membrane whose shape and environment disagree, with both citations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MorphologyFinding {
    pub membrane: String,
    pub kind: &'static str,
    pub ret: String,
    pub uses: Vec<String>,
}

/// The morphology census over every named row.
pub fn morphology_census(graph: &OperationGraph) -> BTreeMap<&'static str, usize> {
    let mut counts = BTreeMap::new();
    for op in &graph.operations {
        if op.name.is_empty() {
            continue;
        }
        *counts.entry(morphology(op).label()).or_insert(0) += 1;
    }
    counts
}

/// Every `unobserved`/`collapsed` membrane, each exact use cited.
pub fn morphology_findings(graph: &OperationGraph) -> Vec<MorphologyFinding> {
    let mut out = Vec::new();
    for op in &graph.operations {
        if op.name.is_empty() {
            continue;
        }
        let kind = morphology(op);
        if !matches!(kind, Morphology::Unobserved | Morphology::Collapsed) {
            continue;
        }
        out.push(MorphologyFinding {
            membrane: op.id.clone(),
            kind: kind.label(),
            ret: op.return_kind.clone().unwrap_or_default(),
            uses: op
                .callers
                .iter()
                .chain(op.tests.iter())
                .filter(|c| {
                    !crate::docdrift::is_import(&c.detail)
                        && matches!(
                            call_usage(&c.detail, op.name.rsplit('.').next().unwrap_or(&op.name)),
                            Usage::Discard | Usage::Unwrap
                        )
                })
                .map(|c| c.cite.clone())
                .collect(),
        });
    }
    out
}

/// The partition over every function row, with a citation per row.
#[derive(Debug, Clone, Default)]
pub struct Partition {
    pub counts: BTreeMap<&'static str, usize>,
    pub total: usize,
    /// `(status label, file::name)` for every row; the full publication.
    pub rows: Vec<(&'static str, String)>,
}

impl Partition {
    pub fn count(&self, status: Status) -> usize {
        self.counts.get(status.label()).copied().unwrap_or(0)
    }
}

/// Every function row gets a status and a citation; module nodes are omitted.
pub fn partition(graph: &OperationGraph) -> Partition {
    let mut partition = Partition::default();
    for op in &graph.operations {
        if op.name.is_empty() {
            continue;
        }
        let status = status(op, graph);
        *partition.counts.entry(status.label()).or_default() += 1;
        partition.total += 1;
        partition
            .rows
            .push((status.label(), format!("{}::{}", op.file, op.name)));
    }
    partition
}

/// The telos verdict for one function, with the realization when a cheaper
/// one is admitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Already minimal for its telos.
    Canonical,
    /// A cheaper realization passes the witnesses; name it.
    Suboptimal(String),
    /// The fold would delete the witness; cite both sides.
    OracleRefused(DifferentialReference),
    /// No telos is stated: `Unknown`, never "bad".
    Unfounded,
    /// Two mirrors disagree; cite the law.
    Contradicted(String),
    /// Not a telos verdict (echo/independent/refused): name the reason.
    Undecided(&'static str),
}

/// Classify one function. `chosen` is the realization `feature::choose`
/// selected, when the caller ran it; `None` means no cheaper candidate was
/// offered. The function itself never invents a candidate.
pub fn classify(op: &OperationNode, graph: &OperationGraph, chosen: Option<&str>) -> Verdict {
    if let Some(reference) = differential_reference(op, graph) {
        return Verdict::OracleRefused(reference);
    }
    match status(op, graph) {
        Status::Contradicted => Verdict::Contradicted(
            op.contract
                .as_ref()
                .map(|contract| contract.law.clone())
                .unwrap_or_default(),
        ),
        Status::Silent => Verdict::Unfounded,
        Status::Judged => match chosen {
            Some(name) => Verdict::Suboptimal(name.to_string()),
            None => Verdict::Canonical,
        },
        other => Verdict::Undecided(other.label()),
    }
}

/// A private helper compared with a public implementation by a test: the
/// differential reference the operation graph cannot see (it reads public
/// functions only). This is the measured `mean_iou_reference` shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivateReference {
    pub twin: String,
    /// 1-based lines: the private definition and the witness call.
    pub definition_line: usize,
    pub witness_line: usize,
}

/// The declaration prefix of a function at `at` on its own line.
fn declaration(source: &str, at: usize) -> &str {
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    &source[line_start..at]
}

fn is_external_public(prefix: &str) -> bool {
    prefix.split_whitespace().any(|word| word == "pub")
}

fn collapse_space(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn split_params(params: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (index, ch) in params.char_indices() {
        match ch {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&params[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    out.push(&params[start..]);
    out
}

/// Parameter types and return type, names excluded.
type SignatureKey = (Vec<String>, String);

/// The parameter types and return type of a function, names excluded. A
/// differential reference has the twin's signature; a test constructor does
/// not.
fn signature_key(source: &str, name: &str) -> Option<SignatureKey> {
    let slice = rheo_reason::code_source::function_slice(source, name)?;
    let open = slice.find('(')?;
    let mut depth = 0i32;
    let mut close = None;
    for (offset, ch) in slice[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let params = &slice[open + 1..close];
    let tail = &slice[close + 1..];
    let ret = tail
        .find("->")
        .map(|at| {
            let rest = &tail[at + 2..];
            let end = rest.find(['{', ';']).unwrap_or(rest.len());
            collapse_space(rest[..end].trim())
        })
        .unwrap_or_default();
    let mut types = Vec::new();
    for part in split_params(params) {
        let part = part.trim();
        if part.is_empty() || part.starts_with("&self") || part.starts_with("self") {
            continue;
        }
        let ty = part
            .split_once(':')
            .map(|(_, ty)| ty.trim())
            .unwrap_or(part);
        types.push(collapse_space(ty));
    }
    Some((types, ret))
}

/// Byte ranges of `#[cfg(test)] mod` regions. A test assertion can live in any
/// of them; production code after the first test module is not a witness.
fn test_regions(source: &str) -> Vec<(usize, usize)> {
    let mut regions = Vec::new();
    for (at, _) in source.match_indices("#[cfg(test)]") {
        let after = at + "#[cfg(test)]".len();
        let Some(brace) = source[after..].find('{') else {
            continue;
        };
        let brace = after + brace;
        if brace - after > 160 || !source[after..brace].contains("mod") {
            continue;
        }
        if let Some(close) = rheo_reason::adapter::matching_brace(source, brace) {
            regions.push((at, close));
        }
    }
    if regions.is_empty()
        && let Some(at) = source.find("#[cfg(test)]")
    {
        regions.push((at, source.len()));
    }
    regions
}

/// Equality assertions as statements, not lines: rustfmt puts the two calls on
/// separate lines inside one `assert_eq!(…)`. Returns `(byte offset, 1-based
/// line, collapsed statement)` for each assertion macro and each single-line
/// equality.
fn comparison_windows(source: &str) -> Vec<(usize, usize, String)> {
    let mut windows = Vec::new();
    for marker in [
        "assert_eq!(",
        "assert_ne!(",
        "debug_assert_eq!(",
        "debug_assert_ne!(",
    ] {
        for (at, _) in source.match_indices(marker) {
            let open = at + marker.len() - 1;
            let mut depth = 0i32;
            let mut in_string = false;
            let mut escaped = false;
            let mut in_comment = false;
            let mut close = None;
            for (offset, ch) in source[open..].char_indices() {
                if in_comment {
                    if ch == '\n' {
                        in_comment = false;
                    }
                    continue;
                }
                if in_string {
                    if escaped {
                        escaped = false;
                    } else if ch == '\\' {
                        escaped = true;
                    } else if ch == '"' {
                        in_string = false;
                    }
                    continue;
                }
                match ch {
                    '"' => in_string = true,
                    '/' if source[open + offset..].starts_with("//") => in_comment = true,
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            close = Some(open + offset);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(close) = close {
                windows.push((
                    at,
                    source[..at].matches('\n').count() + 1,
                    collapse_space(&source[at..=close]),
                ));
            }
        }
    }
    for (index, line) in source.lines().enumerate() {
        if line.contains(" == ") || line.contains(" != ") {
            let at = source
                .split_inclusive('\n')
                .take(index)
                .map(str::len)
                .sum::<usize>();
            windows.push((at, index + 1, collapse_space(line)));
        }
    }
    windows.sort_by_key(|(at, _, _)| *at);
    windows
}

/// The per-file facts a private-reference scan reuses: test regions, equality
/// assertions, and the public twins with their signatures.
struct ReferenceScan {
    regions: Vec<(usize, usize)>,
    windows: Vec<(usize, usize, String)>,
    public: Vec<(String, Option<SignatureKey>)>,
}

fn reference_scan(source: &str) -> ReferenceScan {
    let public = rheo_reason::code_source::function_entries(source)
        .into_iter()
        .filter_map(|(printed, at)| {
            let prefix = declaration(source, at);
            if is_external_public(prefix) && !printed.contains('.') {
                let key = signature_key(source, &printed);
                Some((printed, key))
            } else {
                None
            }
        })
        .collect();
    ReferenceScan {
        regions: test_regions(source),
        windows: comparison_windows(source),
        public,
    }
}

fn private_reference_in(
    source: &str,
    name: &str,
    scan: &ReferenceScan,
) -> Option<PrivateReference> {
    let slice = rheo_reason::code_source::function_slice(source, name)?;
    let at = source.find(slice)?;
    if is_external_public(declaration(source, at)) {
        return None;
    }
    let definition_line = source[..at].matches('\n').count() + 1;
    let bare = name.rsplit('.').next().unwrap_or(name);
    let key = signature_key(source, name)?;
    for (offset, line, statement) in &scan.windows {
        if *line == definition_line
            || !calls(statement, bare)
            || !scan
                .regions
                .iter()
                .any(|(start, end)| offset >= start && offset <= end)
        {
            continue;
        }
        if let Some((twin, _)) = scan.public.iter().find(|(twin, twin_key)| {
            twin != name && calls(statement, twin) && twin_key.as_ref() == Some(&key)
        }) {
            return Some(PrivateReference {
                twin: twin.clone(),
                definition_line,
                witness_line: *line,
            });
        }
    }
    None
}

/// A private function in `source` whose only call sites are tests that compare
/// it, by an equality assertion, with a public function of the same file with
/// the same signature. The assertion must be inside a `#[cfg(test)]` region.
pub fn private_reference(source: &str, name: &str) -> Option<PrivateReference> {
    let scan = reference_scan(source);
    private_reference_in(source, name, &scan)
}

/// A guide claim contradicted by a code fact: the guide requires a
/// dependency the code has retired. Two citations, one derivation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideMisfit {
    pub dependency: String,
    pub guide_cite: String,
    pub code_cite: String,
    pub derivation: String,
}

fn requirement_tokens(lower_line: &str) -> Vec<String> {
    fn is_token_char(ch: char) -> bool {
        ch.is_alphanumeric() || ch == '-' || ch == '_'
    }
    fn token_before(line: &str, needle: &str) -> Option<String> {
        let at = line.find(needle)?;
        let before = line[..at].trim_end_matches(|ch: char| !is_token_char(ch));
        let start = before
            .char_indices()
            .rev()
            .find(|(_, ch)| !is_token_char(*ch))
            .map(|(index, ch)| index + ch.len_utf8())
            .unwrap_or(0);
        let token = &before[start..];
        (token.len() >= 3).then(|| token.to_string())
    }
    fn token_after_marker(line: &str, marker: &str) -> Option<String> {
        let at = line.find(marker)? + marker.len();
        let rest = &line[at..];
        // Skip the remainder of the marker word (`requirements` -> `ments`)
        // and any punctuation, then take the next token.
        let rest = rest.trim_start_matches(|ch: char| ch.is_alphanumeric());
        let rest = rest.trim_start_matches(|ch: char| !is_token_char(ch));
        let end = rest
            .find(|ch: char| !is_token_char(ch))
            .unwrap_or(rest.len());
        let token = &rest[..end];
        (token.len() >= 3).then(|| token.to_string())
    }
    let mut tokens = Vec::new();
    if let Some(dep) = token_before(lower_line, "on path") {
        tokens.push(dep);
    }
    for marker in ["requires", "require", "needs", "need"] {
        if let Some(dep) = token_after_marker(lower_line, marker) {
            if !tokens.contains(&dep) {
                tokens.push(dep);
            }
            break;
        }
    }
    tokens
}

/// Guide claims of an external dependency contradicted by a code retirement
/// fact. The guide line must state a requirement (`requires`, `needs`, or
/// `on PATH`); the code line must name the same dependency as retired
/// (`is gone`, `was retired`, `retired:`, `no longer`, `is retired`).
/// Anything weaker refuses: no witness, no misfit.
pub fn retired_dependency_misfits(
    guide_path: &std::path::Path,
    guide_text: &str,
    code_files: &[(PathBuf, String)],
) -> Vec<GuideMisfit> {
    let mut out = Vec::new();
    for (line_index, line) in guide_text.lines().enumerate() {
        let lower = line.to_lowercase();
        for dependency in requirement_tokens(&lower) {
            for (path, text) in code_files {
                for (code_index, code_line) in text.lines().enumerate() {
                    let code_lower = code_line.to_lowercase();
                    let names_it = code_lower
                        .split(|ch: char| !(ch.is_alphanumeric() || ch == '-' || ch == '_'))
                        .any(|token| token == dependency);
                    let retires_it = [
                        "is gone",
                        "was retired",
                        "retired:",
                        "no longer",
                        "is retired",
                    ]
                    .iter()
                    .any(|marker| code_lower.contains(marker));
                    if names_it && retires_it {
                        out.push(GuideMisfit {
                            dependency: dependency.clone(),
                            guide_cite: format!("{}:{}", guide_path.display(), line_index + 1),
                            code_cite: format!("{}:{}", path.display(), code_index + 1),
                            derivation: format!("guide requires `{dependency}`; code retires it"),
                        });
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| (&a.guide_cite, &a.code_cite).cmp(&(&b.guide_cite, &b.code_cite)));
    out.dedup();
    out
}

/// Every private differential reference in one file, in source order.
pub fn private_references(source: &str) -> Vec<(String, PrivateReference)> {
    let scan = reference_scan(source);
    rheo_reason::code_source::function_entries(source)
        .into_iter()
        .filter_map(|(name, _)| {
            private_reference_in(source, &name, &scan).map(|reference| (name, reference))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docdrift::{ImpactCitation, OperationContract};

    fn cite(kind: &'static str, cite: &str, detail: &str) -> ImpactCitation {
        ImpactCitation {
            kind,
            cite: cite.to_string(),
            detail: detail.to_string(),
        }
    }

    fn node(name: &str, file: &str) -> OperationNode {
        OperationNode {
            name: name.to_string(),
            file: file.to_string(),
            ..Default::default()
        }
    }

    fn proved(law: &str) -> OperationContract {
        OperationContract {
            verdict: "proved",
            doc: "doc.rs:1".to_string(),
            body: "body.rs:2".to_string(),
            law: law.to_string(),
        }
    }

    fn judged(op: &mut OperationNode) {
        op.contract = Some(proved("guard"));
        op.edges_exact = true;
        op.callers = vec![cite("call", "src/lib.rs:3", "let x = f(y);")];
        op.tests = vec![cite("test", "tests/t.rs:4", "assert!(f(y));")];
    }

    /// The measured case: a slow reference compared with the optimized
    /// implementation, called from tests only.
    #[test]
    fn a_test_only_reference_compared_with_production_is_an_oracle() {
        let mut reference = node("mean_iou_reference", "metrics.rs");
        reference.tests = vec![cite(
            "test",
            "metrics.rs:1716",
            "assert_eq!(mean_iou(&a, &b, classes), mean_iou_reference(&a, &b, classes));",
        )];
        let mut production = node("mean_iou", "metrics.rs");
        production.callers = vec![cite("call", "lib.rs:9", "mean_iou(a, b, c)")];
        let graph = OperationGraph {
            operations: vec![reference.clone(), production],
        };
        let receipt = differential_reference(&reference, &graph).expect("the oracle");
        assert_eq!(receipt.compared_with, "mean_iou");
        assert_eq!(receipt.witness, "metrics.rs:1716");
        assert_eq!(role(&reference, &graph), Role::Oracle);
        assert_eq!(status(&reference, &graph), Status::OracleRefused);
        assert_eq!(
            classify(&reference, &graph, Some("histogram")),
            Verdict::OracleRefused(receipt)
        );
    }

    /// A call to `edit_plan(` is not a call to `plan(`: the boundary is the
    /// difference between 38 reported oracles and none.
    #[test]
    fn a_name_suffix_is_not_a_call() {
        let mut plan = node("plan", "a.rs");
        plan.callers = vec![cite("call", "b.rs:1", "plan(x)")];
        let mut edit_plan = node("edit_plan", "a.rs");
        edit_plan.tests = vec![cite("test", "a.rs:90", "assert!(edit_plan(x).is_some());")];
        // A call in a `let` is not a comparison, even when a production `new`
        // is called in its arguments.
        let mut construct = node("extract_constants", "a.rs");
        construct.tests = vec![cite(
            "test",
            "a.rs:91",
            "let items = extract_constants(source, Path::new(\"lib.rs\"));",
        )];
        let mut new = node("new", "a.rs");
        new.callers = vec![cite("call", "b.rs:2", "new()")];
        let graph = OperationGraph {
            operations: vec![plan, edit_plan.clone(), construct.clone(), new],
        };
        assert!(differential_reference(&edit_plan, &graph).is_none());
        assert!(differential_reference(&construct, &graph).is_none());
        assert!(calls("let p = plan(x);", "plan"));
        assert!(!calls("let p = edit_plan(x);", "plan"));
        assert!(calls("p.plan(x)", "plan"));
    }

    /// The real measured shape: a private slow reference compared with the
    /// public implementation inside `#[cfg(test)]`.
    #[test]
    fn a_private_test_reference_is_found_by_the_file_scan() {
        let source = "pub fn fast(x: i32) -> i32 {\n    x * 2\n}\n\n#[cfg(test)]\nmod tests {\n    fn slow_reference(x: i32) -> i32 {\n        x + x\n    }\n\n    #[test]\n    fn agrees() {\n        assert_eq!(fast(3), slow_reference(3));\n    }\n}\n";
        let reference = private_reference(source, "slow_reference").expect("the oracle");
        assert_eq!(reference.twin, "fast");
        assert_eq!(reference.definition_line, 7);
        assert_eq!(reference.witness_line, 13);
        // A public function is not a private reference.
        assert!(private_reference(source, "fast").is_none());
        // A constructor with a different signature is not a reference.
        let mismatched = source.replace(
            "pub fn fast(x: i32) -> i32 {",
            "pub fn fast(x: i64) -> i64 {",
        );
        assert!(private_reference(&mismatched, "slow_reference").is_none());
        // rustfmt puts each call on its own line inside one assertion.
        let wrapped = source.replace(
            "assert_eq!(fast(3), slow_reference(3));",
            "assert_eq!(\n            fast(3),\n            slow_reference(3)\n        );",
        );
        let wrapped_reference =
            private_reference(&wrapped, "slow_reference").expect("the wrapped oracle");
        assert_eq!(wrapped_reference.twin, "fast");
        assert_eq!(wrapped_reference.witness_line, 13);
    }

    /// A public function is API, even when only tests call it. This is the
    /// measured 38-row false positive: `edit_plan` is not a reference for
    /// `plan` merely because its test compares them.
    #[test]
    fn a_public_function_is_not_a_reference() {
        let mut edit_plan = node("edit_plan", "a.rs");
        edit_plan.public = true;
        edit_plan.tests = vec![cite(
            "test",
            "a.rs:90",
            "assert_eq!(edit_plan(x), plan(x));",
        )];
        let mut plan = node("plan", "a.rs");
        plan.public = true;
        let graph = OperationGraph {
            operations: vec![edit_plan.clone(), plan],
        };
        assert!(differential_reference(&edit_plan, &graph).is_none());
        assert_eq!(role(&edit_plan, &graph), Role::Production);
    }

    #[test]
    fn a_test_only_helper_without_a_production_twin_is_not_an_oracle() {
        let mut helper = node("fixture", "tests.rs");
        helper.tests = vec![cite("test", "tests.rs:5", "let x = fixture(2);")];
        let graph = OperationGraph {
            operations: vec![helper.clone()],
        };
        assert!(differential_reference(&helper, &graph).is_none());
        assert_eq!(role(&helper, &graph), Role::Production);
    }

    #[test]
    fn a_function_with_a_production_caller_is_not_an_oracle() {
        let mut used = node("parse", "src.rs");
        used.callers = vec![cite("call", "main.rs:3", "parse(x)")];
        used.tests = vec![cite(
            "test",
            "tests.rs:9",
            "assert_eq!(parse(x), reference(x));",
        )];
        let mut reference = node("reference", "tests.rs");
        reference.tests = vec![cite(
            "test",
            "tests.rs:9",
            "assert_eq!(parse(x), reference(x));",
        )];
        let graph = OperationGraph {
            operations: vec![used.clone(), reference],
        };
        assert!(differential_reference(&used, &graph).is_none());
    }

    /// The four kinds the discernment gate labels, at precision 1.00.
    #[test]
    fn the_four_kinds_are_labelled_exactly() {
        // canonical: judged, no cheaper realization offered.
        let mut canonical = node("canonical", "a.rs");
        judged(&mut canonical);
        // suboptimal: judged, a cheaper realization passes the witnesses.
        let mut suboptimal = node("suboptimal", "a.rs");
        judged(&mut suboptimal);
        // oracle: the reference of a differential.
        let mut oracle = node("slow_reference", "a.rs");
        oracle.tests = vec![cite(
            "test",
            "a.rs:40",
            "assert_eq!(fast(&x), slow_reference(&x));",
        )];
        let mut fast = node("fast", "a.rs");
        fast.callers = vec![cite("call", "b.rs:1", "fast(x)")];
        // unfounded: no doc, no witness.
        let unfounded = node("mystery", "a.rs");
        let graph = OperationGraph {
            operations: vec![
                canonical.clone(),
                suboptimal.clone(),
                oracle.clone(),
                fast,
                unfounded.clone(),
            ],
        };
        let labelled = [
            (classify(&canonical, &graph, None), "canonical"),
            (
                classify(&suboptimal, &graph, Some("histogram")),
                "suboptimal",
            ),
            (classify(&oracle, &graph, None), "oracle-refused"),
            (classify(&unfounded, &graph, None), "unfounded"),
        ];
        let mut right = 0usize;
        for (verdict, want) in &labelled {
            let got = match verdict {
                Verdict::Canonical => "canonical",
                Verdict::Suboptimal(_) => "suboptimal",
                Verdict::OracleRefused(_) => "oracle-refused",
                Verdict::Unfounded => "unfounded",
                _ => "other",
            };
            if got == *want {
                right += 1;
            }
        }
        let precision = right as f64 / labelled.len() as f64;
        assert_eq!(precision, 1.0, "{labelled:?}");
        assert_eq!(partition(&graph).total, 5);
        assert_eq!(partition(&graph).count(Status::OracleRefused), 1);
    }

    /// The seeded live case: the guide requires a dependency the code has
    /// retired. Both citations are named; the derivation states both sides.
    #[test]
    fn a_retired_dependency_is_a_guide_misfit() {
        let guide = "Requirements: `ffmpeg` + `colmap` on PATH (SfM).";
        let code = [(
            std::path::PathBuf::from("src/bin/dzog_gen.rs"),
            "let mut solver = String::from(\"native\");\n\
             let msg = \"--solver was retired: the native front-end is the only builder (COLMAP is gone)\";"
                .to_string(),
        )];
        let misfits = retired_dependency_misfits(std::path::Path::new("README.md"), guide, &code);
        assert_eq!(misfits.len(), 1, "{misfits:?}");
        assert_eq!(misfits[0].dependency, "colmap");
        assert_eq!(misfits[0].guide_cite, "README.md:1");
        assert_eq!(misfits[0].code_cite, "src/bin/dzog_gen.rs:2");
    }

    /// Precision negatives: a requirement the code still satisfies, a mere
    /// mention, and a retirement of some other token are not misfits.
    #[test]
    fn satisfied_and_mentioned_dependencies_are_not_misfits() {
        let code = [(
            std::path::PathBuf::from("src/bin/dzog_gen.rs"),
            "let ffmpeg = find(\"ffmpeg\");\n\
             let msg = \"the old builder was retired\";"
                .to_string(),
        )];
        let satisfied = retired_dependency_misfits(
            std::path::Path::new("README.md"),
            "Requirements: `ffmpeg` on PATH.",
            &code,
        );
        assert!(satisfied.is_empty(), "{satisfied:?}");
        let mentioned = retired_dependency_misfits(
            std::path::Path::new("README.md"),
            "We used to rely on colmap for SfM poses.",
            &code,
        );
        assert!(mentioned.is_empty(), "{mentioned:?}");
    }

    fn membrane(name: &str, ret: &str) -> OperationNode {
        OperationNode {
            id: format!("src/lib.rs::{name}"),
            file: "src/lib.rs".to_string(),
            name: name.to_string(),
            public: true,
            edges_exact: true,
            return_kind: Some(ret.to_string()),
            ..Default::default()
        }
    }

    /// The measured defect class: a boolean no caller reads.
    #[test]
    fn a_bool_every_caller_discards_is_unobserved() {
        let mut probe = membrane("is_empty", "bool");
        probe.callers = vec![
            cite("call", "src/a.rs:4", "store.is_empty();"),
            cite("call", "src/b.rs:9", "guard.is_empty();"),
        ];
        assert_eq!(morphology(&probe), Morphology::Unobserved);
        let graph = OperationGraph {
            operations: vec![probe],
        };
        let findings = morphology_findings(&graph);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].membrane, "src/lib.rs::is_empty");
        assert_eq!(findings[0].uses, vec!["src/a.rs:4", "src/b.rs:9"]);
    }

    /// A condition observes the distinction: the same bool is coherent.
    #[test]
    fn a_bool_used_in_a_condition_is_observed() {
        let mut probe = membrane("is_empty", "bool");
        probe.callers = vec![cite("call", "src/a.rs:4", "if store.is_empty() {")];
        assert_eq!(morphology(&probe), Morphology::Observed);
    }

    /// A fallible membrane every caller unwraps advertises a branch the
    /// environment collapses.
    #[test]
    fn a_fallible_return_every_caller_unwraps_is_collapsed() {
        let mut parse = membrane("parse", "Result<usize, Error>");
        parse.callers = vec![
            cite("call", "src/a.rs:4", "let n = parse(s).unwrap();"),
            cite("call", "src/b.rs:9", r#"let m = parse(t).expect("n");"#),
        ];
        assert_eq!(morphology(&parse), Morphology::Collapsed);
        // One handled branch makes it coherent.
        parse
            .callers
            .push(cite("call", "src/c.rs:2", "match parse(u) {"));
        assert_eq!(morphology(&parse), Morphology::Observed);
    }

    /// A test assertion observes the boolean; only the production calls
    /// discard it. The distinction is specified even if production ignores it.
    #[test]
    fn a_test_assertion_observes_the_value() {
        let mut add = membrane("add_signed_spec", "bool");
        add.callers = vec![cite(
            "call",
            "src/read.rs:410",
            "program.add_signed_spec(spec);",
        )];
        add.tests = vec![cite(
            "test",
            "src/lib.rs:1212",
            "assert!(program.add_signed_spec(&spec));",
        )];
        assert_eq!(morphology(&add), Morphology::Observed);
        assert!(
            morphology_findings(&OperationGraph {
                operations: vec![add],
            })
            .is_empty()
        );
    }

    /// A value passed to an outer call is consumed, not discarded.
    #[test]
    fn an_outer_call_is_not_a_discard() {
        let mut inner = membrane("inner", "bool");
        inner.callers = vec![cite("call", "src/a.rs:4", "record(inner(x));")];
        assert_eq!(morphology(&inner), Morphology::Observed);
    }

    /// A re-export is not a use that discards: the `enfold` false positive.
    #[test]
    fn a_pub_use_is_not_an_unobserved_use() {
        let mut enfold = membrane("enfold", "Option<ArmTable>");
        enfold.callers = vec![cite(
            "call",
            "src/adapter.rs:52",
            "pub use crate::arm_table::{ArmRow, ArmTable, enfold as enfold_arms};",
        )];
        assert_eq!(morphology(&enfold), Morphology::Absent);
        let graph = OperationGraph {
            operations: vec![enfold],
        };
        assert!(morphology_findings(&graph).is_empty());
    }

    /// A command is not a value decision, and an absent environment is a gap.
    #[test]
    fn a_command_and_an_absent_environment_are_not_findings() {
        let mut apply = membrane("apply", "()");
        apply.callers = vec![cite("call", "src/a.rs:4", "apply(x);")];
        assert_eq!(morphology(&apply), Morphology::Data);
        let no_caller = membrane("unused", "bool");
        assert_eq!(morphology(&no_caller), Morphology::Absent);
    }
}
