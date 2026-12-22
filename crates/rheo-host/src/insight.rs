//! Insight-bearing read and grep views.
//!
//! A read returns the requested bytes plus structural context: language/kind,
//! line span, outline, function contracts, coverage, duplicate warnings, and
//! content hashes usable as `expect_hashes`. A grep groups matches by file and
//! enclosing function or document section, with next reads/reviews.

use crate::conversation::truncate;
use crate::doc_outline;
use crate::session::content_digest;
use rheo_code::code_reader::{self, Language, Verb};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const MAX_READ_BYTES: usize = 2 * 1024 * 1024;
const MAX_GREP_FILE_BYTES: u64 = 1024 * 1024;
const MAX_GREP_FILES: usize = 2000;
const MAX_GREP_EXPLAIN_LINES: usize = 400;
const MAX_OUTLINE: usize = 80;
const MAX_INLINE_CHECK_BYTES: usize = 128 * 1024;
const MAX_COMMON_IMPACT_FILES: usize = 40;
const MAX_BATCH_READS: usize = 32;
const MAX_CODE_META_CACHE: usize = 32;

#[derive(Clone, Debug, Default)]
pub struct ReadOptions {
    pub start_line: Option<usize>,
    pub end_line: Option<usize>,
    pub function: Option<String>,
    pub meta_only: bool,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct ReadBatchItem {
    pub path: String,
    #[serde(default)]
    pub start_line: Option<usize>,
    #[serde(default)]
    pub end_line: Option<usize>,
    #[serde(default)]
    pub function: Option<String>,
    #[serde(default)]
    pub meta_only: bool,
}

#[derive(Clone)]
struct CachedCodeMeta {
    digest: String,
    line_index: Vec<usize>,
    slice_ranges: std::collections::BTreeMap<String, (usize, usize)>,
}

fn code_meta_cache() -> &'static std::sync::Mutex<Vec<(PathBuf, CachedCodeMeta)>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<Vec<(PathBuf, CachedCodeMeta)>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

fn cached_code_meta(
    target: &Path,
    digest: &str,
    language: Language,
    source: &str,
    can_read: bool,
) -> (
    Vec<usize>,
    std::collections::BTreeMap<String, (usize, usize)>,
) {
    if let Ok(mut guard) = code_meta_cache().lock()
        && let Some(pos) = guard
            .iter()
            .position(|(path, entry)| path == target && entry.digest == digest)
    {
        let (path, entry) = guard.remove(pos);
        let result = (entry.line_index.clone(), entry.slice_ranges.clone());
        guard.push((path, entry));
        return result;
    }
    let line_index = line_starts(source);
    let slice_ranges: std::collections::BTreeMap<String, (usize, usize)> = if can_read {
        code_reader::reader(language)
            .symbol_slices(source)
            .into_iter()
            .map(|(name, start, end)| (name, (start, end)))
            .collect()
    } else {
        std::collections::BTreeMap::new()
    };
    if let Ok(mut guard) = code_meta_cache().lock() {
        guard.retain(|(path, _)| path != target);
        if guard.len() >= MAX_CODE_META_CACHE {
            guard.remove(0);
        }
        guard.push((
            target.to_path_buf(),
            CachedCodeMeta {
                digest: digest.to_string(),
                line_index: line_index.clone(),
                slice_ranges: slice_ranges.clone(),
            },
        ));
    }
    (line_index, slice_ranges)
}

pub const DEFAULT_MAX_TOTAL_MATCHES: usize = 32;
const MAX_TOTAL_MATCHES_CAP: usize = 300;
const MAX_BATCH_GREPS: usize = 16;

#[derive(Clone, Debug)]
pub struct GrepOptions {
    pub path: Option<String>,
    pub regex: bool,
    pub ignore_case: bool,
    pub limit: usize,
    pub max_total_matches: usize,
    pub context_lines: usize,
}

impl Default for GrepOptions {
    fn default() -> Self {
        Self {
            path: None,
            regex: false,
            ignore_case: false,
            limit: 50,
            max_total_matches: DEFAULT_MAX_TOTAL_MATCHES,
            context_lines: 0,
        }
    }
}

fn default_grep_limit() -> usize {
    50
}

fn default_grep_max_total() -> usize {
    DEFAULT_MAX_TOTAL_MATCHES
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct GrepBatchItem {
    pub pattern: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub regex: bool,
    #[serde(default)]
    pub ignore_case: bool,
    #[serde(default = "default_grep_limit")]
    pub limit: usize,
    #[serde(default = "default_grep_max_total")]
    pub max_total_matches: usize,
    #[serde(default)]
    pub context_lines: usize,
}

fn looks_like_regex(pattern: &str) -> bool {
    pattern.contains('|')
        || pattern.contains(".*")
        || pattern.contains("\\(")
        || pattern.contains("\\)")
        || pattern.contains("\\b")
        || pattern.contains("\\s")
        || pattern.contains("\\d")
        || pattern.contains("\\w")
}

fn canonical_root(root: &Path) -> Result<PathBuf, String> {
    let root = if root.is_absolute() {
        root.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| format!("cwd: {error}"))?
            .join(root)
    };
    root.canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))
}

fn resolve_path(root: &Path, path: &str) -> Result<PathBuf, String> {
    let candidate = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        root.join(path)
    };
    candidate
        .canonicalize()
        .map_err(|_| format!("path does not exist: {path}"))
}

fn resolve_path_for(root: &Path, path: &str, confined: bool) -> Result<PathBuf, String> {
    let resolved = resolve_path(root, path)?;
    if confined && !resolved.starts_with(root) {
        return Err(format!(
            "path escapes workspace root `{}`: {path}",
            root.display()
        ));
    }
    Ok(resolved)
}

/// Resolve `path` strictly within `root`, rejecting absolute paths, `..`
/// escapes, and symlinks whose target lies outside `root`.
pub fn resolve_path_confined(root: &Path, path: &str) -> Result<PathBuf, String> {
    let root = canonical_root(root)?;
    resolve_path_for(&root, path, true)
}

fn relative(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let text = relative.to_string_lossy().replace('\\', "/");
    if text.is_empty() {
        ".".to_string()
    } else {
        text
    }
}

fn line_count(source: &str) -> usize {
    source.split_inclusive('\n').count()
}

