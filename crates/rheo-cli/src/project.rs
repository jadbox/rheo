//! Project profiles: one table for reproduction, check, and diagnostics.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

pub(crate) struct ProjectProfile {
    pub name: &'static str,
    pub manifest: &'static str,
    pub repro: &'static str,
    pub check: Option<&'static str>,
    pub diagnostics: Option<&'static str>,
    pub test_script: bool,
}

pub(crate) const PROFILES: &[ProjectProfile] = &[
    ProjectProfile {
        name: "cargo",
        manifest: "Cargo.toml",
        repro: "cargo test",
        check: Some("cargo check"),
        diagnostics: Some("cargo check --message-format=json"),
        test_script: false,
    },
    ProjectProfile {
        name: "go",
        manifest: "go.mod",
        repro: "go test ./...",
        check: None,
        diagnostics: None,
        test_script: false,
    },
    ProjectProfile {
        name: "python",
        manifest: "pyproject.toml",
        repro: "pytest",
        check: None,
        diagnostics: None,
        test_script: false,
    },
    ProjectProfile {
        name: "node",
        manifest: "package.json",
        repro: "npm test",
        check: None,
        diagnostics: None,
        test_script: true,
    },
    ProjectProfile {
        name: "make",
        manifest: "Makefile",
        repro: "make test",
        check: None,
        diagnostics: None,
        test_script: false,
    },
];

pub(crate) fn discover(root: &Path) -> Option<&'static ProjectProfile> {
    PROFILES.iter().find(|profile| {
        let path = root.join(profile.manifest);
        if !path.is_file() {
            return false;
        }
        if profile.test_script {
            return fs::read_to_string(&path)
                .map(|text| text.contains("\"test\""))
                .unwrap_or(false);
        }
        true
    })
}

/// A source file an adapter or the prose path owns.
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

/// `condense <dir>`: the project report, read-only, with the guide picked up
/// from the root `README.md` and the whitepaper in the root or `docs/`.
pub(crate) fn maybe_condense(args: &[String]) -> Result<Option<ExitCode>, String> {
    let Some(prompt) = crate::agent::prompt(args) else {
        return Ok(None);
    };
    if !matches!(
        rheo_simplify::classify_intent(&prompt),
        rheo_simplify::AskIntent::Compact
    ) {
        return Ok(None);
    }
    let dir = directory_in(&prompt).or_else(|| {
        prompt
            .trim()
            .eq_ignore_ascii_case("condense")
            .then(|| PathBuf::from("."))
    });
    let Some(dir) = dir else {
        return Ok(None);
    };
    report(&dir)?;
    Ok(Some(ExitCode::SUCCESS))
}

/// A path token in the prompt that names an existing directory. `.`/`./` and a
/// token with a separator count; a bare word does not, so `condense the
/// document` is not a directory.
fn directory_in(prompt: &str) -> Option<PathBuf> {
    prompt.split_whitespace().find_map(|token| {
        let token = token.trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | ';' | ':'));
        let path = Path::new(token);
        let pathish = token == "."
            || token.starts_with("./")
            || token.starts_with("../")
            || token.contains('/');
        (pathish && path.is_dir()).then(|| path.to_path_buf())
    })
}

