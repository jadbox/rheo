//! Phase 10.3: the delete/update/generate matching laws over the report
//! findings. A row is a proposal with two citations; a missing test is a
//! review item, never a deletion.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rheo_code::proposal::{Change, ChangeSet, Citation, Kind, Oracle, ProposalBasis};
use rheo_rust::census::{BodyFact, DuplicateGroup};

pub(crate) struct ProposalReport {
    pub changes: ChangeSet,
    pub refused: Vec<String>,
}

impl ProposalReport {
    pub fn counts(&self) -> (usize, usize, usize) {
        let mut delete = 0;
        let mut update = 0;
        let mut generate = 0;
        for change in &self.changes.changes {
            match change.kind {
                Kind::Delete => delete += 1,
                Kind::Update => update += 1,
                Kind::Generate => generate += 1,
            }
        }
        (delete, update, generate)
    }
}

/// The real changelog over a project root. The report passes its own data;
/// the `ask` spec route uses this convenience.
pub(crate) fn changelog(root: &Path) -> ProposalReport {
    if let Ok(view) = rheo_host::view::WorkspaceView::open(root)
        && let (Ok(facts), Ok(contracts)) =
            (view.census(), view.contract_report(None, None))
    {
        let tested = view.tested_report().ok();
        let tests = crate::arch::test_findings_with_report(root, tested.as_ref());
        let arch = crate::arch::findings(root);
        return proposals(root, &facts, &contracts, &arch, &tests, tested.as_ref());
    }
    let facts = crate::crawl::census(root);
    let contracts = rheo_read::contracts::report(root);
    let arch = crate::arch::findings(root);
    let tested = plugin_lsp::scan_workspace(root).ok();
    let tests = crate::arch::test_findings_with_report(root, tested.as_ref());
    proposals(root, &facts, &contracts, &arch, &tests, tested.as_ref())
}

