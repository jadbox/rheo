//! Shared learning substrate: source collection, canonical IDs, atomic model
//! pair storage, cache checks, line-form detection, and compact section
//! indexes. Payload schemas and admission gates stay in `model` and `domain`.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

pub const MODEL_DIR_DEFAULT: &str = "models";
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// A source passed to training. `content` carries a named refusal for an
/// unsupported/unreadable document instead of silently skipping it.
#[derive(Clone, Debug)]
pub struct TrainInput {
    pub key: String,
    pub path: PathBuf,
    pub kind: String,
    pub content: Result<String, String>,
}

/// A compact form index for one document section. No source prose is stored:
/// only the range, document kind, and detected form counts.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SectionRecord {
    pub source: String,
    pub source_hash: String,
    pub kind: String,
    pub start_line: usize,
    pub end_line: usize,
    #[serde(default)]
    pub forms: BTreeMap<String, usize>,
}

impl SectionRecord {
    pub fn has_domain_form(&self) -> bool {
        ["rule", "law", "equation"]
            .iter()
            .any(|form| self.forms.contains_key(*form))
    }
}

/// Model directory: explicit flag > `$RHEO_MODEL_DIR` > `./models`.
pub fn resolve_model_dir(explicit: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(dir) = explicit {
        return Ok(dir.to_path_buf());
    }
    if let Some(dir) = std::env::var_os("RHEO_MODEL_DIR") {
        return Ok(PathBuf::from(dir));
    }
    std::env::current_dir()
        .map(|cwd| cwd.join(MODEL_DIR_DEFAULT))
        .map_err(|error| format!("cwd: {error}"))
}

pub use rheo_core::canonical::{canonical_json, short_digest};

pub fn load_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| format!("{} is corrupt: {error}", path.display()))
}

pub fn json_body<T: Serialize>(value: &T) -> Result<String, String> {
    Ok(format!(
        "{}\n",
        serde_json::to_string_pretty(value).map_err(|error| error.to_string())?
    ))
}

/// Write two model files atomically: both temp files are written first, then
/// renamed into place. A serialize/disk failure leaves the old pair intact.
/// Atomically write one model file via a temp sibling and rename.
pub fn atomic_save(dir: &Path, name: &str, body: &str) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let path = dir.join(name);
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{name}.tmp-{}-{sequence}", std::process::id()));
    let outcome = (|| -> Result<(), String> {
        fs::write(&tmp, body).map_err(|error| format!("{}: {error}", tmp.display()))?;
        fs::rename(&tmp, &path).map_err(|error| format!("{}: {error}", path.display()))
    })();
    if outcome.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    outcome
}

pub fn atomic_save_pair(
    dir: &Path,
    first_name: &str,
    first_body: &str,
    second_name: &str,
    second_body: &str,
) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let first_path = dir.join(first_name);
    let second_path = dir.join(second_name);
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let suffix = format!(".tmp-{}-{sequence}", std::process::id());
    let first_tmp = first_path.with_file_name(format!("{first_name}{suffix}"));
    let second_tmp = second_path.with_file_name(format!("{second_name}{suffix}"));
    let write = || -> Result<(), String> {
        fs::write(&first_tmp, first_body)
            .map_err(|error| format!("{}: {error}", first_tmp.display()))?;
        fs::write(&second_tmp, second_body)
            .map_err(|error| format!("{}: {error}", second_tmp.display()))?;
        fs::rename(&first_tmp, &first_path)
            .map_err(|error| format!("{}: {error}", first_path.display()))?;
        fs::rename(&second_tmp, &second_path)
            .map_err(|error| format!("{}: {error}", second_path.display()))?;
        Ok(())
    };
    let outcome = write();
    if outcome.is_err() {
        let _ = fs::remove_file(&first_tmp);
        let _ = fs::remove_file(&second_tmp);
    }
    outcome
}

