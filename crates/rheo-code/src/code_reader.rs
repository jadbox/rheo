//! One entry for a source file: its language and its body explainer.
//!
//! The laws are shared; a language is a syntax adapter. Adding a language
//! means one arm here and one adapter module, not another route.

use rheo_reason::adapter::matching_brace;
use std::path::{Path, PathBuf};

/// The source languages the body explainer reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    TypeScript,
    Python,
    Wgsl,
}

impl Language {
    /// The adapter's own name, for a refusal that must say what it read.
    pub fn name(self) -> &'static str {
        match self {
            Language::Rust => "Rust",
            Language::TypeScript => "TypeScript",
            Language::Python => "Python",
            Language::Wgsl => "WGSL",
        }
    }
}

/// A file's language from its extension. An unknown extension is Rust: the
/// first adapter, and the one the CLI's contract paths already assume.
pub fn language_of(path: &Path) -> Language {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("ts" | "tsx" | "js" | "mjs" | "cjs") => Language::TypeScript,
        Some("py") => Language::Python,
        Some("wgsl") => Language::Wgsl,
        _ => Language::Rust,
    }
}

/// A verb an adapter answers. Capability is declared once, in [`adapter_for`],
/// so a refusal names what the adapter has instead of guessing from an
/// extension list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Read,
    Check,
    Optimize,
    Rebuild,
    Synthesize,
}

impl Verb {
    /// The lowercase name a refusal quotes (`no `check` pass`).
    pub fn name(self) -> &'static str {
        match self {
            Verb::Read => "read",
            Verb::Check => "check",
            Verb::Optimize => "optimize",
            Verb::Rebuild => "rebuild",
            Verb::Synthesize => "synthesize",
        }
    }

    fn third_person(self) -> &'static str {
        match self {
            Verb::Read => "reads",
            Verb::Check => "checks",
            Verb::Optimize => "optimizes",
            Verb::Rebuild => "rebuilds",
            Verb::Synthesize => "synthesizes",
        }
    }
}

/// One source adapter: the reader language it projects to, the verbs it
/// answers, and whether its declarations carry a contract adapter.
/// `language` is `None` for source the engine recognises but does not read;
/// `verbs` is then empty and the adapter still has a name to report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adapter {
    pub name: &'static str,
    pub language: Option<Language>,
    pub verbs: &'static [Verb],
    pub declarations: bool,
    /// Whether `heal --diff` can gate this language's behavior: changed
    /// functions are identified from the adapter range and reverted for the
    /// red-before. A language without syntax extraction here stays unchecked.
    pub diff_gate: bool,
}

impl Adapter {
    pub fn has(self, verb: Verb) -> bool {
        self.verbs.contains(&verb)
    }

    /// `<Name> <verbs it has>`: the true half of a capability refusal.
    /// `Python reads`, `Go has no adapter yet`.
    pub fn capabilities(self) -> String {
        let mut names = self.verbs.iter().map(|verb| verb.third_person());
        let Some(first) = names.next() else {
            return format!("{} has no adapter yet", self.name);
        };
        let tail: Vec<&str> = names.collect();
        if tail.is_empty() {
            format!("{} {first}", self.name)
        } else {
            format!("{} {first}, {}", self.name, tail.join(", "))
        }
    }
}

const NONE: &[Verb] = &[];
const ALL: &[Verb] = &[
    Verb::Read,
    Verb::Check,
    Verb::Optimize,
    Verb::Rebuild,
    Verb::Synthesize,
];

/// The one table: extension -> adapter. An extension absent here is not source
/// (config, data, docs, images). A recognised source with no reader still names
/// itself, so a walk reports what it cannot read instead of omitting it.
const ADAPTERS: &[(&[&str], Adapter)] = &[
    (
        &["rs"],
        Adapter {
            name: "Rust",
            language: Some(Language::Rust),
            verbs: ALL,
            declarations: true,
            diff_gate: true,
        },
    ),
    (
        &["ts", "tsx", "js", "mjs", "cjs"],
        Adapter {
            name: "TypeScript",
            language: Some(Language::TypeScript),
            verbs: ALL,
            declarations: true,
            diff_gate: false,
        },
    ),
    (
        &["py"],
        Adapter {
            name: "Python",
            language: Some(Language::Python),
            // The Python emitter consumes the shared body IR; `check`,
            // `write`, and `optimize` are the passes it joins.
            verbs: &[Verb::Read, Verb::Check, Verb::Synthesize, Verb::Optimize],
            declarations: true,
            diff_gate: true,
        },
    ),
    (
        &["wgsl"],
        Adapter {
            name: "WGSL",
            language: Some(Language::Wgsl),
            // The shared sentence reader reads the Rust-shaped body; the
            // adapter owns the spelling. `optimize` is a static safe-cut pass:
            // unreachable functions and duplicate pure lets. `check` and the
            // semantic rewrites do not exist for a shader yet.
            verbs: &[Verb::Read, Verb::Optimize],
            declarations: false,
            diff_gate: false,
        },
    ),
    unread(&["go"], "Go"),
    unread(&["c"], "C"),
    unread(&["cc", "cpp", "hpp"], "C++"),
    unread(&["h"], "C"),
    unread(&["java"], "Java"),
    unread(&["rb"], "Ruby"),
    unread(&["php"], "PHP"),
    unread(&["cs"], "C#"),
    unread(&["swift"], "Swift"),
    unread(&["kt"], "Kotlin"),
    unread(&["scala"], "Scala"),
];

/// A recognised source with no reader: it names its language and answers
/// nothing, so every verb refuses with a true clause.
const fn unread(
    extensions: &'static [&'static str],
    name: &'static str,
) -> (&'static [&'static str], Adapter) {
    (
        extensions,
        Adapter {
            name,
            language: None,
            verbs: NONE,
            declarations: false,
            diff_gate: false,
        },
    )
}

/// The adapter for this path, or `None` when the path is not source. This is
/// the verb table: a capability question is answered here, never by a second
/// extension list.
pub fn adapter_for(path: &Path) -> Option<Adapter> {
    let extension = path.extension().and_then(|ext| ext.to_str())?;
    ADAPTERS
        .iter()
        .find(|(extensions, _)| extensions.contains(&extension))
        .map(|(_, adapter)| *adapter)
}

/// Whether the engine has a code adapter for this path. The CLI walks with
/// this predicate, so a new language is one arm here, not another list. It
/// agrees with `adapter_for(path).language.is_some()`.
/// Returns `true` when `adapter_for(path)` is present and its `language` is present.
pub fn is_code_path(path: &Path) -> bool {
    adapter_for(path).is_some_and(|adapter| adapter.language.is_some())
}

/// Whether the engine reads this path as prose.
/// Returns `true` when `path.extension().and_then(|ext| ext.to_str())` is `Some("md" | "markdown" | "txt")`.
pub fn is_prose_path(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("md" | "markdown" | "txt")
    )
}

pub use rheo_reason::adapter::{SKIP_DIRS, skipped_dir};

/// One function and whether the explainer accepts it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionAudit {
    pub name: String,
    /// The 1-based line where the function definition starts.
    pub line: usize,
    /// The body's clause sentence on success, the named refusal otherwise.
    /// This is the logical form `map` replays; it is not the audit's line.
    pub sentence: Result<String, String>,
    /// The audit's line on success: the declaration's contract and the
    /// sentence's mechanism, not the clause echo. The same named refusal
    /// otherwise, so the count line and the verdict cannot disagree.
    pub outcome: Result<String, String>,
}

/// The audit report for one code file: a count line and one line per
/// function. The CLI and the service print this same text, so a file cannot
/// read differently on the two surfaces.
pub fn audit_report(path: &Path) -> Result<String, String> {
    let Some(adapter) = adapter_for(path) else {
        return Err(format!("{} has no code adapter", path.display()));
    };
    let no_read = || {
        format!(
            "{}: no `read` pass for {}; {}",
            path.display(),
            adapter.name,
            adapter.capabilities()
        )
    };
    let Some(language) = adapter.language.filter(|_| adapter.has(Verb::Read)) else {
        return Err(no_read());
    };
    let source =
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let report = audit(language, &source);
    let explained = report
        .iter()
        .filter(|function| function.outcome.is_ok())
        .count();
    let mut out = format!(
        "{}: {} functions, {explained} explained, {} refused\n",
        path.display(),
        report.len(),
        report.len() - explained
    );
    for function in &report {
        match &function.outcome {
            Ok(line) => out.push_str(&format!(
                "  {:<24} line {:<6} explained: {line}\n",
                function.name, function.line
            )),
            Err(reason) => out.push_str(&format!(
                "  {:<24} line {:<6} refused: {reason}\n",
                function.name, function.line
            )),
        }
    }
    if language == Language::Wgsl {
        out.push_str(&wgsl_review(&source));
        out.push_str(&wgsl_binding_review(path, &source));
    }
    Ok(out)
}

