//! The CLI-surface ledger (P8.00 slice 3): documented surfaces against
//! implemented ones.
//!
//! The guide names CLI surfaces — `rheo clarify <dir>`, `rheo-read --region`
//! — not operation identifiers, so the checkable level between guide and code
//! is the command/flag surface. A documented flag resolves when the literal
//! appears in the crate sources; a documented verb resolves when its literal
//! does. Existence only: a resolved surface is **not** proof its behaviour
//! matches the guide's words, and an unresolved one is named, never silently
//! dropped — which side is stale is decided at the preview gate, never here.

use regex::Regex;
use rheo_code::surface::TsRoute;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Documented-vs-implemented surface counts, with every miss named.
#[derive(Clone, Debug, Default)]
pub struct CliSurface {
    pub guides: Vec<String>,
    pub flags_documented: usize,
    pub flags_implemented: usize,
    /// A documented flag that belongs to an external installer (`brew`,
    /// `npm`, `flatpak`) in the install prose, not to this program.
    pub flags_foreign: Vec<String>,
    /// Realized in the code but absent from the guide: a hidden surface, not a
    /// missing one. For now the Go flag declarations are the precise set.
    pub flags_hidden: Vec<String>,
    pub flags_missing: Vec<String>,
    pub verbs_documented: usize,
    pub verbs_implemented: usize,
    pub verbs_missing: Vec<String>,
}

impl CliSurface {
    pub fn total_documented(&self) -> usize {
        self.flags_documented + self.verbs_documented
    }
    pub fn total_implemented(&self) -> usize {
        self.flags_implemented + self.verbs_implemented
    }
    /// Documented surfaces with no implementation literal, in bps of
    /// documented surfaces. `0` when nothing is documented.
    pub fn missing_bps(&self) -> usize {
        let documented = self.total_documented();
        if documented == 0 {
            return 0;
        }
        (self.flags_missing.len() + self.verbs_missing.len()) * 10_000 / documented
    }
}

/// Guide prose only: fenced code, table rows, and heading markers are
/// structure, not sentences.
fn prose_only(text: &str) -> String {
    let mut out = String::new();
    let mut in_fence = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || trimmed.starts_with('|') || trimmed.starts_with('#') {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn backticked(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else {
            break;
        };
        let span = after[..close].trim();
        if !span.is_empty() && span.len() <= 60 {
            out.push(span.to_string());
        }
        rest = &after[close + 1..];
    }
    out
}

/// The guide files for one directory: its own `README.md` and
/// `docs/whitepaper.md`, or the nearest ancestor's (a `crates/` report
/// reads the repo guide).
fn guides_of(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut current = Some(dir);
    for _ in 0..3 {
        let Some(at) = current else { break };
        for rel in ["README.md", "docs/whitepaper.md"] {
            let path = at.join(rel);
            if path.is_file() && !out.contains(&path) {
                out.push(path);
            }
        }
        if !out.is_empty() {
            break;
        }
        current = at.parent();
    }
    out
}

/// Every TypeScript/JavaScript source under `dir`, excluding test files.
fn ts_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if rheo_reason::adapter::skipped_dir(name)
                || matches!(
                    name,
                    "node_modules" | "dist" | "build" | "testdata" | ".git"
                )
            {
                continue;
            }
            ts_files(&path, out);
        } else if matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("ts" | "tsx" | "js" | "mjs" | "cjs")
        ) {
            out.push(path);
        }
    }
}

/// One HTTP path the guide promises. The cite is the guide line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoutePromise {
    pub path: String,
    pub cite: String,
}

/// The HTTP route surface: each route is a promise to the environment, the
/// handler is its realization, the guide path is the written promise, and a
/// test request is its witness. The classes are the surface law's: `coherent`
/// (a promise and a realization cite), `hidden` (a realization with no
/// promise), and `gap` (a promise with no realization). The mount graph
/// resolves across files, so a router mounted by an imported parent carries
/// the full prefix.
#[derive(Clone, Debug, Default)]
pub struct RouteSurface {
    pub routes: Vec<TsRoute>,
    /// Routes a test request names.
    pub witnessed: usize,
    /// Coherent routes: a guide promise and its realization, both cited.
    pub promised: Vec<(RoutePromise, TsRoute)>,
    /// Guide paths that name a mount prefix (a strict prefix of a route), not
    /// a leaf route. The promise is the namespace, not the endpoint.
    pub mounts: Vec<RoutePromise>,
    /// Realized routes the guide never names.
    pub hidden: Vec<TsRoute>,
    /// Guide paths no route answers.
    pub missing: Vec<RoutePromise>,
    /// The routes no test request names.
    pub gaps: Vec<TsRoute>,
}

/// Guide paths that look like an HTTP route. A URL scheme, an absolute host
/// path, or a bare number is not a promise; a mount prefix (`/api/mcp`) is.
fn route_promises(
    guides: &[(PathBuf, String)],
    namespaces: &BTreeSet<String>,
) -> Vec<RoutePromise> {
    let mut out = Vec::new();
    for (guide, raw) in guides {
        for (line_index, line) in raw.lines().enumerate() {
            if !line.contains('/') {
                continue;
            }
            let cite = format!("{}:{}", guide.display(), line_index + 1);
            for token in line.split(|ch: char| {
                ch.is_whitespace() || "`(),.;:>|\"\u{ff0c}\u{3002}\u{ff1b}\u{ff1a}".contains(ch)
            }) {
                let path = token.trim_matches(|ch: char| {
                    !ch.is_ascii_alphanumeric()
                        && ch != '/'
                        && ch != '-'
                        && ch != '_'
                        && ch != ':'
                        && ch != '*'
                });
                if !path.starts_with('/') || path.len() < 2 {
                    continue;
                }
                if path.contains("://")
                    || path.starts_with("/home/")
                    || path.starts_with("/mnt/")
                    || path.starts_with("/tmp/")
                    || path.starts_with("/usr/")
                    || path.contains("...")
                {
                    continue;
                }
                if !path.chars().any(|ch| ch.is_ascii_alphabetic()) {
                    continue;
                }
                // A filesystem path (`/etc/...`, `/opt/...`) or a URL is not
                // an HTTP promise. The program's own route namespace decides.
                let namespace = path.trim_start_matches('/').split('/').next().unwrap_or("");
                if !namespaces.contains(namespace) {
                    continue;
                }
                out.push(RoutePromise {
                    path: path.trim_end_matches('/').to_string(),
                    cite: cite.clone(),
                });
            }
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path).then(a.cite.cmp(&b.cite)));
    out.dedup_by(|a, b| a.path == b.path);
    out
}

