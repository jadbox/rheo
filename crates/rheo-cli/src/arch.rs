//! S4.1: the workspace architecture pack. Every Cargo manifest's dependency
//! and the guide's no-link invariants enter one ComplexProgram; a finding is a
//! two-span architectural contradiction, and a satisfied invariant has a typed
//! Hypothesized premise from the rule body.

use rheo_reason::project_complex::{ComplexProgram, manifest_dependencies};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type Manifest = (String, PathBuf, Vec<(String, usize)>);

/// The declared mapping from a normative sentence to the crate pairs it
/// forbids. A row is admitted only when its sentence is found in the guide;
/// the span is the found line, not a pinned number.
const NO_LINK: &[(&str, &str, &str)] = &[
    (
        "does not build the LSP or bash clients",
        "rheo-read",
        "plugin-lsp",
    ),
    (
        "does not build the LSP or bash clients",
        "rheo-read",
        "plugin-bash",
    ),
];

/// One two-span architectural finding: the guide citation, the manifest
/// citation, and the crate pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchFinding {
    pub claim: String,
    pub from: String,
    pub to: String,
    pub manifest: String,
}

/// A satisfied invariant and the premise that would violate it, derived from
/// the architecture rule's body rather than supplied by the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchHypothesis {
    pub claim: String,
    pub from: String,
    pub to: String,
    pub missing: Vec<String>,
}

/// One missing test: the guide's obligation citation and the public function's
/// `file:line`. A same-name function in another file is a separate key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestFinding {
    pub claim: String,
    pub file: String,
    pub name: String,
}

/// Every contradiction between a workspace manifest and a declared no-link.
/// The proof is the one ComplexProgram evaluation; an empty root, a missing
/// guide, or a missing manifest returns no findings.
pub fn findings(dir: &Path) -> Vec<ArchFinding> {
    let Some((root, program, manifests)) = pack(dir) else {
        return Vec::new();
    };
    let strip = stripper(&root);
    let mut out: Vec<ArchFinding> = program
        .arch_contradictions()
        .into_iter()
        .map(|(claim, from, to)| {
            let manifest = manifest_span(&manifests, &from, &to);
            ArchFinding {
                claim: strip(&claim),
                from,
                to,
                manifest: strip(&manifest),
            }
        })
        .collect();
    // The workspace-membership law: a walked crate the root does not include
    // is an orphan, cited by the members line and the crate's manifest.
    if let Some((_, line)) = workspace_members(&root) {
        for name in program.workspace_orphans() {
            let manifest = manifests
                .iter()
                .find(|(member, _, _)| *member == name)
                .map(|(_, path, _)| path.display().to_string())
                .unwrap_or_default();
            out.push(ArchFinding {
                claim: format!("{}:{line}", root.join("Cargo.toml").display()),
                from: name,
                to: "workspace".to_string(),
                manifest,
            });
        }
    }
    out
}

/// Every declared invariant the manifest does not (yet) contradict, with the
/// typed premise that would make it one.
pub fn hypotheses(dir: &Path) -> Vec<ArchHypothesis> {
    let Some((root, program, _)) = pack(dir) else {
        return Vec::new();
    };
    let strip = stripper(&root);
    program
        .arch_hypotheses()
        .into_iter()
        .map(|(claim, from, to, missing)| ArchHypothesis {
            claim: strip(&claim),
            from,
            to,
            missing: missing.iter().map(rheo_reason::GroundAtom::key).collect(),
        })
        .collect()
}

/// Every public function the guide's "every public function must have a
/// test" obligation names with no test that reaches it. The report is read
/// from the workspace view snapshot when possible.
pub fn test_findings_with_report(
    dir: &Path,
    report: Option<&plugin_lsp::TestedReport>,
) -> Vec<TestFinding> {
    let root = workspace_root(dir);
    let Some((guide, text)) = guide(&root) else {
        return Vec::new();
    };
    let Some(claim) = test_obligation(&guide, &text) else {
        return Vec::new();
    };
    let Some(report) = report else {
        return Vec::new();
    };
    let key = |function: &plugin_lsp::TestedFunction| {
        format!("{}:{}", function.file.display(), function.line)
    };
    let names: BTreeMap<String, String> = report
        .public
        .iter()
        .map(|function| (key(function), function.name.clone()))
        .collect();
    let mut program = ComplexProgram::new();
    program.add_test_required(&claim);
    for function in &report.public {
        let key = key(function);
        program.add_public_function(&key, &key);
    }
    for function in &report.tested {
        program.add_tested(&key(function));
    }
    let strip = stripper(&root);
    program
        .missing_tests()
        .into_iter()
        .map(|(claim, key, _)| TestFinding {
            claim: strip(&claim),
            name: names.get(&key).cloned().unwrap_or_default(),
            file: strip(&key),
        })
        .collect()
}