/// The WGSL compile-time review block, or an empty string when the shader is
/// small and clean. Thresholds are review heuristics, not measured limits.
pub fn wgsl_review(source: &str) -> String {
    // Review thresholds, not measured limits: the point is to surface the
    // outlier, not to call every shader risky.
    const REVIEW_LINES: usize = 100;
    const REVIEW_DEPTH: usize = 7;
    const REVIEW_STRUCTS: usize = 8;
    let review = rheo_wgsl::review(source);
    let notable = !review.unused.is_empty()
        || review
            .largest
            .first()
            .is_some_and(|(_, lines)| *lines >= REVIEW_LINES)
        || review
            .deepest
            .first()
            .is_some_and(|(_, depth)| *depth >= REVIEW_DEPTH)
        || review.struct_copies >= REVIEW_STRUCTS;
    if !notable {
        return String::new();
    }
    let top = |pairs: &[(String, usize)]| {
        pairs
            .iter()
            .map(|(name, value)| format!("{name} {value}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut out = format!(
        "review (compile-time factors): {} functions, {} unused, max {} lines, max depth {}\n",
        review.functions,
        review.unused.len(),
        review.largest.first().map(|(_, lines)| *lines).unwrap_or(0),
        review.deepest.first().map(|(_, depth)| *depth).unwrap_or(0),
    );
    if !review.unused.is_empty() {
        out.push_str(&format!(
        "  unused (unreachable from an entry point): {}\n",
        review.unused.join(", ")
    ));
    }
    if !review.largest.is_empty() {
        out.push_str(&format!("  largest: {}\n", top(&review.largest)));
    }
    if !review.deepest.is_empty() {
        out.push_str(&format!("  deepest: {}\n", top(&review.deepest)));
    }
    out.push_str(&format!(
        "  dynamic index reads {} \u{b7} array<> {} \u{b7} textureSample {}\n",
        review.dynamic_indexes, review.array_types, review.texture_samples
    ));
    if review.struct_copies > 0 {
        let name = review
            .largest_struct
            .as_ref()
            .map(|(name, _)| name.as_str())
            .unwrap_or("none");
        let fields = review
            .largest_struct
            .as_ref()
            .map(|(_, fields)| *fields)
            .unwrap_or(0);
        out.push_str(&format!(
            "  structs by value {} \u{b7} largest {name} {fields} fields\n",
            review.struct_copies
        ));
    }
    out.push_str("  a review list, not a measured 10x; benchmark the pipeline\n");
    out
}

#[derive(Debug)]
struct WgslBinding {
    group: Option<u32>,
    binding: Option<u32>,
    name: String,
    element: String,
    len: usize,
    host: Option<String>,
}

fn attribute(prefix: &str, key: &str) -> Option<u32> {
    let at = prefix.find(key)?;
    let rest = prefix[at + key.len()..].trim_start();
    let rest = rest.strip_prefix('(')?;
    let end = rest.find(')')?;
    rest[..end].trim().parse().ok()
}

/// The `MAX_*` name in the comment block above a binding. A shader that names
/// its host cap states the relation; one that does not is left unknown.
fn host_name(comment: &str) -> Option<String> {
    let at = comment.find("MAX_")?;
    let rest = &comment[at..];
    let end = rest
        .find(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

fn preceding_comment(source: &str, var: usize) -> String {
    let mut lines: Vec<&str> = source[..var].lines().collect();
    // The last line is the declaration's own prefix (`@group … ` before `var`).
    lines.pop();
    let mut at = lines.len();
    // Attribute-only lines belong to this declaration. A previous declaration
    // also starts with `@` but carries `var`; stop there, or its comment is
    // stolen.
    while at > 0 {
        let line = lines[at - 1].trim_start();
        if line.starts_with('@') && !line.contains("var") {
            at -= 1;
        } else {
            break;
        }
    }
    let mut comment = String::new();
    while at > 0 && lines[at - 1].trim_start().starts_with("//") {
        comment.push_str(lines[at - 1]);
        comment.push('\n');
        at -= 1;
    }
    comment
}

fn wgsl_bindings(source: &str) -> Vec<WgslBinding> {
    let bytes = source.as_bytes();
    let mut out = Vec::new();
    let mut at = 0usize;
    while let Some(found) = source[at..].find("var<") {
        let var = at + found;
        let Some(close) = source[var..].find('>').map(|offset| var + offset) else {
            break;
        };
        let mut cursor = close + 1;
        while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            cursor += 1;
        }
        let name_start = cursor;
        while bytes
            .get(cursor)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        {
            cursor += 1;
        }
        let name = source[name_start..cursor].to_string();
        while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            cursor += 1;
        }
        if bytes.get(cursor) != Some(&b':') {
            at = close + 1;
            continue;
        }
        cursor += 1;
        while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
            cursor += 1;
        }
        let Some(array) = source[cursor..].strip_prefix("array<") else {
            at = close + 1;
            continue;
        };
        let element_start = cursor + "array<".len();
        let mut depth = 0usize;
        let mut comma = None;
        for (offset, byte) in array.bytes().enumerate() {
            match byte {
                b'<' => depth += 1,
                b'>' => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                b',' if depth == 0 => {
                    comma = Some(element_start + offset);
                    break;
                }
                _ => {}
            }
        }
        let Some(comma) = comma else {
            at = close + 1;
            continue;
        };
        let element = source[element_start..comma].trim().to_string();
        let mut end = comma + 1;
        while end < bytes.len() && bytes[end] != b'>' {
            end += 1;
        }
        let len = source[comma + 1..end].trim().replace('_', "");
        let Ok(len) = len.parse::<usize>() else {
            at = close + 1;
            continue;
        };
        let prefix_start = source[..var]
            .rfind([';', '}'])
            .map(|offset| offset + 1)
            .unwrap_or(0);
        let prefix = &source[prefix_start..var];
        out.push(WgslBinding {
            group: attribute(prefix, "@group"),
            binding: attribute(prefix, "@binding"),
            name,
            element,
            len,
            host: host_name(&preceding_comment(source, var)),
        });
        at = end + 1;
    }
    out
}

/// Resolve `MAX_*` in the shader's sibling Rust sources. The comment states the
/// relation; the constant is the authority.
fn host_constant(dir: &Path, name: &str) -> Option<(String, usize, usize)> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"))
        .collect();
    files.sort();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for (line, source) in text.lines().enumerate() {
            let source = source.trim_start();
            let source = source.strip_prefix("pub ").unwrap_or(source);
            let Some(rest) = source.strip_prefix("const ") else {
                continue;
            };
            let Some(rest) = rest.strip_prefix(name) else {
                continue;
            };
            if rest
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            {
                continue;
            }
            let Some(eq) = rest.find('=') else {
                continue;
            };
            let value = rest[eq + 1..]
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .replace('_', "");
            let Ok(value) = value.parse::<usize>() else {
                continue;
            };
            return Some((
                path.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("?")
                    .to_string(),
                line + 1,
                value,
            ));
        }
    }
    None
}

/// The shader's global array bindings against the host caps they name.
pub fn wgsl_binding_review(path: &Path, source: &str) -> String {
    let bindings = wgsl_bindings(source);
    if bindings.is_empty() {
        return String::new();
    }
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut out = String::from("bindings:\n");
    for binding in bindings {
        let mut label = binding.name.clone();
        if let (Some(group), Some(slot)) = (binding.group, binding.binding) {
            label = format!("{} [group {group}, binding {slot}]", binding.name);
        }
        let host = binding
            .host
            .as_deref()
            .and_then(|name| host_constant(dir, name).map(|found| (name, found)));
        match host {
            Some((name, (file, line, value))) if value == binding.len => {
                out.push_str(&format!(
                    "  {label}: array<{}, {}>; host {name} = {value} ({file}:{line}); match\n",
                    binding.element, binding.len
                ));
            }
            Some((name, (file, line, value))) => {
                out.push_str(&format!(
                    "  {label}: array<{}, {}>; host {name} = {value} ({file}:{line}); MISMATCH (shader {})\n",
                    binding.element, binding.len, binding.len
                ));
            }
            None => match binding.host.as_deref() {
                Some(name) => out.push_str(&format!(
                    "  {label}: array<{}, {}>; host {name}; unresolved (no const in {})\n",
                    binding.element,
                    binding.len,
                    dir.display()
                )),
                None => out.push_str(&format!(
                    "  {label}: array<{}, {}>; host unknown\n",
                    binding.element, binding.len
                )),
            },
        }
    }
    out
}