fn route_answers(promise: &str, route: &str) -> bool {
    route == promise || route.starts_with(&format!("{promise}/"))
}

fn loaded_guides(dir: &Path) -> Vec<(PathBuf, String)> {
    guides_of(dir)
        .into_iter()
        .filter_map(|path| std::fs::read_to_string(&path).ok().map(|text| (path, text)))
        .collect()
}

fn to_texts(texts: &[(PathBuf, String)]) -> String {
    let mut out = String::new();
    for (_, text) in texts {
        out.push_str(text);
        out.push('\n');
    }
    out
}

/// The HTTP route surface over already-pinned sources and guide texts.
pub fn routes_sources(
    dir: &Path,
    guides: &[(PathBuf, String)],
    files: &[(PathBuf, String)],
) -> RouteSurface {
    let mut sources: Vec<(String, String)> = Vec::new();
    let mut tests: Vec<String> = Vec::new();
    for (path, text) in files {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.contains(".test.") || name.contains(".spec.") {
            tests.extend(rheo_code::surface::ts_requests(text));
        } else {
            sources.push((path.display().to_string(), text.clone()));
        }
    }
    let routes = rheo_code::surface::ts_project_routes(&sources);
    let gaps = rheo_code::surface::unwitnessed_ts_routes(&routes, &tests);
    let witnessed = routes.len() - gaps.len();
    // The program's own route namespace: a guide path outside it is a file
    // path or a URL, not a route promise.
    let namespaces: BTreeSet<String> = routes
        .iter()
        .filter_map(|route| {
            route
                .full_path()
                .trim_start_matches('/')
                .split('/')
                .next()
                .map(str::to_string)
        })
        .collect();
    let _ = dir;
    let promises = route_promises(guides, &namespaces);
    let mut promised = Vec::new();
    let mut mounts = Vec::new();
    let mut missing = Vec::new();
    for promise in promises {
        let exact: Vec<&TsRoute> = routes
            .iter()
            .filter(|route| route_matches(&promise.path, &route.full_path()))
            .collect();
        if exact.is_empty() {
            if routes
                .iter()
                .any(|route| route_answers(&promise.path, &route.full_path()))
            {
                mounts.push(promise);
            } else {
                missing.push(promise);
            }
        } else {
            for route in exact {
                promised.push((promise.clone(), route.clone()));
            }
        }
    }
    let hidden: Vec<TsRoute> = routes
        .iter()
        .filter(|route| {
            !promised.iter().any(|(_, promised_route)| {
                promised_route.cite == route.cite && promised_route.method == route.method
            })
        })
        .cloned()
        .collect();
    RouteSurface {
        routes,
        witnessed,
        promised,
        mounts,
        hidden,
        missing,
        gaps,
    }
}

pub fn routes(dir: &Path) -> RouteSurface {
    let root = if dir.join("crates").is_dir() {
        dir.join("crates")
    } else {
        dir.to_path_buf()
    };
    let mut paths = Vec::new();
    ts_files(&root, &mut paths);
    let files: Vec<(PathBuf, String)> = paths
        .into_iter()
        .filter_map(|path| std::fs::read_to_string(&path).ok().map(|text| (path, text)))
        .collect();
    let guides = loaded_guides(dir);
    routes_sources(dir, &guides, &files)
}

/// A guide path names the route when the segments agree; a `:param` on
/// either side matches any one segment.
fn route_matches(promise: &str, route: &str) -> bool {
    let promise: Vec<&str> = promise.trim_matches('/').split('/').collect();
    let route: Vec<&str> = route.trim_matches('/').split('/').collect();
    promise.len() == route.len()
        && promise
            .iter()
            .zip(&route)
            .all(|(a, b)| a == b || a.starts_with(':') || b.starts_with(':'))
}

/// The first command word of a guide line: a prompt, a list marker, or a
/// backtick is not the command.
fn command_word(line: &str) -> String {
    line.trim_start_matches(|ch: char| {
        ch.is_whitespace() || matches!(ch, '`' | '$' | '>' | '-' | '*' | '#')
    })
    .split(|ch: char| ch.is_whitespace() || ch == '`')
    .find(|word| !word.is_empty())
    .unwrap_or("")
    .to_string()
}

/// Whether every guide occurrence of `flag` sits in install prose for an
/// external package manager. A documented flag with no declaration is a
/// missing promise; a package manager's flag is not this program's promise.
fn foreign_install_flag(guides: &[(PathBuf, String)], flag: &str) -> bool {
    const INSTALLERS: [&str; 15] = [
        "brew", "apt", "apt-get", "pacman", "paru", "yay", "dnf", "zypper", "npm", "pnpm", "yarn",
        "flatpak", "snap", "pip", "pip3",
    ];
    let mut seen = false;
    for (_, raw) in guides {
        let lines: Vec<&str> = raw.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            if !line.contains(flag) {
                continue;
            }
            seen = true;
            let start = index.saturating_sub(8);
            let end = (index + 8).min(lines.len());
            let foreign = lines[start..end].iter().any(|window| {
                let command = command_word(window);
                INSTALLERS.contains(&command.as_str())
                    || (command == "cargo" && window.contains("cargo install"))
            });
            if !foreign {
                return false;
            }
        }
    }
    seen
}