/// Standalone wrapper: one view over the root supplies the tested report; a
/// missing view falls back to the shared scanner.
pub fn test_findings(dir: &Path) -> Vec<TestFinding> {
    let root = workspace_root(dir);
    if let Ok(view) = rheo_host::view::WorkspaceView::open(&root) {
        if let Ok(report) = view.tested_report() {
            return test_findings_with_report(dir, Some(&report));
        }
        return Vec::new();
    }
    let Ok(report) = plugin_lsp::scan_workspace(&root) else {
        return Vec::new();
    };
    test_findings_with_report(dir, Some(&report))
}

/// The global test obligation: the paragraph's unqualified "every public
/// function must have a test" clause. The scoped sentence ("every public
/// function in `crate` ... must have a test") names an API surface and is not
/// this obligation. A paragraph with no such clause is not an obligation.
fn test_obligation(guide: &Path, text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0;
    while index < lines.len() {
        if lines[index].trim().is_empty() {
            index += 1;
            continue;
        }
        let mut end = index;
        while end + 1 < lines.len() && !lines[end + 1].trim().is_empty() {
            end += 1;
        }
        let paragraph = lines[index..=end].join(" ");
        if paragraph
            .to_lowercase()
            .contains("every public function must have a test")
        {
            // The citation opens the clause. The scoped sentence opens with
            // `every public function in`, so it is skipped.
            let cue_line = lines[index..=end]
                .iter()
                .position(|line| {
                    let line = line.to_lowercase();
                    line.contains("every public function") && !line.contains(" in `")
                })
                .unwrap_or(0);
            return Some(format!("{}:{}", guide.display(), index + cue_line + 1));
        }
        index = end + 1;
    }
    None
}

fn stripper(root: &Path) -> impl Fn(&str) -> String + '_ {
    let prefix = format!("{}/", root.display());
    move |path: &str| path.strip_prefix(&prefix).unwrap_or(path).to_string()
}

fn pack(dir: &Path) -> Option<(PathBuf, ComplexProgram, Vec<Manifest>)> {
    let root = workspace_root(dir);
    let (guide, text) = guide(&root)?;
    let manifests = manifests(&root);
    if manifests.is_empty() {
        return None;
    }
    let mut program = ComplexProgram::new();
    let members = workspace_members(&root);
    for (name, path, deps) in &manifests {
        program.add_crate_manifest(name);
        match &members {
            Some((patterns, _)) => {
                if is_workspace_member(path, &root, patterns) {
                    program.add_workspace_member(name);
                }
            }
            None => program.add_workspace_member(name),
        }
        for (dep, line) in deps {
            program.add_depends_on(name, dep, &format!("{}:{}", path.display(), line));
        }
    }
    if let Some((claim, names)) = cpu_obligation(&guide, &text) {
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        program.add_cpu_only(&claim, &names);
    }
    for (sentence, from, to) in NO_LINK {
        if let Some((index, _)) = text
            .lines()
            .enumerate()
            .find(|(_, line)| line.contains(sentence))
        {
            let claim = format!("{}:{}", guide.display(), index + 1);
            program.add_no_link(&claim, from, to);
        }
    }
    Some((root, program, manifests))
}