fn impact_path_is_test(path: &Path) -> bool {
    if code_reader::is_test_path(path) {
        return true;
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name.starts_with("test")
        || name.contains("_test.")
        || name.contains(".test.")
        || name.contains(".spec.")
    {
        return true;
    }
    path.components().any(|part| {
        matches!(
            part.as_os_str().to_str(),
            Some("tests" | "__tests__" | "test")
        )
    })
}

fn impact_path_is_doc(path: &Path) -> bool {
    code_reader::is_prose_path(path)
        || matches!(
            path.extension()
                .and_then(|extension| extension.to_str())
                .map(str::to_ascii_lowercase)
                .as_deref(),
            Some("md" | "txt" | "json" | "yaml" | "yml" | "toml" | "rhl")
        )
}

fn line_has_identifier(line: &str, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    let bytes = line.as_bytes();
    let is_word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut from = 0usize;
    while let Some(offset) = line[from..].find(token) {
        let start = from + offset;
        let end = start + token.len();
        let before = start == 0 || !is_word(bytes[start - 1]);
        let after = end == bytes.len() || !is_word(bytes[end]);
        if before && after {
            return true;
        }
        from = start + token.len().max(1);
    }
    false
}

fn push_impact_location(
    list: &mut Vec<Value>,
    total: &mut usize,
    path: &str,
    line: usize,
    excerpt: &str,
) {
    *total += 1;
    if list.len() < 8 {
        list.push(json!({
            "file": path,
            "line": line,
            "excerpt": excerpt,
        }));
    }
}

fn ambiguous_impact(
    symbol: &str,
    bare: &str,
    target_rel: &str,
    def_start: usize,
    def_end: usize,
    candidate_files: usize,
) -> Value {
    json!({
        "symbol": symbol,
        "bare": bare,
        "file": target_rel,
        "definition": {"start_line": def_start, "end_line": def_end},
        "method": "identifier-scan",
        "ambiguous": true,
        "note": format!(
            "`{bare}` matches {candidate_files} candidate file(s); a bare identifier scan is too broad to be symbol-specific"
        ),
        "counts": {
            "references": 0,
            "tests": 0,
            "docs": 0,
            "files": 0,
            "candidate_files": candidate_files,
        },
        "references": [],
        "tests": [],
        "docs": [],
        "truncated": true,
    })
}

/// Cross-file change impact for one symbol, from a bounded identifier scan.
/// This is deliberately labelled `identifier-scan`, not semantic LSP
/// references: it finds source callers, covering-test mentions, and docs.
pub fn impact_for_symbol(
    root: &Path,
    file: &str,
    symbol: &str,
    definition: Option<(usize, usize)>,
) -> Value {
    let root_path = canonical_root(root).unwrap_or_else(|_| root.to_path_buf());
    let target_abs = if Path::new(file).is_absolute() {
        PathBuf::from(file)
    } else {
        root_path.join(file)
    };
    let target_abs = target_abs.canonicalize().unwrap_or(target_abs);
    let target_rel = relative(&root_path, &target_abs);
    let bare = symbol.rsplit(['.', ':']).next().unwrap_or(symbol);
    let definition = definition.or_else(|| {
        let source = std::fs::read_to_string(&target_abs).ok()?;
        let adapter = code_reader::adapter_for(&target_abs)?;
        let language = adapter.language?;
        code_reader::function_line_range(language, &source, symbol)
    });
    let (def_start, def_end) = definition.unwrap_or((0, 0));
    let (candidates, engine) = identifier_candidates(&root_path, bare).unwrap_or_default();
    let candidate_count = candidates.len();
    if engine == "ripgrep" && candidate_count > MAX_COMMON_IMPACT_FILES {
        return ambiguous_impact(
            symbol,
            bare,
            &target_rel,
            def_start,
            def_end,
            candidate_count,
        );
    }
    let mut references = Vec::new();
    let mut tests = Vec::new();
    let mut docs = Vec::new();
    let (mut reference_count, mut test_count, mut doc_count) = (0usize, 0usize, 0usize);
    let mut files_scanned = 0usize;
    let mut matched_files = 0usize;
    let mut truncated = candidate_count > 300;
    for path in candidates.into_iter().take(300) {
        if !path.is_file() {
            continue;
        }
        let Ok(metadata) = std::fs::metadata(&path) else {
            continue;
        };
        if metadata.len() > MAX_GREP_FILE_BYTES {
            truncated = true;
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        files_scanned += 1;
        let path_rel = relative(&root_path, &path);
        let is_target = path_rel == target_rel;
        let is_test_file = impact_path_is_test(&path);
        let is_doc_file = impact_path_is_doc(&path);
        let inline_test_line = if !is_test_file && !is_doc_file && path_rel == target_rel {
            text.find("#[cfg(test)]")
                .map(|at| text[..at].bytes().filter(|byte| *byte == b'\n').count() + 1)
        } else {
            None
        };
        let mut matched_here = false;
        for (index, line) in text.lines().enumerate() {
            if !line_has_identifier(line, bare) {
                continue;
            }
            matched_here = true;
            let line_number = index + 1;
            if is_target && def_start > 0 && line_number >= def_start && line_number <= def_end {
                continue;
            }
            let role = if is_doc_file {
                "doc"
            } else if is_test_file || inline_test_line.is_some_and(|start| line_number >= start) {
                "test"
            } else {
                "source"
            };
            let excerpt = truncate(line.trim(), 160);
            match role {
                "test" => push_impact_location(
                    &mut tests,
                    &mut test_count,
                    &path_rel,
                    line_number,
                    &excerpt,
                ),
                "doc" => push_impact_location(
                    &mut docs,
                    &mut doc_count,
                    &path_rel,
                    line_number,
                    &excerpt,
                ),
                _ => push_impact_location(
                    &mut references,
                    &mut reference_count,
                    &path_rel,
                    line_number,
                    &excerpt,
                ),
            }
        }
        if matched_here {
            matched_files += 1;
            if matched_files > MAX_COMMON_IMPACT_FILES {
                return ambiguous_impact(
                    symbol,
                    bare,
                    &target_rel,
                    def_start,
                    def_end,
                    candidate_count.max(matched_files),
                );
            }
        }
    }
    json!({
        "symbol": symbol,
        "bare": bare,
        "file": target_rel,
        "definition": {"start_line": def_start, "end_line": def_end},
        "method": "identifier-scan",
        "note": "text identifier hits, not LSP-resolved references",
        "counts": {
            "references": reference_count,
            "tests": test_count,
            "docs": doc_count,
            "files": files_scanned,
        },
        "references": references,
        "tests": tests,
        "docs": docs,
        "truncated": truncated,
    })
}

pub fn impact_summary(impact: &Value) -> String {
    if impact["ambiguous"].as_bool() == Some(true) {
        return format!(
            "`{}` is too common for a bare identifier scan ({} candidate file(s)); not symbol-specific",
            impact["bare"].as_str().unwrap_or("?"),
            impact["counts"]["candidate_files"].as_u64().unwrap_or(0),
        );
    }
    let counts = &impact["counts"];
    format!(
        "{} source reference(s), {} test mention(s), {} doc mention(s) across {} file(s) (identifier scan)",
        counts["references"].as_u64().unwrap_or(0),
        counts["tests"].as_u64().unwrap_or(0),
        counts["docs"].as_u64().unwrap_or(0),
        counts["files"].as_u64().unwrap_or(0),
    )
}

fn selected_range(source: &str, options: &ReadOptions) -> Result<(usize, usize, String), String> {
    let lines: Vec<&str> = source.split_inclusive('\n').collect();
    let total = lines.len();
    let start = options.start_line.unwrap_or(1);
    let end = options.end_line.unwrap_or(total);
    if total == 0 {
        if options.start_line.is_some() || options.end_line.is_some() {
            return Err("range is outside an empty file (0 lines)".to_string());
        }
        return Ok((1, 0, String::new()));
    }
    if start == 0 {
        return Err("`start_line` is 1-based".to_string());
    }
    if end < start {
        let hint = if end >= 1 && start <= total {
            format!("; did you mean start_line={end}, end_line={start}?")
        } else {
            format!(" (file has {total} line(s))")
        };
        return Err(format!(
            "`end_line` ({end}) is before `start_line` ({start}){hint}"
        ));
    }
    if start > total {
        let tail_start = total.saturating_sub(7);
        let tail = lines[tail_start..]
            .iter()
            .enumerate()
            .map(|(idx, line)| {
                format!(
                    "  {}: {}",
                    tail_start + idx + 1,
                    line.trim_end_matches('\n')
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let digest = content_digest(source.as_bytes());
        return Err(format!(
            "range {start}..{end} is outside the file (1..{total}); hash: {digest}; pass `meta_only:true` for outline/hashes\nlast lines:\n{tail}"
        ));
    }
    let end = end.min(total);
    let content = lines[start - 1..end].concat();
    Ok((start, end, content))
}

/// Read a file or directory with structural insight attached.
pub fn read_report(root: &Path, path: &str, options: &ReadOptions) -> Result<Value, String> {
    let root = canonical_root(root)?;
    let mut file_cache = std::collections::BTreeMap::new();
    read_report_with_cache(&root, path, options, &mut file_cache, false)
}

/// Read a file or directory strictly inside `root` with structural insight attached.
pub fn read_report_confined(
    root: &Path,
    path: &str,
    options: &ReadOptions,
) -> Result<Value, String> {
    let root = canonical_root(root)?;
    let mut file_cache = std::collections::BTreeMap::new();
    read_report_with_cache(&root, path, options, &mut file_cache, true)
}

/// Read multiple files or line sections in one call, deduplicating file bytes,
/// digests, and parsed code metadata per canonical path. Individual item errors
/// are returned inline instead of aborting the whole batch.
pub fn read_batch_report(root: &Path, items: &[ReadBatchItem]) -> Result<Value, String> {
    read_batch_report_inner(root, items, false)
}

/// Batch read strictly confined to `root`.
pub fn read_batch_report_confined(root: &Path, items: &[ReadBatchItem]) -> Result<Value, String> {
    read_batch_report_inner(root, items, true)
}

fn read_batch_report_inner(
    root: &Path,
    items: &[ReadBatchItem],
    confined: bool,
) -> Result<Value, String> {
    if items.is_empty() {
        return Err("`reads` (or `sections`) must contain at least one item".to_string());
    }
    if items.len() > MAX_BATCH_READS {
        return Err(format!(
            "batch read accepts at most {MAX_BATCH_READS} items per call (got {})",
            items.len()
        ));
    }
    let root = canonical_root(root)?;
    let mut file_cache: std::collections::BTreeMap<PathBuf, (String, String)> =
        std::collections::BTreeMap::new();
    let mut results = Vec::with_capacity(items.len());
    let mut expect_hashes = serde_json::Map::new();
    let mut ok_count = 0usize;
    let mut error_count = 0usize;
    for item in items {
        let options = ReadOptions {
            start_line: item.start_line,
            end_line: item.end_line,
            function: item.function.clone(),
            meta_only: item.meta_only,
        };
        match read_report_with_cache(&root, &item.path, &options, &mut file_cache, confined) {
            Ok(report) => {
                if let (Some(path), Some(hash)) = (
                    report.get("path").and_then(Value::as_str),
                    report.get("hash").and_then(Value::as_str),
                ) {
                    expect_hashes.insert(path.to_string(), json!(hash));
                    if let Some(hashes) = report.get("function_hashes").and_then(Value::as_object) {
                        for (name, digest) in hashes {
                            expect_hashes.insert(format!("{path}:{name}"), digest.clone());
                        }
                    }
                }
                ok_count += 1;
                results.push(report);
            }
            Err(error) => {
                error_count += 1;
                results.push(json!({
                    "status": "error",
                    "path": item.path,
                    "start_line": item.start_line,
                    "end_line": item.end_line,
                    "function": item.function,
                    "meta_only": item.meta_only,
                    "error": error,
                }));
            }
        }
    }
    let status = if error_count == 0 {
        "ok"
    } else if ok_count == 0 {
        "error"
    } else {
        "partial"
    };
    Ok(json!({
        "status": status,
        "batch": true,
        "root": root.display().to_string(),
        "count": items.len(),
        "ok": ok_count,
        "errors": error_count,
        "expect_hashes": expect_hashes,
        "results": results,
    }))
}

fn read_report_with_cache(
    root: &Path,
    path: &str,
    options: &ReadOptions,
    file_cache: &mut std::collections::BTreeMap<PathBuf, (String, String)>,
    confined: bool,
) -> Result<Value, String> {
    let target = resolve_path_for(root, path, confined)?;
    let relative_path = relative(root, &target);
    if target.is_dir() {
        let mut entries: Vec<String> = Vec::new();
        for entry in std::fs::read_dir(&target)
            .map_err(|error| format!("{}: {error}", target.display()))?
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().to_string();
            let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
            if is_dir && grep_skipped_dir(&name) {
                continue;
            }
            entries.push(if is_dir { format!("{name}/") } else { name });
        }
        entries.sort();
        let dirs = entries.iter().filter(|entry| entry.ends_with('/')).count();
        let files = entries.len().saturating_sub(dirs);
        let content = entries.join("\n");
        let mut next = Vec::new();
        for entry in entries.iter().take(5) {
            let child = entry.trim_end_matches('/');
            let child_path = if relative_path == "." {
                child.to_string()
            } else {
                format!("{relative_path}/{child}")
            };
            next.push(json!({
                "tool": "read",
                "arguments": {"path": child_path, "root": root.display().to_string()},
                "why": if entry.ends_with('/') { "list directory" } else { "read file with insights" },
            }));
        }
        return Ok(json!({
            "status": "ok",
            "path": relative_path,
            "kind": "directory",
            "root": root.display().to_string(),
            "content": content,
            "entries": entries,
            "insights": [{"kind": "summary", "text": format!("directory: {dirs} subdirector(y/ies), {files} file(s)")}],
            "next": next,
        }));
    }
    let (source, file_digest) =
        if let Some((cached_source, cached_digest)) = file_cache.get(&target) {
            (cached_source.clone(), cached_digest.clone())
        } else {
            let loaded = read_text_file(&target)?;
            let digest = content_digest(loaded.as_bytes());
            file_cache.insert(target.clone(), (loaded.clone(), digest.clone()));
            (loaded, digest)
        };
    let total = line_count(&source);
    let adapter = code_reader::adapter_for(&target);
    if options.function.is_some() && (options.start_line.is_some() || options.end_line.is_some()) {
        return Err("use either `function` or `start_line`/`end_line`, not both".to_string());
    }
    let (start, end, raw_content) = if let Some(function) = &options.function {
        let Some(adapter) = adapter else {
            return Err(format!(
                "`{relative_path}` is not a source file with an adapter"
            ));
        };
        let Some(language) = adapter.language else {
            return Err(format!(
                "`{relative_path}` has no read pass for {}; {}",
                adapter.name,
                adapter.capabilities()
            ));
        };
        if !adapter.has(Verb::Read) {
            return Err(format!(
                "`{relative_path}` has no read pass for {}; {}",
                adapter.name,
                adapter.capabilities()
            ));
        }
        let (raw_start, end) = code_reader::function_line_range(language, &source, function)
            .ok_or_else(|| {
                code_reader::not_a_function(
                    language,
                    &source,
                    function,
                    &format!("`{relative_path}`"),
                )
            })?;
        let start = if language == Language::Rust {
            rheo_reason::code_source::function_item(&source, function)
                .map(|item| {
                    let at = item.as_ptr() as usize - source.as_ptr() as usize;
                    source[..at].bytes().filter(|byte| *byte == b'\n').count() + 1
                })
                .unwrap_or(raw_start)
        } else {
            raw_start
        };
        let lines: Vec<&str> = source.split_inclusive('\n').collect();
        let content = if options.meta_only {
            String::new()
        } else {
            lines
                .get(start.saturating_sub(1)..end.min(lines.len()))
                .map(|slice| slice.concat())
                .unwrap_or_default()
        };
        (start, end, content)
    } else {
        let (start, end, selected) = selected_range(&source, options)?;
        (
            start,
            end,
            if options.meta_only {
                String::new()
            } else {
                selected
            },
        )
    };
    let content = raw_content;
    let kind = classify_kind(&target, adapter);
    let language = adapter.and_then(|adapter| adapter.language.map(|language| language.name()));
    let mut outline = Vec::new();
    let mut insights = Vec::new();
    let mut next = Vec::new();
    let mut function_hashes = serde_json::Map::new();
    let mut impact = Value::Null;
    if let Some(adapter) = adapter {
        let language = adapter.language;
        if let Some(language) = language {
            let (line_index, slice_ranges) = cached_code_meta(
                &target,
                &file_digest,
                language,
                &source,
                adapter.has(Verb::Read),
            );
            let audit = if adapter.has(Verb::Read) {
                if let Some(function) = &options.function {
                    let slice = slice_ranges
                        .get(function)
                        .and_then(|(at, end_at)| source.get(*at..*end_at));
                    let local = function.rsplit(['.', ':']).next().unwrap_or(function);
                    let (sentence, outcome) = match slice {
                        Some(slice) => {
                            let sentence = code_reader::explain(language, slice, local);
                            let outcome = match &sentence {
                                Ok(text) => {
                                    Ok(code_reader::contract_line(language, slice, local, text))
                                }
                                Err(reason) => Err(reason.clone()),
                            };
                            (sentence, outcome)
                        }
                        None => {
                            let sentence = code_reader::explain(language, &source, function);
                            let outcome = match &sentence {
                                Ok(text) => Ok(code_reader::contract_line(
                                    language, &source, function, text,
                                )),
                                Err(reason) => Err(reason.clone()),
                            };
                            (sentence, outcome)
                        }
                    };
                    let line = slice_ranges
                        .get(function)
                        .map(|(at, _)| line_at(&line_index, *at))
                        .or_else(|| code_reader::function_line(language, &source, function))
                        .unwrap_or(0);
                    vec![code_reader::FunctionAudit {
                        name: function.clone(),
                        line,
                        sentence,
                        outcome,
                    }]
                } else if options.start_line.is_some() || options.end_line.is_some() {
                    let mut selected = Vec::new();
                    for (name, (at, end_at)) in slice_ranges.clone() {
                        let first = line_at(&line_index, at);
                        let last = line_at(&line_index, end_at.saturating_sub(1).max(at));
                        if first > end || last < start {
                            continue;
                        }
                        let slice = source.get(at..end_at).unwrap_or("");
                        let local = name.rsplit(['.', ':']).next().unwrap_or(&name);
                        let sentence = code_reader::explain(language, slice, local);
                        let outcome = match &sentence {
                            Ok(text) => {
                                Ok(code_reader::contract_line(language, slice, local, text))
                            }
                            Err(reason) => Err(reason.clone()),
                        };
                        selected.push(code_reader::FunctionAudit {
                            name,
                            line: first,
                            sentence,
                            outcome,
                        });
                    }
                    selected.sort_by_key(|function| function.line);
                    selected
                } else {
                    symbol_audit(language, &source, &slice_ranges)
                }
            } else {
                Vec::new()
            };
            let explained = audit
                .iter()
                .filter(|function| function.outcome.is_ok())
                .count();
            if !audit.is_empty() {
                insights.push(json!({
                    "kind": "summary",
                    "text": format!(
                        "{}: {} function(s), {} explained, {} refused",
                        adapter.name,
                        audit.len(),
                        explained,
                        audit.len().saturating_sub(explained)
                    )
                }));
            } else if !adapter.has(Verb::Read) {
                insights.push(json!({
                    "kind": "summary",
                    "text": format!("{}: no `read` pass; {}", adapter.name, adapter.capabilities())
                }));
            }
            let focus = if let Some(function) = options.function.as_deref() {
                Some(function.to_string())
            } else if options.start_line.is_some() || options.end_line.is_some() {
                if start <= 1 && end >= total {
                    None
                } else {
                    audit
                        .iter()
                        .filter_map(|function| {
                            let (at, end_at) = slice_ranges.get(&function.name)?;
                            let first = line_at(&line_index, *at);
                            let last = line_at(&line_index, end_at.saturating_sub(1).max(*at));
                            if first > end || last < start {
                                return None;
                            }
                            let overlap = last.min(end) - first.max(start) + 1;
                            Some((overlap, function.line, function.name.clone()))
                        })
                        .max_by(|left, right| {
                            left.0.cmp(&right.0).then_with(|| right.1.cmp(&left.1))
                        })
                        .map(|(_, _, name)| name)
                }
            } else {
                None
            };
            for (index, function) in audit.iter().enumerate() {
                let range = slice_ranges
                    .get(&function.name)
                    .map(|(at, end_at)| {
                        (
                            line_at(&line_index, *at),
                            line_at(&line_index, end_at.saturating_sub(1).max(*at)),
                        )
                    })
                    .or_else(|| {
                        code_reader::function_line_range(language, &source, &function.name)
                    });
                if index < MAX_OUTLINE {
                    let summary = match &function.outcome {
                        Ok(line) => truncate(line, 180),
                        Err(reason) => format!("refused: {}", truncate(reason, 160)),
                    };
                    outline.push(json!({
                        "kind": "function",
                        "name": function.name,
                        "line": function.line,
                        "start_line": range.map(|pair| pair.0),
                        "end_line": range.map(|pair| pair.1),
                        "summary": summary,
                    }));
                }
                let in_requested_slice = if let Some(target_fn) = &options.function {
                    function.name == *target_fn
                        || function.name.ends_with(&format!("::{target_fn}"))
                        || function.name.ends_with(&format!(".{target_fn}"))
                } else if options.start_line.is_some() || options.end_line.is_some() {
                    let req_start = options.start_line.unwrap_or(1);
                    let req_end = options.end_line.unwrap_or(usize::MAX);
                    range.is_some_and(|(s, e)| s <= req_end && e >= req_start)
                } else {
                    true
                };
                if in_requested_slice {
                    let slice = slice_ranges
                        .get(&function.name)
                        .and_then(|(at, end_at)| source.get(*at..*end_at))
                        .or_else(|| {
                            code_reader::function_source(language, &source, &function.name)
                        });
                    if let Some(slice) = slice {
                        function_hashes.insert(
                            function.name.clone(),
                            json!(content_digest(slice.as_bytes())),
                        );
                    }
                }
            }
            if audit.len() > MAX_OUTLINE {
                insights.push(json!({
                    "kind": "truncated",
                    "text": format!("outline shows {MAX_OUTLINE} of {} functions; use review audit for the full list", audit.len())
                }));
            }
            let is_range_slice = options.function.is_none()
                && (options.start_line.is_some() || options.end_line.is_some());
            let is_large = source.len() > MAX_INLINE_CHECK_BYTES;
            if is_range_slice && is_large {
                insights.push(json!({
                    "kind": "tip",
                    "text": format!(
                        "large file ({} KB); batch slices with `sections:[...]` or `reads:[...]`, or pass `meta_only:true` for hashes/outline",
                        source.len().div_ceil(1024)
                    )
                }));
            }
            if adapter.has(Verb::Check) {
                let inline = if options.meta_only && is_large {
                    false
                } else if options.function.is_some() {
                    source.len() <= MAX_INLINE_CHECK_BYTES * 2
                } else {
                    !is_large
                };
                if !inline && language == Language::Wgsl {
                    let scoped =
                        (is_range_slice || options.function.is_some()).then_some([(start, end)]);
                    for note in code_reader::wgsl_footgun_review(
                        &source,
                        scoped.as_ref().map(|slice| slice.as_slice()),
                    )
                    .lines()
                    .take(14)
                    {
                        if !note.trim().is_empty() {
                            insights.push(json!({
                                "kind": "wgsl_footgun",
                                "text": note.trim_end(),
                            }));
                        }
                    }
                }
                if !inline {
                    insights.push(json!({
                        "kind": "consideration",
                        "text": format!(
                            "check skipped for a large file ({} bytes; inline bound {MAX_INLINE_CHECK_BYTES}); use `review` check on a function or range",
                            source.len()
                        )
                    }));
                } else {
                    let scoped = options.function.is_some()
                        || options.start_line.is_some()
                        || options.end_line.is_some();
                    let range = scoped.then_some([(start, end)]);
                    match crate::update::check_file_lines(
                        &target,
                        range.as_ref().map(|slice| slice.as_slice()),
                    ) {
                        Ok(report) => {
                            if !report.not_exact.is_empty() {
                                insights.push(json!({
                                    "kind": "finding",
                                    "text": format!(
                                        "check: {} documented contract(s) differ from the body: {}",
                                        report.not_exact.len(),
                                        report.not_exact.iter().take(4).cloned().collect::<Vec<_>>().join(", ")
                                    )
                                }));
                            }
                            if !report.refused.is_empty() {
                                let reasons: Vec<String> = report
                                    .refused
                                    .iter()
                                    .take(3)
                                    .map(|(name, reason)| format!("{name}: {reason}"))
                                    .collect();
                                insights.push(json!({
                                    "kind": "consideration",
                                    "text": format!("check refused {}: {}", body_count(report.refused.len()), reasons.join("; "))
                                }));
                            }
                            if !report.unread.is_empty() {
                                insights.push(json!({
                                    "kind": "consideration",
                                    "text": format!("check found {} unread: {}", body_count(report.unread.len()), report.unread.iter().take(4).map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(", "))
                                }));
                            }
                            // File-level static review notes (unused/largest/deepest/counts)
                            // belong on full-file or meta_only reads, not repeated per slice.
                            if !is_range_slice {
                                for note in report.notes.iter().take(6) {
                                    insights.push(json!({
                                        "kind": "review",
                                        "text": note.trim_end(),
                                    }));
                                }
                            }
                            if report.not_exact.is_empty()
                                && report.refused.is_empty()
                                && report.unread.is_empty()
                                && !report.exact.is_empty()
                            {
                                insights.push(json!({
                                    "kind": "check",
                                    "text": format!("check: {} round-trip exact", body_count(report.exact.len()))
                                }));
                            } else if !report.reviewed.is_empty() {
                                insights.push(json!({
                                    "kind": "check",
                                    "text": format!("check: {} reviewed (static)", body_count(report.reviewed.len()))
                                }));
                            }
                        }
                        Err(reason) => {
                            insights.push(json!({
                                "kind": "consideration",
                                "text": format!("check unavailable: {reason}")
                            }));
                        }
                    }
                }
            }
            let huge_enclosing_slice = is_range_slice
                && focus.as_deref().is_some_and(|name| {
                    slice_ranges
                        .get(name)
                        .map(|(at, end_at)| {
                            let first = line_at(&line_index, *at);
                            let last = line_at(&line_index, end_at.saturating_sub(1).max(*at));
                            last.saturating_sub(first) > 200
                        })
                        .unwrap_or(false)
                });
            if huge_enclosing_slice && let Some(name) = focus.as_deref() {
                let (first, last) = slice_ranges
                    .get(name)
                    .map(|(at, end_at)| {
                        (
                            line_at(&line_index, *at),
                            line_at(&line_index, end_at.saturating_sub(1).max(*at)),
                        )
                    })
                    .unwrap_or((start, end));
                insights.push(json!({
                    "kind": "enclosing",
                    "line": first,
                    "text": format!(
                        "slice sits inside `{name}` (lines {first}-{last}); pass `function:\"{name}\"` for full contract and impact"
                    ),
                }));
            } else if let Some(ref name) = focus {
                let name = name.as_str();
                let found = audit.iter().find(|function| function.name == name);
                let line = found.map(|function| function.line).unwrap_or(0);
                if let Some(function) = found {
                    match &function.outcome {
                        Ok(line) => insights.push(json!({
                            "kind": "contract",
                            "line": function.line,
                            "text": line.clone(),
                        })),
                        Err(reason) => insights.push(json!({
                            "kind": "refusal",
                            "line": function.line,
                            "text": reason.clone(),
                        })),
                    }
                }
                if let Some(doc) = code_reader::documented_contract(language, &source, name) {
                    insights.push(json!({
                        "kind": "documented_contract",
                        "line": line,
                        "text": truncate(&doc, 260),
                    }));
                }
                if let Some(verdict) =
                    code_reader::documented_contract_verdict(language, &source, name, &target)
                {
                    let row = match verdict {
                        rheo_reason::contract::Verdict::Satisfied => Some((
                            "contract",
                            "documented contract satisfied by the body".to_string(),
                        )),
                        rheo_reason::contract::Verdict::Violated { law, .. } => {
                            Some(("finding", format!("documented contract violated: {law}")))
                        }
                        rheo_reason::contract::Verdict::Refused(reason)
                            if !reason.starts_with("no ") =>
                        {
                            Some(("finding", format!("documented contract refused: {reason}")))
                        }
                        rheo_reason::contract::Verdict::Refused(_) => None,
                    };
                    if let Some((kind, text)) = row {
                        insights.push(json!({
                            "kind": kind,
                            "line": line,
                            "text": text,
                        }));
                    }
                }
                if let Some(risk) = code_reader::body_contract(language, &source, name) {
                    insights.push(json!({"kind": "risk", "line": line, "text": risk}));
                }
                let impact_value =
                    impact_for_symbol(root, &relative_path, name, Some((start, end)));
                let impact_ambiguous = impact_value["ambiguous"].as_bool().unwrap_or(false);
                let is_test_symbol = name
                    .split("::")
                    .any(|part| part == "tests" || part == "test")
                    || source
                        .lines()
                        .skip(line.saturating_sub(3))
                        .take(3)
                        .any(|value| value.trim_start().starts_with("#[test"));
                if !impact_ambiguous && language == Language::Rust && !is_test_symbol {
                    let bare = name.rsplit(['.', ':']).next().unwrap_or(name);
                    let covered = impact_value["counts"]["tests"].as_u64().unwrap_or(0) > 0;
                    insights.push(json!({
                        "kind": "coverage",
                        "line": line,
                        "text": if covered {
                            format!("covering test references `{bare}`")
                        } else {
                            format!("no crate test names `{bare}`; add or strengthen a covering test")
                        }
                    }));
                }
                let bare = name.rsplit(['.', ':']).next().unwrap_or(name);
                let refs: Vec<usize> = source
                    .lines()
                    .enumerate()
                    .filter(|(index, text_line)| {
                        *index + 1 != line && line_has_identifier(text_line, bare)
                    })
                    .map(|(index, _)| index + 1)
                    .collect();
                if !refs.is_empty() {
                    insights.push(json!({
                        "kind": "references",
                        "line": line,
                        "text": format!("`{bare}` appears on line(s) {}", refs.iter().take(8).map(ToString::to_string).collect::<Vec<_>>().join(", ")),
                    }));
                }
                if language == Language::Rust && !(is_range_slice && is_large) {
                    let facts = rheo_rust::census::bodies_in_source(&target, &source);
                    for group in rheo_rust::census::duplicate_groups(&facts) {
                        if group.members.iter().any(|member| {
                            member.ends_with(&format!(":{name}"))
                                || member.ends_with(&format!(":{bare}"))
                        }) {
                            insights.push(json!({
                                "kind": "duplicate",
                                "text": format!("duplicate body group: {}", group.members.join(", "))
                            }));
                        }
                    }
                }
                insights.push(json!({
                    "kind": "impact",
                    "line": line,
                    "text": format!("change impact: {} — {}", name, impact_summary(&impact_value)),
                }));
                for (label, key) in [
                    ("tests", "tests"),
                    ("docs", "docs"),
                    ("references", "references"),
                ] {
                    let locations = impact_value[key].as_array().cloned().unwrap_or_default();
                    let shown = locations
                        .iter()
                        .take(3)
                        .filter_map(|location| {
                            Some(format!(
                                "{}:{}",
                                location["file"].as_str()?,
                                location["line"].as_u64()?
                            ))
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    if !shown.is_empty() {
                        insights.push(json!({
                            "kind": "impact",
                            "line": line,
                            "text": format!("{label}: {shown}"),
                        }));
                    }
                }
                if let Some((test_file, test_line)) = impact_value["tests"]
                    .as_array()
                    .and_then(|rows| rows.first())
                    .and_then(|row| {
                        Some((
                            row["file"].as_str()?.to_string(),
                            row["line"].as_u64()? as usize,
                        ))
                    })
                {
                    next.push(json!({
                        "tool": "read",
                        "arguments": {
                            "path": test_file,
                            "start_line": test_line.saturating_sub(2).max(1),
                            "end_line": test_line + 2,
                            "root": root.display().to_string(),
                        },
                        "why": "read the covering test mention before editing",
                    }));
                }
                impact = impact_value;
                next.push(json!({
                    "tool": "review",
                    "arguments": {"path": relative_path, "mode": "check", "function": name, "root": root.display().to_string()},
                    "why": "verify the documented contract and body together",
                }));
                next.push(json!({
                    "tool": "grep",
                    "arguments": {"pattern": bare, "path": relative_path, "root": root.display().to_string()},
                    "why": "find callers and references in this file",
                }));
            } else if options.function.is_none() {
                next.push(json!({
                    "tool": "review",
                    "arguments": {"path": relative_path, "mode": "check", "root": root.display().to_string()},
                    "why": "check body/doc contracts across the file",
                }));
                next.push(json!({
                    "tool": "review",
                    "arguments": {"path": relative_path, "mode": "explain", "root": root.display().to_string()},
                    "why": "explain every function's contract and mechanism",
                }));
            }
            // V21.3: quiet semantic annotation on focused/ranged reads only.
            if (options.function.is_some()
                || options.start_line.is_some()
                || options.end_line.is_some())
                && let Some(semantic) =
                    rust_semantic_line(root, &relative_path, &source, focus.as_deref())
            {
                insights.push(json!({
                    "kind": "semantic",
                    "text": semantic,
                }));
            }
        } else {
            insights.push(json!({
                "kind": "summary",
                "text": format!("{} source: no read adapter yet; {}", adapter.name, adapter.capabilities())
            }));
        }
    } else if code_reader::is_prose_path(&target) {
        let outline_data = doc_outline::outline(&source);
        let headings = &outline_data.markdown_headings;
        let total = line_count(&source);
        let ranged = options.start_line.is_some() || options.end_line.is_some();
        for (index, heading) in headings.iter().enumerate() {
            let section_end = headings
                .get(index + 1)
                .map(|next| next.line.saturating_sub(1))
                .unwrap_or(total);
            if ranged && (heading.line > end || section_end < start) {
                continue;
            }
            if outline.len() >= MAX_OUTLINE {
                break;
            }
            outline.push(json!({
                "kind": "heading",
                "level": heading.level,
                "title": heading.title,
                "line": heading.line,
                "start_line": heading.line,
                "end_line": section_end,
            }));
        }
        insights.push(json!({
            "kind": "summary",
            "text": format!(
                "prose document: {total} line(s), {} heading(s), {} code region(s), {} theory block(s)",
                headings.len(),
                outline_data.code_regions.len(),
                outline_data.theory_blocks.len()
            )
        }));
        if let Some(section) = headings.iter().rev().find(|heading| heading.line <= end) {
            let section_end = headings
                .iter()
                .find(|next| next.line > section.line)
                .map(|next| next.line.saturating_sub(1))
                .unwrap_or(total);
            insights.push(json!({
                "kind": "section",
                "line": section.line,
                "text": format!("range sits in section `{}` (lines {}-{})", section.title, section.line, section_end)
            }));
        }
        for (line, target) in broken_markdown_links(&target, &source) {
            insights.push(json!({
                "kind": "finding",
                "line": line,
                "text": format!("broken link target `{target}`"),
            }));
        }
        next.push(json!({
            "tool": "review",
            "arguments": {"path": relative_path, "mode": "report", "root": root.display().to_string()},
            "why": "prose audit for numeric and contrast contradictions"
        }));
    } else {
        let mut summary = format!("text/data file: {total} line(s)");
        if target.extension().and_then(|ext| ext.to_str()) == Some("json")
            && let Ok(value) = serde_json::from_str::<Value>(&source)
        {
            let keys: Vec<String> = value
                .as_object()
                .map(|object| object.keys().take(12).cloned().collect())
                .unwrap_or_default();
            if !keys.is_empty() {
                summary.push_str(&format!("; JSON keys: {}", keys.join(", ")));
            }
        }
        insights.push(json!({"kind": "summary", "text": summary}));
    }
    if next.is_empty() {
        next.push(json!({
            "tool": "grep",
            "arguments": {"pattern": relative_path, "root": root.display().to_string()},
            "why": "find references to this path",
        }));
    }
    Ok(json!({
        "status": "ok",
        "path": relative_path,
        "kind": kind,
        "language": language,
        "root": root.display().to_string(),
        "line_count": total,
        "span": {"start_line": start, "end_line": end},
        "meta_only": options.meta_only,
        "content": content,
        "hash": file_digest,
        "function_hashes": function_hashes,
        "outline": outline,
        "impact": impact,
        "insights": insights,
        "next": next,
    }))
}

fn body_count(count: usize) -> String {
    if count == 1 {
        "1 body".to_string()
    } else {
        format!("{count} bodies")
    }
}

fn broken_markdown_links(target: &Path, source: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    if target.extension().and_then(|ext| ext.to_str()) != Some("md") {
        return out;
    }
    let parent = target.parent().unwrap_or(Path::new("."));
    for (index, line) in source.lines().enumerate() {
        let mut rest = line;
        while let Some(marker) = rest.find("](") {
            let after = &rest[marker + 2..];
            let Some(end) = after.find(')') else {
                break;
            };
            let raw = after[..end].split_whitespace().next().unwrap_or("");
            let link = raw.split('#').next().unwrap_or("");
            if !link.is_empty()
                && !link.starts_with("http://")
                && !link.starts_with("https://")
                && !link.starts_with("mailto:")
                && !parent.join(link).exists()
            {
                out.push((index + 1, link.to_string()));
            }
            rest = &after[end + 1..];
        }
    }
    out
}

fn classify_kind(path: &Path, adapter: Option<code_reader::Adapter>) -> &'static str {
    if adapter.is_some() {
        return "code";
    }
    if code_reader::is_prose_path(path) {
        return "prose";
    }
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("json" | "yaml" | "yml" | "toml" | "rhl") => "data",
        _ => "text",
    }
}

fn read_text_file(path: &Path) -> Result<String, String> {
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if metadata.len() as usize > MAX_READ_BYTES {
        return Err(format!(
            "{} is {} bytes; the read bound is {MAX_READ_BYTES} bytes",
            path.display(),
            metadata.len()
        ));
    }
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if bytes.contains(&0) {
        return Err(format!("{}: binary file (contains NUL)", path.display()));
    }
    String::from_utf8(bytes).map_err(|_| format!("{}: binary file (not UTF-8)", path.display()))
}

#[derive(Clone)]
enum LineMatcher {
    Literal { needle: String, ignore_case: bool },
    Regex(regex::Regex),
}

impl LineMatcher {
    fn compile(pattern: &str, regex: bool, ignore_case: bool) -> Result<Self, String> {
        if pattern.is_empty() {
            return Err("`pattern` must not be empty".to_string());
        }
        if regex {
            regex::RegexBuilder::new(pattern)
                .case_insensitive(ignore_case)
                .build()
                .map(LineMatcher::Regex)
                .map_err(|error| format!("invalid regex `{pattern}`: {error}"))
        } else {
            Ok(LineMatcher::Literal {
                needle: if ignore_case {
                    pattern.to_lowercase()
                } else {
                    pattern.to_string()
                },
                ignore_case,
            })
        }
    }

    fn matches(&self, line: &str) -> bool {
        match self {
            LineMatcher::Literal {
                needle,
                ignore_case,
            } => {
                if *ignore_case {
                    line.to_lowercase().contains(needle)
                } else {
                    line.contains(needle)
                }
            }
            LineMatcher::Regex(regex) => regex.is_match(line),
        }
    }
}

/// Directories a content search skips. Unlike the code-rewrite census, tests,
/// examples, benches, and archives are user search targets; only hidden,
/// build, vendor, and generated trees are pruned.
const GREP_SKIP_DIRS: &[&str] = &[
    "target",
    "node_modules",
    "__pycache__",
    "dist",
    "build",
    "out",
    "vendor",
    "third_party",
    "third-party",
    "external",
    "deps",
    "generated",
    "autogen",
    "bower_components",
    "venv",
    "site-packages",
    "coverage",
    "tmpagent",
    "tmpagents",
    "Pods",
    "DerivedData",
];

fn grep_skipped_dir(name: &str) -> bool {
    name.starts_with('.') || GREP_SKIP_DIRS.contains(&name)
}

fn rg_binary() -> PathBuf {
    std::env::var_os("RHEO_RG_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("rg"))
}

fn rg_enabled() -> bool {
    !matches!(
        std::env::var("RHEO_RG").ok().as_deref(),
        Some("0" | "off" | "false" | "walk")
    )
}

/// First find matching files with ripgrep (`-l -0`) so a repository-wide
/// grep never reads or analyzes non-matching files. Returns `Ok(None)` when
/// ripgrep is unavailable or disabled, so the bounded walker remains the
/// portable fallback.
fn rg_matching_files(
    root: &Path,
    scope: &Path,
    pattern: &str,
    options: &GrepOptions,
    word: bool,
) -> Result<Option<Vec<PathBuf>>, String> {
    if !rg_enabled() {
        return Ok(None);
    }
    let mut command = std::process::Command::new(rg_binary());
    command.current_dir(root);
    command.args([
        "--files-with-matches",
        "--null",
        "--no-messages",
        "--color=never",
    ]);
    for dir in GREP_SKIP_DIRS {
        command.arg("--glob").arg(format!("!**/{dir}/**"));
    }
    if options.regex {
        // The Rust regex crate has already validated the pattern.
    } else {
        command.arg("--fixed-strings");
    }
    if options.ignore_case {
        command.arg("--ignore-case");
    }
    if word {
        command.arg("--word-regexp");
    }
    let relative_scope = relative(root, scope);
    command
        .arg("--")
        .arg(pattern)
        .arg(if relative_scope == "." {
            ".".to_string()
        } else {
            relative_scope
        });
    let output = match command.output() {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("ripgrep: {error}")),
    };
    if !output.status.success() && output.status.code() != Some(1) {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("ripgrep failed: {}", stderr.trim()));
    }
    let raw = String::from_utf8_lossy(&output.stdout);
    let mut files = Vec::new();
    for item in raw.split('\0').filter(|item| !item.is_empty()) {
        let item = item.trim_end_matches(['\r', '\n']);
        let path = PathBuf::from(item);
        let path = if path.is_absolute() {
            path
        } else {
            root.join(path)
        };
        let path = path
            .canonicalize()
            .unwrap_or_else(|_| path.components().collect());
        if path.starts_with(scope) && path.is_file() {
            files.push(path);
        }
    }
    files.sort();
    files.dedup();
    Ok(Some(files))
}

fn candidate_files(
    root: &Path,
    scope: &Path,
    pattern: &str,
    options: &GrepOptions,
) -> Result<(Vec<PathBuf>, &'static str), String> {
    if !scope.is_dir() {
        return Ok((vec![scope.to_path_buf()], "direct"));
    }
    if let Some(mut files) = rg_matching_files(root, scope, pattern, options, false)? {
        let truncated = files.len() > MAX_GREP_FILES;
        files.truncate(MAX_GREP_FILES);
        let _ = truncated;
        return Ok((files, "ripgrep"));
    }
    let mut all = Vec::new();
    walk_files(scope, &mut all);
    Ok((all, "walk"))
}

fn identifier_candidates(root: &Path, token: &str) -> Result<(Vec<PathBuf>, &'static str), String> {
    let options = GrepOptions {
        path: None,
        regex: false,
        ignore_case: false,
        limit: 200,
        max_total_matches: MAX_TOTAL_MATCHES_CAP,
        context_lines: 0,
    };
    if let Some(mut files) = rg_matching_files(root, root, token, &options, true)? {
        files.truncate(MAX_GREP_FILES);
        return Ok((files, "ripgrep"));
    }
    let mut all = Vec::new();
    walk_files(root, &mut all);
    Ok((all, "walk"))
}

fn collect_matches(matcher: &LineMatcher, lines: &[&str], limit: usize) -> (Vec<usize>, bool) {
    let mut indices = Vec::new();
    let mut truncated = false;
    for (index, line) in lines.iter().enumerate() {
        if matcher.matches(line) {
            if indices.len() < limit {
                indices.push(index);
            } else {
                truncated = true;
            }
        }
    }
    (indices, truncated)
}

fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    for (offset, byte) in text.bytes().enumerate() {
        if byte == b'\n' && offset + 1 < text.len() {
            starts.push(offset + 1);
        }
    }
    starts
}

fn line_at(starts: &[usize], offset: usize) -> usize {
    match starts.binary_search(&offset) {
        Ok(index) => index + 1,
        Err(index) => index.max(1),
    }
}

/// Audit every symbol in `slice_ranges`. Rust explains each slice locally so
/// qualified modules and tests keep the one-pass cost; other readers share
/// their existing audit.
fn symbol_audit(
    language: Language,
    source: &str,
    slice_ranges: &std::collections::BTreeMap<String, (usize, usize)>,
) -> Vec<code_reader::FunctionAudit> {
    if language != Language::Rust {
        return code_reader::audit(language, source);
    }
    let starts = line_starts(source);
    slice_ranges
        .iter()
        .map(|(name, (start, end))| {
            let slice = source.get(*start..*end).unwrap_or("");
            let local = name.rsplit(['.', ':']).next().unwrap_or(name);
            let sentence = code_reader::explain(language, slice, local);
            let outcome = match &sentence {
                Ok(text) => Ok(code_reader::contract_line(language, slice, local, text)),
                Err(reason) => Err(reason.clone()),
            };
            code_reader::FunctionAudit {
                name: name.clone(),
                line: line_at(&starts, *start),
                sentence,
                outcome,
            }
        })
        .collect()
}

#[derive(Clone, Debug)]
struct DocSection {
    title: String,
    level: usize,
    start: usize,
    end: usize,
    purpose: Option<String>,
}

/// First sentence of prose, collapsed and capped to 80 chars.
fn first_sentence(text: &str) -> Option<String> {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed
        .trim()
        .trim_matches(['"', '\'', '`', '-', '*', '#', '>', ' ']);
    if trimmed.len() < 3 {
        return None;
    }
    let mut end = trimmed.len();
    if let Some(pos) = trimmed.find(". ").or_else(|| trimmed.find("? "))
        && pos >= 4
    {
        end = pos;
    }
    let sentence = trimmed[..end].trim_end_matches(['.', '?', '!']).trim();
    if sentence.is_empty() {
        return None;
    }
    Some(truncate(sentence, 80))
}

/// First sentence of the contiguous doc comment immediately above `start_line`
/// (1-based). Handles Rust `///`, `/ ** ... * /`, `//`, and `#` comment styles.
fn comment_purpose_above(lines: &[&str], start_line: usize) -> Option<String> {
    let mut collected: Vec<String> = Vec::new();
    let mut idx = start_line.saturating_sub(2);
    let mut steps = 0usize;
    while let Some(line) = lines.get(idx) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if trimmed.starts_with("#[") {
            if idx == 0 {
                break;
            }
            idx -= 1;
            steps += 1;
            if steps > 12 {
                break;
            }
            continue;
        }
        let clean = if let Some(rest) = trimmed.strip_prefix("///") {
            rest.trim()
        } else if let Some(rest) = trimmed.strip_prefix("//!") {
            rest.trim()
        } else if let Some(rest) = trimmed.strip_prefix("/**") {
            rest.trim().trim_end_matches("*/").trim()
        } else if let Some(rest) = trimmed.strip_prefix("//") {
            rest.trim()
        } else if let Some(rest) = trimmed.strip_prefix('*') {
            rest.trim().trim_end_matches("*/").trim()
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            rest.trim()
        } else if trimmed.starts_with("/*") {
            ""
        } else {
            break;
        };
        if !clean.is_empty() && !clean.starts_with('@') {
            collected.push(clean.to_string());
        }
        if trimmed.starts_with("/*") || idx == 0 {
            break;
        }
        idx -= 1;
        steps += 1;
        if steps > 12 {
            break;
        }
    }
    collected.reverse();
    first_sentence(&collected.join(" "))
}

/// Deterministic short purpose phrase derived from the body's control steps.
fn control_steps_purpose(body: &str) -> Option<String> {
    let mut phrases: Vec<&'static str> = Vec::new();
    let mut push = |phrase: &'static str| {
        if !phrases.contains(&phrase) {
            phrases.push(phrase);
        }
    };
    let has_guard = (body.contains("if ") || body.contains("match "))
        && (body.contains("return Err(")
            || body.contains("return None")
            || body.contains("continue")
            || body.contains("break")
            || body.contains("?;"));
    if has_guard {
        push("guards input");
    }
    if body.contains("read_to_string")
        || body.contains("fs::read")
        || body.contains("File::open")
        || body.contains("open(")
    {
        push("reads source");
    }
    if body.contains("fs::write")
        || body.contains("File::create")
        || body.contains("write_all")
        || body.contains("fs::copy")
    {
        push("writes output");
    }
    if body.contains("fs::rename") || body.contains(".rename(") {
        push("renames atomically");
    }
    if body.contains(".parse")
        || body.contains("from_str")
        || body.contains("serde_json::from")
        || body.contains("serde_json::to")
    {
        push("parses value");
    }
    if body.contains("for ")
        || body.contains("while ")
        || body.contains("loop ")
        || body.contains("loop{")
    {
        push("iterates items");
    }
    if body.contains("match ") {
        push("dispatches");
    }
    if body.contains(".insert(") || body.contains(".push(") || body.contains("extend(") {
        push("accumulates results");
    }
    if body.contains("map_err(") || body.contains("?;") {
        push("propagates errors");
    }
    phrases.truncate(3);
    if phrases.is_empty() {
        None
    } else {
        Some(phrases.join(", "))
    }
}