/// The long flags a clap derive declares: `#[arg(long)] field: T` is
/// `--field`; `#[arg(long = "name")]` is `--name`. The literal `--json` never
/// appears in a derive, so a lexical scan alone reports a documented flag as
/// missing on a real project.
fn clap_long_flags(source: &str) -> BTreeSet<String> {
    let attribute = Regex::new(
        r#"(?s)#\[(?:arg|clap)\(([^\]]*)\)\]\s*(?:pub(?:\([^)]*\))?\s+)?([A-Za-z_][A-Za-z0-9_]*)"#,
    )
    .expect("clap attribute regex");
    let explicit = Regex::new(r#"long\s*=\s*"([^"]+)""#).expect("explicit long regex");
    let mut out = BTreeSet::new();
    for captures in attribute.captures_iter(source) {
        let args = &captures[1];
        let has_long = args
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'))
            .any(|word| word == "long");
        if !has_long {
            continue;
        }
        if let Some(name) = explicit.captures(args) {
            out.insert(name[1].to_string());
        } else {
            out.insert(captures[2].replace('_', "-"));
        }
    }
    out
}

/// The Go flag declarations in one text: a `Flags()` call's first string, and
/// every `Lookup("name")`. The built-in `help` is present when the CLI uses
/// cobra or pflag.
fn go_flags_of_text(text: &str) -> BTreeMap<String, usize> {
    let mut out: BTreeMap<String, usize> = BTreeMap::new();
    if text.contains("cobra.") || text.contains("pflag.") {
        out.insert("help".to_string(), 1);
    }
    for name in go_flag_names(text) {
        *out.entry(name).or_default() += 1;
    }
    out
}

/// The short/long pairs a Go `*VarP` declaration states: `BoolVarP(&p,
/// "pager", "p", ...)` is `--pager` / `-p`. A short flag and its long form are
/// one surface, so a guide naming either form promises the flag.
fn go_flag_pairs(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (at, _) in text.match_indices("Flags()") {
        let rest = &text[at + "Flags()".len()..];
        let Some(open) = rest.find('(') else {
            continue;
        };
        if !rest[..open].ends_with("VarP") {
            continue;
        }
        let args = &rest[open + 1..];
        let mut strings = Vec::new();
        let mut cursor = args;
        for _ in 0..2 {
            let Some(start) = cursor.find('"') else { break };
            let after = &cursor[start + 1..];
            let Some(end) = after.find('"') else { break };
            strings.push(after[..end].to_string());
            cursor = &after[end + 1..];
        }
        if strings.len() == 2
            && strings[1].len() == 1
            && strings[1].chars().all(|ch| ch.is_ascii_alphabetic())
        {
            out.insert(strings[0].clone(), strings[1].clone());
        }
    }
    out
}

/// Flags the program itself marks hidden (`MarkHidden("name")`): a maintained
/// refusal, not a leak.
fn go_hidden_flags(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (at, _) in text.match_indices("MarkHidden(") {
        if let Some(name) = first_string(&text[at + "MarkHidden(".len()..]) {
            out.insert(name);
        }
    }
    out
}

fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if rheo_reason::adapter::skipped_dir(name)
                || matches!(name, "node_modules" | "dist" | "build" | "testdata")
            {
                continue;
            }
            source_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("go")
            && !name.ends_with("_test.go")
        {
            out.push(path);
        }
    }
}

fn go_flag_names(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (at, _) in text.match_indices("Flags()") {
        let rest = &text[at + "Flags()".len()..];
        if let Some(open) = rest.find('(')
            && let Some(name) = first_string(&rest[open + 1..])
        {
            out.push(name);
        }
    }
    for (at, _) in text.match_indices("Lookup(") {
        if let Some(name) = first_string(&text[at + "Lookup(".len()..]) {
            out.push(name);
        }
    }
    out
}

fn first_string(text: &str) -> Option<String> {
    let start = text.find('"')?;
    let rest = &text[start + 1..];
    let end = rest.find('"')?;
    let name = &rest[..end];
    (!name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.')))
    .then(|| name.to_string())
}

/// The documented surface over already-pinned guide and source texts.
pub fn surface_sources(
    guides: &[(PathBuf, String)],
    rust_sources: &[(PathBuf, String)],
    go_sources: &[(PathBuf, String)],
) -> CliSurface {
    let sources = to_texts(rust_sources);
    let clap_flags = clap_long_flags(&sources);
    let go_text = to_texts(go_sources);
    let go_flags = go_flags_of_text(&go_text);
    let go_shorts = go_flag_pairs(&go_text);
    let go_hidden = go_hidden_flags(&go_text);
    let mut flags: BTreeMap<String, usize> = BTreeMap::new();
    let mut short_flags: BTreeSet<String> = BTreeSet::new();
    let mut verbs: BTreeMap<String, usize> = BTreeMap::new();
    let mut guide_names = Vec::new();
    for (guide, raw) in guides {
        guide_names.push(guide.display().to_string());
        let text = prose_only(raw);
        for token in text.split(|ch: char| ch.is_whitespace() || "`(),.;:>|".contains(ch)) {
            let Some(flag) = token.trim().strip_prefix("--") else {
                continue;
            };
            let flag: String = flag
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '-')
                .collect();
            if flag.len() >= 3 {
                *flags.entry(format!("--{flag}")).or_default() += 1;
            }
        }
        for token in text.split(|ch: char| ch.is_whitespace() || "`(),.;:>|".contains(ch)) {
            let bare = token.trim_matches(|ch: char| !ch.is_ascii_alphabetic() && ch != '-');
            let Some(short) = bare.strip_prefix('-') else {
                continue;
            };
            if short.len() == 1 && short.chars().all(|ch| ch.is_ascii_alphabetic()) {
                short_flags.insert(short.to_string());
            }
        }
        // A verb resolves only inside the guide's own backticked
        // invocation form (`rheo clarify <dir>`); bare prose ("rheo
        // answers") is not a declared command.
        for span in backticked(&text) {
            let words: Vec<&str> = span.split_whitespace().collect();
            if !words.first().is_some_and(|word| word.starts_with("rheo")) {
                continue;
            }
            let Some(verb) = words.get(1) else { continue };
            let verb = verb
                .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-')
                .to_string();
            let ok = !verb.is_empty()
                && verb
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_lowercase())
                && verb
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '-');
            if ok {
                *verbs.entry(verb).or_default() += 1;
            }
        }
    }
    let mut surface = CliSurface {
        guides: guide_names,
        ..Default::default()
    };
    for flag in flags.keys() {
        surface.flags_documented += 1;
        let name = flag.trim_start_matches("--");
        if sources.contains(flag.as_str())
            || go_flags.contains_key(name)
            || clap_flags.contains(name)
        {
            surface.flags_implemented += 1;
        } else if foreign_install_flag(guides, flag) {
            surface.flags_foreign.push(flag.clone());
        } else {
            surface.flags_missing.push(flag.clone());
        }
    }
    for flag in go_flags.keys() {
        let documented = format!("--{flag}");
        if flag == "help" || go_hidden.contains(flag) {
            // A built-in help or a maintained hidden flag is not a leak.
            continue;
        }
        if flags.contains_key(&documented) {
            continue;
        }
        if go_shorts
            .get(flag)
            .is_some_and(|short| short_flags.contains(short))
        {
            // The guide promises the short form; the pair is one surface.
            surface.flags_documented += 1;
            surface.flags_implemented += 1;
            continue;
        }
        surface.flags_hidden.push(documented);
    }
    surface.flags_hidden.sort();
    for verb in verbs.keys() {
        surface.verbs_documented += 1;
        if sources.contains(&format!("\"{verb}\"")) {
            surface.verbs_implemented += 1;
        } else {
            surface.verbs_missing.push(verb.clone());
        }
    }
    surface.flags_missing.sort();
    surface.verbs_missing.sort();
    surface
}

