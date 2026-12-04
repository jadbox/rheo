//! The human project crawl: the guide, the entry points, then the source.
//!
//! One interface: `crawl(root)` is the ordered files; `members(root)` is the
//! manifest directories; `census(root)` is the operation basis; `guide(root)`
//! is the README/whitepaper above the target. Vendored and generated trees are
//! not crawled.

use std::fs;
use std::path::{Path, PathBuf};

/// The project guide: the root README and the whitepaper, in either place.
/// A code root (`./crates`) finds the guide at the nearest ancestor with a
/// manifest or `.git`, so the project's own guide is not lost.
pub(crate) fn guide(dir: &Path) -> Vec<PathBuf> {
    let mut roots = vec![dir.to_path_buf()];
    let mut at = dir.to_path_buf();
    while let Some(parent) = at.parent() {
        if parent.as_os_str().is_empty() {
            break;
        }
        if parent.join("Cargo.toml").is_file() || parent.join(".git").exists() {
            roots.push(parent.to_path_buf());
            break;
        }
        at = parent.to_path_buf();
    }
    let mut out = Vec::new();
    for root in roots {
        for name in [
            "README.md",
            "docs/README.md",
            "whitepaper.md",
            "docs/whitepaper.md",
        ] {
            let path = root.join(name);
            if path.is_file() && !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out
}

fn is_source(path: &Path) -> bool {
    rheo_code::code_reader::adapter_for(path).is_some()
        || rheo_code::code_reader::is_prose_path(path)
}

/// The human order, language-agnostic: the guide, the root prose, then each
/// member's own guide, its entry points (`main`, `lib`, `index`, `app`,
/// `__init__`, `mod`), and the rest of its source. A member is a directory
/// with a manifest; a `members`/`workspaces` glob or a flat `crates/`,
/// `packages/`, `apps/`, or `modules/` list expands to the manifests inside.
pub(crate) fn crawl(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    push_unique(&mut out, guide(root));
    if let Ok(entries) = fs::read_dir(root) {
        let mut docs: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_file() && rheo_code::code_reader::is_prose_path(path))
            .collect();
        docs.sort();
        push_unique(&mut out, docs);
    }
    for member in members(root) {
        push_unique(&mut out, guide(&member));
        let mut files = Vec::new();
        collect_source(&member, &mut files);
        files.sort();
        let (mut entries, rest): (Vec<PathBuf>, Vec<PathBuf>) =
            files.into_iter().partition(|path| is_entry_point(path));
        entries.sort_by_key(|path| entry_rank(path));
        push_unique(&mut out, entries);
        push_unique(&mut out, rest);
    }
    out
}

/// The entry order a human follows: the binary, the library, the package
/// index, the app, and then the language's module root.
fn entry_rank(path: &Path) -> u8 {
    match path.file_stem().and_then(|stem| stem.to_str()) {
        Some("main") => 0,
        Some("lib") => 1,
        Some("index") => 2,
        Some("app") => 3,
        Some("__init__") => 4,
        Some("mod") => 5,
        Some("server") => 6,
        Some("cli") => 7,
        _ => 8,
    }
}

fn is_entry_point(path: &Path) -> bool {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| {
            matches!(
                stem,
                "main" | "lib" | "index" | "app" | "__init__" | "mod" | "server" | "cli"
            )
        })
}

fn push_unique(out: &mut Vec<PathBuf>, paths: impl IntoIterator<Item = PathBuf>) {
    for path in paths {
        if !out.contains(&path) {
            out.push(path);
        }
    }
}

/// The project members. Cargo's `[workspace] members`, npm's `workspaces`, a
/// flat `crates/`/`packages/`/`apps/`/`modules/` monorepo, or the package root.
pub(crate) fn members(root: &Path) -> Vec<PathBuf> {
    if let Ok(text) = fs::read_to_string(root.join("Cargo.toml")) {
        if let Some(list) = members_list(&text) {
            let mut out = Vec::new();
            for member in list {
                if member.contains('*') {
                    let prefix = member.trim_end_matches('*').trim_end_matches('/');
                    out.extend(manifest_dirs(&root.join(prefix)));
                } else {
                    let path = root.join(member);
                    if path.is_dir() {
                        out.push(path);
                    }
                }
            }
            if !out.is_empty() {
                out.sort();
                return out;
            }
        }
        return vec![root.to_path_buf()];
    }
    if let Ok(text) = fs::read_to_string(root.join("package.json")) {
        let mut out = Vec::new();
        for member in json_array(&text, "workspaces") {
            if member.contains('*') {
                let prefix = member.trim_end_matches('*').trim_end_matches('/');
                out.extend(manifest_dirs(&root.join(prefix)));
            } else {
                let path = root.join(member);
                if path.is_dir() {
                    out.push(path);
                }
            }
        }
        if !out.is_empty() {
            out.sort();
            return out;
        }
        return vec![root.to_path_buf()];
    }
    for name in ["crates", "packages", "apps", "modules"] {
        let dirs = manifest_dirs(&root.join(name));
        if !dirs.is_empty() {
            return dirs;
        }
    }
    vec![root.to_path_buf()]
}