fn call_target_re() -> Option<&'static regex::Regex> {
    static RE: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    RE.get_or_init(|| {
        regex::Regex::new(r"\b([A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*)\s*\(").ok()
    })
    .as_ref()
}

fn identifier_words(name: &str) -> Vec<String> {
    let bare = name.rsplit([':', '.']).next().unwrap_or(name);
    let mut words = Vec::new();
    for part in bare.split('_') {
        let chars: Vec<char> = part.chars().collect();
        let mut start = 0usize;
        for index in 1..=chars.len() {
            let boundary = index == chars.len()
                || (chars[index].is_uppercase()
                    && (chars[index - 1].is_lowercase()
                        || chars[index - 1].is_ascii_digit()
                        || (index + 1 < chars.len() && chars[index + 1].is_lowercase())));
            if boundary {
                let word = chars[start..index]
                    .iter()
                    .collect::<String>()
                    .to_ascii_lowercase();
                if !word.is_empty() {
                    words.push(word);
                }
                start = index;
            }
        }
    }
    words
}

fn purpose_action(words: &[String]) -> Option<(&'static str, String)> {
    let first = words.first()?.as_str();
    let rest = || words[1..].join(" ");
    let action = match first {
        "get" | "fetch" => Some(("fetches", rest())),
        "load" | "open" => Some(("loads", rest())),
        "read" => Some(("reads", rest())),
        "save" | "write" | "store" | "persist" => Some(("saves", rest())),
        "build" | "make" | "create" | "new" | "spawn" | "construct" => Some(("builds", rest())),
        "generate" | "gen" => Some(("generates", rest())),
        "render" | "draw" => Some(("renders", rest())),
        "parse" | "decode" | "deserialize" => Some(("parses", rest())),
        "format" | "encode" | "serialize" => Some(("formats", rest())),
        "is" | "has" | "can" | "should" | "check" | "validate" | "valid" => {
            Some(("checks", rest()))
        }
        "count" => Some(("counts", rest())),
        "find" | "search" | "lookup" | "locate" => Some(("finds", rest())),
        "filter" | "select" => Some(("filters", rest())),
        "sort" | "order" => Some(("sorts", rest())),
        "compute" | "calc" | "calculate" => Some(("computes", rest())),
        "update" | "set" | "change" | "modify" => Some(("updates", rest())),
        "remove" | "delete" | "drop" | "clear" => Some(("removes", rest())),
        "add" | "push" | "insert" | "append" => Some(("adds", rest())),
        "reset" => Some(("resets", rest())),
        "run" | "start" | "spin" | "loop" | "tick" | "step" => Some(("runs", rest())),
        "handle" | "process" | "dispatch" => Some(("handles", rest())),
        "explain" | "describe" => Some(("explains", rest())),
        "query" => Some(("queries", rest())),
        "main" => Some(("runs", "the program".to_string())),
        _ => None,
    };
    if action.is_some() {
        return action;
    }
    if words.len() > 1
        && let Some(last) = words.last()
        && matches!(last.as_str(), "count" | "total" | "sum" | "size" | "length")
    {
        return Some(("computes", words.join(" ")));
    }
    None
}