pub(crate) fn proposals(
    root: &Path,
    facts: &[BodyFact],
    contracts: &rheo_read::contracts::ContractReport,
    arch: &[crate::arch::ArchFinding],
    tests: &[crate::arch::TestFinding],
    tested: Option<&plugin_lsp::TestedReport>,
) -> ProposalReport {
    let mut changes = Vec::new();
    let mut refused = Vec::new();

    // A missing test is a review item: a Generate row, never a Delete.
    for test in tests {
        changes.push(Change::new(
            Kind::Generate,
            citation(&test.claim, &test.claim),
            citation(&test.file, &format!("{} ({})", test.file, test.name)),
            String::new(),
            ProposalBasis::Observed,
            BTreeMap::new(),
            Oracle::Refused(
                "a generated test needs the function's behavior and arguments".to_string(),
            ),
        ));
    }

    // A contract violation is an Update; a refusal has no checkable contract.
    // Skip gitignored scratch fixtures under `tmpagent/`.
    for finding in &contracts.findings {
        if finding.doc.contains("tmpagent/") || finding.body.contains("tmpagent/") {
            refused.push(format!(
                "contract {} vs {}: scratch fixture under tmpagent/",
                finding.doc, finding.body
            ));
            continue;
        }
        changes.push(Change::new(
            Kind::Update,
            citation(&finding.doc, &finding.doc),
            citation(&finding.body, &finding.body),
            String::new(),
            ProposalBasis::Observed,
            before_hash(root, &finding.body),
            Oracle::Command("cargo test".to_string()),
        ));
    }
    for refusal in &contracts.refusals {
        refused.push(format!(
            "contract {} vs {}: {}",
            refusal.doc, refusal.body, refusal.reason
        ));
    }

    // An architecture contradiction is an Update of the manifest/spec.
    for finding in arch {
        changes.push(Change::new(
            Kind::Update,
            citation(&finding.claim, &finding.claim),
            citation(&finding.manifest, &finding.manifest),
            String::new(),
            ProposalBasis::Observed,
            before_hash(root, &finding.manifest),
            Oracle::Command("cargo check".to_string()),
        ));
    }

    // A duplicate is a Delete only for a real operation. Trait defaults,
    // named constructors, private-state scaffolding, and quoted aliases are
    // named refusals. Retain the tested owner when one exists; never propose
    // deleting the copy that a covering test reaches.
    for group in rheo_rust::census::duplicate_groups(facts) {
        match duplicate_class(&group, facts) {
            DuplicateClass::Real => {
                let retained = choose_retained(&group.members, facts, tested);
                let removed = group
                    .members
                    .iter()
                    .find(|member| *member != &retained)
                    .unwrap_or(&group.members[0]);
                let spec = Citation::new(
                    "docs/whitepaper.md",
                    0,
                    "two identical predicates are one operation".to_string(),
                );
                let code = citation(removed, removed);
                changes.push(Change::new(
                    Kind::Delete,
                    spec,
                    code,
                    String::new(),
                    ProposalBasis::Inferred,
                    before_hash(root, removed),
                    Oracle::Refused(
                        "delete the duplicate copy; a covering test names the retained owner"
                            .to_string(),
                    ),
                ));
            }
            DuplicateClass::Refused(reason) => {
                refused.push(format!("duplicate {}: {reason}", group.members.join(", ")))
            }
        }
    }
    for group in rheo_rust::census::cross_owner_groups(facts) {
        let members: Vec<&BodyFact> = group
            .members
            .iter()
            .filter_map(|member| find_fact(facts, member))
            .collect();
        let reason = if !members.is_empty() && members.iter().all(|fact| is_quote(fact)) {
            "a quoted expression or one-line alias, not a duplicate operation"
        } else {
            "a cross-owner group needs its owners inspected before a cut"
        };
        refused.push(format!(
            "cross-owner {}: {} ({reason})",
            group.artifact,
            group.members.join(", ")
        ));
    }

    let deps = crate_dependencies(root);
    for group in rheo_rust::census::workspace_duplicate_groups(facts) {
        let retained = &group.members[0];
        let retained_crate = crate_of(retained);
        for duplicate in &group.members[1..] {
            let dup_crate = crate_of(duplicate);
            let linked = has_edge(&deps, &dup_crate, &retained_crate)
                || has_edge(&deps, &retained_crate, &dup_crate);
            if !linked {
                refused.push(format!(
                    "workspace duplicate {} vs {}: no existing dependency edge between `{}` and `{}`",
                    retained, duplicate, retained_crate, dup_crate
                ));
                continue;
            }
            changes.push(Change::new(
                Kind::Update,
                citation(retained, retained),
                citation(duplicate, duplicate),
                String::new(),
                ProposalBasis::Inferred,
                before_hash(root, duplicate),
                Oracle::Refused(format!(
                    "hoist `{}` across [{}] to a shared dependency crate and verify with cargo test",
                    group.ret,
                    group.artifacts.join(", ")
                )),
            ));
        }
    }

    ProposalReport {
        changes: ChangeSet::new(changes),
        refused,
    }
}