/// Every function in `source`, with the explainer's verdict and its reason.
pub fn audit(language: Language, source: &str) -> Vec<FunctionAudit> {
    function_names(language, source)
        .into_iter()
        // A declaration with no body (a trait method, a `declare function`) is
        // not a function to explain. It is skipped, not reported as a refusal:
        // the same file must not count differently from `check`.
        .filter(|name| defined(language, source, name))
        .map(|name| {
            let line = function_line(language, source, &name).unwrap_or(0);
            let sentence = explain(language, source, &name);
            let outcome = match &sentence {
                Ok(text) => Ok(contract_line(language, source, &name, text)),
                Err(reason) => Err(reason.clone()),
            };
            FunctionAudit {
                name,
                line,
                sentence,
                outcome,
            }
        })
        .collect()
}

/// The names an adapter prints for this source. One enumeration serves the
/// audit, `check`, and the name hint, so the tool cannot print a name it
/// cannot then resolve.
pub fn function_names(language: Language, source: &str) -> Vec<String> {
    match language {
        // The same enumeration `check` uses: library functions, not test
        // modules or macro templates, so the two verbs count one file alike.
        Language::Rust => rheo_reason::adapter::library_function_names(source),
        Language::TypeScript => rheo_ts::function_names(source),
        Language::Python => rheo_py::function_names(source),
        Language::Wgsl => rheo_wgsl::function_names(source),
    }
}

/// Whether a function is an entry point: the test harness or a consumer calls
/// it, not a name in this source, so it is never a dead candidate. The *law* is
/// one line here; each adapter owns its own spelling of it.
pub fn entry_point(language: Language, source: &str, name: &str) -> bool {
    // `main` is the process entry point in every supported language.
    if name == "main" {
        return true;
    }
    match language {
        Language::Rust => rheo_rust::code_prose::entry_point(source, name),
        Language::TypeScript => rheo_ts::entry_point(source, name),
        Language::Python => rheo_py::entry_point(source, name),
        Language::Wgsl => rheo_wgsl::entry_point(source, name),
    }
}

/// The qualified forms a bare member name could mean (`put` ->/// The qualified forms a bare member name could mean (`put` ->
/// `PriceCache.put`). The audit prints the qualified name, so a refusal that
/// names it is the difference between a dead end and the string to type.
/// Silent when the bare name is itself a function, or nothing ends in it.
/// A body compiled only under `#[cfg(...)]`: its deadness is target-specific.
pub fn cfg_gated(language: Language, source: &str, name: &str) -> bool {
    match language {
        Language::Rust => rheo_rust::code_prose::cfg_gated(source, name),
        Language::TypeScript | Language::Python | Language::Wgsl => false,
    }
}

