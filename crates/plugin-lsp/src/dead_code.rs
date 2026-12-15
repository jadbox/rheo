//! One dead-code ledger: compiler diagnostics, LSP references, and the
//! name-scan guard over the same Rust files.

use crate::compact::{DeadCodeItem, collect_cargo_dead_code, is_test_location, is_test_path};
use crate::profile;
use crate::search;
use crate::workspace::WorkspaceIndex;
use rheo_code::code_reader::{Language, cfg_gated, entry_point, function_names};
use rheo_reason::code_source::{enclosing_owner_at, function_item};
use rheo_reason::reference::ReferenceVerdict;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeadCut {
    Removable,
    ReportOnly(String),
}

impl DeadCut {
    pub fn removable(&self) -> bool {
        matches!(self, Self::Removable)
    }

    pub fn reason(&self) -> Option<&str> {
        match self {
            Self::Removable => None,
            Self::ReportOnly(reason) => Some(reason),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeadFunctionCandidate {
    pub file: PathBuf,
    pub name: String,
    /// 1-based first line of the whole item (doc block/attrs through brace).
    pub line: u32,
    /// 1-based last line of the item.
    pub end_line: u32,
    pub references: usize,
    pub compiler_dead: bool,
    pub name_scan: usize,
    pub verdict: ReferenceVerdict,
    pub cut: DeadCut,
    pub reasons: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeadFileCandidate {
    pub file: PathBuf,
    pub module_name: String,
    pub module_file: Option<PathBuf>,
    pub module_line: Option<u32>,
    pub functions: Vec<String>,
    pub cut: DeadCut,
    pub reasons: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct DeadCodeLedger {
    pub root: PathBuf,
    pub lsp_used: bool,
    pub mode: String,
    pub functions: Vec<DeadFunctionCandidate>,
    pub files: Vec<DeadFileCandidate>,
    pub total_functions: usize,
    pub unresolved: usize,
    pub guarded: usize,
    pub platform: usize,
    pub notes: Vec<String>,
}

impl DeadCodeLedger {
    pub fn empty(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            lsp_used: false,
            mode: "none".to_string(),
            functions: Vec::new(),
            files: Vec::new(),
            total_functions: 0,
            unresolved: 0,
            guarded: 0,
            platform: 0,
            notes: Vec::new(),
        }
    }

    pub fn to_json(&self) -> crate::json::Value {
        use crate::json::Value;
        let functions = self
            .functions
            .iter()
            .map(|item| {
                Value::object(vec![
                    ("file", Value::string(item.file.display().to_string())),
                    ("name", Value::string(&item.name)),
                    ("line", Value::number(item.line)),
                    ("end_line", Value::number(item.end_line)),
                    ("references", Value::number(item.references as f64)),
                    ("compiler_dead", Value::Bool(item.compiler_dead)),
                    ("name_scan", Value::number(item.name_scan as f64)),
                    ("removable", Value::Bool(item.cut.removable())),
                    (
                        "reason",
                        item.cut.reason().map(Value::string).unwrap_or(Value::Null),
                    ),
                    ("verdict", Value::string(item.verdict.render().trim_end())),
                ])
            })
            .collect();
        let files = self
            .files
            .iter()
            .map(|file| {
                Value::object(vec![
                    ("file", Value::string(file.file.display().to_string())),
                    ("module", Value::string(&file.module_name)),
                    (
                        "module_file",
                        file.module_file
                            .as_ref()
                            .map(|path| Value::string(path.display().to_string()))
                            .unwrap_or(Value::Null),
                    ),
                    (
                        "module_line",
                        file.module_line.map(Value::number).unwrap_or(Value::Null),
                    ),
                    ("removable", Value::Bool(file.cut.removable())),
                    (
                        "reason",
                        file.cut.reason().map(Value::string).unwrap_or(Value::Null),
                    ),
                ])
            })
            .collect();
        Value::object(vec![
            ("root", Value::string(self.root.display().to_string())),
            ("lsp_used", Value::Bool(self.lsp_used)),
            ("mode", Value::string(&self.mode)),
            (
                "total_functions",
                Value::number(self.total_functions as f64),
            ),
            ("unresolved", Value::number(self.unresolved as f64)),
            ("guarded", Value::number(self.guarded as f64)),
            ("platform", Value::number(self.platform as f64)),
            ("functions", Value::array(functions)),
            ("files", Value::array(files)),
        ])
    }

    pub fn removable_functions(&self) -> impl Iterator<Item = &DeadFunctionCandidate> {
        self.functions.iter().filter(|item| item.cut.removable())
    }

    pub fn removable_files(&self) -> impl Iterator<Item = &DeadFileCandidate> {
        self.files.iter().filter(|item| item.cut.removable())
    }

    pub fn summary(&self) -> String {
        let removable_functions = self.removable_functions().count();
        let removable_files = self.removable_files().count();
        format!(
            "dead-code ledger: {} function candidate(s), {} removable; {} file candidate(s), {} removable; {} unresolved, {} guarded, {} platform (lsp={}, {})",
            self.functions.len(),
            removable_functions,
            self.files.len(),
            removable_files,
            self.unresolved,
            self.guarded,
            self.platform,
            self.lsp_used,
            self.mode
        )
    }
}

fn word_count(text: &str, needle: &str) -> usize {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .filter(|word| *word == needle)
        .count()
}

fn item_line(item: &str) -> Option<String> {
    for line in item.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("///") || trimmed.starts_with("#[") {
            continue;
        }
        if let Some(at) = trimmed.find("fn ") {
            let prefix = &trimmed[..at];
            if prefix
                .split_whitespace()
                .any(|word| word == "pub" || word.starts_with("pub("))
            {
                return Some("public API".to_string());
            }
            break;
        }
    }
    None
}

fn item_guard(item: &str, source: &str, offset: usize) -> Option<String> {
    for needle in [
        "extern ",
        "no_mangle",
        "export_name",
        "link_section",
        "#[used]",
        "macro_rules!",
    ] {
        if item.contains(needle) {
            return Some(format!("item carries `{needle}`"));
        }
    }
    if let Some(reason) = item_line(item) {
        return Some(reason);
    }
    if enclosing_owner_at(source, offset).is_some() {
        return Some(
            "method or associated function inside impl/trait; only free functions are cut"
                .to_string(),
        );
    }
    None
}

fn protected_path(root: &Path, abs: &Path) -> Option<&'static str> {
    if is_test_path(root, abs) {
        return Some("test/bench/example path");
    }
    if matches!(
        abs.file_stem().and_then(|name| name.to_str()),
        Some("test" | "tests" | "bench" | "benches")
    ) {
        return Some("test/bench source file");
    }
    let rel = abs.strip_prefix(root).unwrap_or(abs);
    for component in rel.components() {
        let name = component.as_os_str().to_string_lossy();
        if matches!(
            name.as_ref(),
            "vendor" | "third_party" | "node_modules" | ".git" | "target" | "generated" | "gen"
        ) {
            return Some("vendored/generated directory");
        }
    }
    None
}

fn looks_generated(text: &str) -> bool {
    text.lines().take(12).any(|line| {
        let lower = line.trim().to_ascii_lowercase();
        lower.contains("@generated")
            || lower.contains("code generated")
            || lower.contains("automatically generated")
            || lower.contains("do not edit")
    })
}

fn diagnostic_matches(item: &DeadCodeItem, rel: &Path, name: &str) -> bool {
    if item.code != "dead_code" {
        return false;
    }
    let bare = name.rsplit(['.', ':']).next().unwrap_or(name);
    let same_file =
        item.file.as_os_str().is_empty() || rel.ends_with(&item.file) || item.file.ends_with(rel);
    same_file && item.message.contains(&format!("`{bare}`"))
}

fn item_span(text: &str, name: &str) -> Option<(String, usize, u32, u32)> {
    let item = function_item(text, name)?;
    let offset = text.find(item)?;
    let line = text[..offset].matches('\n').count() as u32 + 1;
    let end_line = line + item.matches('\n').count() as u32;
    Some((item.to_string(), offset, line, end_line))
}

fn module_declaration(
    sources: &[(PathBuf, PathBuf, String)],
    module_name: &str,
) -> Vec<(PathBuf, u32, bool)> {
    let mut out = Vec::new();
    for (_abs, rel, text) in sources {
        for (index, line) in text.lines().enumerate() {
            let trimmed = line.trim();
            let public = trimmed.starts_with("pub mod ");
            let rest = trimmed
                .strip_prefix("pub mod ")
                .or_else(|| trimmed.strip_prefix("mod "));
            if let Some(rest) = rest
                && rest.trim_end_matches(';').trim() == module_name
                && rest.trim_end().ends_with(';')
            {
                out.push((rel.clone(), index as u32 + 1, public));
            }
        }
    }
    out
}

fn file_remainder_is_empty(text: &str, items: &[String]) -> bool {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    for item in items {
        if let Some(at) = text.find(item) {
            ranges.push((at, at + item.len()));
        }
    }
    ranges.sort_unstable();
    let mut remainder = String::new();
    let mut cursor = 0usize;
    for (start, end) in ranges {
        if start >= cursor {
            remainder.push_str(&text[cursor..start]);
            cursor = end;
        }
    }
    remainder.push_str(&text[cursor..]);
    remainder
        .lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty()
                && !line.starts_with("//")
                && !line.starts_with("/*")
                && !line.starts_with('*')
        })
        .collect::<String>()
        .is_empty()
}