/// The CPU-only obligation: a sentence naming the modules this project must
/// not depend on. The citation is the sentence's first line; the forbidden
/// names are its backticked modules. A sentence with no such module is not an
/// obligation.
fn cpu_obligation(guide: &Path, text: &str) -> Option<(String, Vec<String>)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut index = 0;
    while index < lines.len() {
        if lines[index].trim().is_empty() {
            index += 1;
            continue;
        }
        let mut end = index;
        while end + 1 < lines.len() && !lines[end + 1].trim().is_empty() {
            end += 1;
        }
        let paragraph = lines[index..=end].join(" ");
        let lower = paragraph.to_lowercase();
        if let Some(cue) = lower.find("does not depend on") {
            // The sentence is bounded by the nearest periods, so a wrapped
            // line or a previous sentence's names do not leak in.
            let start = paragraph[..cue].rfind('.').map(|at| at + 1).unwrap_or(0);
            let stop = paragraph[cue..]
                .find('.')
                .map(|at| cue + at)
                .unwrap_or(paragraph.len());
            let sentence = &paragraph[start..stop];
            let lower_sentence = sentence.to_lowercase();
            // A dependency obligation belongs to the project's own frame
            // (project/engine/core/workspace); a technical note that a sum
            // "does not depend on its order" is not one.
            let domain = ["project", "workspace", "engine", "core"]
                .iter()
                .any(|word| lower_sentence.contains(word));
            if domain && let Some(names) = module_names(sentence) {
                let cue_line = lines[index..=end]
                    .iter()
                    .position(|line| line.to_lowercase().contains("depend on"))
                    .unwrap_or(0);
                return Some((
                    format!("{}:{}", guide.display(), index + cue_line + 1),
                    names,
                ));
            }
        }
        index = end + 1;
    }
    None
}

/// The module names in a sentence's backticked spans: a crate is an identifier
/// (letters, digits, `_`, `-`), not a code fragment such as `.rev()`.
fn module_names(sentence: &str) -> Option<Vec<String>> {
    let names: Vec<String> = sentence
        .split('`')
        .skip(1)
        .step_by(2)
        .map(|name| name.trim().to_string())
        .filter(|name| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-')
        })
        .collect();
    (!names.is_empty()).then_some(names)
}

/// The root workspace's member patterns and the members line. A virtual root
/// with no members is `None`, so the membership law does not fire.
fn workspace_members(root: &Path) -> Option<(Vec<String>, usize)> {
    let text = std::fs::read_to_string(root.join("Cargo.toml")).ok()?;
    let mut in_workspace = false;
    let mut collecting = false;
    let mut line = 0;
    let mut patterns = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let trimmed = raw.trim();
        if trimmed.starts_with('[') {
            in_workspace = trimmed == "[workspace]";
            collecting = false;
            continue;
        }
        if !in_workspace {
            continue;
        }
        if trimmed.starts_with("members") {
            line = index + 1;
            collecting = true;
        }
        if collecting {
            for item in trimmed.split([',', '[', ']']) {
                let item = item.trim().trim_matches('"').trim();
                if item.is_empty()
                    || item.contains('=')
                    || item == "members"
                    || item.starts_with('#')
                {
                    continue;
                }
                patterns.push(item.to_string());
            }
            if trimmed.contains(']') {
                collecting = false;
            }
        }
    }
    (!patterns.is_empty()).then_some((patterns, line))
}

/// Whether a crate's directory matches a workspace member pattern. A trailing
/// `/*` includes the directory's children; a literal is one directory.
fn is_workspace_member(manifest: &Path, root: &Path, patterns: &[String]) -> bool {
    let Some(directory) = manifest.parent() else {
        return false;
    };
    let Ok(relative) = directory.strip_prefix(root) else {
        return false;
    };
    let relative = relative.to_string_lossy().replace('\\', "/");
    patterns.iter().any(|pattern| {
        if let Some(prefix) = pattern.strip_suffix("/*") {
            relative == prefix || relative.starts_with(&format!("{prefix}/"))
        } else {
            relative == *pattern
        }
    })
}

fn manifest_span(manifests: &[Manifest], from: &str, to: &str) -> String {
    manifests
        .iter()
        .find(|(name, _, deps)| name == from && deps.iter().any(|(dep, _)| dep == to))
        .and_then(|(_, path, deps)| {
            deps.iter()
                .find(|(dep, _)| dep == to)
                .map(|(_, line)| format!("{}:{}", path.display(), line))
        })
        .unwrap_or_default()
}

fn guide(root: &Path) -> Option<(PathBuf, String)> {
    for candidate in [root.join("docs/whitepaper.md"), root.join("README.md")] {
        if let Ok(text) = std::fs::read_to_string(&candidate) {
            return Some((candidate, text));
        }
    }
    None
}