pub fn name_hint(language: Language, source: &str, wanted: &str) -> Option<String> {
    let names = function_names(language, source);
    if names.iter().any(|name| name == wanted) {
        return None;
    }
    // A repeated callable is printed line-qualified (`test("x")@12`); a bare
    // duplicate says which lines it could mean.
    let qualified = format!("{wanted}@");
    let mut matches: Vec<&str> = names
        .iter()
        .filter(|name| name.starts_with(&qualified))
        .map(String::as_str)
        .collect();
    if !wanted.contains('.') && !wanted.contains("::") {
        let suffix_dot = format!(".{wanted}");
        let suffix_colon = format!("::{wanted}");
        matches.extend(
            names
                .iter()
                .filter(|name| name.ends_with(&suffix_dot) || name.ends_with(&suffix_colon))
                .map(String::as_str),
        );
    }
    matches.sort_unstable();
    matches.dedup();
    match matches.as_slice() {
        [] => None,
        [only] => Some(format!("did you mean `{only}`?")),
        many => Some(format!(
            "did you mean one of {}?",
            many.iter()
                .map(|name| format!("`{name}`"))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// One refusal for an unknown function name: the context the caller knows
/// (a file, or `this source`) and, when the adapter can see it, the qualified
/// form the audit printed. Every verb that takes a name calls this, so `check`,
/// `optimize`, `edit`, `write`, and `explain` cannot phrase one miss two ways.
pub fn not_a_function(language: Language, source: &str, name: &str, context: &str) -> String {
    let base = format!("`{name}` is not a function in {context}");
    match name_hint(language, source, name) {
        Some(hint) => format!("{base}; {hint}"),
        None => base,
    }
}

/// Whether the file has a definition with a body under this name.
fn defined(language: Language, source: &str, name: &str) -> bool {
    match language {
        Language::Rust => rheo_reason::adapter::function_slice(source, name).is_some(),
        Language::TypeScript => rheo_ts::function_range(source, name).is_some(),
        Language::Python => true,
        Language::Wgsl => rheo_wgsl::function_slice(source, name).is_some(),
    }
}

/// The 1-based line where `name` starts.
pub fn function_line(language: Language, source: &str, name: &str) -> Option<usize> {
    let start = match language {
        Language::Rust => {
            let slice = rheo_reason::adapter::function_slice(source, name)?;
            source.find(slice)?
        }
        Language::TypeScript => rheo_ts::function_range(source, name)?.0,
        Language::Python => rheo_py::function_range(source, name)?.0,
        Language::Wgsl => rheo_wgsl::function_range(source, name)?.0,
    };
    Some(source[..start].bytes().filter(|byte| *byte == b'\n').count() + 1)
}

/// The 1-based inclusive line span of `name`'s body slice.
pub fn function_line_range(
    language: Language,
    source: &str,
    name: &str,
) -> Option<(usize, usize)> {
    let (start, end) = match language {
        Language::Rust => {
            let slice = rheo_reason::adapter::function_slice(source, name)?;
            let start = source.find(slice)?;
            (start, start + slice.len())
        }
        Language::TypeScript => rheo_ts::function_range(source, name)?,
        Language::Python => rheo_py::function_range(source, name)?,
        Language::Wgsl => {
            let slice = rheo_wgsl::function_slice(source, name)?;
            let start = source.find(slice)?;
            (start, start + slice.len())
        }
    };
    if start >= source.len() || end <= start {
        return None;
    }
    let line_at = |offset: usize| {
        source[..offset.min(source.len())]
            .bytes()
            .filter(|byte| *byte == b'\n')
            .count()
            + 1
    };
    Some((line_at(start), line_at(end.saturating_sub(1))))
}

/// The documented contract text, when the adapter has a doc reader.
pub fn documented_contract(language: Language, source: &str, name: &str) -> Option<String> {
    match language {
        Language::Rust => rheo_reason::code_source::documented_contract(source, name),
        Language::TypeScript => rheo_ts::documented_contract(source, name),
        Language::Python => rheo_py::documented_contract(source, name),
        Language::Wgsl => None,
    }
}

/// The documented contract of `name` judged against its body. Each adapter
/// supplies its own syntax; the shared `contract::Verdict` is the one law.
pub fn documented_contract_verdict(
    language: Language,
    source: &str,
    name: &str,
    path: &Path,
) -> Option<rheo_reason::contract::Verdict> {
    let doc_span = format!("{} (doc)", path.display());
    let source_span = format!("{}:{name}", path.display());
    match language {
        Language::Rust => {
            let bare = name.rsplit('.').next().unwrap_or(name);
            let doc = rheo_reason::code_source::documented_contract(source, bare)?;
            Some(rheo_reason::contract::check_in_file(
                &doc,
                source,
                bare,
                &path.display().to_string(),
            ))
        }
        Language::TypeScript => {
            let doc = rheo_ts::documented_contract(source, name)?;
            let body = rheo_ts::function_body(source, name).ok()?;
            let (owned, nested) = rheo_ts::body_throws(source, name)?;
            let mut facts = rheo_reason::contract_ts::body_facts(&body);
            facts.throw_sites = owned;
            facts.nested_throws = nested;
            Some(rheo_reason::contract_ts::check_facts(
                &doc, facts, &doc_span, &source_span,
            ))
        }
        Language::Python => {
            let doc = rheo_py::documented_contract(source, name)?;
            let bare = rheo_py::bare_name(name);
            Some(rheo_reason::contract_py::check(
                &doc, source, bare, &doc_span,
            ))
        }
        Language::Wgsl => None,
    }
}

/// The source slice of one function, through the adapter's own range. One
/// accessor serves diff change detection and red-before for every language.
pub fn function_source<'a>(language: Language, source: &'a str, name: &str) -> Option<&'a str> {
    match language {
        Language::Rust => rheo_reason::adapter::function_slice(source, name),
        Language::TypeScript => {
            let (start, end) = rheo_ts::function_range(source, name)?;
            source.get(start..end)
        }
        Language::Python => {
            let (start, end) = rheo_py::function_range(source, name)?;
            source.get(start..end)
        }
        Language::Wgsl => rheo_wgsl::function_slice(source, name),
    }
}

/// The test function names whose body changed between two revisions. A Rust
/// diff uses them to narrow the derived suite to the changed tests; names
/// are bare function names, the cargo test filter spelling.
pub fn changed_tests(language: Language, before: &str, after: &str) -> Vec<String> {
    if language != Language::Rust {
        return Vec::new();
    }
    let before_slices = rheo_reason::code_source::test_function_slices(before);
    let mut changed = Vec::new();
    for (name, start, end) in rheo_reason::code_source::test_function_slices(after) {
        let after_slice = &after[start..end];
        let before_slice = before_slices
            .iter()
            .find(|(known, _, _)| known == &name)
            .map(|(_, before_start, before_end)| &before[*before_start..*before_end]);
        if Some(after_slice) != before_slice {
            let bare = name.rsplit('.').next().unwrap_or(&name).to_string();
            if !changed.contains(&bare) {
                changed.push(bare);
            }
        }
    }
    changed
}

/// The production names whose function source changed between two revisions.
pub fn changed_functions(language: Language, before: &str, after: &str) -> Vec<String> {
    let mut changed = Vec::new();
    for name in function_names(language, after) {
        let Some(after_source) = function_source(language, after, &name) else {
            continue;
        };
        if Some(after_source) != function_source(language, before, &name) {
            changed.push(name);
        }
    }
    changed
}

/// The production source of a file: Rust removes inline `#[cfg(test)]`
/// modules; another language's tests live in their own test path.
pub fn production_source(language: Language, source: &str) -> String {
    match language {
        Language::Rust => rheo_reason::code_source::without_tests(source),
        Language::TypeScript | Language::Python | Language::Wgsl => source.to_string(),
    }
}

/// Whether a path is a test file by the adapter's own naming convention.
pub fn is_test_path(path: &Path) -> bool {
    let Some(adapter) = adapter_for(path) else {
        return false;
    };
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
    let tests_dir = path
        .components()
        .any(|part| part.as_os_str() == "tests" || part.as_os_str() == "test");
    match adapter.language {
        Some(Language::Rust) => tests_dir,
        Some(Language::TypeScript) => {
            name.contains(".test.") || name.contains(".spec.") || tests_dir
        }
        Some(Language::Python) => {
            (name.starts_with("test_") && name.ends_with(".py")) || name.ends_with("_test.py")
        }
        Some(Language::Wgsl) => false,
        None => false,
    }
}

/// Explain the function `name` in `source` with the language's adapter. A
/// name the adapter cannot see refuses through the one miss message, so a
/// bare member name is never answered with a dead end.
pub fn explain(language: Language, source: &str, name: &str) -> Result<String, String> {
    if !defined(language, source, name) {
        return Err(not_a_function(language, source, name, "the file"));
    }
    match language {
        Language::Rust => rheo_reason::adapter::function_slice(source, name)
            .ok_or_else(|| not_a_function(language, source, name, "the file"))
            .and_then(rheo_rust::code_prose::explain_function),
        Language::TypeScript => rheo_ts::explain_function(source, name),
        Language::Python => rheo_py::explain_function(source, name),
        // WGSL is Rust-shaped for the statements the sentence reader owns:
        // `let`, `if`, `for`, `return`. The slice is the adapter's spelling;
        // the mechanism is the engine's.
        Language::Wgsl => rheo_wgsl::function_slice(source, name)
            .ok_or_else(|| not_a_function(language, source, name, "the file"))
            .and_then(rheo_rust::code_prose::explain_function),
    }
}

/// The body's own refusal fact: a loop that calls an effect and has no handler
/// around it. Earlier iterations are not undone by this body, so a failure is
/// a partial effect. The statement is read from the source, not guessed from a
/// method name; a handler inside the loop or enclosing it is silent.
/// Returns the value when `!(enclosing_try(&body, start))`, or `None` otherwise.
pub fn body_contract(language: Language, source: &str, name: &str) -> Option<String> {
    let body = function_body(language, source, name)?;
    let (start, block) = loop_block(&body)?;
    if enclosing_try(&body, start) {
        return None;
    }
    let call = uncaught_call(language, &block)?;
    Some(format!(
        "a failure at `{call}` is not caught here; the earlier iterations are not undone by this body"
    ))
}

/// The declaration's own contract: how many arguments a caller supplies and the
/// kind of value the function returns. The sentence states the mechanism; this
/// states what a caller may rely on without reading it. A return type outside
/// the shared kind table is a named refusal, never a guess.
pub fn declaration_contract(
    language: Language,
    source: &str,
    name: &str,
) -> Result<String, String> {
    use rheo_reason::signature::declared;
    let found = match language {
        Language::Rust => {
            let slice = rheo_reason::adapter::function_slice(source, name)
                .ok_or_else(|| format!("no source declaration for `{name}`"))?;
            let open = slice
                .find('{')
                .ok_or_else(|| format!("`{name}` has no body"))?;
            declared(name, &slice[..open], true, true).map_err(|reason| reason.label())?
        }
        Language::TypeScript => {
            if rheo_ts::is_callable(source, name) {
                return Err(format!("`{name}` is a callable, not a declaration"));
            }
            let (start, end) = rheo_ts::function_range(source, name)
                .ok_or_else(|| format!("no source declaration for `{name}`"))?;
            let header = rheo_ts::function_header(&source[start..end])
                .ok_or_else(|| format!("`{name}` has no declaration"))?;
            // TypeScript infers an unannotated return: that is not `()`.
            declared(name, &header, false, false).map_err(|reason| reason.label())?
        }
        Language::Python => {
            let header = rheo_py::function_header(source, name)
                .ok_or_else(|| format!("no source declaration for `{name}`"))?;
            declared(name, &header, true, false).map_err(|reason| reason.label())?
        }
        Language::Wgsl => {
            let slice = rheo_wgsl::function_slice(source, name)
                .ok_or_else(|| format!("no source declaration for `{name}`"))?;
            let open = slice
                .find('{')
                .ok_or_else(|| format!("`{name}` has no body"))?;
            declared(name, &slice[..open], true, true).map_err(|reason| reason.label())?
        }
    };
    let arguments = match found.arity {
        0 => "no arguments".to_string(),
        1 => "1 argument".to_string(),
        count => format!("{count} arguments"),
    };
    // A constructor has no return annotation by the language's own rule: it
    // returns the instance of its class. The qualified name carries the class,
    // so the contract is attested, not inferred from the body.
    if language == Language::TypeScript {
        if let Some(class) = name.strip_suffix(".constructor") {
            return Ok(format!("takes {arguments}; returns a new `{class}`"));
        }
        if name == "constructor" {
            return Ok(format!("takes {arguments}; returns a new instance"));
        }
    }
    // The declaration's own type is the contract; the kind table is the review's
    // comparison, not a label that hides `Task[]` behind a refusal.
    let value = if found.ret_text.is_empty() {
        if matches!(language, Language::Rust | Language::Wgsl) {
            // Rust's absent annotation is `()`; WGSL's is nothing.
            "returns nothing".to_string()
        } else {
            // An unannotated Python or TypeScript return is the language's own
            // unknown, not a refusal: the declaration truly says nothing (TS
            // infers it, the source does not state it). The mechanism prose is
            // still stated; only the return clause is unknown.
            "no declared return".to_string()
        }
    } else if found.ret_text.trim() == "()" {
        "returns nothing".to_string()
    } else {
        format!(
            "returns `{}`",
            found
                .ret_text
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        )
    };
    Ok(format!("takes {arguments}; {value}"))
}

/// The audit's one line for an explained function: what a caller may rely on.
/// The declaration states the arity and the return; the sentence's projection
/// states the mechanism. A declaration or sentence outside the declared tables
/// is named; the line never falls back to the clause echo or to a guess.
pub fn contract_line(language: Language, source: &str, name: &str, sentence: &str) -> String {
    let declaration = declaration_contract(language, source, name)
        .unwrap_or_else(|reason| format!("signature refused: {reason}"));
    let mechanism = rheo_reason::spec::project_prose("contract", sentence)
        .and_then(|spec| mechanism_summary(&spec))
        .unwrap_or_else(|reason| format!("none ({reason})"));
    format!("{declaration}; mechanism: {mechanism}")
}

/// The bare function calls the body composes, in order and once each. A
/// receiver or path call (`x.insert(…)`, `Type::new(…)`) is the receiver's
/// operation, not the body's; only an identifier call (`forwarder(...)`) names
/// an operation the body composes. A macro (`matches!(…)`) is not a call here.
fn composed_calls(spec: &rheo_reason::spec::Spec) -> Vec<String> {
    const NOT_A_CALL: &[&str] = &[
        "if", "match", "for", "while", "loop", "return", "let", "unsafe", "Some", "Ok", "Err",
        "String", "Vec", "BTreeMap", "BTreeSet",
    ];
    let mut names: Vec<String> = Vec::new();
    for effect in &spec.effects {
        for text in [
            &effect.object,
            &effect.relation,
            &effect.form,
            &effect.subject,
        ] {
            // A string literal is data: `"#[cfg(test)]"` is not a call to
            // `cfg`. The backtick fence is prose, not a template, so the
            // template-free mask keeps the expression inside it code.
            let mask = rheo_reason::code_source::code_mask_without_templates(text);
            let bytes = text.as_bytes();
            let mut at = 0usize;
            while at < text.len() {
                let ch = text[at..].chars().next().unwrap_or(' ');
                if !(ch.is_ascii_alphabetic() || ch == '_') {
                    at += ch.len_utf8();
                    continue;
                }
                let start = at;
                let mut end = at;
                while end < text.len() {
                    let c = text[end..].chars().next().unwrap_or(' ');
                    if c.is_ascii_alphanumeric() || c == '_' {
                        end += c.len_utf8();
                    } else {
                        break;
                    }
                }
                at = end;
                let name = &text[start..end];
                if !mask[start] {
                    continue;
                }
                if matches!(text[..start].chars().next_back(), Some('.') | Some(':')) {
                    continue;
                }
                let mut open = end;
                while open < bytes.len() && bytes[open].is_ascii_whitespace() {
                    open += 1;
                }
                if open < bytes.len()
                    && bytes[open] == b'('
                    && !NOT_A_CALL.contains(&name)
                    && !names.iter().any(|known| known == name)
                {
                    names.push(name.to_string());
                }
            }
        }
    }
    names
}

/// The sentence's own contract in one line: the principal declared mechanism
/// and nothing else. The vocabulary is the engine's effect table, not a second
/// language; a sentence with no principal mechanism refuses by name.
///
/// One law for both surfaces: the CLI's `explain` line prints this summary, so
/// `rheo-cli` must call this function rather than keep a copy of the table.
fn state_verb(relation: &str) -> &'static str {
    match relation {
        "append" => "appends to",
        "append_text" => "writes to",
        "set" => "sets",
        "add" => "accumulates",
        "subtract" => "subtracts from",
        "multiply" => "multiplies",
        "divide" => "divides",
        _ => "updates",
    }
}

/// The effect signature of a state run: the guards, the loops, and the fields
/// it sets, in a stable order. A single effect is not a run.
fn state_run(spec: &rheo_reason::spec::Spec) -> Option<String> {
    let mut guards: Vec<String> = Vec::new();
    let mut loops: Vec<String> = Vec::new();
    let mut sets: Vec<String> = Vec::new();
    let mut binds = 0usize;
    for effect in &spec.effects {
        match effect.kind {
            "guard" | "when" => {
                let guard = short(&effect.subject, 44);
                if !guard.is_empty() && !guards.contains(&guard) {
                    guards.push(guard);
                }
            }
            "loop" => {
                let loop_ = short(&effect.relation, 36);
                if !loop_.is_empty() && !loops.contains(&loop_) {
                    loops.push(loop_);
                }
            }
            "state" => {
                let set = short(&effect.subject, 36);
                if !set.is_empty() && !sets.contains(&set) {
                    sets.push(set);
                }
            }
            "bind" => binds += 1,
            _ => {}
        }
    }
    let mut parts = Vec::new();
    if binds > 0 {
        parts.push(format!("binds {binds} values"));
    }
    if !guards.is_empty() {
        parts.push(format!("guards {}", list(&guards, 4)));
    }
    if !loops.is_empty() {
        parts.push(format!("loops over {}", list(&loops, 3)));
    }
    if !sets.is_empty() {
        parts.push(format!("sets {}", list(&sets, 4)));
    }
    if parts.len() < 2 {
        return None;
    }
    Some(parts.join("; "))
}

fn list(items: &[String], cap: usize) -> String {
    let mut out = items
        .iter()
        .take(cap)
        .map(|item| format!("`{item}`"))
        .collect::<Vec<_>>()
        .join(", ");
    if items.len() > cap {
        out.push_str(", …");
    }
    out
}

fn short(text: &str, width: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > width {
        format!(
            "{}…",
            text.chars().take(width.saturating_sub(1)).collect::<String>()
        )
    } else {
        text
    }
}

pub fn mechanism_summary(spec: &rheo_reason::spec::Spec) -> Result<String, String> {
    let find = |kinds: &[&str]| {
        spec.effects
            .iter()
            .find(|effect| kinds.contains(&effect.kind))
    };
    if let Some(effect) = find(&["fold", "reduce", "loop_sum", "loop_product"]) {
        // A fold states the accumulator, the iter, and the op; a reduce clause
        // places the collection in the subject and the op in the relation.
        let (op, collection) = match effect.kind {
            "fold" => (effect.object.as_str(), effect.relation.as_str()),
            "reduce" => (effect.relation.as_str(), effect.subject.as_str()),
            "loop_sum" => ("sum", effect.relation.as_str()),
            _ => ("product", effect.relation.as_str()),
        };
        return Ok(format!("{op} of `{collection}`"));
    }
    if let Some(argmin) = find(&["argmin_index", "argmin_element"]) {
        return Ok(if argmin.kind == "argmin_index" {
            format!(
                "the index of `{}` in `{}` with the smallest `{}`",
                argmin.form, argmin.subject, argmin.relation
            )
        } else {
            format!(
                "the `{}` in `{}` with the smallest `{}`",
                argmin.form, argmin.subject, argmin.relation
            )
        });
    }
    if let Some(first) = find(&["first", "first_index"]) {
        let verb = if first.kind == "first" {
            "the first"
        } else {
            "the index of the first"
        };
        return Ok(format!(
            "{verb} `{}` in `{}` when `{}`",
            first.form, first.subject, first.relation
        ));
    }
    if let Some(dispatch) = find(&["match_value", "case"]) {
        return Ok(format!("cases on `{}`", dispatch.relation));
    }
    if let Some(quantifier) = find(&["any", "all"]) {
        let verb = if quantifier.kind == "any" {
            "any"
        } else {
            "all"
        };
        return Ok(format!(
            "whether {verb} `{}` in `{}` satisfies `{}`",
            quantifier.subject, quantifier.relation, quantifier.object
        ));
    }
    if let Some(group) = find(&["group_by"]) {
        return Ok(format!(
            "groups each `{}` in `{}` by `{}`",
            group.relation, group.subject, group.object
        ));
    }
    if let Some(dedup) = find(&["dedup"]) {
        return Ok(format!(
            "keeps the first occurrence of each `{}` in `{}`",
            dedup.relation, dedup.subject
        ));
    }
    if let Some(map) = find(&["map", "map_ref"]) {
        return Ok(format!(
            "maps each `{}` in `{}` to `{}`",
            map.relation, map.subject, map.object
        ));
    }
    if let Some(filter) = find(&["filter"]) {
        let condition = match filter.relation.as_str() {
            "lt" => format!("is below `{}`", filter.object),
            "gt" => format!("is above `{}`", filter.object),
            "eq" => format!("equals `{}`", filter.object),
            _ => filter.object.clone(),
        };
        return Ok(format!("keeps `{}` when `{condition}`", filter.subject));
    }
    if let Some(default) = find(&["fallback_default"]) {
        return Ok(format!("the first present value, or `{}`", default.object));
    }
    // A multi-step body has no single declared mechanism; its law is the
    // operations it composes. A loop binding (`sets reduced over names`) names
    // where a value goes, not what the function does. The specialized branches
    // above already own a fold, a map, an argmin, and a value chain; this one
    // catches the rest before a `state`/`loop` paraphrase can win.
    let composed = composed_calls(spec);
    if composed.len() >= 2 {
        let list = composed
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>()
            .join(", ");
        return Ok(format!("composes {list}"));
    }
    // A single accumulation inside one loop is that accumulation, not a state
    // run: `counts[v] += 1` over `vs` accumulates, it does not merely set a
    // field. A guard or a second field makes it a run.
    let states = spec
        .effects
        .iter()
        .filter(|effect| effect.kind == "state")
        .count();
    if states == 1
        && find(&["guard", "when"]).is_none()
        && let (Some(state), Some(loop_)) = (find(&["state"]), find(&["loop"]))
    {
        return Ok(format!(
            "{} `{}` over `{}`",
            state_verb(&state.relation),
            state.subject,
            loop_.relation
        ));
    }
    // A run of guards, loops, and state writes is a state run, not its first
    // assignment. The full sentence is the trace; this is its effect signature.
    if let Some(run) = state_run(spec) {
        return Ok(run);
    }
    if let Some(state) = find(&["state"]) {
        let verb = state_verb(&state.relation);
        return Ok(match find(&["loop"]) {
            Some(loop_) => format!("{verb} `{}` over `{}`", state.subject, loop_.relation),
            None => format!("{verb} `{}`", state.subject),
        });
    }
    if let Some(loop_) = find(&["loop"]) {
        return Ok(format!("a loop over `{}`", loop_.relation));
    }
    // A restated statement has an operator of its own. Scan every `stmt` and
    // name the first one that classifies; a bare `return`/`break` carries no
    // operator, so it must not shadow a later call. If nothing classifies, the
    // fallback below is "a statement".
    let statements: Vec<&rheo_reason::spec::Effect> = spec
        .effects
        .iter()
        .filter(|effect| effect.kind == "stmt")
        .collect();
    for stmt in &statements {
        let quoted = stmt.object.trim().trim_matches('`').trim();
        // A quoted control statement is a loop the reader declined to
        // decompose; naming it is more useful than "a statement".
        if ["for ", "while ", "loop ", "do "]
            .iter()
            .any(|cue| quoted.starts_with(cue))
        {
            return Ok("a quoted loop".to_string());
        }
        if let Some(summary) = statement_summary(quoted) {
            return Ok(summary);
        }
    }
    // A quoted expression is still a value: name a boolean expression as
    // one, and an opaque expression as quoted, never "a value".
    if let Some(quote) = find(&["quote"]) {
        // One lexical table for a value, whatever surface carried it. An
        // opaque expression stays a quote rather than a bare value.
        return Ok(match value_summary(&quote.object) {
            "a value" => "a quoted expression",
            summary => summary,
        }
        .to_string());
    }
    if find(&["compute"]).is_some() {
        return Ok("an arithmetic value".to_string());
    }
    // The projector declares an empty body as `unit`; the audit may not call a
    // declared mechanism undeclared.
    if find(&["unit"]).is_some() {
        return Ok("does nothing".to_string());
    }
    if find(&["when", "guard", "retif"]).is_some() {
        return Ok("a guard".to_string());
    }
    if find(&["arm"]).is_some() {
        return Ok("a guard chain".to_string());
    }
    if find(&[
        "if_value",
        "if_default",
        "if_value_block",
        "if_default_block",
    ])
    .is_some()
    {
        return Ok("a value chain".to_string());
    }
    if find(&["case", "dispatch", "match_value", "match_default"]).is_some() {
        return Ok("a dispatch".to_string());
    }
    if let Some(recover) = find(&["recover"]) {
        return Ok(format!(
            "the attempt falls back to `{}` on `{}`",
            recover.object, recover.relation
        ));
    }
    if let Some(quote) = find(&["quote"]) {
        return Ok(value_summary(&quote.object).to_string());
    }
    if let Some(ret) = find(&["return"]) {
        // The two return laws orient the value differently.
        let value = if ret.relation == "then" {
            &ret.object
        } else {
            &ret.relation
        };
        return Ok(value_summary(value).to_string());
    }
    if find(&["bind"]).is_some() {
        return Ok("a binding".to_string());
    }
    if !statements.is_empty() {
        return Ok("a statement".to_string());
    }
    Err("the mechanism is not in the declared table".to_string())
}

/// A restated statement's own operator, read from its span: a call names its
/// callee and receiver, an assignment names its place. This is the same
/// lexical classification as `value_summary`, one level up; the clause grammar
/// declined to decompose the statement, so the summary must not hide what the
/// span says.
fn statement_summary(text: &str) -> Option<String> {
    let text = text
        .trim()
        .trim_matches('`')
        .trim()
        .trim_end_matches(';')
        .trim();
    let text = text.strip_prefix("await ").map(str::trim).unwrap_or(text);
    // A control block is a guard, not a call: its head may contain a call in
    // its condition, but the statement's own operator is the control keyword.
    for (cue, summary) in [
        ("if (", "a guard"),
        ("if(", "a guard"),
        ("if ", "a guard"),
        ("switch ", "a dispatch"),
        ("try {", "a guarded attempt"),
        ("try ", "a guarded attempt"),
        ("throw ", "raises a value"),
    ] {
        if text.starts_with(cue) {
            return Some(summary.to_string());
        }
    }
    // A call: `recv.name(args)` or `name(args)`. The first `(` opens the
    // arguments; the head before it must be a dotted identifier path, so a
    // statement that merely contains a call (a block, an expression) is not
    // read as one.
    if let Some(at) = text.find('(') {
        let head = text[..at].trim();
        let is_path = |path: &str| {
            !path.is_empty()
                && path.split('.').all(|part| {
                    !part.is_empty()
                        && part
                            .chars()
                            .all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '$')
                })
        };
        if is_path(head) {
            let (receiver, name) = match head.rsplit_once('.') {
                Some((receiver, name)) => (receiver.trim(), name.trim()),
                None => ("", head),
            };
            return Some(if receiver.is_empty() {
                format!("calls `{name}`")
            } else {
                format!("calls `{name}` on `{receiver}`")
            });
        }
    }
    // An assignment or an update: the place is one operand.
    for op in [" += ", " -= ", " *= ", " /= ", " = "] {
        if let Some((place, _)) = text.split_once(op) {
            let place = place.trim();
            if !place.is_empty() && !place.contains(char::is_whitespace) {
                return Some(format!("assigns to `{place}`"));
            }
        }
    }
    None
}