fn body_call_targets(body: &str, own: &str) -> Vec<String> {
    const GENERIC: &[&str] = &[
        "iter",
        "into_iter",
        "map",
        "map_err",
        "and_then",
        "or_else",
        "ok_or",
        "ok_or_else",
        "filter",
        "filter_map",
        "fold",
        "collect",
        "reduce",
        "sum",
        "count",
        "len",
        "is_empty",
        "clone",
        "cloned",
        "copied",
        "to_string",
        "as_str",
        "as_ref",
        "unwrap",
        "unwrap_or",
        "unwrap_or_default",
        "expect",
        "ok",
        "err",
        "push",
        "pop",
        "insert",
        "remove",
        "get",
        "extend",
        "contains",
        "parse",
        "format",
        "println",
        "print",
        "eprintln",
        "write",
        "writeln",
        "read",
        "open",
        "create",
        "metadata",
        "modified",
        "split",
        "split_whitespace",
        "trim",
        "join",
        "replace",
        "starts_with",
        "ends_with",
        "Some",
        "Ok",
        "Err",
        "Vec",
        "String",
        "Option",
        "Result",
        "assert",
        "assert_eq",
        "panic",
        "todo",
        "unimplemented",
        "dbg",
    ];
    let Some(re) = call_target_re() else {
        return Vec::new();
    };
    let own_bare = own.rsplit("::").next().unwrap_or(own);
    let mut targets: Vec<String> = Vec::new();
    for capture in re.captures_iter(body) {
        let target = capture[1].trim();
        let bare = target.rsplit("::").next().unwrap_or(target);
        if bare == own_bare || matches!(bare, "self" | "Self") || GENERIC.contains(&bare) {
            continue;
        }
        if !targets.iter().any(|seen| seen == target) {
            targets.push(target.to_string());
        }
        if targets.len() >= 2 {
            break;
        }
    }
    targets
}

fn summary_return_type(summary: &str) -> Option<String> {
    let rest = summary.split("returns ").nth(1)?;
    let raw = rest.split([';', ',']).next()?.trim().trim_matches('`');
    if raw.is_empty()
        || matches!(
            raw,
            "nothing" | "a value" | "the result" | "its return kind is undeclared"
        )
    {
        return None;
    }
    Some(raw.to_string())
}

fn capitalize_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn body_intent_purpose(name: &str, body: &str, summary: &str) -> Option<String> {
    let words = identifier_words(name);
    if words.is_empty() {
        return None;
    }
    let action = purpose_action(&words);
    let mut object = action
        .as_ref()
        .map(|(_, object)| object.clone())
        .unwrap_or_else(|| words.join(" "));
    let callees = body_call_targets(body, name);
    let has_read = body.contains("read_to_string")
        || body.contains("fs::read")
        || body.contains("File::open")
        || body.contains("open(");
    let has_write = body.contains("fs::write")
        || body.contains("File::create")
        || body.contains("write_all")
        || body.contains("fs::copy");
    let verb = action.as_ref().map(|(verb, _)| *verb).unwrap_or_else(|| {
        if body.contains(".count()") || body.contains(".len()") {
            "counts"
        } else if body.contains(".sum()") || body.contains(".fold(") {
            "computes"
        } else if has_read {
            "loads"
        } else if has_write {
            "saves"
        } else if !callees.is_empty() {
            "produces"
        } else if body.contains("if ") || body.contains("match ") {
            "checks"
        } else {
            "provides"
        }
    });
    let return_type = summary_return_type(summary);
    if object.is_empty() {
        object = match verb {
            "builds" | "computes" => return_type
                .as_ref()
                .map(|kind| format!("a `{kind}`"))
                .unwrap_or_else(|| "a value".to_string()),
            "queries" => "data".to_string(),
            "runs" => "the task".to_string(),
            "checks" => "the condition".to_string(),
            _ => callees
                .first()
                .map(|callee| format!("`{callee}()`"))
                .or_else(|| return_type.map(|kind| format!("a `{kind}`")))
                .unwrap_or_else(|| "the result".to_string()),
        };
    }
    let mut purpose = format!("{verb} {object}");
    if !callees.is_empty() {
        let shown = callees
            .iter()
            .map(|callee| format!("`{callee}()`"))
            .collect::<Vec<_>>()
            .join(", ");
        if !purpose.contains(&callees[0]) {
            purpose.push_str(&format!(" via {shown}"));
        }
    } else if action.is_some() {
        if matches!(verb, "loads" | "reads") && has_read && !object.contains("disk") {
            purpose.push_str(" from disk");
        } else if verb == "saves" && has_write && !object.contains("disk") {
            purpose.push_str(" to disk");
        }
    }
    Some(truncate(&purpose, 80))
}

/// Reuse the code reader's `explain` sentence (the same sentence `summarize`
/// projects) when it is already a compact purpose, not a signature line.
fn explanation_purpose(sentence: &str, name: &str, body: &str, summary: &str) -> Option<String> {
    let bare = name.rsplit([':', '.']).next().unwrap_or(name);
    let mut text = sentence.trim();
    for prefix in [
        format!("`{name}` "),
        format!("`{bare}` "),
        format!("{name} "),
        format!("{bare} "),
    ] {
        if let Some(rest) = text.strip_prefix(&prefix) {
            text = rest.trim();
            break;
        }
    }
    let text = text.trim_end_matches('.');
    if text.is_empty() || text.len() > 80 || text.contains('{') || text.contains(';') {
        return None;
    }
    let rest = text.strip_prefix("returns ")?;
    let expr = rest.trim();
    let bare_expr = expr.trim_matches('`');
    if summary_return_type(summary).as_deref() == Some(bare_expr) {
        return None;
    }
    let looks_like_simple_call = bare_expr.ends_with(')')
        && !bare_expr.contains(char::is_whitespace)
        && !bare_expr.contains('=')
        && !bare_expr.contains('?');
    if looks_like_simple_call && let Some(purpose) = body_intent_purpose(name, body, summary) {
        return Some(purpose);
    }
    let prose_like = expr.starts_with("the ")
        || expr.starts_with("a ")
        || expr.starts_with("an ")
        || expr.starts_with("whether ")
        || expr.starts_with("its ");
    if prose_like {
        Some(capitalize_first(&truncate(text, 80)))
    } else {
        None
    }
}

fn symbol_purpose(
    lines: &[&str],
    start_line: usize,
    end_line: usize,
    name: &str,
    summary: &str,
    sentence: Option<&str>,
) -> String {
    if let Some(purpose) = comment_purpose_above(lines, start_line) {
        return purpose;
    }
    let start = start_line.saturating_sub(1).min(lines.len());
    let end = end_line.min(lines.len()).max(start);
    let body = lines[start..end].join("\n");
    if let Some(sentence) = sentence
        && let Some(purpose) = explanation_purpose(sentence, name, &body, summary)
    {
        return purpose;
    }
    if let Some(purpose) = body_intent_purpose(name, &body, summary) {
        return purpose;
    }
    if let Some(purpose) = control_steps_purpose(&body) {
        return truncate(&purpose, 80);
    }
    let words = identifier_words(name).join(" ");
    if !words.is_empty() {
        truncate(&format!("handles {words}"), 80)
    } else {
        "function".to_string()
    }
}

fn strip_html_tags(line: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in line.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn html_heading_re() -> Option<&'static regex::Regex> {
    static RE: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(?i)<h([1-6])[^>]*>(.*?)</h[1-6]>").ok())
        .as_ref()
}

fn json_key_re() -> Option<&'static regex::Regex> {
    static RE: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r#"^(\s*)"([^"]+)"\s*:"#).ok())
        .as_ref()
}

fn first_content_purpose(lines: &[&str], start: usize, end: usize) -> Option<String> {
    let s = start.min(lines.len());
    let e = end.min(lines.len());
    for line in lines.get(s..e).unwrap_or(&[]) {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('|')
            || trimmed.starts_with("```")
            || trimmed.starts_with('#')
            || trimmed.starts_with("//")
            || trimmed.starts_with("/*")
            || trimmed.starts_with('*')
        {
            continue;
        }
        let cleaned = strip_html_tags(trimmed);
        let cleaned = cleaned.trim_start_matches(['-', '*', '>', ' ']).trim();
        if cleaned.len() >= 3
            && let Some(purpose) = first_sentence(cleaned)
        {
            return Some(purpose);
        }
    }
    None
}

fn plain_paragraph_sections(lines: &[&str], _text: &str) -> Vec<DocSection> {
    let mut sections = Vec::new();
    let mut start: Option<usize> = None;
    let mut push_section = |start_line: usize, end_line: usize| {
        if sections.len() >= 200 {
            return;
        }
        let purpose = first_content_purpose(lines, start_line - 1, end_line);
        sections.push(DocSection {
            title: format!("paragraph {}", sections.len() + 1),
            level: 1,
            start: start_line,
            end: end_line,
            purpose,
        });
    };
    for (idx, line) in lines.iter().enumerate() {
        let line_no = idx + 1;
        if line.trim().is_empty() {
            if let Some(s) = start.take() {
                push_section(s, line_no.saturating_sub(1));
            }
        } else if start.is_none() {
            start = Some(line_no);
        }
    }
    if let Some(s) = start {
        push_section(s, lines.len());
    }
    sections
}

fn json_value_preview(value: &Value) -> Option<String> {
    match value {
        Value::Null => Some("null".to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) => first_sentence(s),
        Value::Array(items) => Some(format!("array of {} item(s)", items.len())),
        Value::Object(map) => {
            let keys: Vec<&str> = map.keys().take(4).map(String::as_str).collect();
            Some(truncate(
                &format!("object with keys: {}", keys.join(", ")),
                80,
            ))
        }
    }
}

fn json_sections(text: &str) -> Vec<DocSection> {
    let lines: Vec<&str> = text.lines().collect();
    let total = lines.len();
    let Some(re) = json_key_re() else {
        return Vec::new();
    };
    let parsed: Option<Value> = serde_json::from_str(text).ok();
    let mut found: Vec<(usize, String, usize)> = Vec::new();
    for (idx, line) in lines.iter().enumerate() {
        if let Some(cap) = re.captures(line) {
            found.push((cap[1].len(), cap[2].to_string(), idx + 1));
        }
    }
    if found.is_empty() {
        return Vec::new();
    }
    let min_indent = found
        .iter()
        .map(|(indent, _, _)| *indent)
        .min()
        .unwrap_or(0);
    let keys: Vec<(String, usize)> = found
        .into_iter()
        .filter(|(indent, _, _)| *indent == min_indent)
        .map(|(_, key, line)| (key, line))
        .collect();
    let mut sections = Vec::new();
    for (idx, (key, start)) in keys.iter().enumerate() {
        let end = keys
            .get(idx + 1)
            .map(|(_, next)| next.saturating_sub(1))
            .unwrap_or(total);
        let purpose = parsed
            .as_ref()
            .and_then(|value| value.get(key))
            .and_then(json_value_preview);
        sections.push(DocSection {
            title: key.clone(),
            level: 1,
            start: *start,
            end,
            purpose,
        });
    }
    sections
}

fn doc_sections(path: &Path, text: &str) -> Vec<DocSection> {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let lines: Vec<&str> = text.lines().collect();
    let total = lines.len();
    match ext.as_str() {
        "md" | "markdown" => {
            let headings = doc_outline::outline(text).markdown_headings;
            if headings.is_empty() {
                return plain_paragraph_sections(&lines, text);
            }
            let mut sections = Vec::new();
            for (idx, heading) in headings.iter().enumerate() {
                let end = headings
                    .get(idx + 1)
                    .map(|next| next.line.saturating_sub(1))
                    .unwrap_or(total);
                let purpose = first_content_purpose(&lines, heading.line, end);
                sections.push(DocSection {
                    title: heading.title.clone(),
                    level: heading.level,
                    start: heading.line,
                    end,
                    purpose,
                });
            }
            sections
        }
        "html" | "htm" => {
            let mut headings: Vec<(usize, String, usize)> = Vec::new();
            if let Some(re) = html_heading_re() {
                for (idx, line) in lines.iter().enumerate() {
                    for cap in re.captures_iter(line) {
                        let level = cap[1].parse::<usize>().unwrap_or(1);
                        let title = strip_html_tags(&cap[2]);
                        if !title.is_empty() {
                            headings.push((level, title, idx + 1));
                        }
                    }
                }
            }
            if headings.is_empty() {
                return plain_paragraph_sections(&lines, text);
            }
            let mut sections = Vec::new();
            for (idx, (level, title, line)) in headings.iter().enumerate() {
                let end = headings
                    .get(idx + 1)
                    .map(|(_, _, next)| next.saturating_sub(1))
                    .unwrap_or(total);
                let purpose = first_content_purpose(&lines, *line, end);
                sections.push(DocSection {
                    title: title.clone(),
                    level: *level,
                    start: *line,
                    end,
                    purpose,
                });
            }
            sections
        }
        "json" => json_sections(text),
        "txt" | "text" | "rst" | "adoc" => plain_paragraph_sections(&lines, text),
        _ => Vec::new(),
    }
}

fn split_prompt_tokens(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut has_token = false;
    for ch in input.chars() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
            has_token = true;
        } else if ch.is_whitespace() {
            if has_token || !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
                has_token = false;
            }
        } else {
            current.push(ch);
            has_token = true;
        }
    }
    if has_token || !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn looks_like_grep_path(token: &str) -> bool {
    let trimmed = token.trim_matches(['`', '"', '\'']);
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return false;
    }
    trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('.')
}

fn grep_prompt_stopword(token: &str) -> bool {
    matches!(
        token
            .trim_matches(['`', '"', '\''])
            .to_ascii_lowercase()
            .as_str(),
        "a" | "an"
            | "the"
            | "to"
            | "of"
            | "on"
            | "at"
            | "by"
            | "with"
            | "from"
            | "for"
            | "what"
            | "which"
            | "how"
            | "why"
            | "who"
            | "where"
            | "when"
            | "does"
            | "do"
            | "is"
            | "are"
    )
}

fn looks_like_grep_target(token: &str) -> bool {
    let trimmed = token.trim_matches(['`', '"', '\'']);
    !(trimmed.is_empty()
        || trimmed.starts_with('-')
        || grep_prompt_stopword(trimmed)
        || !(looks_like_grep_path(trimmed)
            || trimmed
                .chars()
                .all(|ch| ch.is_alphanumeric() || matches!(ch, '_' | '-' | '~'))))
}

