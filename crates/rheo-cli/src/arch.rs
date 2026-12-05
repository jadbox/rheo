//! S4.1: the workspace architecture pack. Every Cargo manifest's dependency
//! and the guide's no-link invariants enter one ComplexProgram; a finding is a
//! two-span architectural contradiction, and a satisfied invariant has a typed
//! Hypothesized premise from the rule body.

use rheo_reason::project_complex::{ComplexProgram, manifest_dependencies};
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
    ("engine does not link a plugin", "rheo-reason", "plugin-api"),
    ("engine is CPU-only", "rheo-reason", "wgpu"),
    ("engine is CPU-only", "rheo-reason", "bevy"),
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

/// Every contradiction between a workspace manifest and a declared no-link.
/// The proof is the one ComplexProgram evaluation; an empty root, a missing
/// guide, or a missing manifest returns no findings.
pub fn findings(dir: &Path) -> Vec<ArchFinding> {
    let Some((root, program, manifests)) = pack(dir) else {
        return Vec::new();
    };
    let strip = stripper(&root);
    program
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
        .collect()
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
    for (name, path, deps) in &manifests {
        for (dep, line) in deps {
            program.add_depends_on(name, dep, &format!("{}:{}", path.display(), line));
        }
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
    let mut current = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    loop {
        if current.join("docs/whitepaper.md").is_file() || current.join(".git").exists() {
            return current;
        }
        if !current.pop() {
            return current;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_declared_invariant_has_a_seeded_two_span_violation() {
        for (index, (sentence, from, to)) in NO_LINK.iter().enumerate() {
            let root = std::env::temp_dir().join(format!("rheo-arch-seed-{index}-{from}-{to}"));
            let _ = std::fs::remove_dir_all(&root);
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
    fn the_real_workspace_has_a_two_span_contradiction() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let findings = findings(&root);
        let finding = findings
            .iter()
            .find(|finding| finding.from == "rheo-read" && finding.to == "plugin-lsp")
            .expect("rheo-read links plugin-lsp against the whitepaper");
        assert!(
            finding.claim.contains("whitepaper.md:"),
            "{}",
            finding.claim
        );
        assert!(
            finding.manifest.contains("Cargo.toml:"),
            "{}",
            finding.manifest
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
        assert!(
            hypotheses.iter().all(
                |hypothesis| !(hypothesis.from == "rheo-read" && hypothesis.to == "plugin-lsp")
            ),
            "a contradicted invariant is a finding, not a hypothesis"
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
        let root = std::env::temp_dir().join("rheo-arch-empty-root");
        std::fs::create_dir_all(&root).expect("temp root");
        assert!(findings(&root).is_empty());
        assert!(hypotheses(&root).is_empty());
    }
}