/// A quoted value's form: a literal, a comparison, or a call. A lexical
/// classification of the sentence's own span, not a parse of the expression.
fn value_summary(text: &str) -> &'static str {
    let text = text.trim().trim_matches('`').trim();
    if text.is_empty() {
        return "a value";
    }
    let first = text.chars().next().unwrap_or(' ');
    if first.is_ascii_digit() || first == '"' || first == '\'' || matches!(text, "true" | "false") {
        return "a literal";
    }
    // A closure argument (`find(|i| i.sku == sku)`) carries a comparison
    // inside a call; the call is the value's form.
    if !text.contains('|')
        && [
            " == ", " != ", " === ", " !== ", " < ", " > ", " <= ", " >= ", " && ", " || ",
        ]
        .iter()
        .any(|op| text.contains(op))
    {
        return "a comparison";
    }
    if text.contains('(') {
        return "a call";
    }
    "a value"
}

/// The declaration's signature and source line for `name`, through the one
/// declaration parser. Rust reads the `fn` header; TypeScript reads the
/// function's own header, where an absent annotation is inferred rather than
/// unit.
pub fn declaration_signature(
    language: Language,
    source: &str,
    name: &str,
) -> Result<(rheo_reason::signature::Signature, usize), String> {
    use rheo_reason::signature::{SignatureRefusal, from_declared, from_header, from_source};
    match language {
        Language::Rust => from_source(source, name).map_err(|reason| reason.label()),
        Language::TypeScript => {
            if rheo_ts::is_callable(source, name) {
                return Err(SignatureRefusal::NoSource(name.to_string()).label());
            }
            let (start, end) = rheo_ts::function_range(source, name)
                .ok_or_else(|| SignatureRefusal::NoSource(name.to_string()).label())?;
            let header = rheo_ts::function_header(&source[start..end])
                .ok_or_else(|| SignatureRefusal::NoSource(name.to_string()).label())?;
            let line = source[..start].matches('\n').count() + 1;
            from_declared(name, &header, false)
                .map(|signature| (signature, line))
                .map_err(|reason| reason.label())
        }
        Language::Python => {
            let (start, _) = rheo_py::function_range(source, name)
                .ok_or_else(|| SignatureRefusal::NoSource(name.to_string()).label())?;
            let header = rheo_py::function_header(source, name)
                .ok_or_else(|| SignatureRefusal::NoSource(name.to_string()).label())?;
            let line = source[..start].matches('\n').count() + 1;
            from_header(name, &header, true, false)
                .map(|signature| (signature, line))
                .map_err(|reason| reason.label())
        }
        Language::Wgsl => Err("WGSL has no declaration contract yet".to_string()),
    }
}