/// A manifest source row exposes the three fields the shared cache checks.
pub trait CachedSource {
    fn source_hash(&self) -> &str;
    fn source_kind(&self) -> &str;
    fn source_extractor(&self) -> &str;
}

/// One cache view shared by shape and domain training. `new` derives validity
/// from the model/extractor pair; `prepare` clears stale source rows; `hit`
/// answers the per-source hash/kind/extractor check.
#[derive(Clone, Debug)]
pub struct TrainCache {
    pub valid: bool,
    pub extractor: String,
}

impl TrainCache {
    pub fn new(
        existing_model_id: Option<&str>,
        manifest_extractor: &str,
        manifest_model_id: &str,
        extractor: &str,
    ) -> Self {
        let valid = existing_model_id.is_some_and(|model_id| {
            manifest_extractor == extractor && manifest_model_id == model_id
        });
        Self {
            valid,
            extractor: extractor.to_string(),
        }
    }

    pub fn prepare<S>(&self, sources: &mut BTreeMap<String, S>, manifest_extractor: &mut String) {
        if !self.valid {
            sources.clear();
            *manifest_extractor = self.extractor.clone();
        }
    }

    pub fn hit<S: CachedSource>(
        &self,
        sources: &BTreeMap<String, S>,
        key: &str,
        hash: &str,
        kind: &str,
    ) -> bool {
        self.valid
            && sources.get(key).is_some_and(|trained| {
                trained.source_hash() == hash
                    && trained.source_kind() == kind
                    && trained.source_extractor() == self.extractor
            })
    }
}

/// Deterministic text normalization for OCR/PDF mirrors. Preserves line
/// counts (no newlines are removed) so provenance line locators stay stable.
pub fn normalize_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    out.push('\n');
                    chars.next();
                } else {
                    out.push('\n');
                }
            }
            '\u{00ad}' | '\u{200b}' | '\u{feff}' => {}
            '\u{00a0}' | '\u{2007}' | '\u{202f}' => out.push(' '),
            '\u{fb01}' => out.push_str("fi"),
            '\u{fb02}' => out.push_str("fl"),
            '\u{fb00}' => out.push_str("ff"),
            '\u{fb03}' => out.push_str("ffi"),
            '\u{fb04}' => out.push_str("ffl"),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201c}' | '\u{201d}' => out.push('"'),
            other => out.push(other),
        }
    }
    out
}

/// Replace likely repeated page furniture (running heads/footers) with blank
/// lines while preserving line count. A short line repeated at least three
/// times near page markers is treated as furniture.
pub fn normalize_document(text: &str) -> String {
    let normalized = normalize_text(text);
    let lines: Vec<&str> = normalized.lines().collect();
    let mut repeated: BTreeMap<String, usize> = BTreeMap::new();
    let mut page_seen = 0usize;
    for line in &lines {
        let trimmed = line.trim();
        if trimmed.starts_with("=== page ") && trimmed.ends_with(" ===") {
            page_seen += 1;
            continue;
        }
        if page_seen == 0 || trimmed.is_empty() || trimmed.len() > 80 {
            continue;
        }
        if is_structural_marker(trimmed)
            || trimmed.starts_with("Filename:")
            || is_code_marker(trimmed)
        {
            continue;
        }
        if trimmed.split_whitespace().count() <= 8 {
            *repeated.entry(trimmed.to_ascii_lowercase()).or_default() += 1;
        }
    }
    let furniture: BTreeSet<String> = repeated
        .into_iter()
        .filter(|(_, count)| *count >= 3)
        .map(|(line, _)| line)
        .collect();
    let mut out = String::with_capacity(normalized.len());
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let trimmed = line.trim().to_ascii_lowercase();
        if is_structural_marker(line.trim()) || !furniture.contains(&trimmed) {
            out.push_str(line);
        }
    }
    if normalized.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// Short lines with code punctuation are source listings, not running page