enum DuplicateClass {
    Real,
    Refused(&'static str),
}

/// One cut the report can propose: the removed body, the retained body, the
/// oracle requirement, the suite, and the measured reduction. The row is a
/// ledger entry, not an applied edit: the report writes nothing.
#[derive(Clone, Debug)]
pub(crate) struct CutRow {
    /// `file:line `name`` of the body to remove.
    pub removed: String,
    /// `file:line `name`` of the body to keep.
    pub retained: String,
    /// The oracle that must name the retained side before a write.
    pub oracle: String,
    /// The suite that gates the cut.
    pub suite: String,
    /// The removed body's source lines and characters.
    pub lines: usize,
    pub chars: usize,
}

/// The duplicate cut rows over a root: one row per redundant body, retaining
/// the tested owner when one exists, else the first sorted member. A named
/// refusal (constructors, trait scaffolding, private state, quotes) is not a
/// row.
pub(crate) fn cut_rows(
    root: &Path,
    facts: &[BodyFact],
    tested: Option<&plugin_lsp::TestedReport>,
) -> Vec<CutRow> {
    let mut rows = Vec::new();
    for group in rheo_rust::census::duplicate_groups(facts) {
        if !matches!(duplicate_class(&group, facts), DuplicateClass::Real) {
            continue;
        }
        let retained = choose_retained(&group.members, facts, tested);
        for member in &group.members {
            if member == &retained {
                continue;
            }
            let Some(fact) = find_fact(facts, member) else {
                continue;
            };
            rows.push(CutRow {
                removed: cited(root, member),
                retained: cited(root, &retained),
                oracle: "a covering test names the retained owner".to_string(),
                suite: format!("cargo test -p {}", group.artifact),
                lines: fact.source_lines,
                chars: fact.chars,
            });
        }
    }
    rows.sort_by(|a, b| b.lines.cmp(&a.lines).then(a.removed.cmp(&b.removed)));
    rows
}

/// Retain a duplicate member reached from a test when one exists; ties and
/// the no-test case stay alphabetical so the ledger is deterministic.
fn choose_retained(
    members: &[String],
    facts: &[BodyFact],
    tested: Option<&plugin_lsp::TestedReport>,
) -> String {
    let Some(report) = tested else {
        return members[0].clone();
    };
    for member in members {
        let Some(fact) = find_fact(facts, member) else {
            continue;
        };
        let same = |function: &plugin_lsp::TestedFunction| {
            function.name == fact.name
                && (function.file == fact.file
                    || function.file.ends_with(&fact.file)
                    || fact.file.ends_with(&function.file))
        };
        if report.reachable.iter().any(same) || report.tested.iter().any(same) {
            return member.clone();
        }
    }
    members[0].clone()
}

/// `file:line `name`` for a census member (`file:name`). The line is the
/// function slice's start; a member the source no longer holds cites the file
/// and name without a fabricated line.
fn cited(root: &Path, member: &str) -> String {
    let (file, name) = member.rsplit_once(':').unwrap_or((member, ""));
    let path = root.join(file);
    let path = if path.is_file() {
        path
    } else {
        PathBuf::from(file)
    };
    let display = path
        .strip_prefix(root)
        .map(|relative| relative.display().to_string())
        .unwrap_or_else(|_| file.to_string());
    let Ok(source) = std::fs::read_to_string(&path) else {
        return format!("{display} `{name}`");
    };
    let Some(slice) = rheo_reason::adapter::function_slice(&source, name) else {
        return format!("{display} `{name}`");
    };
    let offset = slice.as_ptr() as usize - source.as_ptr() as usize;
    let line = source[..offset].matches('\n').count() + 1;
    format!("{display}:{line} `{name}`")
}

fn duplicate_class(group: &DuplicateGroup, facts: &[BodyFact]) -> DuplicateClass {
    if group.ret == "Self" && !group.owner.is_empty() {
        return DuplicateClass::Refused("named constructors; the names carry intent");
    }
    let members: Vec<&BodyFact> = group
        .members
        .iter()
        .filter_map(|member| find_fact(facts, member))
        .collect();
    if members.len() != group.members.len() || members.is_empty() {
        return DuplicateClass::Refused("a member body is absent from the census");
    }
    if members.iter().any(|fact| fact.trait_impl) {
        return DuplicateClass::Refused("trait default/impl scaffolding");
    }
    if members.iter().any(|fact| fact.touches_private) {
        return DuplicateClass::Refused("private-state scaffolding");
    }
    if members.iter().all(|fact| is_quote(fact)) {
        return DuplicateClass::Refused("a quoted expression, not an operation");
    }
    DuplicateClass::Real
}

fn find_fact<'a>(facts: &'a [BodyFact], member: &str) -> Option<&'a BodyFact> {
    facts
        .iter()
        .find(|fact| format!("{}:{}", fact.file.display(), fact.name) == member)
}