/// Compare a document claim against a declaration in any adapter. The
/// language supplies the signature; the shared kind table decides the verdict.
/// A return type outside the table is a named refusal, never a guess.
pub fn compare_declared_claim(
    language: Language,
    claim: &rheo_reason::signature::PartialSignature,
    source: &str,
    doc_span: &str,
) -> rheo_reason::signature::Verdict {
    match declaration_signature(language, source, &claim.name) {
        Ok((signature, line)) => {
            rheo_reason::signature::compare_known(claim, &signature, line, doc_span)
        }
        Err(reason) => rheo_reason::signature::Verdict::Refusal(reason),
    }
}

/// The body between a function's braces. A declaration without a block has no
/// body. The Rust slice begins at `fn`, so its first brace is the body; a
/// TypeScript declaration may carry an object return type or destructured
/// parameters, so its own header decides where the body opens.
pub fn function_body(language: Language, source: &str, name: &str) -> Option<String> {
    let (slice, open) = match language {
        Language::Rust => {
            let slice = rheo_reason::adapter::function_slice(source, name)?;
            let open = slice.find('{')?;
            (slice, open)
        }
        Language::TypeScript => {
            let (start, end) = rheo_ts::function_range(source, name)?;
            let slice = source.get(start..end)?;
            let declaration = rheo_ts::function_declaration(slice)?;
            let after = slice.find(declaration)? + declaration.len();
            (slice, after + slice[after..].find('{')?)
        }
        Language::Python => return rheo_py::function_body(source, name).ok(),
        Language::Wgsl => {
            let slice = rheo_wgsl::function_slice(source, name)?;
            let open = slice.find('{')?;
            (slice, open)
        }
    };
    let close = matching_brace(slice, open)?;
    (open < close).then(|| slice[open + 1..close].to_string())
}