fn rust_source_texts(dir: &Path) -> Vec<(PathBuf, String)> {
    let root = if dir.join("crates").is_dir() {
        dir.join("crates")
    } else {
        dir.to_path_buf()
    };
    rheo_read::contracts::rust_files(&root)
        .into_iter()
        .filter_map(|path| std::fs::read_to_string(&path).ok().map(|text| (path, text)))
        .collect()
}

fn go_source_texts(dir: &Path) -> Vec<(PathBuf, String)> {
    let root = if dir.join("crates").is_dir() {
        dir.join("crates")
    } else {
        dir.to_path_buf()
    };
    let mut files = Vec::new();
    source_files(&root, &mut files);
    files
        .into_iter()
        .filter_map(|path| std::fs::read_to_string(&path).ok().map(|text| (path, text)))
        .collect()
}

/// The documented surface of the guides at/above `dir`, resolved
/// against the crate sources beneath it.
pub fn surface(dir: &Path) -> CliSurface {
    let guides = loaded_guides(dir);
    let rust = rust_source_texts(dir);
    let go = go_source_texts(dir);
    surface_sources(&guides, &rust, &go)
}

/// The declared per-binary surface pack: a guide's paragraph marker names
/// the binary whose surface it describes. Data, not a guess — the guide
/// says "**Service.**", never "`rheo-serve --flag`", so the marker is the
/// only lawful scoping key. A term not in this table scopes nothing.
pub const GUIDE_SURFACES: &[(&str, &str)] = &[
    ("service", "rheo-serve"),
    ("reader", "rheo-read"),
    ("cli", "rheo-cli"),
    ("engine", "rheo-reason"),
    ("reason", "rheo-reason"),
    ("host", "rheo-host"),
    ("library", "rheo-library"),
    ("math", "rheo-math"),
    ("simplify", "rheo-simplify"),
    ("build", "rheo-build"),
    ("repair", "rheo-repair"),
    ("probability", "rheo-probability"),
    ("adapter", "rheo-rust"),
    ("type", "rheo-ts"),
    ("python", "rheo-py"),
];

/// One documented flag with the binary it was attributed to and the
/// resolution against that binary's crate sources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopedFlag {
    pub flag: String,
    pub binary: String,
    /// `"ok"` | `"misplaced"` (implemented elsewhere) | `"missing"`.
    pub status: &'static str,
}

#[derive(Clone, Debug, Default)]
pub struct ScopedSurface {
    pub rows: Vec<ScopedFlag>,
}

impl ScopedSurface {
    pub fn count(&self, status: &str) -> usize {
        self.rows.iter().filter(|row| row.status == status).count()
    }
    pub fn misses(&self) -> Vec<&ScopedFlag> {
        self.rows.iter().filter(|row| row.status != "ok").collect()
    }
}

/// A short leading bold run (`**Service.** …`) is a section marker for
/// its paragraph, and any prose after it on the same line still belongs
/// to that paragraph. A long bold lead sentence is prose emphasis, not a
/// marker. Returns `(marker, remainder)`.
fn marker_of(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("**")?;
    let close = rest.find("**")?;
    let inner = rest[..close].trim().trim_end_matches('.');
    if inner.is_empty() || inner.split_whitespace().count() > 3 {
        return None;
    }
    Some((
        inner.to_ascii_lowercase(),
        rest[close + 2..].trim_start().to_string(),
    ))
}

fn binary_for_marker(marker: &str) -> Option<&'static str> {
    GUIDE_SURFACES
        .iter()
        .find(|(term, _)| marker.contains(term))
        .map(|(_, binary)| *binary)
}

/// Scope every documented flag to a binary: inline binary before the flag,
/// else the paragraph's short bold marker through the declared pack.
/// Unattributed flags are skipped, never guessed.
fn crates_from_texts(rust: &[(PathBuf, String)]) -> BTreeMap<String, String> {
    let mut crates: BTreeMap<String, String> = BTreeMap::new();
    for (path, text) in rust {
        let display = path.display().to_string();
        let Some(at) = display.rfind("/crates/") else {
            continue;
        };
        let name = display[at + "/crates/".len()..]
            .split('/')
            .next()
            .unwrap_or_default();
        if !name.is_empty() {
            crates.entry(name.to_string()).or_default().push_str(text);
        }
    }
    crates
}

/// Scope every documented flag over pinned guide and crate source texts.
pub fn scoped_surface_sources(
    guides: &[(PathBuf, String)],
    rust: &[(PathBuf, String)],
) -> ScopedSurface {
    let sources = to_texts(rust);
    let crates = crates_from_texts(rust);
    let mut out = ScopedSurface::default();
    for (_, raw) in guides {
        let mut marker: Option<String> = None;
        let mut paragraph = String::new();
        let flush = |marker: &Option<String>, paragraph: &mut String, out: &mut ScopedSurface| {
            if paragraph.trim().is_empty() {
                paragraph.clear();
                return;
            }
            for sentence in rheo_reason::spec::spec_sentences(paragraph) {
                scope_sentence(&sentence, marker.as_deref(), &crates, &sources, out);
            }
            paragraph.clear();
        };
        let mut in_fence = false;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("```") {
                in_fence = !in_fence;
                continue;
            }
            if in_fence || trimmed.starts_with('|') {
                continue;
            }
            if trimmed.starts_with('#') {
                flush(&marker, &mut paragraph, &mut out);
                marker = None;
                continue;
            }
            if trimmed.is_empty() {
                flush(&marker, &mut paragraph, &mut out);
                continue;
            }
            // The scoping ledger keeps the strict marker rule it was
            // gated under: a marker line ends with `**`. A leading bold
            // run with trailing prose scopes only the claim level.
            if trimmed.len() >= 4
                && trimmed.starts_with("**")
                && trimmed.ends_with("**")
                && let Some((found, _)) = marker_of(line)
            {
                flush(&marker, &mut paragraph, &mut out);
                marker = Some(found);
                continue;
            }
            paragraph.push_str(line);
            paragraph.push(' ');
        }
        flush(&marker, &mut paragraph, &mut out);
    }
    out
}

