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
            if rheo_code::code_reader::skipped_dir(name) {
                continue;
            }
            collect_source(&path, out);
        } else if is_source(&path) {
            out.push(path);
        }
    }
}

/// The project's own bodies: each member's source, not a scratch clone under
/// the root. The Rust adapter reads `.rs`; the TS adapter reads `.ts`/`.js` and
/// returns engine bodies, which the host maps to the same fact. One project
/// census, two language readers.
pub(crate) fn census(root: &Path) -> Vec<rheo_rust::census::BodyFact> {
    let mut facts = Vec::new();
    for member in members(root) {
        let src = member.join("src");
        let member_root = if src.is_dir() { src } else { member };
        facts.extend(rheo_rust::census::bodies(&member_root));
        facts.extend(ts_facts(&member_root));
        facts.extend(go_facts(&member_root));
    }
    if facts.is_empty() {
        facts = rheo_rust::census::bodies(root);
        facts.extend(ts_facts(root));
        facts.extend(go_facts(root));
    }
    facts
}

/// The Go function census: every `func` declaration is an accepted body with a
/// named non-operation reason. The Go operation reader is the next law; the
/// surface must at least name the bodies it cannot classify.
fn go_facts(root: &Path) -> Vec<rheo_rust::census::BodyFact> {
    let mut files = Vec::new();
    collect_go(root, &mut files);
    let mut out = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let operations: std::collections::BTreeMap<String, rheo_reason::adapter::Body> =
            rheo_go::core_ast::bodies(&text).into_iter().collect();
        for line in text.lines() {
            let Some(name) = go_function_name(line) else {
                continue;
            };
            let (class, key, core) = if let Some(body) = operations.get(&name) {
                (
                    rheo_rust::census::Class::Operation(body.operation().unwrap_or("go operation")),
                    Some(body.key()),
                    Some(body.lower()),
                )
            } else {
                (
                    rheo_rust::census::Class::NonOperation("go body"),
                    None,
                    None,
                )
            };
            out.push(rheo_rust::census::BodyFact {
                file: file.clone(),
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
                core,
                site: None,
                guards: Default::default(),
                fusion: None,
                fusion_guards: Default::default(),
                source_lines: 0,
                callees: Vec::new(),
                effects: Default::default(),
            });
        }
    }
    out
}

fn collect_go(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
        if path.is_dir() {
            if rheo_code::code_reader::skipped_dir(name) || name == "testdata" {
                continue;
            }
            collect_go(&path, out);
        } else if name.ends_with(".go") && !name.ends_with("_test.go") {
            out.push(path);
        }
    }
}

fn go_function_name(line: &str) -> Option<String> {
    let rest = line.trim_start().strip_prefix("func ")?;
    let rest = rest.trim_start();
    let rest = if rest.starts_with('(') {
        let close = rest.find(')')?;
        rest[close + 1..].trim_start()
    } else {
        rest
    };
    let name = rest
        .split(|ch: char| ch == '(' || ch == '[' || ch.is_whitespace())
        .next()
        .unwrap_or("");
    if name.is_empty()
        || !name.chars().next().is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
    {
        return None;
    }
    Some(name.to_string())
}

/// The TS adapter's function bodies as the host's fact. The operation name and
/// the canonical key are the engine's; the source measures are the later
/// surface law, so they start at zero.
fn ts_facts(root: &Path) -> Vec<rheo_rust::census::BodyFact> {
    rheo_ts::census::function_bodies(root)
        .into_iter()
        .map(|function| {
            let (class, key) = match function.body.operation() {
                Ok(name) => (
                    rheo_rust::census::Class::Operation(name),
                    Some(function.body.key()),
                ),
                Err(reason) => (rheo_rust::census::Class::NonOperation(reason), None),
            };
            rheo_rust::census::BodyFact {
                file: function.file,
                name: function.name,
                class,
                key,
                ret: None,
                owner: None,
                trait_impl: false,
                touches_private: false,
                cascade: None,
                chars: 0,
                kinds: Vec::new(),
                core: Some(function.body.lower()),
                site: None,
                guards: Default::default(),
                fusion: None,
                fusion_guards: Default::default(),
                source_lines: 0,
                callees: Vec::new(),
                effects: Default::default(),
            }
        })
        .collect()
}

/// The guide's backticked identifiers: the laws, types, commands, and
/// functions it names. It is a lexical anchor, not a semantic unification: a
/// type, a command, and a function are all names. The report shows the match
/// and the frontier; the semantic map is a later law.
/// The guide's code-shaped backticked names with their first citation. A
/// qualified name, a call, or a snake_case identifier counts; a prose word, a
/// type, a number, and a hash do not.
pub(crate) fn guide_anchor_spans(
    paths: &[PathBuf],
) -> std::collections::BTreeMap<String, (PathBuf, usize)> {
    let mut out = std::collections::BTreeMap::new();
    for path in paths {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        for (line_no, line) in text.lines().enumerate() {
            let parts: Vec<&str> = line.split('`').collect();
            for (index, part) in parts.iter().enumerate() {
                if index % 2 == 1
                    && let Some(name) = anchor_name(part)
                {
                    out.entry(name).or_insert((path.clone(), line_no + 1));
                }
            }
        }
    }
    out
}

fn anchor_name(token: &str) -> Option<String> {
    let code_shaped = token.contains("::") || token.contains('(') || token.contains('_');
    if !code_shaped {
        return None;
    }
    let name = token.rsplit([':', '.']).next()?.trim();
    let name = name.split('(').next()?.trim();
    if name.is_empty()
        || !name.chars().any(|c| c.is_ascii_alphabetic())
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return None;
    }
    Some(name.to_string())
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
    use super::guide_anchor_spans;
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
        let anchors = guide_anchor_spans(&[guide]);
        assert!(anchors.contains_key("key"), "{anchors:?}");
        assert!(anchors.contains_key("reduce_forwarders"), "{anchors:?}");
        assert!(!anchors.contains_key("0"), "{anchors:?}");
        assert!(!anchors.contains_key("0001"), "{anchors:?}");
        assert!(super::is_operation_anchor("reduce_forwarders"));
        assert!(super::is_operation_anchor("argmin"));
        assert!(!super::is_operation_anchor("ArgMin"));
        assert!(!super::is_operation_anchor("must"));
        assert!(!super::is_operation_anchor("760890b2cc3471ee"));
        let _ = fs::remove_dir_all(&dir);
    }
}