/// furniture; stripping them would erase braces, shells, and `Filename:`
/// labels from PDF text mirrors before program learning.
fn is_code_marker(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.starts_with('$')
        || trimmed.starts_with("```")
        || trimmed
            .chars()
            .any(|ch| matches!(ch, '{' | '}' | ';' | '=' | '[' | ']' | '!' | '<' | '>'))
}

/// Structural block labels repeat on every page in recipe/reference books and
/// must never be mistaken for running page furniture.
fn is_structural_marker(line: &str) -> bool {
    matches!(
        line.trim().to_ascii_lowercase().as_str(),
        "problem"
            | "solution"
            | "discussion"
            | "see also"
            | "definition"
            | "theorem"
            | "lemma"
            | "corollary"
            | "proposition"
            | "axiom"
            | "rule"
            | "example"
            | "proof"
            | "summary"
            | "contents"
            | "introduction"
            | "preface"
            | "chapter outline"
            | "key terms"
            | "glossary"
            | "practice exercises"
    )
}

/// A conservative OCR-noise screen for one non-empty line. Returns a named
/// cause when the line cannot be trusted as prose; extraction skips it rather
/// than turning corrupted text into a fact or law.
pub fn ocr_noise_reason(line: &str) -> Option<&'static str> {
    if line.contains('\u{fffd}') {
        return Some("replacement_character");
    }
    if line.chars().any(|ch| ch.is_control() && ch != '\t') {
        return Some("control_character");
    }
    let trimmed = line.trim();
    if trimmed.len() >= 24
        && trimmed
            .split_whitespace()
            .any(|token| token.len() >= 24 && !token.chars().any(char::is_alphanumeric))
    {
        return Some("garbled_token");
    }
    None
}

pub fn is_doc_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("md" | "markdown" | "txt" | "rhl")
    )
}

pub fn is_code_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("rs" | "ts" | "tsx" | "js" | "mjs" | "cjs" | "py" | "go" | "wgsl")
    )
}

pub fn is_trainable_path(path: &Path) -> bool {
    is_doc_path(path) || is_code_path(path)
}

/// Collect the global library's readable text documents. Folder PDFs use their
/// fresh text mirror; missing mirrors are named refusals, never silently
/// skipped. One collector serves both shape and domain training.
pub fn library_inputs() -> Result<Vec<TrainInput>, String> {
    let entries = rheo_library::enumerate()?;
    let mut inputs = Vec::new();
    for entry in entries {
        if entry.broken {
            inputs.push(TrainInput {
                key: format!("library:{}", entry.name),
                path: entry.path,
                kind: "library".to_string(),
                content: Err("broken_library_entry".to_string()),
            });
            continue;
        }
        match entry.kind {
            rheo_library::EntryKind::File => {
                let key = format!("library:{}", entry.name);
                let content = if rheo_library::is_text_path(&entry.path) {
                    fs::read_to_string(&entry.path).map_err(|error| error.to_string())
                } else {
                    Err("unsupported_library_file".to_string())
                };
                inputs.push(TrainInput {
                    key,
                    path: entry.path,
                    kind: "library".to_string(),
                    content,
                });
            }
            rheo_library::EntryKind::Folder => {
                for doc in entry.docs {
                    let key = format!("library:{}", doc.relpath);
                    let content = if doc.is_text {
                        fs::read_to_string(&doc.text_path).map_err(|error| error.to_string())
                    } else {
                        Err("pending_pdf_conversion".to_string())
                    };
                    inputs.push(TrainInput {
                        key,
                        path: doc.text_path,
                        kind: "library".to_string(),
                        content,
                    });
                }
            }
        }
    }
    Ok(inputs)
}