fn manifests(root: &Path) -> Vec<Manifest> {
    let mut out = Vec::new();
    for base in [root.join("crates"), root.to_path_buf()] {
        let Ok(entries) = std::fs::read_dir(&base) else {
            continue;
        };
        for entry in entries.flatten() {
            let manifest = entry.path().join("Cargo.toml");
            let Ok(text) = std::fs::read_to_string(&manifest) else {
                continue;
            };
            let Some(name) = package_name(&text) else {
                continue;
            };
            out.push((name, manifest, manifest_dependencies(&text)));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

fn package_name(manifest: &str) -> Option<String> {
    let mut in_package = false;
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_package = trimmed == "[package]";
            continue;
        }
        if in_package
            && let Some((key, value)) = trimmed.split_once('=')
            && key.trim() == "name"
        {
            return Some(value.trim().trim_matches('"').to_string());
        }
    }
    None
}

fn workspace_root(dir: &Path) -> PathBuf {
    let start = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let mut current = start.clone();
    loop {
        // A Cargo manifest with a `[workspace]` table is a workspace root.
        if let Ok(manifest) = std::fs::read_to_string(current.join("Cargo.toml"))
            && manifest.contains("[workspace]")
        {
            return current;
        }
        // A non-Cargo project is its own root; it must not inherit the
        // enclosing Rust repository's guide or architecture.
        if ["package.json", "pyproject.toml", "go.mod", "setup.py"]
            .iter()
            .any(|name| current.join(name).is_file())
        {
            return current;
        }
        // A directory with no manifest is its own report root, not the git
        // root above it. A member crate has a Cargo.toml and climbs to its
        // workspace root.
        if current == start && !start.join("Cargo.toml").is_file() {
            return current;
        }
        if !current.pop() {
            return start;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nested_standalone_workspace_is_its_own_root() {
        let dir = std::env::temp_dir().join(format!("rheo-standalone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).expect("app");
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[workspace]\n",
        )
        .expect("manifest");
        std::fs::write(dir.join("src/lib.rs"), "").expect("source");
        assert_eq!(workspace_root(&dir), std::fs::canonicalize(&dir).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_non_cargo_project_is_its_own_root() {
        let dir = std::env::temp_dir().join(format!("rheo-ts-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).expect("app");
        std::fs::write(dir.join("package.json"), "{\"name\":\"app\"}").expect("manifest");
        std::fs::write(dir.join("src/index.ts"), "").expect("source");
        assert_eq!(workspace_root(&dir), std::fs::canonicalize(&dir).unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_manifestless_subdirectory_does_not_inherit_the_repo() {
        let dir = std::env::temp_dir().join(format!("rheo-manifestless-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("notes")).expect("notes");
        assert_eq!(
            workspace_root(dir.join("notes").as_path()),
            std::fs::canonicalize(dir.join("notes")).unwrap()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_member_crate_uses_the_enclosing_workspace_root() {
        let dir = std::env::temp_dir().join(format!("rheo-member-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("member/src")).expect("member");
        std::fs::write(
            dir.join("Cargo.toml"),
            "[workspace]\nmembers = [\"member\"]\n",
        )
        .expect("root manifest");
        std::fs::write(
            dir.join("member/Cargo.toml"),
            "[package]\nname = \"member\"\nversion = \"0.1.0\"\n",
        )
        .expect("member manifest");
        std::fs::write(dir.join("member/src/lib.rs"), "").expect("source");
        assert_eq!(
            workspace_root(&dir.join("member")),
            std::fs::canonicalize(&dir).unwrap()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_declared_invariant_has_a_seeded_two_span_violation() {
        for (index, (sentence, from, to)) in NO_LINK.iter().enumerate() {
            let root =
                rheo_host::test_support::temp_crate(&format!("arch-seed-{index}-{from}-{to}"), &[]);
            std::fs::create_dir_all(root.join("docs")).expect("docs");
            std::fs::create_dir_all(root.join("crates").join(from).join("src")).expect("crate");
            std::fs::write(root.join("docs/whitepaper.md"), format!("{sentence}.\n"))
                .expect("guide");
            std::fs::write(
                root.join("crates").join(from).join("Cargo.toml"),
                format!(
                    "[package]\nname = \"{from}\"\nversion = \"0.1.0\"\n\n[dependencies]\n{to} = \"1\"\n"
                ),
            )
            .expect("manifest");
            let findings = findings(&root);
            assert_eq!(findings.len(), 1, "{from} -> {to}: {findings:?}");
            assert_eq!(
                (findings[0].from.as_str(), findings[0].to.as_str()),
                (*from, *to)
            );
            assert!(
                findings[0].claim.contains("whitepaper.md:"),
                "{}",
                findings[0].claim
            );
            assert!(
                findings[0].manifest.contains("Cargo.toml:"),
                "{}",
                findings[0].manifest
            );
        }
    }

    #[test]
    fn the_real_workspace_has_no_no_link_contradiction() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let findings = findings(&root);
        assert!(
            findings.is_empty(),
            "the real workspace still links a plugin against the guide: {findings:?}"
        );
    }

    #[test]
    fn the_cpu_only_obligation_names_the_forbidden_modules() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let text = std::fs::read_to_string(root.join("docs/whitepaper.md")).expect("the guide");
        let (claim, names) =
            cpu_obligation(Path::new("docs/whitepaper.md"), &text).expect("the CPU-only sentence");
        assert!(claim.contains("whitepaper.md:"), "{claim}");
        for name in ["rheo-dzog", "wgpu", "bevy"] {
            assert!(
                names.iter().any(|candidate| candidate == name),
                "{name} is not in {names:?}"
            );
        }
    }

    #[test]
    fn a_forbidden_dependency_is_a_two_span_finding() {
        let root = rheo_host::test_support::temp_crate("arch-cpu-seed", &[]);
        std::fs::create_dir_all(root.join("docs")).expect("docs");
        std::fs::create_dir_all(root.join("crates/other")).expect("crate");
        std::fs::write(
            root.join("docs/whitepaper.md"),
            "This project does not depend on `wgpu` or `bevy`.\n",
        )
        .expect("guide");
        std::fs::write(
            root.join("crates/other/Cargo.toml"),
            "[package]\nname = \"other\"\nversion = \"0.1.0\"\n\n[dependencies]\nbevy = \"0.14\"\n",
        )
        .expect("manifest");
        let findings = findings(&root);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert_eq!(
            (findings[0].from.as_str(), findings[0].to.as_str()),
            ("other", "bevy")
        );
        assert!(findings[0].claim.contains("whitepaper.md:"), "{findings:?}");
        assert!(findings[0].manifest.contains("Cargo.toml:"), "{findings:?}");
    }

    #[test]
    fn a_crate_outside_the_workspace_is_a_two_span_finding() {
        let root = rheo_host::test_support::temp_crate("arch-orphan", &[]);
        std::fs::create_dir_all(root.join("docs")).expect("docs");
        std::fs::create_dir_all(root.join("crates/a/src")).expect("a");
        std::fs::create_dir_all(root.join("crates/b/src")).expect("b");
        std::fs::write(root.join("docs/whitepaper.md"), "The core is CPU-only.\n").expect("guide");
        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/a\"]\n",
        )
        .expect("root");
        for name in ["a", "b"] {
            std::fs::write(
                root.join("crates").join(name).join("Cargo.toml"),
                format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
            )
            .expect("manifest");
        }
        let found = findings(&root);
        let orphan = found
            .iter()
            .find(|finding| finding.from == "b" && finding.to == "workspace")
            .expect("the orphan is a finding");
        assert!(orphan.claim.contains("Cargo.toml:2"), "{orphan:?}");
        assert!(
            orphan.manifest.contains("crates/b/Cargo.toml"),
            "{orphan:?}"
        );
        // The glob includes both; the law goes quiet.
        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n",
        )
        .expect("root");
        assert!(
            findings(&root)
                .iter()
                .all(|finding| finding.to != "workspace"),
            "a glob left an orphan"
        );
    }

    #[test]
    fn a_satisfied_invariant_has_a_typed_hypothesis() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let hypotheses = hypotheses(&root);
        let bash = hypotheses
            .iter()
            .find(|hypothesis| hypothesis.from == "rheo-read" && hypothesis.to == "plugin-bash")
            .expect("rheo-read does not depend on plugin-bash");
        assert_eq!(
            bash.missing,
            vec![r#"depends_on("rheo-read","plugin-bash")"#.to_string()],
            "the premise is the rule body grounded by the query: {bash:?}"
        );
        let lsp = hypotheses
            .iter()
            .find(|hypothesis| hypothesis.from == "rheo-read" && hypothesis.to == "plugin-lsp")
            .expect("a satisfied no-link invariant has its breaking premise as a hypothesis");
        assert_eq!(
            lsp.missing,
            vec![r#"depends_on("rheo-read","plugin-lsp")"#.to_string()],
            "the premise is the rule body grounded by the query: {lsp:?}"
        );
    }

    #[test]
    fn each_declared_invariant_is_a_finding_or_a_hypothesis() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let findings = findings(&root);
        let hypotheses = hypotheses(&root);
        for (_, from, to) in NO_LINK {
            let found = findings.iter().any(|f| &f.from == from && &f.to == to);
            let hypothesized = hypotheses.iter().any(|h| &h.from == from && &h.to == to);
            assert!(
                found ^ hypothesized,
                "{from} -> {to} must be exactly one of a finding or a hypothesis"
            );
        }
    }

    #[test]
    fn an_empty_root_has_no_findings_or_hypotheses() {
        let root = rheo_host::test_support::temp_crate("arch-empty-root", &[]);
        assert!(findings(&root).is_empty());
        assert!(hypotheses(&root).is_empty());
    }

    #[test]
    fn a_missing_test_is_a_two_span_finding() {
        let root = rheo_host::test_support::temp_crate("arch-missing-test-seed", &[]);
        std::fs::create_dir_all(root.join("docs")).expect("docs");
        std::fs::create_dir_all(root.join("crates/demo/src")).expect("crate");
        std::fs::write(
            root.join("docs/whitepaper.md"),
            "The policy check joins a prose obligation (\"every public function must have a\ntest\") to each untested function.\n",
        )
        .expect("guide");
        std::fs::write(
            root.join("crates/demo/src/lib.rs"),
            "pub fn orphan(x: u32) -> u32 {\n    x\n}\n",
        )
        .expect("source");
        let findings = test_findings(&root);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(
            findings[0].claim.contains("whitepaper.md:1"),
            "{findings:?}"
        );
        assert!(findings[0].file.contains("lib.rs:1"), "{findings:?}");
        assert_eq!(findings[0].name, "orphan");
        // Red before: without the obligation the same untested function is
        // silent, so the finding is the obligation's proof, not the scanner's.
        std::fs::write(root.join("docs/whitepaper.md"), "No obligation here.\n").expect("guide");
        assert!(test_findings(&root).is_empty());
    }

    #[test]
    fn the_real_guide_states_the_test_obligation() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (guide, text) = guide(&root).expect("the guide");
        let claim = test_obligation(&guide, &text).expect("the wrapped obligation");
        assert!(claim.contains("whitepaper.md:"), "{claim}");
        let line: usize = claim
            .rsplit(':')
            .next()
            .and_then(|line| line.parse().ok())
            .expect("a cited line");
        let source = text.lines().nth(line - 1).unwrap_or("");
        assert!(
            source.to_lowercase().contains("every public function"),
            "the citation does not open the clause: {source}"
        );
    }
    #[test]
    fn a_same_name_pair_in_two_files_keeps_the_untested_key() {
        let root = rheo_host::test_support::temp_crate("arch-same-name-seed", &[]);
        std::fs::create_dir_all(root.join("docs")).expect("docs");
        std::fs::create_dir_all(root.join("src")).expect("src");
        std::fs::write(
            root.join("docs/whitepaper.md"),
            "Every public function must have a test.\n",
        )
        .expect("guide");
        std::fs::write(
            root.join("src/a.rs"),
            "pub fn helper() -> u32 { 1 }\n\n#[test]\nfn checks() { assert_eq!(helper(), 1); }\n",
        )
        .expect("a");
        std::fs::write(root.join("src/b.rs"), "pub fn helper() -> u32 { 2 }\n").expect("b");
        let findings = test_findings(&root);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].file.contains("b.rs:1"), "{findings:?}");
        assert!(!findings[0].file.contains("a.rs"), "{findings:?}");
    }
}