/// Parse CLI-style grep prompts `grep|search|find <pattern> [path] [flags]`
/// into the same `(pattern, GrepOptions)` used by `rheo grep`. Returns `None`
/// for natural-language prompts (e.g. `find an API to write a file`) so existing
/// routing is preserved.
pub fn parse_grep_prompt(prompt: &str) -> Option<(String, GrepOptions)> {
    let (positionals, mut options) = grep_prompt_positionals(prompt)?;
    let pattern = positionals.first()?.clone();
    if pattern.trim().is_empty() {
        return None;
    }
    match positionals.as_slice() {
        [_] => Some((pattern, options)),
        [_, middle, path] if middle.eq_ignore_ascii_case("in") => {
            if !looks_like_grep_target(path) {
                return None;
            }
            options.path = Some(path.clone());
            Some((pattern, options))
        }
        [_, path] if !grep_prompt_stopword(&pattern) && looks_like_grep_target(path) => {
            options.path = Some(path.clone());
            Some((pattern, options))
        }
        _ => None,
    }
}

/// Root-aware grep prompt parser: a two-word natural query whose last word is
/// not an existing path under `root` is the search phrase, not a missing file
/// (`find retry budget` searches for `retry budget`, while `find total in
/// docs/guide.md` still targets the path).
pub fn parse_grep_prompt_at(prompt: &str, root: &Path) -> Option<(String, GrepOptions)> {
    let (positionals, mut options) = grep_prompt_positionals(prompt)?;
    let pattern = positionals.first()?.clone();
    if pattern.trim().is_empty() {
        return None;
    }
    match positionals.as_slice() {
        [_] => Some((pattern, options)),
        [_, middle, path] if middle.eq_ignore_ascii_case("in") => {
            if !looks_like_grep_target(path) {
                return None;
            }
            options.path = Some(path.clone());
            Some((pattern, options))
        }
        [pattern, path] if !grep_prompt_stopword(pattern) && looks_like_grep_target(path) => {
            let path_like = looks_like_grep_path(path) || root.join(path).exists();
            if path_like {
                options.path = Some(path.clone());
                Some((pattern.clone(), options))
            } else {
                Some((positionals.join(" "), options))
            }
        }
        _ => None,
    }
}

fn grep_prompt_positionals(prompt: &str) -> Option<(Vec<String>, GrepOptions)> {
    let trimmed = prompt.trim();
    let lower = trimmed.to_ascii_lowercase();
    let offset = if lower.starts_with("grep ") {
        5
    } else if lower.starts_with("search ") {
        7
    } else if lower.starts_with("find ") {
        5
    } else {
        return None;
    };
    let rest = trimmed.get(offset..)?.trim();
    if rest.is_empty() {
        return None;
    }
    let tokens = split_prompt_tokens(rest);
    let mut options = GrepOptions::default();
    let mut positionals: Vec<String> = Vec::new();
    let mut idx = 0usize;
    let mut tokens = tokens.as_slice();
    if tokens.len() > 1 && tokens[0].eq_ignore_ascii_case("for") {
        tokens = &tokens[1..];
    }
    while idx < tokens.len() {
        match tokens[idx].as_str() {
            "-i" | "--ignore-case" => options.ignore_case = true,
            "--regex" => options.regex = true,
            "-C" | "--context" => {
                idx += 1;
                options.context_lines = tokens.get(idx)?.parse::<usize>().ok()?.min(3);
            }
            "--limit" => {
                idx += 1;
                options.limit = tokens.get(idx)?.parse::<usize>().ok()?;
            }
            "--max-total" | "--max-total-matches" => {
                idx += 1;
                options.max_total_matches = tokens.get(idx)?.parse::<usize>().ok()?;
            }
            other if other.starts_with('-') && other.len() > 1 => return None,
            other => positionals.push(other.to_string()),
        }
        idx += 1;
    }
    Some((positionals, options))
}

/// Whether `raw` names an existing target or path-like target worth reading.
pub fn looks_like_read_target(root: &Path, raw: &str) -> bool {
    let path = raw.trim().trim_matches(['"', '\'']);
    if path.is_empty() || path.starts_with("rheo://") || path.starts_with("library://") {
        return false;
    }
    let candidate = Path::new(path);
    let joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        root.join(candidate)
    };
    joined.exists() || path.contains('/') || path.contains('\\') || path.contains('.')
}

/// Parse `read|show|cat <path>` prompts into one workspace path shared by
/// CLI `ask`, MCP `ask`, and the OpenAI service.
pub fn parse_read_prompt(prompt: &str, root: &Path) -> Option<String> {
    let trimmed = prompt.trim();
    let lower = trimmed.to_ascii_lowercase();
    let offset = if lower.starts_with("read ") || lower.starts_with("show ") {
        5
    } else if lower.starts_with("cat ") {
        4
    } else {
        return None;
    };
    let rest = trimmed.get(offset..)?.trim();
    let tokens = split_prompt_tokens(rest);
    if tokens.len() != 1 {
        return None;
    }
    let path = tokens[0].trim_matches(['`', '"', '\'']);
    looks_like_read_target(root, path).then(|| path.to_string())
}

/// One-pass function byte ranges for grep. This deliberately avoids the full
/// explainer/check pass: a grep only needs the enclosing name, span, and a
/// cheap first-line summary, not a semantic contract for every function in
/// every matching file.
fn function_ranges(language: Language, text: &str) -> Vec<(String, usize, usize, String)> {
    let slices = code_reader::reader(language).symbol_slices(text);
    let starts = line_starts(text);
    slices
        .into_iter()
        .map(|(name, start, end)| {
            let first_line = text
                .get(start..end)
                .and_then(|slice| slice.lines().next())
                .unwrap_or("")
                .trim();
            (
                name,
                line_at(&starts, start),
                line_at(&starts, end.saturating_sub(1)),
                truncate(first_line, 160),
            )
        })
        .collect()
}

/// Search files under the root and group matches by enclosing symbol/section.
/// When ripgrep is installed, `rg -l` finds candidate files first; only those
/// files are read and structurally analyzed. Otherwise the bounded walker is
/// the fallback; both paths produce the same report shape.
pub fn grep_report(root: &Path, pattern: &str, options: &GrepOptions) -> Result<Value, String> {
    let root = canonical_root(root)?;
    let mut file_cache = std::collections::BTreeMap::new();
    grep_report_with_cache(&root, pattern, options, &mut file_cache, false)
}

/// Search files strictly under `root` and group matches by enclosing symbol/section.
pub fn grep_report_confined(
    root: &Path,
    pattern: &str,
    options: &GrepOptions,
) -> Result<Value, String> {
    let root = canonical_root(root)?;
    let mut file_cache = std::collections::BTreeMap::new();
    grep_report_with_cache(&root, pattern, options, &mut file_cache, true)
}

/// Run multiple grep patterns/scopes in one call, sharing cached file bytes per
/// canonical path and isolating individual query errors.
pub fn grep_batch_report(root: &Path, items: &[GrepBatchItem]) -> Result<Value, String> {
    grep_batch_report_inner(root, items, false)
}

/// Run multiple grep patterns/scopes strictly confined to `root`.
pub fn grep_batch_report_confined(root: &Path, items: &[GrepBatchItem]) -> Result<Value, String> {
    grep_batch_report_inner(root, items, true)
}

fn grep_batch_report_inner(
    root: &Path,
    items: &[GrepBatchItem],
    confined: bool,
) -> Result<Value, String> {
    if items.is_empty() {
        return Err("`greps` (or `patterns`) must contain at least one item".to_string());
    }
    if items.len() > MAX_BATCH_GREPS {
        return Err(format!(
            "batch grep accepts at most {MAX_BATCH_GREPS} items per call (got {})",
            items.len()
        ));
    }
    let root = canonical_root(root)?;
    let mut file_cache: std::collections::BTreeMap<PathBuf, String> =
        std::collections::BTreeMap::new();
    let mut results = Vec::with_capacity(items.len());
    let mut ok_count = 0usize;
    let mut error_count = 0usize;
    let mut total_matches = 0usize;
    for item in items {
        let options = GrepOptions {
            path: item.path.clone(),
            regex: item.regex,
            ignore_case: item.ignore_case,
            limit: item.limit,
            max_total_matches: item.max_total_matches,
            context_lines: item.context_lines,
        };
        match grep_report_with_cache(&root, &item.pattern, &options, &mut file_cache, confined) {
            Ok(report) => {
                total_matches += report["total_matches"].as_u64().unwrap_or(0) as usize;
                ok_count += 1;
                results.push(report);
            }
            Err(error) => {
                error_count += 1;
                results.push(json!({
                    "status": "error",
                    "pattern": item.pattern,
                    "path": item.path,
                    "error": error,
                }));
            }
        }
    }
    let status = if error_count == 0 {
        "ok"
    } else if ok_count == 0 {
        "error"
    } else {
        "partial"
    };
    Ok(json!({
        "status": status,
        "batch": true,
        "root": root.display().to_string(),
        "count": items.len(),
        "ok": ok_count,
        "errors": error_count,
        "total_matches": total_matches,
        "results": results,
    }))
}