fn analyze_with_compiler(
    root: &Path,
    use_lsp: bool,
    budget: Option<Duration>,
    compiler: Option<&[DeadCodeItem]>,
    shared_workspace: Option<&mut WorkspaceIndex>,
    preloaded: Option<Vec<(PathBuf, String)>>,
) -> DeadCodeLedger {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let mut notes = Vec::new();
    let owned_compiler;
    let compiler_items: &[DeadCodeItem] = match compiler {
        Some(items) => items,
        None => {
            owned_compiler = if root.join("Cargo.toml").is_file() {
                match collect_cargo_dead_code(&root, budget) {
                    Ok((items, errors)) => {
                        notes.extend(errors);
                        items
                    }
                    Err(error) => {
                        notes.push(error);
                        Vec::new()
                    }
                }
            } else {
                notes.push("no Cargo.toml at root; skipped cargo check".to_string());
                Vec::new()
            };
            &owned_compiler
        }
    };
    let sources: Vec<(PathBuf, PathBuf, String)> = match preloaded {
        Some(preloaded) => preloaded
            .into_iter()
            .map(|(abs, text)| {
                let rel = abs.strip_prefix(&root).unwrap_or(&abs).to_path_buf();
                (abs, rel, text)
            })
            .collect(),
        None => {
            let (files, truncated) =
                search::source_files(&root, "rs").unwrap_or((Vec::new(), false));
            if truncated {
                notes.push("source file list truncated at search limit".to_string());
            }
            files
                .iter()
                .filter_map(|abs| {
                    let text = fs::read_to_string(abs).ok()?;
                    let rel = abs.strip_prefix(&root).unwrap_or(abs).to_path_buf();
                    Some((abs.clone(), rel, text))
                })
                .collect()
        }
    };

    let owns_workspace = use_lsp && shared_workspace.is_none();
    let mut owned_workspace = None;
    if owns_workspace {
        owned_workspace = Some(WorkspaceIndex::open(&root, profile::RUST, budget));
    }
    let mut workspace: Option<&mut WorkspaceIndex> = match shared_workspace {
        Some(index) => Some(index),
        None => owned_workspace.as_mut(),
    };
    if use_lsp
        && owns_workspace
        && let Some(index) = &workspace
        && !index.available()
    {
        notes.push(format!(
            "LSP unavailable: {}",
            index.error().unwrap_or("unknown reason")
        ));
    }
    let lsp_used = use_lsp && workspace.as_ref().is_some_and(|index| index.available());
    if !lsp_used {
        workspace = None;
    }
    let unavailable_reason = if use_lsp {
        notes
            .iter()
            .find_map(|note| note.strip_prefix("LSP unavailable: ").map(str::to_string))
            .unwrap_or_else(|| "LSP disabled".to_string())
    } else {
        "LSP disabled".to_string()
    };
    let mut functions = Vec::new();
    let mut files_out = Vec::new();
    let mut total_functions = 0usize;
    let mut unresolved = 0usize;
    let mut guarded = 0usize;
    let mut platform = 0usize;

    for (abs, rel, text) in &sources {
        let names = function_names(Language::Rust, text);
        total_functions += names.len();
        let path_guard = protected_path(&root, abs);
        let generated = looks_generated(text);
        let mut symbols = if let Some(index) = workspace.as_deref_mut() {
            match index.document_symbols(abs) {
                Ok(symbols) => Some(symbols),
                Err(error) => {
                    unresolved += names.len();
                    notes.push(format!(
                        "document_symbols failed for {}: {error}",
                        rel.display()
                    ));
                    None
                }
            }
        } else {
            None
        };
        let mut file_entry = (Vec::new(), Vec::new());
        let mut item_texts = Vec::new();
        for name in &names {
            let bare = name.rsplit(['.', ':']).next().unwrap_or(name).trim();
            if entry_point(Language::Rust, text, name) {
                file_entry
                    .1
                    .push(format!("`{bare}` is an entry point or public API"));
                continue;
            }
            if cfg_gated(Language::Rust, text, name) {
                platform += 1;
                file_entry
                    .1
                    .push(format!("`{bare}` is cfg-gated/platform-specific"));
                continue;
            }
            let Some((item, item_offset, line, end_line)) = item_span(text, name) else {
                continue;
            };
            let item_guard_reason = item_guard(&item, text, item_offset)
                .or_else(|| path_guard.map(str::to_string))
                .or_else(|| generated.then(|| "generated file marker".to_string()))
                .or_else(|| {
                    is_test_location(&root, abs, line.saturating_sub(1))
                        .then(|| "inside a test module or test location".to_string())
                });
            if let Some(reason) = &item_guard_reason {
                file_entry.1.push(format!("`{bare}` refused: {reason}"));
            }
            item_texts.push(item.clone());
            let name_scan: usize = sources
                .iter()
                .map(|(_, _, source)| word_count(source, bare))
                .sum();
            let compiler_dead = compiler_items
                .iter()
                .any(|diagnostic| diagnostic_matches(diagnostic, rel, name));
            let (mut candidate, verdict) = if let Some(index) = workspace.as_deref_mut() {
                let symbols = symbols.as_mut();
                let symbol = symbols.as_ref().and_then(|symbols| {
                    let (container, bare) = name
                        .rsplit_once(['.', ':'])
                        .map_or((None, name.as_str()), |(head, tail)| (Some(head), tail));
                    symbols.iter().find(|symbol| {
                        symbol.name == bare
                            && symbol.kind == crate::client::FUNCTION
                            && container
                                .map(|head| symbol.container.as_deref() == Some(head))
                                .unwrap_or(true)
                    })
                });
                let Some(symbol) = symbol else {
                    unresolved += 1;
                    file_entry.1.push(format!("`{bare}` unresolved by LSP"));
                    continue;
                };
                match index.references(abs, symbol.line, symbol.character) {
                    Ok(references) if references.is_empty() => {
                        let verdict = ReferenceVerdict::dead(
                            "lsp",
                            format!("{}:{}", rel.display(), line),
                            vec![format!(
                                "0 references from {} (workspace {})",
                                profile::RUST.index_label,
                                root.display()
                            )],
                        );
                        (true, verdict)
                    }
                    Ok(_) => continue,
                    Err(error) => {
                        unresolved += 1;
                        file_entry
                            .1
                            .push(format!("`{bare}` reference query failed: {error}"));
                        continue;
                    }
                }
            } else {
                if name_scan > 1 {
                    continue;
                }
                let name_verdict = ReferenceVerdict::dead(
                    "name scan",
                    format!("{}:{bare}", rel.display()),
                    vec![format!(
                        "{name_scan} name reference(s); a name scan is a candidate, not an LSP proof"
                    )],
                );
                let verdict = ReferenceVerdict::unknown(
                    "lsp",
                    format!(
                        "unavailable: {unavailable_reason}; {}",
                        name_verdict.render().trim_end()
                    ),
                );
                (true, verdict)
            };
            if candidate && lsp_used && name_scan > 1 {
                guarded += 1;
                file_entry
                    .1
                    .push(format!("`{bare}` reached by the name scan (guarded)"));
                candidate = false;
            }
            if !candidate && item_guard_reason.is_none() {
                continue;
            }
            let mut reasons = Vec::new();
            if let Some(reason) = &item_guard_reason {
                reasons.push(reason.clone());
            }
            if !lsp_used {
                reasons.push(format!("LSP unavailable: {unavailable_reason}"));
            }
            if !compiler_dead {
                reasons.push("compiler did not report dead_code".to_string());
            }
            if name_scan > 1 && lsp_used {
                reasons.push(format!("name scan found {name_scan} occurrences"));
            }
            let cut = if reasons.is_empty() {
                DeadCut::Removable
            } else {
                DeadCut::ReportOnly(reasons.join("; "))
            };
            if cut.removable() {
                file_entry.0.push(name.clone());
            }
            functions.push(DeadFunctionCandidate {
                file: rel.clone(),
                name: name.clone(),
                line,
                end_line,
                references: if lsp_used { 0 } else { name_scan },
                compiler_dead,
                name_scan,
                verdict,
                cut,
                reasons,
            });
        }
        // A file is a deletion candidate only when every function in it is a
        // removable candidate and no other code remains.
        let all_names = names.clone();
        if !all_names.is_empty()
            && all_names.iter().all(|name| file_entry.0.contains(name))
            && file_entry.1.is_empty()
            && path_guard.is_none()
            && !generated
            && !matches!(
                abs.file_name().and_then(|name| name.to_str()),
                Some("main.rs" | "lib.rs" | "mod.rs" | "build.rs")
            )
        {
            let module_name = if abs.file_name().and_then(|name| name.to_str()) == Some("mod.rs") {
                abs.parent()
                    .and_then(|parent| parent.file_name())
                    .and_then(|name| name.to_str())
                    .unwrap_or("")
                    .to_string()
            } else {
                abs.file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or("")
                    .to_string()
            };
            let declarations = module_declaration(&sources, &module_name);
            let mut reasons = Vec::new();
            let mut parent_file = None;
            let mut module_line = None;
            if declarations.len() != 1 {
                reasons.push(format!(
                    "module `{module_name}` has {} declaration(s)",
                    declarations.len()
                ));
            } else {
                let (decl_file, line, public) = &declarations[0];
                if *public {
                    reasons.push(format!("module `{module_name}` is public"));
                }
                if *decl_file == *rel {
                    reasons.push("module declaration is in the candidate file".to_string());
                }
                let refs: usize = sources
                    .iter()
                    .filter(|(_, path, _)| path != rel)
                    .map(|(_, _, source)| word_count(source, &module_name))
                    .sum();
                if refs != 1 {
                    reasons.push(format!(
                        "module name occurs {refs} time(s) outside the file"
                    ));
                }
                let build_refs = fs::read_to_string(root.join("build.rs"))
                    .ok()
                    .map(|build| word_count(&build, &module_name))
                    .unwrap_or(0);
                if build_refs > 0 {
                    reasons.push("build.rs mentions the module".to_string());
                }
                let file_name = rel.file_name().and_then(|name| name.to_str()).unwrap_or("");
                let rel_text = rel.display().to_string();
                for (_, path, source) in sources.iter().filter(|(_, path, _)| path != rel) {
                    if source.contains("include!") && word_count(source, &module_name) > 0 {
                        reasons.push(format!(
                            "{} uses include! naming the module",
                            path.display()
                        ));
                    }
                    if !file_name.is_empty()
                        && (source.contains(&format!("\"{file_name}\""))
                            || source.contains(&format!("\"{rel_text}\"")))
                    {
                        reasons.push(format!(
                            "{} names the file in a string literal",
                            path.display()
                        ));
                    }
                }
                if let Ok(manifest) = fs::read_to_string(root.join("Cargo.toml"))
                    && (word_count(&manifest, &module_name) > 0
                        || (!file_name.is_empty() && manifest.contains(file_name)))
                {
                    reasons.push("Cargo.toml names the module or file".to_string());
                }
                parent_file = Some(decl_file.clone());
                module_line = Some(*line);
            }
            if !file_remainder_is_empty(text, &item_texts) {
                reasons.push("file has non-function items".to_string());
            }
            let cut = if reasons.is_empty() {
                DeadCut::Removable
            } else {
                DeadCut::ReportOnly(reasons.join("; "))
            };
            files_out.push(DeadFileCandidate {
                file: rel.clone(),
                module_name,
                module_file: parent_file,
                module_line,
                functions: names.clone(),
                cut,
                reasons,
            });
        }
    }
    if let Some(index) = owned_workspace {
        index.shutdown();
    }
    let mode = if lsp_used {
        format!("LSP workspace + name-scan guard: {}", root.display())
    } else {
        "name scan".to_string()
    };
    DeadCodeLedger {
        root,
        lsp_used,
        mode,
        functions,
        files: files_out,
        total_functions,
        unresolved,
        guarded,
        platform,
        notes,
    }
}