/// The project guide: the root README and the whitepaper, in either place.
/// A code root (`./crates`) finds the guide at the nearest ancestor with a
/// manifest or `.git`, so the project's own guide is not lost.
fn guide(dir: &Path) -> Vec<PathBuf> {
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

/// The smallest project report: the guide, the operation basis, and the
/// duplicate groups. It is a projection, not a rewrite.
fn report(dir: &Path) -> Result<(), String> {
    let root = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    println!("project: {}", root.display());
    let guides = guide(dir);
    if guides.is_empty() {
        println!("guide: none (no README.md or whitepaper.md)");
    } else {
        for path in &guides {
            let relative = path.strip_prefix(dir).unwrap_or(path);
            println!("guide: {}", relative.display());
        }
    }
    let plan = crawl(dir);
    let members = members(dir);
    let entries = plan
        .iter()
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| matches!(name, "main.rs" | "lib.rs"))
        })
        .count();
    println!(
        "crawl: {} members, {entries} entry points, {} files",
        members.len(),
        plan.len()
    );
    let facts = census(dir);
    let summary = rheo_rust::census::summarize(&facts);
    println!(
        "bodies: {} accepted, {} operations ({:.2}%), {} distinct",
        summary.accepted,
        summary.operation_count(),
        summary.coverage_bps() as f64 / 100.0,
        summary.distinct_keys(),
    );
    let mut groups: std::collections::BTreeMap<(String, String, String), Vec<String>> =
        std::collections::BTreeMap::new();
    for fact in &facts {
        if let Some(key) = &fact.key {
            groups
                .entry((
                    key.clone(),
                    fact.ret.clone().unwrap_or_default(),
                    fact.owner.clone().unwrap_or_default(),
                ))
                .or_default()
                .push(format!("{}:{}", fact.file.display(), fact.name));
        }
    }
    let groups: Vec<&Vec<String>> = groups.values().filter(|names| names.len() > 1).collect();
    if groups.is_empty() {
        println!("duplicates: none");
    } else {
        let redundant: usize = groups.iter().map(|names| names.len() - 1).sum();
        println!("duplicates: {} groups, {redundant} redundant", groups.len());
        for names in groups {
            let shown = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            if names.len() > 3 {
                println!("  {shown} (+{} more)", names.len() - 3);
            } else {
                println!("  {shown}");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::discover;
    use std::fs;
    use std::path::PathBuf;

    fn root(label: &str) -> PathBuf {
        let root = PathBuf::from("/tmp/opencode")
            .join("rheo-profile-tests")
            .join(format!("{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("root");
        root
    }

    #[test]
    fn manifests_select_one_profile() {
        let cargo = root("cargo");
        fs::write(cargo.join("Cargo.toml"), "[package]\n").expect("manifest");
        assert_eq!(discover(&cargo).map(|profile| profile.name), Some("cargo"));
        let _ = fs::remove_dir_all(&cargo);

        let go = root("go");
        fs::write(go.join("go.mod"), "module x\n").expect("manifest");
        assert_eq!(discover(&go).map(|profile| profile.name), Some("go"));
        let _ = fs::remove_dir_all(&go);

        let python = root("python");
        fs::write(python.join("pyproject.toml"), "[project]\n").expect("manifest");
        assert_eq!(
            discover(&python).map(|profile| profile.name),
            Some("python")
        );
        let _ = fs::remove_dir_all(&python);

        let make = root("make");
        fs::write(make.join("Makefile"), "test:\n").expect("manifest");
        assert_eq!(discover(&make).map(|profile| profile.name), Some("make"));
        let _ = fs::remove_dir_all(&make);
    }

    #[test]
    fn a_directory_token_is_recognized() {
        assert_eq!(
            super::directory_in("condense ./"),
            Some(PathBuf::from("./"))
        );
        assert_eq!(super::directory_in("condense ."), Some(PathBuf::from(".")));
        assert!(super::directory_in("condense ./src").is_some());
        assert_eq!(super::directory_in("condense the document"), None);
    }

    #[test]
    fn the_guide_is_auto_discovered() {
        let dir = root("guide");
        fs::write(dir.join("README.md"), "# x\n").expect("readme");
        fs::create_dir_all(dir.join("docs")).expect("docs");
        fs::write(dir.join("docs/whitepaper.md"), "# y\n").expect("whitepaper");
        let found: Vec<String> = super::guide(&dir)
            .iter()
            .map(|path| {
                path.strip_prefix(&dir)
                    .expect("relative")
                    .display()
                    .to_string()
            })
            .collect();
        assert_eq!(found, vec!["README.md", "docs/whitepaper.md"]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The crawl is the human order: the guide, then the member's entry
    /// points, then the rest of `src`.
    #[test]
    fn a_workspace_crawl_starts_with_the_guide_and_entry_points() {
        let root = root("crawl");
        fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n",
        )
        .expect("manifest");
        fs::write(root.join("README.md"), "# x\n").expect("readme");
        fs::create_dir_all(root.join("docs")).expect("docs");
        fs::write(root.join("docs/whitepaper.md"), "# y\n").expect("whitepaper");
        fs::create_dir_all(root.join("crates/a/src")).expect("src");
        fs::write(root.join("crates/a/Cargo.toml"), "[package]\nname=\"a\"\n").expect("member");
        fs::write(root.join("crates/a/src/lib.rs"), "pub fn a() {}\n").expect("lib");
        fs::write(root.join("crates/a/src/main.rs"), "fn main() {}\n").expect("main");
        fs::write(root.join("crates/a/src/deep.rs"), "pub fn d() {}\n").expect("deep");
        let plan: Vec<String> = super::crawl(&root)
            .iter()
            .map(|path| {
                path.strip_prefix(&root)
                    .expect("relative")
                    .display()
                    .to_string()
            })
            .collect();
        assert_eq!(plan[0], "README.md");
        assert_eq!(plan[1], "docs/whitepaper.md");
        assert_eq!(plan[2], "crates/a/src/main.rs");
        assert_eq!(plan[3], "crates/a/src/lib.rs");
        assert!(
            plan.contains(&"crates/a/src/deep.rs".to_string()),
            "{plan:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_crawl_skips_vendored_and_generated_code() {
        let root = root("crawl-skip");
        fs::write(root.join("Cargo.toml"), "[package]\nname=\"a\"\n").expect("manifest");
        fs::create_dir_all(root.join("src")).expect("src");
        fs::write(root.join("src/lib.rs"), "pub fn a() {}\n").expect("lib");
        fs::create_dir_all(root.join("node_modules/pkg")).expect("node_modules");
        fs::write(root.join("node_modules/pkg/index.js"), "const x = 1;\n").expect("dep");
        fs::create_dir_all(root.join("vendor")).expect("vendor");
        fs::write(root.join("vendor/v.rs"), "pub fn v() {}\n").expect("vendored");
        let plan = super::crawl(&root);
        assert!(
            plan.iter().any(|path| path.ends_with("src/lib.rs")),
            "{plan:?}"
        );
        assert!(
            !plan
                .iter()
                .any(|path| path.to_string_lossy().contains("node_modules")),
            "{plan:?}"
        );
        assert!(
            !plan
                .iter()
                .any(|path| path.to_string_lossy().contains("vendor")),
            "{plan:?}"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_code_root_finds_the_guide_above_it() {
        let root = root("guide-up");
        fs::write(root.join("Cargo.toml"), "[workspace]\n").expect("manifest");
        fs::write(root.join("README.md"), "# x\n").expect("readme");
        fs::create_dir_all(root.join("docs")).expect("docs");
        fs::write(root.join("docs/whitepaper.md"), "# y\n").expect("whitepaper");
        fs::create_dir_all(root.join("crates/a")).expect("code root");
        let found: Vec<String> = super::guide(&root.join("crates/a"))
            .iter()
            .map(|path| {
                path.strip_prefix(&root)
                    .expect("relative")
                    .display()
                    .to_string()
            })
            .collect();
        assert_eq!(found, vec!["README.md", "docs/whitepaper.md"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn node_needs_a_test_script() {
        let node = root("node");
        fs::write(node.join("package.json"), "{\"scripts\":{}}").expect("manifest");
        assert!(discover(&node).is_none());
        fs::write(node.join("package.json"), "{\"scripts\":{\"test\":\"x\"}}").expect("manifest");
        assert_eq!(discover(&node).map(|profile| profile.name), Some("node"));
        let _ = fs::remove_dir_all(&node);
    }
}
