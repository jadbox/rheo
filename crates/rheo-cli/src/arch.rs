//! S4.1: the workspace architecture pack. Every Cargo manifest's dependency
//! and the guide's no-link invariants enter one ComplexProgram; a finding is a
//! two-span architectural contradiction.

use rheo_reason::project_complex::{ComplexProgram, manifest_dependencies};
use std::path::{Path, PathBuf};

/// The declared mapping from a normative sentence to the crate pairs it
/// forbids. A row is admitted only when its sentence is found in the guide;
/// the span is the found line, not a pinned line number.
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

type Manifest = (String, PathBuf, Vec<(String, usize)>);

/// One two-span architectural finding: the guide citation, the manifest
/// citation, and the crate pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchFinding {
    pub claim: String,
    pub from: String,
    pub to: String,
    pub manifest: String,
}

/// Every contradiction between a workspace manifest and a declared no-link.
/// The proof is the one ComplexProgram evaluation; an empty root, a missing
/// guide, or a missing manifest returns no findings.
pub fn findings(dir: &Path) -> Vec<ArchFinding> {
    let root = workspace_root(dir);
    let Some((guide, text)) = guide(&root) else {
        return Vec::new();
    };
    let manifests = manifests(&root);
    if manifests.is_empty() {
        return Vec::new();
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
    let prefix = format!("{}/", root.display());
    let strip = |path: &str| {
        path.strip_prefix(&prefix)
            .unwrap_or(path)
            .to_string()
    };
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

fn manifest_span(manifests: &[Manifest], from: &str, to: &str) -> String {
    manifests
        .iter()
        .find(|(name, _, deps)| {
            name == from && deps.iter().any(|(dep, _)| dep == to)
        })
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
        assert!(finding.manifest.contains("Cargo.toml:"), "{}", finding.manifest);
    }

    #[test]
    fn an_empty_root_has_no_findings() {
        let root = std::env::temp_dir().join("rheo-arch-empty-root");
        std::fs::create_dir_all(&root).expect("temp root");
        assert!(findings(&root).is_empty());
    }
}