/// The first `for`/`while` block and its byte offset in the body.
fn loop_block(body: &str) -> Option<(usize, String)> {
    let mut offset = 0usize;
    for line in body.split_inclusive('\n') {
        let text = line.trim_start();
        if text.starts_with("for ") || text.starts_with("while ") {
            let open = offset + body[offset..].find('{')?;
            let close = matching_brace(body, open)?;
            return Some((offset, body[open + 1..close].to_string()));
        }
        offset += line.len();
    }
    None
}

/// Whether a `try` block encloses the loop (its handler already owns the
/// failure). A `try` before or after the loop is a different statement.
fn enclosing_try(body: &str, loop_start: usize) -> bool {
    let mut from = 0usize;
    while let Some(at) = body[from..].find("try") {
        let at = from + at;
        let after = at + 3;
        if body[..at]
            .chars()
            .last()
            .is_none_or(|ch| !ch.is_alphanumeric() && ch != '_')
            && let Some(open) = body[after..].find('{').map(|offset| after + offset)
            && let Some(close) = matching_brace(body, open)
            && at < loop_start
            && loop_start < close
        {
            return true;
        }
        from = after;
    }
    false
}

/// The first fallible call in the loop with no handler in the block. A Rust
/// failure is attested by propagation (`?` or `try!`), never guessed from a
/// name: `HashMap::insert` returns `()` and cannot fail, and naming it would
/// invent a contract the source does not carry. A TypeScript exception is
/// untyped, so any call is a possible failure point.
fn uncaught_call(language: Language, block: &str) -> Option<String> {
    if ["try", "catch", "except"]
        .iter()
        .any(|cue| block.contains(cue))
    {
        return None;
    }
    if language == Language::Rust {
        return propagated_call(block);
    }
    for line in block.lines() {
        let text = line.trim();
        if text.is_empty()
            || [
                "if ", "for ", "while ", "return ", "let ", "const ", "}", "{",
            ]
            .iter()
            .any(|cue| text.starts_with(cue))
        {
            continue;
        }
        if text.contains('(') {
            return Some(text.trim_end_matches(';').trim().to_string());
        }
    }
    None
}

/// The expression whose failure the source propagates: `?` outside a string,
/// or a `try!(…)`. The call is named as the source writes it, without the
/// binding that receives it.
fn propagated_call(block: &str) -> Option<String> {
    if let Some(at) = block.find("try!(") {
        let start = at + "try!(".len();
        let close = block[start..].find(')')?;
        return Some(block[start..start + close].trim().to_string());
    }
    let mask = rheo_reason::adapter::code_mask(block);
    let at = block
        .char_indices()
        .find(|(at, ch)| *ch == '?' && mask.get(*at).copied().unwrap_or(false))
        .map(|(at, _)| at)?;
    let before = block[..at].trim_end();
    let start = ["= ", ", ", "; ", "{ ", "return "]
        .iter()
        .filter_map(|separator| before.rfind(separator).map(|at| at + separator.len()))
        .max()
        .unwrap_or(0);
    let call = before[start..].trim();
    (!call.is_empty()).then(|| call.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_generated_tree_is_outside_the_project_source() {
        assert!(skipped_dir("generated"));
        assert!(skipped_dir("target"));
        assert!(skipped_dir("tests"));
        assert!(skipped_dir(".git"));
        assert!(!skipped_dir("src"));
        assert!(!skipped_dir("algebra"));
    }

    #[test]
    fn main_and_nested_tests_are_entry_points() {
        assert!(entry_point(Language::Rust, "fn main() {}", "main"));
        let source = "mod tests {\n    #[test]\n    fn checks() {}\n}\n";
        assert!(entry_point(Language::Rust, source, "checks"));
    }

    #[test]
    fn a_ts_constructor_returns_its_class() {
        // A constructor has no return annotation by rule; the instance is the
        // contract, and the qualified name carries the class.
        let source = "export class E {\n  constructor(name: string, code: number) {\n    this.name = name;\n  }\n}\n";
        assert_eq!(
            declaration_contract(Language::TypeScript, source, "E.constructor").as_deref(),
            Ok("takes 2 arguments; returns a new `E`")
        );
    }

    #[test]
    fn a_changed_test_is_named_and_a_changed_helper_is_not() {
        let before = "fn helper() -> i64 { 1 }\n\n#[test]\nfn smoke() {\n    assert_eq!(helper(), 1);\n}\n\n#[test]\nfn other() {\n    assert_eq!(helper(), 1);\n}\n";
        let after = "fn helper() -> i64 { 2 }\n\n#[test]\nfn smoke() {\n    assert_eq!(helper(), 2);\n}\n\n#[test]\nfn other() {\n    assert_eq!(helper(), 1);\n}\n";
        assert_eq!(
            changed_tests(Language::Rust, before, after),
            vec!["smoke".to_string()]
        );
        assert!(changed_tests(Language::Python, before, after).is_empty());
    }

    #[test]
    fn a_python_declaration_states_its_own_contract() {
        let source = "def squares(values):\n    return [value * value for value in values]\n";
        assert_eq!(
            declaration_contract(Language::Python, source, "squares").as_deref(),
            Ok("takes 1 argument; no declared return")
        );
        let source = "def count(self, xs: list[int]) -> int:\n    return len(xs)\n";
        assert_eq!(
            declaration_contract(Language::Python, source, "count").as_deref(),
            Ok("takes 1 argument; returns `int`")
        );
    }

    #[test]
    fn a_declaration_states_its_own_contract() {
        let source = "pub fn with(pairs: &[(&str, u32)]) -> Result<MemoryStock, OrderError> { Ok(MemoryStock::new()) }";
        assert_eq!(
            declaration_contract(Language::Rust, source, "with").as_deref(),
            Ok("takes 1 argument; returns `Result<MemoryStock, OrderError>`")
        );
        let source =
            "impl S {\n    fn is_empty(&self) -> bool {\n        self.lines.is_empty()\n    }\n}";
        assert_eq!(
            declaration_contract(Language::Rust, source, "is_empty").as_deref(),
            Ok("takes no arguments; returns `bool`")
        );
        // A record is outside the kind table: a named refusal, not a guess.
        let source = "impl S {\n    fn lines(&self) -> &[Line] {\n        &self.lines\n    }\n}";
        // A container is quoted, not hidden behind a kind it is not.
        assert_eq!(
            declaration_contract(Language::Rust, source, "lines").as_deref(),
            Ok("takes no arguments; returns `&[Line]`")
        );
        assert_eq!(
            declaration_contract(Language::Python, "def f(x):\n    return x\n", "f").as_deref(),
            Ok("takes 1 argument; no declared return")
        );
    }

    #[test]
    fn a_statement_summary_names_its_operator() {
        assert_eq!(
            statement_summary("sessionStorage.setItem(a, b)").as_deref(),
            Some("calls `setItem` on `sessionStorage`")
        );
        assert_eq!(
            statement_summary("hide();").as_deref(),
            Some("calls `hide`")
        );
        assert_eq!(
            statement_summary("this.nextStepTime.set(room, 1)").as_deref(),
            Some("calls `set` on `this.nextStepTime`")
        );
        assert_eq!(
            statement_summary("x.y = 1").as_deref(),
            Some("assigns to `x.y`")
        );
        assert_eq!(
            statement_summary("if (ready) {").as_deref(),
            Some("a guard")
        );
        // A block that contains a call is not itself a call: it is the
        // guarded attempt. A declaration is not an assignment.
        assert_eq!(
            statement_summary("try {\n  prepare();\n}").as_deref(),
            Some("a guarded attempt")
        );
        assert_eq!(statement_summary("const x = 1"), None);
    }

    #[test]
    fn the_audit_line_states_the_contract_not_the_clause_echo() {
        let source = "pub fn add(a: i64, b: i64) -> i64 {\n    a + b\n}\n";
        let report = audit(Language::Rust, source);
        assert_eq!(
            report[0].outcome.as_deref(),
            Ok("takes 2 arguments; returns `i64`; mechanism: an arithmetic value")
        );
        // The sentence is the logical form `map` replays; it is not the line.
        assert_eq!(report[0].sentence.as_deref(), Ok("`add` returns `a + b`."));
    }

    #[test]
    fn an_undeclared_return_and_an_empty_body_are_named() {
        // TypeScript infers an unannotated return, so the declaration states
        // nothing: the line says so instead of refusing the whole contract.
        let source = "export function f(x) {\n  return x;\n}\n";
        assert_eq!(
            audit(Language::TypeScript, source)[0].outcome.as_deref(),
            Ok("takes 1 argument; no declared return; mechanism: a quoted expression")
        );
        // A projector-declared mechanism is not called undeclared.
        let source = "pub fn empty() {}\n";
        assert_eq!(
            audit(Language::Rust, source)[0].outcome.as_deref(),
            Ok("takes no arguments; returns nothing; mechanism: does nothing")
        );
    }

    #[test]
    fn a_rust_failure_point_is_a_propagated_call_only() {
        // An ordinary call in a loop cannot fail; naming it invents a contract.
        let source = "fn f(xs: &[i64]) { for x in xs { map.insert(*x, 0); } }";
        assert_eq!(body_contract(Language::Rust, source, "f"), None);
        // A `let` whose `?` propagates names the call, not the binding.
        let source = "fn f(raw: &str) -> Result<()> { for part in raw.split(',') { let sku = parse(part)?; map.insert(sku, 0); } Ok(()) }";
        assert_eq!(
            body_contract(Language::Rust, source, "f").as_deref(),
            Some(
                "a failure at `parse(part)` is not caught here; the earlier iterations are not undone by this body"
            )
        );
    }

    #[test]
    fn a_body_less_declaration_is_not_a_refusal() {
        let source = "trait T {\n    fn f(&self) -> i64;\n}\n\npub fn g() -> i64 {\n    1\n}\n";
        let audit = audit(Language::Rust, source);
        let names: Vec<&str> = audit.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec!["g"], "{names:?}");
        assert!(audit[0].outcome.is_ok(), "{:?}", audit[0].outcome);
    }

    #[test]
    fn a_bare_member_name_hints_the_qualified_name_the_audit_prints() {
        let source = "class PriceCache {\n  put(symbol: string) {}\n}\n";
        assert_eq!(
            name_hint(Language::TypeScript, source, "put").as_deref(),
            Some("did you mean `PriceCache.put`?")
        );
        assert_eq!(
            not_a_function(Language::TypeScript, source, "put", "this source"),
            "`put` is not a function in this source; did you mean `PriceCache.put`?"
        );
        // A name already the tool's own, and one nothing ends in, are silent.
        assert_eq!(
            name_hint(Language::TypeScript, source, "PriceCache.put"),
            None
        );
        assert_eq!(name_hint(Language::TypeScript, source, "missing"), None);
    }

    #[test]
    fn the_walk_predicates_name_every_adapter() {
        use std::path::Path;
        for path in ["a.rs", "a.ts", "a.tsx", "a.js", "a.mjs", "a.cjs", "a.py"] {
            assert!(is_code_path(Path::new(path)), "{path} is code");
            assert!(!is_prose_path(Path::new(path)), "{path} is not prose");
        }
        for path in ["a.md", "a.markdown", "a.txt"] {
            assert!(is_prose_path(Path::new(path)), "{path} is prose");
            assert!(!is_code_path(Path::new(path)), "{path} is not code");
        }
        assert!(!is_code_path(Path::new("a.json")));
    }

    #[test]
    fn the_registry_is_the_one_verb_table() {
        use std::path::Path;
        let all = &[
            Verb::Read,
            Verb::Check,
            Verb::Optimize,
            Verb::Rebuild,
            Verb::Synthesize,
        ];
        for path in ["a.rs", "a.ts", "a.tsx", "a.js", "a.mjs", "a.cjs"] {
            let adapter = adapter_for(Path::new(path)).unwrap_or_else(|| panic!("{path}"));
            assert_eq!(adapter.verbs, &all[..], "{path}");
            assert!(adapter.has(Verb::Read), "{path} reads");
            // The walk predicate and the registry cannot drift.
            assert_eq!(is_code_path(Path::new(path)), adapter.language.is_some());
        }
        let python = adapter_for(Path::new("a.py")).expect("Python reads");
        assert_eq!(python.language, Some(Language::Python));
        assert_eq!(
            python.verbs,
            &[Verb::Read, Verb::Check, Verb::Synthesize, Verb::Optimize][..]
        );
        assert_eq!(
            python.capabilities(),
            "Python reads, checks, synthesizes, optimizes"
        );

        for path in ["a.go", "a.c", "a.cc", "a.cpp", "a.h", "a.hpp", "a.java"] {
            let adapter = adapter_for(Path::new(path)).unwrap_or_else(|| panic!("{path}"));
            assert!(adapter.language.is_none(), "{path} has no reader");
            assert!(adapter.verbs.is_empty(), "{path} answers no verb");
            assert!(!is_code_path(Path::new(path)), "{path} is unread");
            assert!(
                adapter.capabilities().ends_with("has no adapter yet"),
                "{path}: {}",
                adapter.capabilities()
            );
        }

        // Config, data, and documents are not source: no adapter at all.
        for path in [
            "a.toml", "a.lock", "a.json", "a.yaml", "a.md", "a.txt", "a.pdf",
        ] {
            assert!(adapter_for(Path::new(path)).is_none(), "{path}");
        }
    }
}