fn manifest_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && has_manifest(&path) {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn has_manifest(dir: &Path) -> bool {
    [
        "Cargo.toml",
        "package.json",
        "pyproject.toml",
        "go.mod",
        "setup.py",
        "Makefile",
    ]
    .iter()
    .any(|name| dir.join(name).is_file())
}

fn members_list(text: &str) -> Option<Vec<String>> {
    let workspace = text.find("[workspace]")?;
    let key = workspace + text[workspace..].find("members")?;
    let open = key + text[key..].find('[')?;
    let close = open + text[open..].find(']')?;
    Some(
        text[open + 1..close]
            .split(',')
            .map(|part| part.trim().trim_matches('"').trim().to_string())
            .filter(|part| !part.is_empty())
            .collect(),
    )
}

fn json_array(text: &str, key: &str) -> Vec<String> {
    let Some(at) = text.find(&format!("\"{key}\"")) else {
        return Vec::new();
    };
    let Some(open) = text[at..].find('[') else {
        return Vec::new();
    };
    let open = at + open;
    let Some(close) = text[open..].find(']') else {
        return Vec::new();
    };
    text[open + 1..close]
        .split(',')
        .map(|part| part.trim().trim_matches('"').trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

/// Third-party, generated, build, and oracle directories. A crawl proposes
/// changes only for the project's own source; a vendored library may be read
/// for an interface, never rewritten. Tests, examples, and benches are the
/// oracle, not the proposal.
const SKIP_DIRS: &[&str] = &[
    "target",
    "node_modules",
    ".git",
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
    "bower_components",
    ".venv",
    "venv",
    "site-packages",
    "coverage",
    ".next",
    ".nuxt",
    "Pods",
    "DerivedData",
    "examples",
    "benches",
    "templates",
    "archive",
];

fn collect_source(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            if SKIP_DIRS.contains(&name) || name.starts_with('.') {
                continue;
            }
            collect_source(&path, out);
        } else if is_source(&path) {
            out.push(path);
        }
    }
}

/// The project's own bodies: each member's source, not a scratch clone under
/// the root. The operation census is the Rust adapter's; a non-Rust member is
/// visible in the crawl and has no operation basis yet.
pub(crate) fn census(root: &Path) -> Vec<rheo_rust::census::BodyFact> {
    let mut facts = Vec::new();
    for member in members(root) {
        let src = member.join("src");
        let root = if src.is_dir() { src } else { member };
        facts.extend(rheo_rust::census::bodies(&root));
    }
    if facts.is_empty() {
        facts = rheo_rust::census::bodies(root);
    }
    facts
}

/// The guide's backticked identifiers: the laws, types, commands, and
/// functions it names. It is a lexical anchor, not a semantic unification: a
/// type, a command, and a function are all names. The report shows the match
/// and the frontier; the semantic map is a later law.
pub(crate) fn guide_anchors(paths: &[PathBuf]) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for path in paths {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        let mut inside = false;
        let mut token = String::new();
        for ch in text.chars() {
            if ch == '`' {
                if inside {
                    // A code-shaped anchor: a qualified name, a call, or a
                    // snake_case identifier. A single prose word in backticks
                    // (`must`, `advance`) is not a declared operation.
                    let code_shaped =
                        token.contains("::") || token.contains('(') || token.contains('_');
                    let name = token.rsplit([':', '.']).next().unwrap_or("").trim();
                    let name = name.split('(').next().unwrap_or(name).trim();
                    if code_shaped
                        && !name.is_empty()
                        && name.chars().any(|c| c.is_ascii_alphabetic())
                        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        out.insert(name.to_string());
                    }
                    token.clear();
                }
                inside = !inside;
            } else if inside {
                token.push(ch);
            }
        }
    }
    out
}

/// An operation-shaped guide anchor: lowercase snake_case or a lower word of
/// at least five letters. A CamelCase type, a one-letter word, a number, and a
/// hex digest are not operation names; the report's declared frontier is the
/// guide's operations, not every backticked token.
pub(crate) fn is_operation_anchor(name: &str) -> bool {
    let lower = name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    let hex = name.len() >= 8 && name.chars().all(|c| c.is_ascii_hexdigit());
    let short = name.len() < 5 && !name.contains('_');
    lower && !hex && !short
}

#[cfg(test)]
mod tests {
    use super::guide_anchors;
    use std::fs;

    fn scratch(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rheo-anchors-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        dir
    }

    /// A backticked identifier is a guide anchor; a backticked number is not.
    #[test]
    fn guide_anchors_are_identifiers_not_numbers() {
        let dir = scratch("identifiers");
        let guide = dir.join("README.md");
        fs::write(
            &guide,
            "See `Body::key`, `reduce_forwarders`, `0`, `0001`, and `3.1`.\n",
        )
        .expect("guide");
        let anchors = guide_anchors(&[guide]);
        assert!(anchors.contains("key"), "{anchors:?}");
        assert!(anchors.contains("reduce_forwarders"), "{anchors:?}");
        assert!(!anchors.contains("0"), "{anchors:?}");
        assert!(!anchors.contains("0001"), "{anchors:?}");
        assert!(super::is_operation_anchor("reduce_forwarders"));
        assert!(super::is_operation_anchor("argmin"));
        assert!(!super::is_operation_anchor("ArgMin"));
        assert!(!super::is_operation_anchor("must"));
        assert!(!super::is_operation_anchor("760890b2cc3471ee"));
        let _ = fs::remove_dir_all(&dir);
    }
}