fn is_quote(fact: &BodyFact) -> bool {
    matches!(
        &fact.core,
        Some(core)
            if matches!(
                core.node,
                rheo_reason::core_ir::Node::Atom(rheo_reason::core_ir::Atom::Lit(_))
            )
    )
}

fn citation(text: &str, sentence: &str) -> Citation {
    let head = text.split_once(" (").map(|(head, _)| head).unwrap_or(text);
    if let Some((file, line)) = head.rsplit_once(':')
        && let Ok(line) = line.parse::<usize>()
    {
        return Citation::new(file, line, sentence);
    }
    Citation::new(text, 0, sentence)
}

fn before_hash(root: &Path, text: &str) -> BTreeMap<PathBuf, Option<u64>> {
    let file = file_of(text);
    let path = root.join(&file);
    match std::fs::read_to_string(&path) {
        Ok(content) => BTreeMap::from([(
            PathBuf::from(file),
            Some(rheo_effect::document_hash(&content)),
        )]),
        Err(_) => BTreeMap::new(),
    }
}

fn crate_dependencies(root: &Path) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    let crates_dir = root.join("crates");
    let Ok(entries) = std::fs::read_dir(&crates_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let manifest = entry.path().join("Cargo.toml");
        let Ok(text) = std::fs::read_to_string(&manifest) else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_string();
        let deps = rheo_reason::project_complex::manifest_dependencies(&text)
            .into_iter()
            .map(|(dep, _)| dep)
            .collect();
        out.insert(name, deps);
    }
    out
}

fn has_edge(deps: &BTreeMap<String, Vec<String>>, from: &str, to: &str) -> bool {
    deps.get(from)
        .is_some_and(|list| list.iter().any(|dep| dep == to))
}

fn crate_of(member: &str) -> String {
    let path = member.split(':').next().unwrap_or(member);
    let mut parts = path.split('/');
    while let Some(part) = parts.next() {
        if part == "crates"
            && let Some(name) = parts.next()
        {
            return name.to_string();
        }
    }
    String::new()
}

fn file_of(text: &str) -> String {
    let head = text.split_once(" (").map(|(head, _)| head).unwrap_or(text);
    head.rsplit_once(':')
        .and_then(|(file, line)| line.parse::<usize>().ok().map(|_| file.to_string()))
        .unwrap_or_else(|| head.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn the_real_changelog_has_no_applicable_cut() {
        use rheo_code::proposal::Accept;
        use std::collections::BTreeSet;

        let root = root();
        let report = changelog(&root);
        let error = report
            .changes
            .apply(&root, &Accept::All, &BTreeSet::new(), |_| Ok(()))
            .expect_err("the real changelog is review-only");
        assert_eq!(error.code, "oracle", "{error}");
    }

    #[test]
    fn the_real_changelog_is_zero_delete_update_with_named_refusals() {
        let report = changelog(&root());
        let (delete, update, generate) = report.counts();
        assert_eq!(delete, 0, "{:?}", report.changes.changes);
        assert_eq!(update, 0, "{:?}", report.changes.changes);
        assert!(generate > 0, "the missing-test review rows");
        assert!(
            report
                .refused
                .iter()
                .any(|refusal| refusal.contains("duplicate")),
            "{:?}",
            report.refused
        );
        assert!(
            report
                .changes
                .changes
                .iter()
                .all(|change| !change.spec.file.as_os_str().is_empty()
                    && !change.code.file.as_os_str().is_empty()),
            "a one-sided row is not a proposal"
        );
        assert!(
            report
                .changes
                .changes
                .iter()
                .filter(|change| change.kind == Kind::Generate)
                .all(|change| matches!(change.oracle, Oracle::Refused(_))),
            "a missing test is a review item, never a deletion"
        );
    }
}