fn grep_report_with_cache(
    root: &Path,
    pattern: &str,
    options: &GrepOptions,
    file_cache: &mut std::collections::BTreeMap<PathBuf, String>,
    confined: bool,
) -> Result<Value, String> {
    let matcher = LineMatcher::compile(pattern, options.regex, options.ignore_case)?;
    let limit = options.limit.clamp(1, 200);
    let max_total = options.max_total_matches.clamp(1, MAX_TOTAL_MATCHES_CAP);
    let scope = match options.path.as_deref() {
        Some(path) => resolve_path_for(root, path, confined)?,
        None => root.to_path_buf(),
    };
    let scope_label = relative(root, &scope);
    let (candidates, engine) = candidate_files(root, &scope, pattern, options)?;
    let mut total = 0usize;
    let mut truncated = candidates.len() >= MAX_GREP_FILES;
    let mut capped_total = false;
    let mut files = Vec::new();
    let mut impacts = Vec::new();
    for path in candidates {
        if total >= max_total {
            truncated = true;
            capped_total = true;
            break;
        }
        let text = if let Some(cached) = file_cache.get(&path) {
            cached.clone()
        } else {
            let Ok(metadata) = std::fs::metadata(&path) else {
                continue;
            };
            if metadata.len() > MAX_GREP_FILE_BYTES {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if bytes.contains(&0) {
                continue;
            }
            let Ok(text) = String::from_utf8(bytes) else {
                continue;
            };
            file_cache.insert(path.clone(), text.clone());
            text
        };
        let remaining = max_total.saturating_sub(total);
        let file_limit = limit.min(remaining);
        let lines: Vec<&str> = text.lines().collect();
        let (matched_indices, file_truncated) = collect_matches(&matcher, &lines, file_limit);
        if matched_indices.is_empty() {
            continue;
        }
        if file_truncated && remaining <= limit {
            capped_total = true;
        }
        truncated |= file_truncated;
        let adapter = code_reader::adapter_for(&path);
        let language = adapter.and_then(|adapter| adapter.language);
        let sections = doc_sections(&path, &text);
        let ranges = language
            .map(|language| function_ranges(language, &text))
            .unwrap_or_default();
        let mut matches = Vec::new();
        let mut symbols = Vec::new();
        let mut symbol_details: std::collections::BTreeMap<String, (String, Option<String>)> =
            std::collections::BTreeMap::new();
        let mut symbol_purposes: std::collections::BTreeMap<String, String> =
            std::collections::BTreeMap::new();
        for index in matched_indices {
            let line_number = index + 1;
            total += 1;
            let line = lines[index];
            let mut entry = json!({
                "line": line_number,
                "text": truncate(line.trim_end(), 260),
            });
            if let Some((name, start, end, summary)) = ranges
                .iter()
                .filter(|(_, start, end, _)| *start <= line_number && *end >= line_number)
                .max_by_key(|(_, start, _, _)| *start)
            {
                let is_test = *start > 1
                    && lines[start.saturating_sub(3)..*start]
                        .iter()
                        .any(|line| line.contains("#[test]") || line.contains("::test]"));
                let role = if is_test {
                    "test"
                } else if *start == line_number {
                    "definition"
                } else {
                    "reference"
                };
                let (detail, sentence) = symbol_details
                    .entry(name.clone())
                    .or_insert_with(|| {
                        // Explaining a multi-thousand-line function scans its whole
                        // body; grep only needs the enclosing name, span, and a cheap
                        // first-line summary for oversized functions.
                        if (*end).saturating_sub(*start) + 1 > MAX_GREP_EXPLAIN_LINES {
                            return (summary.clone(), None);
                        }
                        let sentence = language
                            .and_then(|language| code_reader::explain(language, &text, name).ok());
                        let detail = language
                            .zip(sentence.as_deref())
                            .map(|(language, sentence)| {
                                code_reader::contract_line(language, &text, name, sentence)
                            })
                            .unwrap_or_else(|| summary.clone());
                        (detail, sentence)
                    })
                    .clone();
                let detail = truncate(&detail, 220);
                let purpose = symbol_purposes
                    .entry(name.clone())
                    .or_insert_with(|| {
                        symbol_purpose(&lines, *start, *end, name, &detail, sentence.as_deref())
                    })
                    .clone();
                entry["role"] = json!(role);
                entry["symbol"] = json!({
                    "name": name,
                    "start_line": start,
                    "end_line": end,
                    "summary": detail,
                    "purpose": purpose,
                    "role": role,
                });
                if !symbols.iter().any(|symbol: &Value| symbol["name"] == *name) {
                    symbols.push(json!({
                        "name": name,
                        "start_line": start,
                        "end_line": end,
                        "summary": detail,
                        "purpose": purpose,
                        "role": role,
                    }));
                }
            } else if let Some(section) = sections
                .iter()
                .filter(|section| section.start <= line_number && line_number <= section.end)
                .max_by_key(|section| section.start)
            {
                entry["role"] = json!("doc");
                let mut section_json = json!({
                    "title": section.title,
                    "level": section.level,
                    "start_line": section.start,
                    "end_line": section.end,
                });
                if let Some(purpose) = &section.purpose {
                    section_json["purpose"] = json!(purpose);
                }
                entry["section"] = section_json;
            } else {
                entry["role"] = json!("reference");
            }
            if options.context_lines > 0 {
                let context: Vec<Value> = (0..lines.len())
                    .filter(|at| {
                        *at + 1 != line_number && at.abs_diff(index) <= options.context_lines
                    })
                    .map(|at| json!({"line": at + 1, "text": truncate(lines[at].trim_end(), 200)}))
                    .collect();
                entry["context"] = Value::Array(context);
            }
            matches.push(entry);
        }
        let relative_path = relative(root, &path);
        let mut insights = vec![json!({
            "kind": "summary",
            "text": if symbols.is_empty() {
                format!("{} match(es) in {}", matches.len(), relative_path)
            } else {
                format!(
                    "{} match(es) in {} function(s): {}",
                    matches.len(),
                    symbols.len(),
                    symbols
                        .iter()
                        .filter_map(|symbol| symbol["name"].as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        })];
        for symbol in &symbols {
            insights.push(json!({
                "kind": "symbol",
                "text": format!(
                    "{} (lines {}-{}): {}",
                    symbol["name"].as_str().unwrap_or("?"),
                    symbol["start_line"],
                    symbol["end_line"],
                    symbol["summary"].as_str().unwrap_or("")
                ),
            }));
        }
        let impact_start = impacts.len();
        for symbol in &mut symbols {
            if impacts.len() >= 3 {
                break;
            }
            let Some(name) = symbol["name"].as_str().map(str::to_string) else {
                continue;
            };
            let start = symbol["start_line"].as_u64().unwrap_or(0) as usize;
            let end = symbol["end_line"].as_u64().unwrap_or(0) as usize;
            let impact = impact_for_symbol(root, &relative_path, &name, Some((start, end)));
            if let Some(object) = symbol.as_object_mut() {
                object.insert("impact".to_string(), impact.clone());
            }
            impacts.push(impact);
        }
        for impact in &impacts[impact_start..] {
            insights.push(json!({
                "kind": "impact",
                "text": format!(
                    "change impact: {} — {}",
                    impact["symbol"].as_str().unwrap_or("?"),
                    impact_summary(impact)
                ),
            }));
        }
        // V22.2: form hints removed from grep; form guidance lives in read/review/generate_code.
        files.push(json!({
            "path": relative_path,
            "kind": classify_kind(&path, adapter),
            "language": language.map(|language| language.name()),
            "matches": matches,
            "insights": insights,
            "symbols": symbols,
        }));
    }
    let mut next = Vec::new();
    let mut seen_ranges = std::collections::BTreeSet::new();
    for file in &files {
        let path = file["path"].as_str().unwrap_or("");
        for symbol in file["symbols"].as_array().into_iter().flatten() {
            let sym_name = symbol["name"].as_str().unwrap_or("symbol");
            let sym_start = symbol["start_line"].as_u64().unwrap_or(0);
            let sym_end = symbol["end_line"].as_u64().unwrap_or(sym_start);
            let (read_start, read_end, why) = if sym_end.saturating_sub(sym_start) > 120 {
                let first_match = file["matches"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|entry| {
                        entry.pointer("/symbol/name").and_then(Value::as_str) == Some(sym_name)
                    })
                    .and_then(|entry| entry["line"].as_u64())
                    .unwrap_or(sym_start);
                let win_start = first_match.saturating_sub(15).max(sym_start).max(1);
                let win_end = (first_match + 25).min(sym_end);
                (
                    win_start,
                    win_end,
                    format!(
                        "read window around match in `{sym_name}` (lines {sym_start}-{sym_end})"
                    ),
                )
            } else {
                (
                    sym_start,
                    sym_end,
                    format!(
                        "read `{sym_name}` ({}) with contract and coverage insight",
                        symbol["role"].as_str().unwrap_or("symbol")
                    ),
                )
            };
            let key = (path.to_string(), read_start, read_end);
            if next.len() >= 3 || !seen_ranges.insert(key.clone()) {
                continue;
            }
            next.push(json!({
                "tool": "read",
                "arguments": {
                    "path": path,
                    "start_line": key.1,
                    "end_line": key.2,
                    "root": root.display().to_string(),
                },
                "why": why,
            }));
        }
        for entry in file["matches"].as_array().into_iter().flatten() {
            if next.len() >= 3 {
                break;
            }
            if let Some(section) = entry.get("section") {
                let start = section["start_line"].as_u64().unwrap_or(1);
                let end = section["end_line"].as_u64().unwrap_or(start);
                let key = (path.to_string(), start, end);
                if seen_ranges.insert(key.clone()) {
                    next.push(json!({
                        "tool": "read",
                        "arguments": {
                            "path": path,
                            "start_line": start,
                            "end_line": end,
                            "root": root.display().to_string(),
                        },
                        "why": format!("read section `{}`", section["title"].as_str().unwrap_or("?")),
                    }));
                }
            }
        }
    }
    let files_count = files.len();
    let mut top_insights = vec![json!({
        "kind": "summary",
        "text": if total == 0 {
            if !options.regex && looks_like_regex(pattern) {
                format!(
                    "no literal matches for `{pattern}` under {scope_label}; pattern looks like a regex (contains '|' or regex syntax) — retry with regex:true or pass `patterns:[...]`"
                )
            } else {
                format!("no matches for `{pattern}` under {scope_label}; try ignore_case, regex, or a broader path")
            }
        } else if capped_total {
            format!("{total} match(es) in {files_count} file(s); capped at max_total_matches={max_total} — retry with max_total_matches:{} (max {MAX_TOTAL_MATCHES_CAP}) or narrow path/pattern", (max_total * 2).min(MAX_TOTAL_MATCHES_CAP))
        } else if truncated {
            format!("{total} match(es) in {files_count} file(s); response capped, narrow the pattern or path")
        } else {
            format!("{total} match(es) in {files_count} file(s) ({engine})")
        }
    })];
    if truncated {
        top_insights.push(json!({
            "kind": "consideration",
            "text": if capped_total {
                format!("results capped at {max_total} total match(es); narrow the scope or raise `max_total_matches` up to {MAX_TOTAL_MATCHES_CAP}")
            } else {
                "results truncated; increase `limit` up to 200 or narrow the scope".to_string()
            }
        }));
    }
    Ok(json!({
        "status": if total == 0 { "empty" } else { "ok" },
        "pattern": pattern,
        "scope": scope_label,
        "root": root.display().to_string(),
        "engine": engine,
        "total_matches": total,
        "truncated": truncated,
        "files": files,
        "impacts": impacts,
        "insights": top_insights,
        "next": next,
    }))
}

fn walk_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if out.len() >= MAX_GREP_FILES {
            return;
        }
        if path.is_dir() {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("");
            if grep_skipped_dir(name) {
                continue;
            }
            walk_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// V21.3: compact language-neutral semantic annotation for a Rust function
/// (receiver access, return effect, up to 2 active matched `code_form`s).
fn rust_semantic_line(
    root: &Path,
    relative_path: &str,
    source: &str,
    focus: Option<&str>,
) -> Option<String> {
    if !relative_path.ends_with(".rs") {
        return None;
    }
    let symbol = focus.map(str::to_string).or_else(|| {
        source.lines().find_map(|line| {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                return None;
            }
            let pos = trimmed.find("fn ")?;
            let rest = &trimmed[pos + 3..];
            let name: String = rest
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                .collect();
            (!name.is_empty()).then_some(name)
        })
    })?;
    let sig = crate::holon_router::parse_rust_signature(relative_path, source, &symbol)?;
    let recv = match sig.receiver_access {
        crate::holon_router::ReceiverAccess::None => "free",
        crate::holon_router::ReceiverAccess::Shared => "shared_recv",
        crate::holon_router::ReceiverAccess::Exclusive => "exclusive_recv",
    };
    let ret = match &sig.return_effect {
        crate::holon_router::ReturnEffect::Value => "value".to_string(),
        crate::holon_router::ReturnEffect::Optional { inner } => format!("optional({inner})"),
        crate::holon_router::ReturnEffect::Fallible { ok, err } => {
            format!("fallible({ok} / {})", err.as_deref().unwrap_or("Err"))
        }
    };
    let mut line = format!("{symbol}: {recv}, {ret}");
    if let Some(dir) = crate::privacy::model_dir_for(Some(root)) {
        let query = format!("{relative_path} {symbol}");
        let forms: Vec<String> = crate::holon_router::match_code_forms(&dir, &query)
            .into_iter()
            .filter(|plan| plan.activity == "active")
            .map(|plan| plan.shape)
            .take(2)
            .collect();
        if !forms.is_empty() {
            line.push_str(&format!(" — forms: {}", forms.join(", ")));
        }
    }
    Some(line)
}

/// Human-readable rendering of a read report for CLI and MCP text content.
pub fn render_read(report: &Value) -> String {
    let mut out = String::new();
    if let Some(content) = report.get("content").and_then(Value::as_str) {
        out.push_str(content);
    }
    if !out.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    let path = report.get("path").and_then(Value::as_str).unwrap_or("?");
    let kind = report.get("kind").and_then(Value::as_str).unwrap_or("file");
    let language = report
        .get("language")
        .and_then(Value::as_str)
        .map(|language| format!(" {language}"))
        .unwrap_or_default();
    let total = report
        .get("line_count")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let span = report.get("span");
    let span_text = span
        .and_then(|span| {
            let start = span.get("start_line")?.as_u64()?;
            let end = span.get("end_line")?.as_u64()?;
            Some(format!("lines {start}-{end} of {total}"))
        })
        .unwrap_or_default();
    let meta_tag = if report.get("meta_only").and_then(Value::as_bool) == Some(true) {
        ", meta_only"
    } else {
        ""
    };
    out.push_str(&format!(
        "\n--- rheo insight: {path} ({kind}{language}, {span_text}{meta_tag}) ---\n"
    ));
    if let Some(hash) = report.get("hash").and_then(Value::as_str) {
        out.push_str(&format!("hash: {hash}\n"));
        let mut map = serde_json::Map::new();
        map.insert(path.to_string(), json!(hash));
        if let Some(hashes) = report.get("function_hashes").and_then(Value::as_object) {
            for (name, digest) in hashes {
                map.insert(format!("{path}:{name}"), digest.clone());
            }
        }
        out.push_str(&format!(
            "expect_hashes: {}\n",
            serde_json::to_string(&Value::Object(map)).unwrap_or_default()
        ));
    }
    if let Some(outline) = report.get("outline").and_then(Value::as_array)
        && !outline.is_empty()
    {
        out.push_str("outline:\n");
        for item in outline.iter().take(12) {
            let line = item.get("line").and_then(Value::as_u64).unwrap_or(0);
            let label = item
                .get("name")
                .or_else(|| item.get("title"))
                .and_then(Value::as_str)
                .unwrap_or("?");
            let detail = item
                .get("summary")
                .and_then(Value::as_str)
                .map(|summary| format!(" — {summary}"))
                .unwrap_or_default();
            out.push_str(&format!("  line {line}: {label}{detail}\n"));
        }
        let shown = outline.len().min(12);
        if outline.len() > shown {
            out.push_str(&format!("  … {} more\n", outline.len() - shown));
        }
    }
    for insight in report
        .get("insights")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let kind = insight
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("info");
        let text = insight.get("text").and_then(Value::as_str).unwrap_or("");
        let line = insight
            .get("line")
            .and_then(Value::as_u64)
            .map(|line| format!(" (line {line})"))
            .unwrap_or_default();
        out.push_str(&format!("- [{kind}]{line} {text}\n"));
    }
    for step in report
        .get("next")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let tool = step.get("tool").and_then(Value::as_str).unwrap_or("tool");
        let args = step.get("arguments").cloned().unwrap_or(Value::Null);
        let why = step.get("why").and_then(Value::as_str).unwrap_or("");
        out.push_str(&format!(
            "next: {tool} {} — {why}\n",
            serde_json::to_string(&args).unwrap_or_default()
        ));
    }
    out
}

/// Human-readable rendering of a batched read report for CLI and MCP text output.
pub fn render_read_batch(report: &Value) -> String {
    let mut out = String::new();
    let results = report
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    for (index, item) in results.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        if item.get("status").and_then(Value::as_str) == Some("error") {
            let path = item.get("path").and_then(Value::as_str).unwrap_or("?");
            let error = item
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("unknown read error");
            out.push_str(&format!(
                "--- rheo read error: {path} ---\nerror: {error}\n"
            ));
        } else {
            out.push_str(&render_read(item));
        }
    }
    let ok = report.get("ok").and_then(Value::as_u64).unwrap_or(0);
    let errors = report.get("errors").and_then(Value::as_u64).unwrap_or(0);
    if results.len() > 1 {
        out.push_str(&format!(
            "\n--- rheo batch read: {ok} ok, {errors} error(s) of {} ---\n",
            results.len()
        ));
        if let Some(hashes) = report.get("expect_hashes").and_then(Value::as_object)
            && !hashes.is_empty()
        {
            out.push_str(&format!(
                "expect_hashes: {}\n",
                serde_json::to_string(&Value::Object(hashes.clone())).unwrap_or_default()
            ));
        }
    }
    out
}

/// Shorten long `mechanism: composes ...` lists in inline grep/outline headers.
fn compact_summary(summary: &str) -> String {
    const MARKER: &str = "mechanism: composes ";
    let Some(idx) = summary.find(MARKER) else {
        return summary.to_string();
    };
    let head = &summary[..idx + MARKER.len()];
    let rest = &summary[idx + MARKER.len()..];
    let items: Vec<&str> = rest.split(", ").collect();
    if items.len() <= 6 {
        return summary.to_string();
    }
    format!(
        "{head}{}, … (+{} more)",
        items[..6].join(", "),
        items.len() - 6
    )
}

/// Human-readable rendering of a grep report for CLI and MCP text content.
fn render_grep_context(
    out: &mut String,
    entry: &Value,
    line: u64,
    before: bool,
    printed: &mut std::collections::BTreeSet<u64>,
) {
    for ctx in entry
        .get("context")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let ctx_line = ctx.get("line").and_then(Value::as_u64).unwrap_or(0);
        if (ctx_line < line) != before || !printed.insert(ctx_line) {
            continue;
        }
        let ctx_text = ctx.get("text").and_then(Value::as_str).unwrap_or("");
        out.push_str(&format!("  {ctx_line}: {ctx_text}\n"));
    }
}

pub fn render_grep(report: &Value) -> String {
    let mut out = String::new();
    for file in report
        .get("files")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let path = file.get("path").and_then(Value::as_str).unwrap_or("?");
        let mut last_group: Option<String> = None;
        let mut printed_context = std::collections::BTreeSet::new();
        for entry in file
            .get("matches")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let line = entry.get("line").and_then(Value::as_u64).unwrap_or(0);
            let text = entry.get("text").and_then(Value::as_str).unwrap_or("");
            if let Some(symbol) = entry.get("symbol") {
                let name = symbol.get("name").and_then(Value::as_str).unwrap_or("?");
                let start = symbol
                    .get("start_line")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let end = symbol.get("end_line").and_then(Value::as_u64).unwrap_or(0);
                let group_key = format!("fn:{name}:{start}-{end}");
                if last_group.as_deref() != Some(group_key.as_str()) {
                    let role = symbol
                        .get("role")
                        .or_else(|| entry.get("role"))
                        .and_then(Value::as_str)
                        .map(|role| format!(" [{role}]"))
                        .unwrap_or_default();
                    let summary = compact_summary(
                        symbol.get("summary").and_then(Value::as_str).unwrap_or(""),
                    );
                    out.push_str(&format!(
                        "{path} :: in {name}{role} (lines {start}-{end}) — {summary}\n"
                    ));
                    if let Some(purpose) = symbol
                        .get("purpose")
                        .and_then(Value::as_str)
                        .filter(|purpose| !purpose.is_empty())
                    {
                        out.push_str(&format!("  purpose: {purpose}\n"));
                    }
                    last_group = Some(group_key);
                }
                render_grep_context(&mut out, entry, line, true, &mut printed_context);
                out.push_str(&format!("  {line}: {text}\n"));
                render_grep_context(&mut out, entry, line, false, &mut printed_context);
            } else if let Some(section) = entry.get("section") {
                let title = section.get("title").and_then(Value::as_str).unwrap_or("?");
                let start = section
                    .get("start_line")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
                let end = section.get("end_line").and_then(Value::as_u64).unwrap_or(0);
                let group_key = format!("sec:{title}:{start}-{end}");
                if last_group.as_deref() != Some(group_key.as_str()) {
                    out.push_str(&format!(
                        "{path} :: in section `{title}` (lines {start}-{end})\n"
                    ));
                    if let Some(purpose) = section
                        .get("purpose")
                        .and_then(Value::as_str)
                        .filter(|purpose| !purpose.is_empty())
                    {
                        out.push_str(&format!("  purpose: {purpose}\n"));
                    }
                    last_group = Some(group_key);
                }
                render_grep_context(&mut out, entry, line, true, &mut printed_context);
                out.push_str(&format!("  {line}: {text}\n"));
                render_grep_context(&mut out, entry, line, false, &mut printed_context);
            } else {
                last_group = None;
                render_grep_context(&mut out, entry, line, true, &mut printed_context);
                out.push_str(&format!("{path}:{line}: {text}\n"));
                render_grep_context(&mut out, entry, line, false, &mut printed_context);
            }
        }
    }
    // V22.3: trimmed footer — no banner, no boilerplate summary on normal hits,
    // no duplicated [symbol]/[impact] insight lines, compressed ambiguous impact.
    let total_matches = report
        .get("total_matches")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let truncated = report
        .get("truncated")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let impacts: Vec<&Value> = report
        .get("impacts")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .collect();
    for impact in impacts {
        let symbol = impact["symbol"].as_str().unwrap_or("?");
        if impact["ambiguous"].as_bool() == Some(true) {
            out.push_str(&format!(
                "impact {symbol}: file-local only (too common for global identifier scan)\n"
            ));
        } else {
            out.push_str(&format!("impact {symbol}: {}\n", impact_summary(impact)));
        }
    }
    for insight in report
        .get("insights")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let kind = insight
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or("info");
        if matches!(kind, "symbol" | "impact") {
            continue;
        }
        if kind == "summary" && total_matches > 0 && !truncated {
            continue;
        }
        let text = insight.get("text").and_then(Value::as_str).unwrap_or("");
        out.push_str(&format!("- [{kind}] {text}\n"));
    }
    for step in report
        .get("next")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let tool = step.get("tool").and_then(Value::as_str).unwrap_or("tool");
        let args = step.get("arguments").cloned().unwrap_or(Value::Null);
        let why = step.get("why").and_then(Value::as_str).unwrap_or("");
        out.push_str(&format!(
            "next: {tool} {} — {why}\n",
            serde_json::to_string(&args).unwrap_or_default()
        ));
    }
    out
}