/// Collect global library documents whose canonical `library:*` key is not in
/// `skip`, avoiding reading and hashing already-scanned books from disk.
/// Returns `(inputs, skipped_count)`.
pub fn library_inputs_excluding(
    skip: &BTreeSet<String>,
) -> Result<(Vec<TrainInput>, usize), String> {
    let entries = rheo_library::enumerate()?;
    let mut inputs = Vec::new();
    let mut skipped = 0usize;
    for entry in entries {
        if entry.broken {
            let key = format!("library:{}", entry.name);
            if skip.contains(&key) {
                skipped += 1;
                continue;
            }
            inputs.push(TrainInput {
                key,
                path: entry.path,
                kind: "library".to_string(),
                content: Err("broken_library_entry".to_string()),
            });
            continue;
        }
        match entry.kind {
            rheo_library::EntryKind::File => {
                let key = format!("library:{}", entry.name);
                if skip.contains(&key) {
                    skipped += 1;
                    continue;
                }
                let content = if rheo_library::is_text_path(&entry.path) {
                    fs::read_to_string(&entry.path).map_err(|error| error.to_string())
                } else {
                    Err("unsupported_library_file".to_string())
                };
                inputs.push(TrainInput {
                    key,
                    path: entry.path,
                    kind: "library".to_string(),
                    content,
                });
            }
            rheo_library::EntryKind::Folder => {
                for doc in entry.docs {
                    let key = format!("library:{}", doc.relpath);
                    if skip.contains(&key) {
                        skipped += 1;
                        continue;
                    }
                    let content = if doc.is_text {
                        fs::read_to_string(&doc.text_path).map_err(|error| error.to_string())
                    } else {
                        Err("pending_pdf_conversion".to_string())
                    };
                    inputs.push(TrainInput {
                        key,
                        path: doc.text_path,
                        kind: "library".to_string(),
                        content,
                    });
                }
            }
        }
    }
    Ok((inputs, skipped))
}

/// Walk a directory once for either model. Shape training includes code and
/// documents; domain training includes documents only.
pub fn directory_inputs(
    root: &Path,
    key_prefix: &str,
    include_code: bool,
) -> Result<Vec<TrainInput>, String> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;
    if !root.is_dir() {
        return Err(format!("{} is not a directory", root.display()));
    }
    let mut inputs = Vec::new();
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        let mut items: Vec<_> = entries.flatten().collect();
        items.sort_by_key(|entry| entry.file_name());
        for item in items {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let Ok(file_type) = item.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                if rheo_reason::adapter::skipped_dir(&name)
                    || matches!(
                        name.as_str(),
                        "node_modules" | "dist" | "build" | "testdata" | "vendor"
                    )
                {
                    continue;
                }
                stack.push(path);
                continue;
            }
            if !file_type.is_file() {
                continue;
            }
            let doc = is_doc_path(&path);
            let code = include_code && is_code_path(&path);
            if !doc && !code {
                continue;
            }
            let key = format!("{key_prefix}:{}", path.display());
            let kind = if code { "code" } else { "doc" };
            let content = fs::read_to_string(&path).map_err(|error| error.to_string());
            inputs.push(TrainInput {
                key,
                path,
                kind: kind.to_string(),
                content,
            });
        }
    }
    Ok(inputs)
}