/// Scope every documented flag to a binary: inline binary before the flag,
/// else the paragraph's short bold marker through the declared pack.
/// Unattributed flags are skipped, never guessed.
pub fn scoped_surface(dir: &Path) -> ScopedSurface {
    let guides = loaded_guides(dir);
    let rust = rust_source_texts(dir);
    scoped_surface_sources(&guides, &rust)
}

fn scope_sentence(
    sentence: &str,
    marker: Option<&str>,
    crates: &BTreeMap<String, String>,
    sources: &str,
    out: &mut ScopedSurface,
) {
    let mut tokens: Vec<String> = Vec::new();
    for token in sentence.split_whitespace() {
        // A URI (`rheo-library:///`) is a resource name, never a binary.
        if token.contains("://") {
            tokens.push(String::new());
            continue;
        }
        tokens.push(
            token
                .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-' && ch != '_')
                .to_string(),
        );
    }
    let binary_crate = |binary: &str| -> Option<String> {
        let name = if binary == "rheo" {
            "rheo-cli".to_string()
        } else {
            binary.to_string()
        };
        crates.contains_key(&name).then_some(name)
    };
    for (index, token) in tokens.iter().enumerate() {
        let Some(flag) = token.strip_prefix("--") else {
            continue;
        };
        let flag: String = flag
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '-')
            .collect();
        if flag.len() < 3 {
            continue;
        }
        let flag = format!("--{flag}");
        // Inline: the nearest binary token before the flag in the sentence.
        let inline = tokens[..index]
            .iter()
            .rev()
            .find(|token| {
                token.starts_with("rheo")
                    && token
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
                    && binary_crate(token).is_some()
            })
            .cloned();
        // Declared scoping key: the paragraph marker through the pack.
        let binary = inline.or_else(|| marker.and_then(binary_for_marker).map(str::to_string));
        let Some(binary) = binary else { continue };
        let Some(crate_name) = binary_crate(&binary) else {
            continue;
        };
        let Some(text) = crates.get(&crate_name) else {
            continue;
        };
        let status = if text.contains(flag.as_str()) {
            "ok"
        } else if sources.contains(flag.as_str()) {
            "misplaced"
        } else {
            "missing"
        };
        out.rows.push(ScopedFlag {
            flag,
            binary,
            status,
        });
    }
}

/// One guide sentence that makes a claim about a module: its paragraph
/// marker (through the pack) or the crate it names, and the backticked
/// surfaces it asserts, each resolved against that crate's sources.
#[derive(Clone, Debug)]
pub struct CapabilityClaim {
    pub guide: String,
    pub sentence: String,
    pub crate_name: String,
    pub surfaces: Vec<(String, bool)>,
}

impl CapabilityClaim {
    /// Every surface the claim names resolves in the crate it is about.
    /// Returns `true` when `self.surfaces` is not empty; every element of `self.surfaces` is found.
    pub fn supported(&self) -> bool {
        !self.surfaces.is_empty() && self.surfaces.iter().all(|(_, found)| *found)
    }
}

fn normalize_surface(raw: &str) -> String {
    let raw = raw.trim().trim_matches('`');
    let raw = raw
        .rsplit("::")
        .next()
        .unwrap_or(raw)
        .rsplit('/')
        .next()
        .unwrap_or(raw)
        .trim_start_matches('-')
        .trim_end_matches("()");
    let raw = raw
        .strip_suffix(".rs")
        .or_else(|| raw.strip_suffix(".md"))
        .or_else(|| raw.strip_suffix(".ts"))
        .or_else(|| raw.strip_suffix(".py"))
        .unwrap_or(raw);
    let mut out = String::new();
    let mut prev: Option<char> = None;
    for ch in raw.chars() {
        if ch.is_ascii_uppercase() {
            if prev.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit()) {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        } else if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(if ch == '-' { '_' } else { ch });
        }
        prev = Some(ch);
    }
    out
}

/// Resolve one named surface in the crate it is about. Lawful kinds
/// only: a flag literal, a command verb/flag, a function/type/module
/// definition, a quoted literal, or a file that exists. No fuzzy match.
fn surface_found(
    span: &str,
    crate_name: &str,
    crates: &BTreeMap<String, String>,
    dir: &Path,
) -> bool {
    surface_found_in(span, crate_name, crates, dir, None)
}