pub fn analyze_dead_code(root: &Path, use_lsp: bool, budget: Option<Duration>) -> DeadCodeLedger {
    analyze_with_compiler(root, use_lsp, budget, None, None, None)
}

/// The same ledger over source texts already pinned in a snapshot: no second
/// source walk or disk read for the projection. A supplied source list is
/// used as-is; the compiler/LSP passes remain the oracle index.
pub fn analyze_dead_code_from_sources(
    root: &Path,
    use_lsp: bool,
    budget: Option<Duration>,
    sources: Vec<(PathBuf, String)>,
) -> DeadCodeLedger {
    analyze_with_compiler(root, use_lsp, budget, None, None, Some(sources))
}

pub(crate) fn analyze_dead_code_with_compiler(
    root: &Path,
    use_lsp: bool,
    budget: Option<Duration>,
    compiler: &[DeadCodeItem],
) -> DeadCodeLedger {
    analyze_with_compiler(root, use_lsp, budget, Some(compiler), None, None)
}

pub(crate) fn analyze_dead_code_with_compiler_and_index(
    root: &Path,
    use_lsp: bool,
    budget: Option<Duration>,
    compiler: &[DeadCodeItem],
    workspace: &mut WorkspaceIndex,
) -> DeadCodeLedger {
    analyze_with_compiler(root, use_lsp, budget, Some(compiler), Some(workspace), None)
}