/// A code or prose line that is a symbolic equation law: `product(v, v) = q(v)`.
/// Prose sentences, code assignments, comparisons, quotes, and unbalanced
/// parentheses refuse.
pub fn looks_like_equation(line: &str) -> bool {
    let Some((left, right)) = line.split_once('=') else {
        return false;
    };
    let allowed = |side: &str| {
        let side = side.trim();
        !side.is_empty()
            && side.chars().all(|ch| {
                ch.is_alphanumeric()
                    || matches!(
                        ch,
                        '_' | '('
                            | ')'
                            | ','
                            | ' '
                            | '*'
                            | '+'
                            | '^'
                            | '/'
                            | '-'
                            | '·'
                            | '×'
                            | '²'
                            | '³'
                    )
            })
    };
    if !allowed(left) || !allowed(right) || !(line.contains('(') || line.contains('*')) {
        return false;
    }
    if line.matches('=').count() != 1
        || line.contains([';', '{', '}', '[', ']', '"', '\'', '`'])
        || line.contains("==")
        || line.contains("!=")
        || line.contains(":=")
        || line.contains("=>")
        || line.matches('(').count() != line.matches(')').count()
    {
        return false;
    }
    let lower = line.to_ascii_lowercase();
    let trimmed = lower.trim_start();
    if [
        "const ", "let ", "var ", "fn ", "func ", "def ", "return ", "if ", "for ", "while ",
        "match ", "class ", "struct ", "enum ", "impl ", "import ", "use ", "pub ",
    ]
    .iter()
    .any(|prefix| trimmed.starts_with(prefix))
    {
        return false;
    }
    let prose = [
        "the ", "a ", "an ", "where", " and ", " or ", " is ", " are ", " given ", "equation",
        "function", " if ", " then ", " this ", " that ", " of ", " to ", " in ", " for ",
        " with ", "we ", "you ", "as ", "on ", "at ", "from ",
    ];
    !prose.iter().any(|cue| lower.contains(cue))
}

/// The canonical domain form of one source line, if any.
pub fn line_form_kind(line: &str) -> Option<&'static str> {
    let trimmed = line.trim();
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = trimmed
        .strip_prefix("Rule:")
        .or_else(|| trimmed.strip_prefix("rule:"))
        .or_else(|| trimmed.strip_prefix("Law rule:"))
        .or_else(|| trimmed.strip_prefix("law rule:"))
        && rest.contains(":-")
    {
        return Some("rule");
    }
    if lower.starts_with("law:")
        && trimmed
            .split_once(':')
            .is_some_and(|(_, rest)| rest.contains('='))
    {
        return Some("law");
    }
    if looks_like_equation(trimmed) {
        return Some("equation");
    }
    if (lower.starts_with("if ") || lower.starts_with("when "))
        && lower.contains(" then ")
        && !trimmed.contains(';')
        && trimmed.len() <= 240
        && [" is ", " are ", " has ", " have "]
            .iter()
            .any(|copula| lower.contains(copula))
    {
        return Some("conditional");
    }
    None
}