fn surface_found_in(
    span: &str,
    crate_name: &str,
    crates: &BTreeMap<String, String>,
    dir: &Path,
    files: Option<&BTreeSet<PathBuf>>,
) -> bool {
    let span = span.trim();
    if span.len() < 3 {
        return false;
    }
    let in_crate = |name: &str| crates.get(name).map(String::as_str).unwrap_or_default();
    let sources = in_crate(crate_name);
    // A file reference (`synth_body.rs`, `AGENTS.md`, `Cargo.toml`):
    // existence, checked at the repo root, a crate root, and corpora.
    let extension = span.rsplit('.').next().unwrap_or_default();
    if matches!(
        extension,
        "rs" | "md" | "toml" | "tsv" | "ts" | "py" | "json"
    ) && !span.contains(' ')
    {
        let root = if dir.join("crates").is_dir() {
            dir.join("crates")
        } else {
            dir.to_path_buf()
        };
        let repo = root.parent().unwrap_or(&root);
        let places = [
            dir.join(span),
            root.join(crate_name).join("src").join(span),
            root.join(crate_name).join(span),
            repo.join(span),
            repo.join("corpora").join(span),
            repo.join("corpora/gold").join(span),
        ];
        if let Some(files) = files {
            return places.iter().any(|place| {
                place
                    .strip_prefix(dir)
                    .ok()
                    .is_some_and(|relative| files.contains(relative))
            });
        }
        return places.iter().any(|place| place.is_file());
    }
    // A crate path (`rheo-reason::support`): the module must be declared
    // in the crate the path names.
    if let Some((owner, module)) = span.split_once("::") {
        // The path's own owner must be a crate (dashes map from the
        // guide's underscores); a path whose owner is not a crate is
        // prose, never resolved against the claim's crate.
        let dashed = owner.replace('_', "-");
        let owner_crate = if crates.contains_key(owner) {
            Some(owner.to_string())
        } else if crates.contains_key(&dashed) {
            Some(dashed)
        } else {
            None
        };
        let name = module.rsplit("::").next().unwrap_or(module);
        let Some(owner_crate) = owner_crate else {
            // Not a crate: the path may be a module inside the claim's
            // own crate (`consistency::check`). The module must be
            // declared there, and the item must exist in the crate.
            let declared = sources.contains(&format!("mod {owner};"))
                || sources.contains(&format!("mod {owner} "));
            let item = sources.contains(&format!("fn {name}("))
                || sources.contains(&format!("\"{name}\""))
                || sources.contains(&format!("{name}("));
            return declared && item;
        };
        let owner_src = in_crate(&owner_crate);
        return owner_src.contains(&format!("mod {name};"))
            || owner_src.contains(&format!("mod {name} "));
    }
    let head: &str = span
        .split(|ch: char| ch.is_whitespace() || ch == '=' || ch == '<')
        .next()
        .unwrap_or(span);
    if head.starts_with("--") {
        if head.len() < 4 {
            return false;
        }
        if sources.contains(head) {
            return true;
        }
        // Cross-crate surface: the flag may be implemented by the one
        // crate that owns the binary the section describes. Resolve only
        // when exactly one crate implements it — a second implementer is
        // ambiguous and refuses.
        let implementers: Vec<&String> = crates
            .iter()
            .filter(|(_, body)| body.contains(head))
            .map(|(name, _)| name)
            .collect();
        return implementers.len() == 1;
    }
    if head.starts_with("rheo") {
        // A command line: the binary names the crate, and its verb or
        // first flag must be a literal there (cross-crate by design:
        // "`rheo-read --region`" resolves in rheo-read, not the claim's
        // crate).
        let mut words = span.split_whitespace();
        let binary = words.next().unwrap_or(head);
        let target = if crates.contains_key(binary) {
            binary
        } else {
            crate_name
        };
        let target_src = in_crate(target);
        let verb = words.next().unwrap_or_default();
        let verb = verb.split('=').next().unwrap_or(verb);
        if verb.starts_with("--") {
            return target_src.contains(verb);
        }
        if !verb.is_empty() {
            return target_src.contains(&format!("\"{verb}\""));
        }
        return target_src.contains(&format!("\"{head}\""));
    }
    let normalized = normalize_surface(head);
    if normalized.len() < 3 {
        return false;
    }
    // A PascalCase name is a type or a named concept: it resolves only
    // against a definition form or a quoted literal, never a lowercase
    // call (`Explain` is not `explain(`).
    // A camelCase schema field (`artifactChanges`) is a data symbol:
    // it resolves workspace-wide as a quoted literal.
    let camel = head.chars().any(|ch| ch.is_ascii_uppercase()) && head.chars().count() > 3;
    if camel {
        // A data symbol must appear as a real symbol: a quoted literal or
        // a field access — never merely inside a doc comment or a larger
        // quoted snippet.
        return crates.values().any(|body| {
            body.contains(&format!("\"{head}\""))
                || body.contains(&format!(".{head}"))
                || body.contains(&format!("{head}:"))
        });
    }
    let pascal = head
        .chars()
        .next()
        .is_some_and(|ch| ch.is_ascii_uppercase());
    if pascal {
        // A type is a workspace symbol: it may be defined in an engine
        // crate and used by the one the guide section names.
        let workspace = crates.values().map(String::as_str).collect::<Vec<_>>();
        let defined = |form: &str| {
            workspace.iter().any(|body| {
                body.contains(&format!("{form} {head}")) || body.contains(&format!("\"{head}\""))
            })
        };
        return ["struct", "enum", "trait", "const", "type"]
            .iter()
            .any(|form| defined(form))
            || workspace.iter().any(|body| {
                body.contains(&format!("{head} {{")) || body.contains(&format!("{head}("))
            });
    }
    // A lowercase word is a declared cue (cue table), a match arm or
    // JSON key, a code-use literal (a quoted argument), or a real
    // identifier — a bare occurrence anywhere is not a surface.
    if let Some(extension) = span.strip_prefix('.') {
        // A leading-dot token is a file-format extension, declared as a
        // quoted literal anywhere in the workspace.
        let extension = extension.trim_matches(|ch: char| !ch.is_ascii_alphanumeric());
        return !extension.is_empty()
            && crates.values().any(|body| {
                body.contains(&format!("\"{extension}\""))
                    || body.contains(&format!(".{extension}\""))
            });
    }
    let declared = declared_cues(crates);
    sources.contains(&format!("fn {normalized}("))
        || sources.contains(&format!("{normalized}("))
        || sources.contains(&format!("\"{normalized}\" =>"))
        || sources.contains(&format!("=> \"{normalized}\""))
        || sources.contains(&format!("\"{normalized}\":"))
        || sources.contains(&format!("\"{normalized}\")"))
        || declared.contains(&normalized)
        // A type, module, trait, or constant the guide names by its own
        // spelling (PascalCase stays PascalCase in source).
        || sources.contains(&format!("struct {head}"))
        || sources.contains(&format!("enum {head}"))
        || sources.contains(&format!("trait {head}"))
        || sources.contains(&format!("const {head}"))
        || sources.contains(&format!("type {head}"))
}

/// The guide's module capability claims: sentences that name a crate,
/// scoped to the binary its paragraph marker declares (or the crate it
/// names), with every backticked surface resolved. Existence only.
/// The guide's module capability claims over pinned guide and crate texts.
pub fn capability_claims_sources(
    dir: &Path,
    guides: &[(PathBuf, String)],
    rust: &[(PathBuf, String)],
) -> Vec<CapabilityClaim> {
    capability_claims_sources_in(dir, guides, rust, None)
}