#[cfg(test)]
mod value_chain_tests {
    use super::*;

    #[test]
    fn a_multi_step_body_composes_its_operations() {
        let spec = rheo_reason::spec::project_prose(
            "x",
            "`process` binds `parsed` to `parse(items)`; binds `clean` to `normalize(parsed)`; returns `clean`.",
        )
        .expect("spec");
        assert_eq!(
            mechanism_summary(&spec).as_deref(),
            Ok("composes `parse`, `normalize`")
        );
    }

    #[test]
    fn a_code_body_composes_its_operations() {
        let source = "fn settle(items: &[i32]) -> i32 {\n    let parsed = parse(items);\n    let clean = normalize(parsed);\n    clean\n}";
        let prose = rheo_rust::code_prose::explain_function(source).expect("explain");
        let spec = rheo_reason::spec::project_prose("explain", &prose).expect("spec");
        assert_eq!(
            mechanism_summary(&spec).as_deref(),
            Ok("composes `parse`, `normalize`"),
            "{prose}"
        );
    }

    #[test]
    fn a_call_inside_a_string_is_not_a_composed_operation() {
        let spec = rheo_reason::spec::project_prose(
            "x",
            "`scan` binds `seen` to `read(\"#[cfg(test)]\")`; binds `hit` to `pattern_matches(line)`; returns `hit`.",
        )
        .expect("spec");
        assert_eq!(
            mechanism_summary(&spec).as_deref(),
            Ok("composes `read`, `pattern_matches`")
        );
    }

    #[test]
    fn a_group_by_and_a_dedup_are_named_mechanisms() {
        let group = rheo_reason::spec::project_prose(
            "x",
            "`group_by_mod3` groups each x in `xs` by `x % 3`.",
        )
        .expect("group spec");
        assert_eq!(
            mechanism_summary(&group).as_deref(),
            Ok("groups each `x` in `xs` by `x % 3`")
        );
        let dedup = rheo_reason::spec::project_prose(
            "x",
            "`dedup` keeps the first occurrence of each x in `xs`.",
        )
        .expect("dedup spec");
        assert_eq!(
            mechanism_summary(&dedup).as_deref(),
            Ok("keeps the first occurrence of each `x` in `xs`")
        );
    }

    #[test]
    fn a_value_chain_is_one_mechanism() {
        let spec = rheo_reason::spec::project_prose(
            "x",
            "`f` returns `\"one\"` when `n === 1`; returns `\"two\"` when `n === 2`; otherwise `\"many\"`.",
        )
        .expect("spec");
        assert_eq!(mechanism_summary(&spec).as_deref(), Ok("a value chain"));
    }

    #[test]
    fn a_wgsl_file_is_read_by_the_thin_adapter() {
        let source = "struct Camera { position: vec4<f32>, }\n\nfn distance_to(p: vec3<f32>) -> f32 {\n    return length(p - camera.position.xyz);\n}\n\n@compute @workgroup_size(4, 4, 4)\nfn update(@builtin(global_invocation_id) id: vec3<u32>) {\n    let d = distance_to(vec3<f32>(f32(id.x), 0.0, 0.0));\n    if (d > 1.0) { return; }\n}\n";
        let adapter = adapter_for(std::path::Path::new("room.wgsl")).expect("adapter");
        assert_eq!(adapter.language, Some(Language::Wgsl));
        assert!(adapter.has(Verb::Read));
        assert!(!adapter.has(Verb::Check));
        let report = audit(Language::Wgsl, source);
        assert_eq!(report.len(), 2, "{report:?}");
        assert!(
            report.iter().all(|function| function.outcome.is_ok()),
            "{report:?}"
        );
        assert!(entry_point(Language::Wgsl, source, "update"));
        assert!(!entry_point(Language::Wgsl, source, "distance_to"));
    }
}