/// Build a compact, bounded section index for one document. Sections split on
/// Markdown headings and at most every 200 lines; only sections carrying at
/// least one detected domain form are retained.
pub fn section_index(
    source: &str,
    source_hash: &str,
    kind: &str,
    text: &str,
) -> Vec<SectionRecord> {
    const MAX_SECTION_LINES: usize = 200;
    const MAX_SECTIONS: usize = 256;
    let outline = crate::doc_outline::outline(text);
    let lines: Vec<&str> = outline.lines.iter().map(String::as_str).collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let heading_lines: BTreeSet<usize> = outline
        .markdown_headings
        .iter()
        .map(|heading| heading.line)
        .collect();
    let mut records = Vec::new();
    let mut start = 1usize;
    let mut forms: BTreeMap<String, usize> = BTreeMap::new();
    let mut flush = |start: usize, end: usize, forms: &mut BTreeMap<String, usize>| {
        if !forms.is_empty() {
            records.push(SectionRecord {
                source: source.to_string(),
                source_hash: source_hash.to_string(),
                kind: kind.to_string(),
                start_line: start,
                end_line: end,
                forms: std::mem::take(forms),
            });
        }
    };
    for (index, line) in lines.iter().enumerate() {
        let line_no = index + 1;
        let heading = heading_lines.contains(&line_no);
        if line_no > start && (heading || line_no - start >= MAX_SECTION_LINES) {
            flush(start, line_no - 1, &mut forms);
            start = line_no;
        }
        if let Some(form) = line_form_kind(line) {
            *forms.entry(form.to_string()).or_default() += 1;
        }
    }
    flush(start, lines.len(), &mut forms);
    records.truncate(MAX_SECTIONS);
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equation_detection_rejects_prose_and_code() {
        assert!(looks_like_equation("product(v, v) = q(v)"));
        assert!(looks_like_equation("hour = minute * 60"));
        assert!(!looks_like_equation(
            "The equation F(r) = k e where it applies."
        ));
        assert!(!looks_like_equation("let mut guess = String::new();"));
        assert!(!looks_like_equation("const pos = array("));
        assert_eq!(
            line_form_kind("Rule: lawful(?x) :- kind(?x, group)."),
            Some("rule")
        );
        assert_eq!(line_form_kind("Law: a * b = b * a"), Some("law"));
        assert_eq!(line_form_kind("product(v, v) = q(v)"), Some("equation"));
        assert_eq!(
            line_form_kind("If the sky is dark, then the ground is wet."),
            Some("conditional")
        );
    }

    #[test]
    fn ocr_normalization_repairs_ligatures_and_preserves_lines() {
        let input = "\u{fb01}rst\u{00ad} line\r\nsecond\u{00a0}line\n";
        let normalized = normalize_text(input);
        assert_eq!(normalized, "first line\nsecond line\n");
        assert_eq!(normalized.lines().count(), 2);
    }

    #[test]
    fn ocr_noise_lines_have_named_causes() {
        assert_eq!(ocr_noise_reason("valid text"), None);
        assert_eq!(
            ocr_noise_reason("broken \u{fffd} text"),
            Some("replacement_character")
        );
        assert_eq!(
            ocr_noise_reason("!!!!!!!!!!!!!!!!!!!!!!!!"),
            Some("garbled_token")
        );
    }

    #[test]
    fn repeated_structural_labels_survive_furniture_blanking() {
        let text = "=== page 1 ===\nProblem\nSolution\n=== page 2 ===\nProblem\nSolution\n=== page 3 ===\nProblem\nSolution\n";
        let normalized = normalize_document(text);
        assert_eq!(normalized.matches("Problem").count(), 3, "{normalized}");
        assert_eq!(normalized.matches("Solution").count(), 3, "{normalized}");
    }

    #[test]
    fn repeated_page_furniture_is_blanked_without_losing_lines() {
        let text = "=== page 1 ===\nRunning Head\nreal one\n=== page 2 ===\nRunning Head\nreal two\n=== page 3 ===\nRunning Head\nreal three\n";
        let normalized = normalize_document(text);
        assert_eq!(normalized.lines().count(), text.lines().count());
        assert!(normalized.lines().all(|line| line.trim() != "Running Head"));
        assert!(normalized.contains("real one"));
        assert!(normalized.contains("real three"));
    }

    #[test]
    fn section_index_keeps_bounds_forms_and_no_prose() {
        let text = "# One\nplain prose\n\n# Two\nRule: p(?x) :- q(?x).\nproduct(v, v) = q(v)\n";
        let sections = section_index("doc:one.md", "hash", "doc", text);
        assert_eq!(sections.len(), 1, "{sections:?}");
        assert_eq!(sections[0].start_line, 4);
        assert_eq!(sections[0].forms.get("rule"), Some(&1));
        assert_eq!(sections[0].forms.get("equation"), Some(&1));
        assert!(sections[0].has_domain_form());
        let json = serde_json::to_string(&sections).unwrap();
        assert!(!json.contains("plain prose"));
    }

    #[test]
    fn library_inputs_excluding_skips_matching_keys() {
        let (all, skipped_none) = library_inputs_excluding(&BTreeSet::new()).unwrap();
        assert_eq!(skipped_none, 0);
        let default = library_inputs().unwrap();
        assert_eq!(all.len(), default.len());
        if let Some(first) = all.first() {
            let mut skip = BTreeSet::new();
            skip.insert(first.key.clone());
            let (filtered, skipped_one) = library_inputs_excluding(&skip).unwrap();
            assert_eq!(skipped_one, 1);
            assert_eq!(filtered.len() + 1, all.len());
            assert!(filtered.iter().all(|item| item.key != first.key));
        }
    }
}