/// Human-readable rendering of a batched grep report for CLI and MCP text output.
pub fn render_grep_batch(report: &Value) -> String {
    let mut out = String::new();
    let results = report
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    for (index, item) in results.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        if item.get("status").and_then(Value::as_str) == Some("error") {
            let pattern = item.get("pattern").and_then(Value::as_str).unwrap_or("?");
            let error = item
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("unknown grep error");
            out.push_str(&format!(
                "--- rheo grep error: `{pattern}` ---\nerror: {error}\n"
            ));
        } else {
            out.push_str(&render_grep(item));
        }
    }
    if results.len() > 1 {
        let ok = report.get("ok").and_then(Value::as_u64).unwrap_or(0);
        let errors = report.get("errors").and_then(Value::as_u64).unwrap_or(0);
        let total = report
            .get("total_matches")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        out.push_str(&format!(
            "\n--- rheo batch grep: {ok} ok, {errors} error(s) of {} ({total} total matches) ---\n",
            results.len()
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rheo-insight-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    #[test]
    fn read_returns_range_hashes_outline_and_contract_insights() {
        let dir = scratch("read-code");
        let source = "/// Returns the sum of values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\npub fn twice(values: &[i64]) -> i64 {\n    total(values) * 2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sums() { assert_eq!(super::total(&[1, 2]), 3); }\n}\n";
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"insight_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .expect("manifest");
        std::fs::write(dir.join("lib.rs"), source).expect("write");
        let report = read_report(
            &dir,
            "lib.rs",
            &ReadOptions {
                function: Some("total".to_string()),
                ..ReadOptions::default()
            },
        )
        .expect("read");
        assert_eq!(report["kind"], "code");
        assert_eq!(report["language"], "Rust");
        let content = report["content"].as_str().expect("content");
        assert!(content.contains("pub fn total"), "{content}");
        assert!(!content.contains("pub fn twice"), "{content}");
        assert!(
            report["function_hashes"]["total"]
                .as_str()
                .is_some_and(|hash| !hash.is_empty()),
            "{report}"
        );
        assert!(report["hash"].as_str().is_some(), "{report}");
        let insights = report["insights"].as_array().expect("insights");
        assert!(
            insights.iter().any(|row| row["kind"] == "coverage"),
            "{insights:?}"
        );
        assert!(
            insights.iter().any(|row| row["kind"] == "contract"),
            "{insights:?}"
        );
        let text = render_read(&report);
        assert!(text.contains("rheo insight: lib.rs"), "{text}");
        assert!(text.contains("pub fn total"), "{text}");
        let digest = report["function_hashes"]["total"].as_str().expect("hash");
        assert!(
            text.contains(&format!("\"lib.rs:total\":\"{digest}\"")),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_range_focuses_largest_overlap_and_full_file_has_no_focus() {
        let dir = scratch("range-focus");
        let source = "pub fn alpha() -> i64 {\n    1\n}\n\npub fn beta() -> i64 {\n    2\n}\n\npub fn gamma() -> i64 {\n    3\n}\n";
        std::fs::write(dir.join("lib.rs"), source).unwrap();
        let report = read_report(
            &dir,
            "lib.rs",
            &ReadOptions {
                start_line: Some(2),
                end_line: Some(8),
                ..ReadOptions::default()
            },
        )
        .expect("range read");
        assert_eq!(report["impact"]["symbol"], "beta", "{report}");
        let whole = read_report(
            &dir,
            "lib.rs",
            &ReadOptions {
                start_line: Some(1),
                end_line: Some(11),
                ..ReadOptions::default()
            },
        )
        .expect("whole range read");
        assert!(whole["impact"].is_null(), "{whole}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_marks_common_bare_names_as_ambiguous_impact_and_skips_coverage() {
        let dir = scratch("common-impact");
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"common_impact\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/lib.rs"),
            "pub fn validate() -> i64 {\n    1\n}\n",
        )
        .unwrap();
        for index in 0..45 {
            std::fs::write(dir.join(format!("src/other{index}.rs")), "// validate\n").unwrap();
        }
        let report = read_report(
            &dir,
            "src/lib.rs",
            &ReadOptions {
                function: Some("validate".to_string()),
                ..ReadOptions::default()
            },
        )
        .expect("common impact read");
        assert_eq!(report["impact"]["ambiguous"], true, "{report}");
        let insights = report["insights"].as_array().unwrap();
        assert!(
            insights.iter().any(|row| {
                row["kind"] == "impact"
                    && row["text"]
                        .as_str()
                        .is_some_and(|text| text.contains("not symbol-specific"))
            }),
            "{insights:?}"
        );
        assert!(
            !insights.iter().any(|row| row["kind"] == "coverage"),
            "common names have no coverage verdict: {insights:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_outlines_markdown_sections_and_data_keys() {
        let dir = scratch("read-prose");
        std::fs::write(
            dir.join("doc.md"),
            "# Guide\n\nIntro paragraph.\n\n## Install\n\nRun the installer.\n\nSee [missing](missing.md).\n",
        )
        .expect("write");
        let report = read_report(
            &dir,
            "doc.md",
            &ReadOptions {
                start_line: Some(5),
                end_line: Some(7),
                ..ReadOptions::default()
            },
        )
        .expect("read");
        assert_eq!(report["kind"], "prose");
        let outline = report["outline"].as_array().expect("outline");
        assert!(
            outline.iter().any(|row| row["title"] == "Install"),
            "{outline:?}"
        );
        assert!(
            !outline.iter().any(|row| row["title"] == "Guide"),
            "a ranged prose read shows only overlapping sections: {outline:?}"
        );
        let insights = report["insights"].as_array().expect("insights");
        assert!(
            insights.iter().any(|row| row["text"]
                .as_str()
                .is_some_and(|text| text.contains("section `Install`"))),
            "{insights:?}"
        );
        assert!(
            insights.iter().any(|row| row["kind"] == "finding"
                && row["text"]
                    .as_str()
                    .is_some_and(|text| text.contains("missing.md"))),
            "{insights:?}"
        );
        std::fs::write(dir.join("config.json"), "{\"alpha\": 1, \"beta\": 2}\n").expect("write");
        let data = read_report(&dir, "config.json", &ReadOptions::default()).expect("data");
        assert_eq!(data["kind"], "data");
        assert!(
            data["insights"][0]["text"]
                .as_str()
                .is_some_and(|text| text.contains("JSON keys: alpha, beta")),
            "{data}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn grep_groups_matches_by_function_and_section_with_next_reads() {
        let dir = scratch("grep");
        std::fs::write(
            dir.join("lib.rs"),
            "pub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\npub fn twice(values: &[i64]) -> i64 {\n    total(values) * 2\n}\n",
        )
        .expect("write");
        std::fs::write(dir.join("notes.md"), "# Guide\n\nTotal the values.\n").expect("write");
        let report = grep_report(
            &dir,
            "total",
            &GrepOptions {
                regex: true,
                ignore_case: true,
                ..GrepOptions::default()
            },
        )
        .expect("grep");
        assert_eq!(report["status"], "ok");
        assert_eq!(report["total_matches"], 3, "{report}");
        let files = report["files"].as_array().expect("files");
        let source = files
            .iter()
            .find(|file| file["path"] == "lib.rs")
            .expect("lib.rs");
        assert!(
            source["matches"][0]["symbol"]["name"] == "total"
                || source["matches"][0]["symbol"]["name"] == "twice",
            "{source}"
        );
        let prose = files
            .iter()
            .find(|file| file["path"] == "notes.md")
            .expect("notes.md");
        assert_eq!(prose["matches"][0]["section"]["title"], "Guide", "{prose}");
        assert!(
            report["next"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row["tool"] == "read")),
            "{report}"
        );
        assert_eq!(source["matches"][0]["role"], "definition", "{source}");
        assert!(
            source["matches"][0]["symbol"]["summary"]
                .as_str()
                .is_some_and(|summary| summary.contains("takes 1 argument")),
            "{source}"
        );
        let text = render_grep(&report);
        assert!(text.contains("lib.rs :: in total [definition]"), "{text}");
        assert!(text.contains("  1: pub fn total"), "{text}");
        assert!(text.contains("[definition]"), "{text}");
        assert!(text.contains("purpose: Total the values"), "{text}");
        assert!(!text.contains("rheo grep insight"), "{text}");
        assert!(!text.contains("1 match(es) in 1 file(s)"), "{text}");
        assert!(!text.contains("summarize"), "{text}");
        assert!(!text.contains("[summary]"), "{text}");
        assert!(!text.contains("[symbol]"), "{text}");

        let missing = grep_report(&dir, "absent", &GrepOptions::default()).expect("empty");
        assert_eq!(missing["status"], "empty");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn grep_skips_explain_for_very_large_functions() {
        let dir = scratch("grep-large-function");
        let mut source =
            String::from("pub fn needle() -> i64 { 1 }\n\npub fn giant(x: i64) -> i64 {\n");
        for _ in 0..405 {
            source.push_str("    x += 1;\n");
        }
        source.push_str("    x\n}\n");
        std::fs::write(dir.join("lib.rs"), source).expect("write");
        let report = grep_report(
            &dir,
            "needle|giant",
            &GrepOptions {
                regex: true,
                ..GrepOptions::default()
            },
        )
        .expect("grep");
        let file = &report["files"][0];
        let matches = file["matches"].as_array().expect("matches");
        let giant = matches
            .iter()
            .find(|row| row["symbol"]["name"] == "giant")
            .expect("giant");
        assert_eq!(
            giant["symbol"]["summary"], "fn giant(x: i64) -> i64 {",
            "{giant}"
        );
        let needle = matches
            .iter()
            .find(|row| row["symbol"]["name"] == "needle")
            .expect("needle");
        assert!(
            needle["symbol"]["summary"]
                .as_str()
                .is_some_and(|summary| summary.contains("takes no arguments")),
            "{needle}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_and_grep_report_cross_file_change_impact() {
        let dir = scratch("impact");
        std::fs::write(
            dir.join("lib.rs"),
            "pub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\npub fn twice(values: &[i64]) -> i64 {\n    total(values) * 2\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn total_adds() {\n        assert_eq!(super::total(&[1, 2]), 3);\n    }\n}\n",
        )
        .expect("write");
        std::fs::write(dir.join("README.md"), "Call `total` for the sum.\n").expect("write");
        let report = read_report(
            &dir,
            "lib.rs",
            &ReadOptions {
                function: Some("total".to_string()),
                ..ReadOptions::default()
            },
        )
        .expect("read");
        assert_eq!(report["impact"]["symbol"], "total", "{report}");
        assert_eq!(report["impact"]["method"], "identifier-scan", "{report}");
        assert!(
            report["impact"]["counts"]["references"]
                .as_u64()
                .unwrap_or(0)
                >= 1,
            "{report}"
        );
        assert!(
            report["impact"]["counts"]["tests"].as_u64().unwrap_or(0) >= 1,
            "{report}"
        );
        assert!(
            report["impact"]["counts"]["docs"].as_u64().unwrap_or(0) >= 1,
            "{report}"
        );
        let text = render_read(&report);
        assert!(text.contains("change impact: total"), "{text}");
        assert!(
            report["next"]
                .as_array()
                .is_some_and(|rows| rows.iter().any(|row| row["tool"] == "read")),
            "{report}"
        );

        let report = grep_report(&dir, "total", &GrepOptions::default()).expect("grep");
        assert!(
            report["impacts"]
                .as_array()
                .is_some_and(|rows| !rows.is_empty()),
            "{report}"
        );
        let text = render_grep(&report);
        assert!(text.contains("impact total:"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn grep_marks_a_test_function_as_test_on_its_definition_line() {
        let dir = scratch("grep-test-role");
        std::fs::write(
            dir.join("lib.rs"),
            "pub fn total() -> i64 { 1 }\n\n#[test]\nfn total_adds() {\n    assert_eq!(total(), 1);\n}\n",
        )
        .expect("write");
        let report = grep_report(&dir, "total_adds", &GrepOptions::default()).expect("grep");
        let entry = &report["files"][0]["matches"][0];
        assert_eq!(entry["role"], "test", "{report}");
        assert_eq!(entry["symbol"]["role"], "test", "{report}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn grep_uses_ripgrep_when_available_and_keeps_the_same_search_scope() {
        let dir = scratch("grep-engine");
        std::fs::create_dir_all(dir.join("src")).expect("src");
        std::fs::create_dir_all(dir.join("tests")).expect("tests");
        std::fs::create_dir_all(dir.join("target")).expect("target");
        std::fs::write(dir.join("src/a.rs"), "pub fn needle() {}\n").expect("a");
        std::fs::write(dir.join("tests/b.rs"), "fn test_needle() {}\n").expect("b");
        std::fs::write(dir.join("target/skip.rs"), "needle\n").expect("skip");
        let report = grep_report(
            &dir,
            "needle",
            &GrepOptions {
                regex: false,
                ignore_case: false,
                ..GrepOptions::default()
            },
        )
        .expect("grep");
        let paths: Vec<&str> = report["files"]
            .as_array()
            .expect("files")
            .iter()
            .filter_map(|file| file["path"].as_str())
            .collect();
        assert_eq!(paths, vec!["src/a.rs", "tests/b.rs"], "{report}");
        let rg_available = std::process::Command::new("rg")
            .arg("--version")
            .output()
            .is_ok();
        assert_eq!(
            report["engine"],
            if rg_available { "ripgrep" } else { "walk" },
            "{report}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_and_grep_include_qualified_test_and_module_symbols() {
        let dir = scratch("qualified-symbols");
        let source = "pub fn total() -> i64 { 1 }\n\nmod helper {\n    pub fn twice() -> i64 { 2 }\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn total_adds() {\n        assert_eq!(super::total(), 1);\n    }\n}\n";
        std::fs::write(dir.join("lib.rs"), source).expect("write");
        let report = read_report(&dir, "lib.rs", &ReadOptions::default()).expect("read");
        let outline = report["outline"].as_array().expect("outline");
        let names: Vec<&str> = outline
            .iter()
            .filter_map(|row| row["name"].as_str())
            .collect();
        assert!(names.contains(&"tests::total_adds"), "{outline:?}");
        assert!(names.contains(&"helper::twice"), "{outline:?}");
        assert!(
            report["function_hashes"]["tests::total_adds"]
                .as_str()
                .is_some(),
            "{report}"
        );
        assert!(
            report["function_hashes"]["helper::twice"]
                .as_str()
                .is_some(),
            "{report}"
        );
        let focused = read_report(
            &dir,
            "lib.rs",
            &ReadOptions {
                function: Some("tests::total_adds".to_string()),
                ..ReadOptions::default()
            },
        )
        .expect("focused read");
        assert!(
            focused["content"]
                .as_str()
                .unwrap_or("")
                .contains("assert_eq!(super::total(), 1)"),
            "{focused}"
        );
        assert!(
            focused["content"]
                .as_str()
                .unwrap_or("")
                .contains("#[test]"),
            "focused test read keeps its attribute: {focused}"
        );
        assert!(
            focused["function_hashes"]["tests::total_adds"]
                .as_str()
                .is_some(),
            "{focused}"
        );
        let grep = grep_report(&dir, "total_adds", &GrepOptions::default()).expect("grep");
        let file = &grep["files"][0];
        assert_eq!(file["symbols"][0]["name"], "tests::total_adds", "{grep}");
        assert_eq!(file["matches"][0]["role"], "test", "{grep}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_read_range_past_the_end_clamps_to_the_last_line() {
        let options = ReadOptions {
            start_line: Some(2),
            end_line: Some(99),
            ..ReadOptions::default()
        };
        let (start, end, content) =
            selected_range("one\ntwo\nthree\n", &options).expect("clamped range");
        assert_eq!((start, end, content.as_str()), (2, 3, "two\nthree\n"));
    }

    #[test]
    fn read_and_grep_allow_paths_outside_root() {
        let parent = scratch("outside-root");
        let root = parent.join("repo");
        let sibling_dir = parent.join("notes");
        std::fs::create_dir_all(&root).expect("root");
        std::fs::create_dir_all(&sibling_dir).expect("sibling dir");
        std::fs::write(sibling_dir.join("book.md"), "# Book\n\ncontact matrix\n").expect("book");

        let read = read_report(&root, "../notes/book.md", &ReadOptions::default())
            .expect("read outside root");
        assert!(
            read["content"]
                .as_str()
                .unwrap_or("")
                .contains("contact matrix"),
            "{read}"
        );

        let grep_file = grep_report(
            &root,
            "contact matrix",
            &GrepOptions {
                path: Some("../notes/book.md".to_string()),
                ..GrepOptions::default()
            },
        )
        .expect("grep file outside root");
        assert_eq!(grep_file["total_matches"], 1, "{grep_file}");

        let grep_dir = grep_report(
            &root,
            "contact matrix",
            &GrepOptions {
                path: Some("../notes".to_string()),
                ..GrepOptions::default()
            },
        )
        .expect("grep dir outside root");
        assert_eq!(grep_dir["total_matches"], 1, "{grep_dir}");
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn confined_read_and_grep_refuse_paths_outside_root() {
        let parent = scratch("confined-root");
        let root = parent.join("repo");
        let sibling_dir = parent.join("notes");
        std::fs::create_dir_all(&root).expect("root");
        std::fs::create_dir_all(&sibling_dir).expect("sibling dir");
        std::fs::write(root.join("inside.md"), "# Inside\n\nallowed text\n").expect("inside");
        let outside_file = sibling_dir.join("secret.md");
        std::fs::write(&outside_file, "# Secret\n\noutside marker\n").expect("secret");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&outside_file, root.join("link.md")).expect("symlink");

        assert!(resolve_path_confined(&root, "inside.md").is_ok());
        assert!(resolve_path_confined(&root, "../notes/secret.md").is_err());
        let ok =
            read_report_confined(&root, "inside.md", &ReadOptions::default()).expect("inside read");
        assert!(ok["content"].as_str().unwrap().contains("allowed text"));

        for bad in [
            "../notes/secret.md".to_string(),
            outside_file.display().to_string(),
            #[cfg(unix)]
            "link.md".to_string(),
        ] {
            let err = read_report_confined(&root, &bad, &ReadOptions::default())
                .expect_err("confined read must refuse escape");
            assert!(err.contains("escapes workspace root"), "{bad}: {err}");
            let err = grep_report_confined(
                &root,
                "outside marker",
                &GrepOptions {
                    path: Some(bad.clone()),
                    ..GrepOptions::default()
                },
            )
            .expect_err("confined grep must refuse escape");
            assert!(err.contains("escapes workspace root"), "{bad}: {err}");
        }
        let batch = read_batch_report_confined(
            &root,
            &[ReadBatchItem {
                path: outside_file.display().to_string(),
                start_line: None,
                end_line: None,
                function: None,
                meta_only: false,
            }],
        )
        .expect("batch report");
        assert_eq!(batch["status"], "error", "{batch}");
        let gbatch = grep_batch_report_confined(
            &root,
            &[GrepBatchItem {
                pattern: "outside marker".to_string(),
                path: Some(outside_file.display().to_string()),
                regex: false,
                ignore_case: false,
                limit: 10,
                max_total_matches: 10,
                context_lines: 0,
            }],
        )
        .expect("grep batch report");
        assert_eq!(gbatch["status"], "error", "{gbatch}");
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn read_batch_and_meta_only_dedup_and_isolate_errors() {
        let dir = std::env::temp_dir().join(format!("rheo-read-batch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).expect("src");
        std::fs::write(
            dir.join("src/lib.rs"),
            "pub fn alpha(x: i32) -> i32 { x + 1 }\npub fn beta(x: i32) -> i32 { x * 2 }\n",
        )
        .expect("lib.rs");
        std::fs::write(dir.join("notes.md"), "# Title\n\nline one\nline two\n").expect("notes.md");

        let meta = read_report(
            &dir,
            "src/lib.rs",
            &ReadOptions {
                meta_only: true,
                ..ReadOptions::default()
            },
        )
        .expect("meta_only read");
        assert_eq!(meta["meta_only"], true);
        assert_eq!(meta["content"], "");
        assert_eq!(meta["line_count"], 2);
        assert!(meta["hash"].as_str().is_some_and(|h| !h.is_empty()));
        assert!(meta["function_hashes"]["alpha"].is_string());
        let rendered_meta = render_read(&meta);
        assert!(rendered_meta.contains("meta_only"), "{rendered_meta}");
        assert!(rendered_meta.contains("expect_hashes:"), "{rendered_meta}");

        let batch = read_batch_report(
            &dir,
            &[
                ReadBatchItem {
                    path: "src/lib.rs".to_string(),
                    start_line: Some(1),
                    end_line: Some(1),
                    function: None,
                    meta_only: false,
                },
                ReadBatchItem {
                    path: "src/lib.rs".to_string(),
                    start_line: Some(2),
                    end_line: Some(2),
                    function: None,
                    meta_only: false,
                },
                ReadBatchItem {
                    path: "notes.md".to_string(),
                    start_line: Some(10),
                    end_line: Some(2),
                    function: None,
                    meta_only: false,
                },
            ],
        )
        .expect("batch read");
        assert_eq!(batch["status"], "partial");
        assert_eq!(batch["batch"], true);
        assert_eq!(batch["ok"], 2);
        assert_eq!(batch["errors"], 1);
        assert!(batch["expect_hashes"]["src/lib.rs"].is_string());
        assert_eq!(
            batch["results"][0]["content"],
            "pub fn alpha(x: i32) -> i32 { x + 1 }\n"
        );
        assert_eq!(
            batch["results"][1]["content"],
            "pub fn beta(x: i32) -> i32 { x * 2 }\n"
        );
        assert_eq!(batch["results"][2]["status"], "error");
        let rendered = render_read_batch(&batch);
        assert!(rendered.contains("2 ok, 1 error(s) of 3"), "{rendered}");
        assert!(rendered.contains("rheo read error: notes.md"), "{rendered}");
        assert!(rendered.contains("expect_hashes:"), "{rendered}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn range_errors_and_grep_grouping_are_actionable_and_compact() {
        let dir = std::env::temp_dir().join(format!("rheo-range-grep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(
            dir.join("sample.rs"),
            "fn a() {\n    let x = 1;\n    let y = 2;\n    let z = 3;\n}\n",
        )
        .expect("sample.rs");

        let swapped = read_report(
            &dir,
            "sample.rs",
            &ReadOptions {
                start_line: Some(4),
                end_line: Some(2),
                ..ReadOptions::default()
            },
        )
        .expect_err("swapped range");
        assert!(
            swapped.contains("did you mean start_line=2, end_line=4?"),
            "{swapped}"
        );

        let oob = read_report(
            &dir,
            "sample.rs",
            &ReadOptions {
                start_line: Some(50),
                end_line: Some(60),
                ..ReadOptions::default()
            },
        )
        .expect_err("out of bounds");
        assert!(oob.contains("hash:"), "{oob}");
        assert!(oob.contains("meta_only:true"), "{oob}");
        assert!(oob.contains("last lines:"), "{oob}");

        let rendered = render_grep(&json!({
            "pattern": "let",
            "files": [{
                "path": "sample.rs",
                "matches": [
                    {
                        "line": 2,
                        "text": "let x = 1;",
                        "symbol": {
                            "name": "a",
                            "role": "reference",
                            "start_line": 1,
                            "end_line": 5,
                            "summary": "mechanism: composes f1, f2, f3, f4, f5, f6, f7, f8"
                        }
                    },
                    {
                        "line": 3,
                        "text": "let y = 2;",
                        "symbol": {
                            "name": "a",
                            "role": "reference",
                            "start_line": 1,
                            "end_line": 5,
                            "summary": "mechanism: composes f1, f2, f3, f4, f5, f6, f7, f8"
                        }
                    }
                ]
            }],
            "impacts": [],
            "insights": [],
            "next": []
        }));
        assert_eq!(
            rendered.matches(":: in a [reference]").count(),
            1,
            "{rendered}"
        );
        assert!(rendered.contains("… (+2 more)"), "{rendered}");
        assert!(rendered.contains("  2: let x = 1;"), "{rendered}");
        assert!(rendered.contains("  3: let y = 2;"), "{rendered}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn grep_batch_total_cap_and_regex_hint() {
        let dir = scratch("grep-batch-cap");
        let many: String = (1..=45).map(|i| format!("hit_{i}\n")).collect();
        std::fs::write(dir.join("many.txt"), many).expect("many");
        std::fs::write(dir.join("other.txt"), "alpha\nbeta\n").expect("other");

        let capped = grep_report(&dir, "hit_", &GrepOptions::default()).expect("capped");
        assert_eq!(capped["total_matches"], DEFAULT_MAX_TOTAL_MATCHES);
        assert_eq!(capped["truncated"], true);
        let summary = capped["insights"][0]["text"].as_str().unwrap_or("");
        assert!(summary.contains("max_total_matches=32"), "{summary}");

        let missed = grep_report(&dir, "alpha|beta", &GrepOptions::default()).expect("missed");
        assert_eq!(missed["status"], "empty");
        let miss_text = missed["insights"][0]["text"].as_str().unwrap_or("");
        assert!(miss_text.contains("regex:true"), "{miss_text}");

        let batch = grep_batch_report(
            &dir,
            &[
                GrepBatchItem {
                    pattern: "alpha".to_string(),
                    path: Some("other.txt".to_string()),
                    regex: false,
                    ignore_case: false,
                    limit: 50,
                    max_total_matches: DEFAULT_MAX_TOTAL_MATCHES,
                    context_lines: 0,
                },
                GrepBatchItem {
                    pattern: "beta".to_string(),
                    path: Some("other.txt".to_string()),
                    regex: false,
                    ignore_case: false,
                    limit: 50,
                    max_total_matches: DEFAULT_MAX_TOTAL_MATCHES,
                    context_lines: 0,
                },
                GrepBatchItem {
                    pattern: "[unclosed".to_string(),
                    path: Some("other.txt".to_string()),
                    regex: true,
                    ignore_case: false,
                    limit: 50,
                    max_total_matches: DEFAULT_MAX_TOTAL_MATCHES,
                    context_lines: 0,
                },
            ],
        )
        .expect("batch");
        assert_eq!(batch["status"], "partial");
        assert_eq!(batch["ok"], 2);
        assert_eq!(batch["errors"], 1);
        assert_eq!(batch["total_matches"], 2);
        let rendered = render_grep_batch(&batch);
        assert!(rendered.contains("2 ok, 1 error(s) of 3"), "{rendered}");
        assert!(rendered.contains("rheo grep error"), "{rendered}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ranged_read_scopes_function_hashes_to_overlapping_slice() {
        let dir = scratch("range-hashes");
        std::fs::write(
            dir.join("sample.rs"),
            "pub fn alpha() -> i32 {\n    1\n}\n\npub fn beta() -> i32 {\n    2\n}\n",
        )
        .expect("sample");
        let report = read_report(
            &dir,
            "sample.rs",
            &ReadOptions {
                start_line: Some(1),
                end_line: Some(3),
                function: None,
                meta_only: false,
            },
        )
        .expect("read");
        let hashes = report["function_hashes"].as_object().expect("hashes");
        assert!(hashes.contains_key("alpha"), "{hashes:?}");
        assert!(!hashes.contains_key("beta"), "{hashes:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v21_3_read_emits_semantic_line_and_grep_attaches_active_form() {
        let dir = scratch("v21-3-semantic");
        let models = dir.join("models");
        std::fs::create_dir_all(&models).expect("models");
        crate::holon_router::enfold_source(
            &models,
            "library",
            "library:cache.md",
            "prose",
            "Use a cache keyed by stamp.",
        )
        .expect("prose fold");
        crate::holon_router::enfold_source(
            &models,
            "alice",
            "session:alice",
            "code",
            "fn helper() { let _ = mtime; let _ = cache; }",
        )
        .expect("code fold");
        std::fs::write(
            dir.join("SQL.rs"),
            r#"
pub struct Db;
impl Db {
    pub async fn query(&self, sql: &str, params: &str) -> Result<Vec<String>, DbError> {
        Ok(vec![])
    }
}
"#,
        )
        .expect("sql");

        let read = read_report(
            &dir,
            "SQL.rs",
            &ReadOptions {
                function: Some("query".to_string()),
                ..Default::default()
            },
        )
        .expect("read");
        let semantic = read["insights"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|row| row["kind"] == "semantic")
            .unwrap_or_else(|| panic!("expected semantic insight: {read}"));
        let text = semantic["text"].as_str().unwrap_or("");
        assert!(text.contains("shared_recv"), "{text}");
        assert!(text.contains("fallible(Vec<String> / DbError)"), "{text}");
        assert!(text.contains("lookup_or_compute_cache"), "{text}");

        let grep = grep_report(&dir, "query", &GrepOptions::default()).expect("grep");
        assert!(grep["files"][0].get("forms").is_none(), "{grep}");
        let purpose = grep["files"][0]["symbols"][0]["purpose"]
            .as_str()
            .expect("purpose");
        assert!(!purpose.is_empty(), "{grep}");
        let rendered = render_grep(&grep);
        assert!(!rendered.contains("forms:"), "{rendered}");
        assert!(!rendered.contains("lookup_or_compute_cache"), "{rendered}");
        assert!(rendered.contains("purpose:"), "{rendered}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v22_1_grep_purpose_from_doc_comment_and_control_fallback() {
        let dir = scratch("v22-purpose");
        std::fs::write(
            dir.join("lib.rs"),
            r#"
/// Loads a config file from disk.
pub fn load_config(path: &Path) -> Result<Config, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map_err(|e| e.to_string())
}

pub fn save_it(path: &Path, data: &str) -> Result<(), String> {
    std::fs::write(path, data).map_err(|e| e.to_string())
}
"#,
        )
        .expect("write");
        let report = grep_report(&dir, "pub fn ", &GrepOptions::default()).expect("grep");
        let symbols = report["files"][0]["symbols"].as_array().expect("symbols");
        let load = symbols
            .iter()
            .find(|symbol| symbol["name"] == "load_config")
            .expect("load_config");
        assert_eq!(load["purpose"], "Loads a config file from disk", "{load}");
        let save = symbols
            .iter()
            .find(|symbol| symbol["name"] == "save_it")
            .expect("save_it");
        assert_eq!(save["purpose"], "saves it to disk", "{save}");
        let text = render_grep(&report);
        assert!(
            text.contains("purpose: Loads a config file from disk"),
            "{text}"
        );
        assert!(text.contains("purpose: saves it to disk"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v23_purpose_reuses_explain_intent_not_signature_echo() {
        let dir = scratch("v23-purpose-intent");
        std::fs::write(
            dir.join("sky.rs"),
            "pub struct Sky;\npub fn sky() -> Sky { Sky }\npub fn outdoor_sky() -> Sky { sky() }\npub fn word_count(text: &str) -> usize { text.split_whitespace().count() }\npub fn total(values: &[i64]) -> i64 { values.iter().sum() }\n",
        )
        .expect("write");
        let report = grep_report(&dir, "pub fn ", &GrepOptions::default()).expect("grep");
        let symbols = report["files"][0]["symbols"].as_array().expect("symbols");
        let purpose = |name: &str| {
            symbols
                .iter()
                .find(|symbol| symbol["name"] == name)
                .and_then(|symbol| symbol["purpose"].as_str())
                .unwrap_or_else(|| panic!("missing {name}: {report}"))
                .to_string()
        };
        let sky = purpose("outdoor_sky");
        assert_eq!(sky, "produces outdoor sky", "{sky}");
        assert!(!sky.contains("takes no arguments"), "{sky}");
        assert!(!sky.contains("mechanism:"), "{sky}");
        assert_eq!(
            purpose("word_count"),
            "Returns the count of `text.split_whitespace()`",
            "{}",
            purpose("word_count")
        );
        assert_eq!(
            purpose("total"),
            "Returns the sum of `values`",
            "{}",
            purpose("total")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v22_3_grep_footer_is_trimmed_to_decision_signals() {
        let report = json!({
            "status": "ok",
            "total_matches": 1,
            "truncated": false,
            "files": [{"path": "a.rs", "matches": [{"line": 1, "text": "x"}]}],
            "impacts": [{
                "symbol": "query",
                "bare": "query",
                "ambiguous": true,
                "counts": {"candidate_files": 549}
            }],
            "insights": [
                {"kind": "summary", "text": "1 match(es) in 1 file(s) (direct)"},
                {"kind": "impact", "text": "change impact: query -- duplicate"},
                {"kind": "symbol", "text": "query (lines 1-1): ..."}
            ],
            "next": []
        });
        let text = render_grep(&report);
        assert!(
            text.contains("impact query: file-local only (too common for global identifier scan)"),
            "{text}"
        );
        assert!(!text.contains("rheo grep insight"), "{text}");
        assert!(!text.contains("1 match(es)"), "{text}");
        assert!(
            !text.contains("[impact]") && !text.contains("[symbol]"),
            "{text}"
        );

        let capped = json!({
            "status": "ok",
            "total_matches": 32,
            "truncated": true,
            "files": [],
            "impacts": [],
            "insights": [{
                "kind": "summary",
                "text": "32 match(es) in 3 file(s); capped at max_total_matches=32 — retry with max_total_matches:64"
            }],
            "next": []
        });
        assert!(render_grep(&capped).contains("capped at max_total_matches=32"));
    }

    #[test]
    fn v22_4_parse_grep_prompt_unifies_search_grep_find() {
        let (pattern, options) = parse_grep_prompt("search query").expect("search");
        assert_eq!(pattern, "query");
        assert!(options.path.is_none());

        let (pattern, options) = parse_grep_prompt("grep query SQL.rs").expect("grep path");
        assert_eq!(pattern, "query");
        assert_eq!(options.path.as_deref(), Some("SQL.rs"));

        let (pattern, options) = parse_grep_prompt("find -i hello src/").expect("find flags");
        assert_eq!(pattern, "hello");
        assert!(options.ignore_case);
        assert_eq!(options.path.as_deref(), Some("src/"));

        let (pattern, options) = parse_grep_prompt("grep cache docs").expect("grep docs");
        assert_eq!(pattern, "cache");
        assert_eq!(options.path.as_deref(), Some("docs"));

        let (pattern, options) = parse_grep_prompt("search for cache").expect("search for");
        assert_eq!(pattern, "cache");
        assert!(options.path.is_none());

        let (pattern, options) =
            parse_grep_prompt("find total in src/lib.rs").expect("find in path");
        assert_eq!(pattern, "total");
        assert_eq!(options.path.as_deref(), Some("src/lib.rs"));

        assert!(parse_grep_prompt("find an API to write a file").is_none());
        assert!(parse_grep_prompt("search the docs").is_none());
        assert!(parse_grep_prompt("what is a kidney?").is_none());
    }

    #[test]
    fn v26_parse_grep_prompt_at_treats_missing_plain_path_as_phrase() {
        let root = scratch("v26-grep-query-phrase");
        std::fs::create_dir_all(root.join("docs")).expect("docs");
        let (pattern, options) = parse_grep_prompt_at("find retry budget", &root).expect("phrase");
        assert_eq!(pattern, "retry budget");
        assert!(options.path.is_none());
        let (pattern, options) = parse_grep_prompt_at("grep cache docs", &root).expect("path");
        assert_eq!(pattern, "cache");
        assert_eq!(options.path.as_deref(), Some("docs"));
    }

    #[test]
    fn v23_grep_context_lines_are_rendered_in_text() {
        let dir = scratch("v23-grep-context");
        std::fs::write(
            dir.join("README.md"),
            "# Demo\n\nThe cache stores bounded values.\n\n## Next\n",
        )
        .expect("write");
        let report = grep_report(
            &dir,
            "cache",
            &GrepOptions {
                context_lines: 1,
                ..GrepOptions::default()
            },
        )
        .expect("grep");
        let text = render_grep(&report);
        assert!(text.contains("  2: "), "{text}");
        assert!(
            text.contains("  3: The cache stores bounded values."),
            "{text}"
        );
        assert!(text.contains("  4: "), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v23_read_skips_noise_dirs_and_omits_noop_findings_and_test_coverage() {
        let dir = scratch("v23-read-noise");
        std::fs::create_dir_all(dir.join("target")).expect("target");
        std::fs::create_dir_all(dir.join(".git")).expect("git");
        std::fs::create_dir_all(dir.join(".rheo")).expect("rheo");
        std::fs::write(
            dir.join("lib.rs"),
            "/// Returns the sum of values.\npub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn adds() { assert_eq!(super::total(&[1, 2]), 3); }\n}\n",
        )
        .expect("lib");
        let listing = read_report(&dir, ".", &ReadOptions::default()).expect("dir");
        let entries = listing["entries"].as_array().expect("entries");
        assert!(
            entries
                .iter()
                .all(|entry| entry != "target/" && entry != ".git/" && entry != ".rheo/"),
            "{listing}"
        );

        let total = read_report(
            &dir,
            "lib.rs",
            &ReadOptions {
                function: Some("total".to_string()),
                ..ReadOptions::default()
            },
        )
        .expect("total");
        let insights = total["insights"].as_array().expect("insights");
        assert!(
            !insights.iter().any(|row| row["text"]
                .as_str()
                .is_some_and(|text| text.contains("documented contract refused"))),
            "{total}"
        );

        let test = read_report(
            &dir,
            "lib.rs",
            &ReadOptions {
                function: Some("tests::adds".to_string()),
                ..ReadOptions::default()
            },
        )
        .expect("test fn");
        let insights = test["insights"].as_array().expect("insights");
        assert!(
            !insights.iter().any(|row| row["kind"] == "coverage"),
            "{test}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn v22_5_doc_grep_reuses_sections_and_purpose_for_md_txt_json_html() {
        let dir = scratch("v22-docs");
        std::fs::write(
            dir.join("guide.md"),
            "# Alpha\n\nIntroduces alpha behavior.\n\n# Beta\n\nExplains beta details.\n",
        )
        .expect("md");
        std::fs::write(
            dir.join("notes.txt"),
            "First paragraph line.\nStill first.\n\nSecond paragraph about needle.\n",
        )
        .expect("txt");
        std::fs::write(
            dir.join("config.json"),
            "{\n  \"cache\": \"bounded cache\",\n  \"items\": [1, 2, 3]\n}\n",
        )
        .expect("json");
        std::fs::write(
            dir.join("page.html"),
            "<html>\n<body>\n<h1>Overview</h1>\n<p>Widgets are bounded.</p>\n<h2>Wiring</h2>\n<p>Connect the widget to cache.</p>\n</body>\n</html>\n",
        )
        .expect("html");

        let md = grep_report(&dir, "beta", &GrepOptions::default()).expect("md grep");
        assert_eq!(
            md["files"][0]["matches"][0]["section"]["title"], "Beta",
            "{md}"
        );
        assert_eq!(
            md["files"][0]["matches"][0]["section"]["purpose"], "Explains beta details",
            "{md}"
        );
        assert!(render_grep(&md).contains("purpose: Explains beta details"));

        let txt = grep_report(&dir, "needle", &GrepOptions::default()).expect("txt grep");
        assert_eq!(
            txt["files"][0]["matches"][0]["section"]["title"], "paragraph 2",
            "{txt}"
        );
        assert_eq!(
            txt["files"][0]["matches"][0]["section"]["purpose"], "Second paragraph about needle",
            "{txt}"
        );

        let json_report = grep_report(&dir, "cache", &GrepOptions::default()).expect("json grep");
        let json_file = json_report["files"]
            .as_array()
            .and_then(|files| files.iter().find(|file| file["path"] == "config.json"))
            .expect("config.json");
        assert_eq!(
            json_file["matches"][0]["section"]["title"], "cache",
            "{json_file}"
        );
        assert_eq!(
            json_file["matches"][0]["section"]["purpose"], "bounded cache",
            "{json_file}"
        );
        let json_items = grep_report(&dir, "items", &GrepOptions::default()).expect("json items");
        let items_file = json_items["files"]
            .as_array()
            .and_then(|files| files.iter().find(|file| file["path"] == "config.json"))
            .expect("config.json items");
        assert_eq!(
            items_file["matches"][0]["section"]["purpose"], "array of 3 item(s)",
            "{items_file}"
        );

        let html = grep_report(&dir, "Widgets", &GrepOptions::default()).expect("html grep");
        let html_file = html["files"]
            .as_array()
            .and_then(|files| files.iter().find(|file| file["path"] == "page.html"))
            .expect("page.html");
        assert_eq!(
            html_file["matches"][0]["section"]["title"], "Overview",
            "{html_file}"
        );
        assert_eq!(
            html_file["matches"][0]["section"]["purpose"], "Widgets are bounded",
            "{html_file}"
        );
        let text = render_grep(&html);
        assert!(text.contains("in section `Overview`"), "{text}");
        assert!(text.contains("purpose: Widgets are bounded"), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