/// The same claims over pinned source texts with snapshot file existence.
pub fn capability_claims_sources_in(
    dir: &Path,
    guides: &[(PathBuf, String)],
    rust: &[(PathBuf, String)],
    files: Option<&BTreeSet<PathBuf>>,
) -> Vec<CapabilityClaim> {
    let crates = crates_from_texts(rust);
    let mut out = Vec::new();
    for (guide, raw) in guides {
        let mut marker: Option<String> = None;
        let mut paragraph = String::new();
        let mut flush = |marker: &Option<String>, paragraph: &mut String| {
            if paragraph.trim().is_empty() {
                paragraph.clear();
                return;
            }
            for sentence in rheo_reason::spec::spec_sentences(paragraph) {
                let lower = sentence.to_ascii_lowercase();
                let named = crates.keys().find(|name| {
                    lower.contains(&format!("`{name}`")) || lower.contains(&format!("{name} "))
                });
                // The paragraph marker is the guide's own scoping key
                // (the pack), so it outranks a crate merely named later
                // in the sentence ("the service routes ... to `rheo-read`").
                let scoped = marker.as_deref().and_then(binary_for_marker);
                let Some(crate_name) = scoped.map(str::to_string).or_else(|| named.cloned()) else {
                    continue;
                };
                if !crates.contains_key(&crate_name) {
                    continue;
                }
                let surfaces: Vec<(String, bool)> = backticked(&sentence)
                    .into_iter()
                    // A surface is a flag, a command line, or a single
                    // identifier token — never a phrase nor an env
                    // assignment (`RHEO_PROFILE=1`).
                    .filter(|span| {
                        let bare = span.trim();
                        bare.starts_with("--")
                            || bare.starts_with("rheo")
                            || (!bare.contains(char::is_whitespace) && !bare.contains('='))
                    })
                    .filter(|span| !span.contains("://") && !span.starts_with("#["))
                    // The crate's own name is identity, not a surface;
                    // milestone/version ids and paths are not surfaces.
                    // A crate name is a cross-reference, not a surface;
                    // keywords and attribute fragments are not surfaces.
                    .filter(|span| {
                        let bare = span.trim_matches('`').trim();
                        bare != crate_name
                            && !crates.contains_key(bare)
                            && !matches!(
                                bare,
                                "pub" | "fn" | "let" | "use" | "const" | "export" | "import"
                            )
                            && !bare.ends_with('_')
                    })
                    .filter(|span| !span.contains('/'))
                    .filter(|span| {
                        let bare = span.trim_matches('`').trim();
                        let milestone = bare.len() <= 3
                            && bare
                                .chars()
                                .next()
                                .is_some_and(|ch| ch.is_ascii_uppercase())
                            && bare.chars().any(|ch| ch.is_ascii_digit());
                        let version = bare.starts_with('v')
                            && bare.chars().nth(1).is_some_and(|ch| ch.is_ascii_digit());
                        !milestone && !version
                    })
                    .map(|span| {
                        // Per-surface owner: the nearest crate named
                        // before the span ("`world-plugin` owns
                        // `civil_from_days`"), else the claim's crate.
                        // Nearest crate named before the span — by
                        // position, never by iteration order.
                        let span_at = sentence.find(&span).unwrap_or(usize::MAX);
                        let owner = crates
                            .keys()
                            .filter_map(|name| {
                                let at = sentence
                                    .find(&format!("`{name}`"))
                                    .or_else(|| sentence.find(&format!("{name} ")))?;
                                (at < span_at).then_some((at, name))
                            })
                            .max_by_key(|(at, _)| *at)
                            .map(|(_, name)| name.clone())
                            .unwrap_or_else(|| crate_name.clone());
                        let found = surface_found_in(&span, &owner, &crates, dir, files);
                        (span, found)
                    })
                    .collect();
                if surfaces.is_empty() {
                    continue;
                }
                out.push(CapabilityClaim {
                    guide: guide.display().to_string(),
                    sentence: sentence.trim().chars().take(160).collect(),
                    crate_name,
                    surfaces,
                });
            }
            paragraph.clear();
        };
        let mut in_fence = false;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("```") {
                in_fence = !in_fence;
                continue;
            }
            if in_fence || trimmed.starts_with('|') {
                continue;
            }
            if trimmed.starts_with('#') {
                flush(&marker, &mut paragraph);
                marker = None;
                continue;
            }
            if trimmed.is_empty() {
                flush(&marker, &mut paragraph);
                continue;
            }
            if let Some((found, remainder)) = marker_of(line) {
                flush(&marker, &mut paragraph);
                marker = Some(found);
                if !remainder.is_empty() {
                    paragraph.push_str(&remainder);
                    paragraph.push(' ');
                }
                continue;
            }
            paragraph.push_str(line);
            paragraph.push(' ');
        }
        flush(&marker, &mut paragraph);
    }
    out
}

/// The guide's module capability claims: sentences that name a crate,
/// scoped to the binary its paragraph marker declares (or the crate it
/// names), with every backticked surface resolved. Existence only.
pub fn capability_claims(dir: &Path) -> Vec<CapabilityClaim> {
    let guides = loaded_guides(dir);
    let rust = rust_source_texts(dir);
    capability_claims_sources(dir, &guides, &rust)
}

/// The declared cue vocabulary of the workspace: every quoted token in a
/// `const *_CUES: &[&str] = &[ … ]` table. Modality and hedge words are
/// data the engine declares, so a modality surface resolves only against
/// a declaration — never against an arbitrary occurrence.
fn declared_cues(crates: &BTreeMap<String, String>) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    for body in crates.values() {
        let mut in_table = false;
        for line in body.lines() {
            if !in_table
                && line.contains("const ")
                && line.contains("CUES")
                && line.contains("&[&str]")
            {
                in_table = true;
            }
            if in_table {
                for piece in line.split('"').skip(1).step_by(2) {
                    let token = piece.trim();
                    if !token.is_empty() && token.len() <= 20 {
                        out.insert(token.to_string());
                    }
                }
                if line.contains("];") {
                    in_table = false;
                }
            }
        }
    }
    out
}

/// The crate sources of a workspace, keyed by crate directory name.
fn workspace_crates(dir: &Path) -> BTreeMap<String, String> {
    crates_from_texts(&rust_source_texts(dir))
}

impl CapabilityClaim {
    /// The mutant battery for this claim: every named surface tampered
    /// must refuse, and a flag that two crates implement must refuse
    /// (ambiguity). Returns `(kills, total)`.
    pub fn mutants_dead(&self, dir: &Path) -> (usize, usize) {
        let crates = workspace_crates(dir);
        let (mut kills, mut total) = (0usize, 0usize);
        for (span, _) in &self.surfaces {
            total += 1;
            let tampered = match span.strip_prefix("--") {
                Some(rest) => format!("--zzz-{rest}"),
                None => format!("zzz_{span}"),
            };
            if !surface_found(&tampered, &self.crate_name, &crates, dir) {
                kills += 1;
            }
        }
        // Ambiguity mutant: only a *cross-crate* flag (absent from the
        // attributed crate) may refuse for having two implementers; a
        // flag the attributed crate implements is resolved, not guessed.
        if let Some((span, _)) = self
            .surfaces
            .iter()
            .find(|(span, _)| span.starts_with("--"))
        {
            let flag = span.split_whitespace().next().unwrap_or(span);
            let attributed_has = crates
                .get(&self.crate_name)
                .map(|body| body.contains(flag))
                .unwrap_or(false);
            let owners = crates.values().filter(|body| body.contains(flag)).count();
            if !attributed_has && owners >= 2 {
                total += 1;
                if !surface_found(flag, &self.crate_name, &crates, dir) {
                    kills += 1;
                }
            }
        }
        (kills, total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prose_only_drops_fences_tables_and_headings() {
        let text = "# Title\nkeep this.\n```\ncode\n```\n| a | b |\nkeep that.\n";
        let prose = prose_only(text);
        assert!(prose.contains("keep this."), "{prose}");
        assert!(prose.contains("keep that."), "{prose}");
        assert!(!prose.contains("code"), "{prose}");
        assert!(!prose.contains("| a |"), "{prose}");
        assert!(!prose.contains("Title"), "{prose}");
    }

    #[test]
    fn a_documented_flag_resolves_only_on_its_literal() {
        let dir = std::env::temp_dir().join(format!("rheo-surface-{}", std::process::id()));
        let src = dir.join("crates/demo/src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            dir.join("README.md"),
            "Run `demo --real` or `demo --absent`.\n",
        )
        .unwrap();
        std::fs::write(src.join("main.rs"), "fn main() { let _ = \"--real\"; }\n").unwrap();
        let surface = surface(&dir);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(surface.flags_documented, 2, "{surface:?}");
        assert_eq!(surface.flags_implemented, 1, "{surface:?}");
        assert_eq!(
            surface.flags_missing,
            vec!["--absent".to_string()],
            "{surface:?}"
        );
        assert!(surface.missing_bps() > 0);
    }

    #[test]
    fn a_short_bold_marker_scopes_and_a_long_lead_does_not() {
        let dir = std::env::temp_dir().join(format!("rheo-scope-{}", std::process::id()));
        let src = dir.join("crates/rheo-serve/src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            dir.join("README.md"),
            "**Service.** Runs `rheo-serve --real` and `rheo-serve --absent`.\n\n\
             **A long bold lead sentence that is plainly prose, not a marker.**\n\
             Mentions `rheo-serve --absent` again.\n",
        )
        .unwrap();
        std::fs::write(src.join("main.rs"), "fn main() { let _ = \"--real\"; }\n").unwrap();
        let scoped = scoped_surface(&dir);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(scoped.count("ok"), 1, "{scoped:?}");
        assert_eq!(scoped.count("missing"), 2, "{scoped:?}");
        assert!(
            scoped.rows.iter().all(|row| row.binary == "rheo-serve"),
            "{scoped:?}"
        );
    }

    #[test]
    fn a_uri_is_never_a_binary_and_an_unscoped_flag_is_skipped() {
        let dir = std::env::temp_dir().join(format!("rheo-scope-uri-{}", std::process::id()));
        let src = dir.join("crates/rheo-library/src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            dir.join("README.md"),
            "Resources are `rheo-library:///` URIs (enabled by default, `--no-library` disables).\n",
        )
        .unwrap();
        std::fs::write(src.join("lib.rs"), "pub fn library() {}\n").unwrap();
        let scoped = scoped_surface(&dir);
        std::fs::remove_dir_all(&dir).ok();
        assert!(
            scoped.rows.is_empty(),
            "a URI must not attribute a flag: {scoped:?}"
        );
    }

    #[test]
    fn a_modality_word_resolves_only_when_declared_or_used_in_code() {
        let dir = std::env::temp_dir().join(format!("rheo-modal-{}", std::process::id()));
        let src = dir.join("crates/rheo-demo/src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            src.join("lib.rs"),
            "const MODAL_CUES: &[&str] = &[\"must\", \"should\"];\n\n\
             pub fn classify(text: &str) -> bool {\n    \
             // seldom is only prose here\n    \
             text.contains(\"may\") || text.contains(\"seldomly\")\n}\n",
        )
        .unwrap();
        let crates = workspace_crates(&dir);
        let resolved = |word: &str| surface_found(word, "rheo-demo", &crates, &dir);
        let must = resolved("must");
        let should = resolved("should");
        let may = resolved("may");
        let prose_only = resolved("seldom");
        std::fs::remove_dir_all(&dir).ok();
        assert!(must, "a declared cue resolves");
        assert!(should, "a declared cue resolves");
        assert!(may, "a code-use literal resolves");
        assert!(!prose_only, "a word that appears only in prose must refuse");
    }

    #[test]
    fn a_capability_claim_supports_only_when_every_surface_resolves() {
        let dir = std::env::temp_dir().join(format!("rheo-claims-{}", std::process::id()));
        let src = dir.join("crates/rheo-read/src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            dir.join("README.md"),
            "**Reader.** `rheo-read --region` finds a region title.\n\n\
             **Reader.** `rheo-read --absent` does nothing.\n",
        )
        .unwrap();
        std::fs::write(
            src.join("lib.rs"),
            "pub fn region() { let _ = \"--region\"; }\n",
        )
        .unwrap();
        let claims = capability_claims(&dir);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(claims.len(), 2, "{claims:?}");
        assert!(claims[0].supported(), "{claims:?}");
        assert_eq!(claims[0].crate_name, "rheo-read", "{claims:?}");
        assert!(!claims[1].supported(), "{claims:?}");
    }

    #[test]
    fn prose_after_rheo_is_not_a_verb() {
        let dir = std::env::temp_dir().join(format!("rheo-surface-v-{}", std::process::id()));
        let src = dir.join("crates/demo/src");
        std::fs::create_dir_all(&src).expect("temp crate");
        std::fs::write(
            dir.join("README.md"),
            "Rheo answers well.\nRun `rheo verify` for this.\n",
        )
        .unwrap();
        std::fs::write(src.join("main.rs"), "fn main() { let _ = \"verify\"; }\n").unwrap();
        let surface = surface(&dir);
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(surface.verbs_documented, 1, "{surface:?}");
        assert_eq!(surface.verbs_implemented, 1, "{surface:?}");
        assert!(surface.verbs_missing.is_empty(), "{surface:?}");
    }
}
