//! Locate the function that contains a literal string.
//!
//! The filesystem finds candidate lines (a plain literal search, not a Rust
//! parser); rust-analyzer supplies the declaration ranges, so the planner gets
//! the smallest enclosing function with its file, start/end lines, docs, and
//! source span.

use crate::client::{FUNCTION, METHOD, Session, Symbol, kind_name};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 20_000;
const MAX_FILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_HITS_PER_FILE: usize = 20;
const MAX_FUNCTIONS: usize = 20;
const MAX_BODY_LINES: usize = 200;

/// A function that encloses one or more literal matches.
#[derive(Debug, Clone)]
pub struct FunctionMatch {
    pub file: PathBuf,
    pub name: String,
    pub kind: u32,
    pub container: Option<String>,
    /// Zero-based full declaration range (doc comments through closing brace).
    pub start_line: u32,
    pub end_line: u32,
    pub docs: Option<String>,
    /// The declaration source, comments included, capped at 200 lines.
    pub body: String,
    /// True when the declaration is longer than the body cap.
    pub body_truncated: bool,
    /// `(zero-based line, trimmed source line)` for each match in this function.
    pub hits: Vec<(u32, String)>,
}

#[derive(Debug, Clone)]
pub struct Located {
    pub literal: String,
    pub functions: Vec<FunctionMatch>,
    pub notes: Vec<String>,
}

impl Located {
    pub fn kind_label(&self, function: &FunctionMatch) -> &'static str {
        kind_name(function.kind)
    }

    /// Human-readable report lines. One line per body line, so the host can
    /// indent every line uniformly.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for function in &self.functions {
            let container = function
                .container
                .as_ref()
                .map(|name| format!("{name}::"))
                .unwrap_or_default();
            lines.push(format!(
                "{}:{}-{} — {}{} ({})",
                function.file.display(),
                function.start_line + 1,
                function.end_line + 1,
                container,
                function.name,
                self.kind_label(function)
            ));
            for (line, text) in function.hits.iter().take(3) {
                lines.push(format!("  match {}: {text}", line + 1));
            }
            if let Some(docs) = &function.docs {
                lines.push(format!("  docs: {docs}"));
            }
            lines.push("  source:".to_string());
            let total = function.body.lines().count();
            for line in function.body.lines().take(40) {
                lines.push(format!("    {line}"));
            }
            if total > 40 {
                lines.push(format!("    … {} more lines", total - 40));
            }
            if function.body_truncated {
                lines.push(format!("    source truncated at {MAX_BODY_LINES} lines"));
            }
        }
        for note in &self.notes {
            lines.push(format!("note: {note}"));
        }
        lines
    }
}

/// Find functions whose declaration range contains `literal`.
pub fn find_functions(
    session: &mut Session,
    root: &Path,
    literal: &str,
    ignore_case: bool,
) -> Result<Located, String> {
    let literal = literal.trim();
    if literal.chars().count() < 2 {
        return Err("the search text needs at least two characters".to_string());
    }
    let root = root
        .canonicalize()
        .map_err(|error| format!("{}: {error}", root.display()))?;
    let needle = if ignore_case {
        literal.to_lowercase()
    } else {
        literal.to_string()
    };

    let mut notes = Vec::new();
    let profile = session.profile();
    let (files, truncated) = source_files(&root, profile.extension)?;
    if truncated {
        notes.push(format!(
            "searched the first {MAX_FILES} {} files",
            profile.name
        ));
    }

    let mut functions: Vec<FunctionMatch> = Vec::new();
    for file in files {
        let Ok(metadata) = std::fs::metadata(&file) else {
            continue;
        };
        if metadata.len() > MAX_FILE_BYTES {
            notes.push(format!(
                "skipped {} (larger than {} KiB)",
                display(&file, &root),
                MAX_FILE_BYTES / 1024
            ));
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&file) else {
            notes.push(format!("skipped {} (not UTF-8)", display(&file, &root)));
            continue;
        };
        let mut hits: Vec<(u32, String)> = text
            .lines()
            .enumerate()
            .filter(|(_, line)| {
                if ignore_case {
                    line.to_lowercase().contains(&needle)
                } else {
                    line.contains(&needle)
                }
            })
            .map(|(line, text)| (line as u32, text.trim().to_string()))
            .collect();
        if hits.is_empty() {
            continue;
        }
        if hits.len() > MAX_HITS_PER_FILE {
            notes.push(format!(
                "{} has more than {MAX_HITS_PER_FILE} matches; showing the first ones",
                display(&file, &root)
            ));
            hits.truncate(MAX_HITS_PER_FILE);
        }
        let symbols = match session.document_symbols(&file) {
            Ok(symbols) => symbols,
            Err(error) => {
                notes.push(format!("{}: {error}", display(&file, &root)));
                continue;
            }
        };
        let callables: Vec<&Symbol> = symbols
            .iter()
            .filter(|symbol| matches!(symbol.kind, FUNCTION | METHOD | 9))
            .collect();
        let mut groups: BTreeMap<(u32, u32, String), Vec<(u32, String)>> = BTreeMap::new();
        for (line, text) in hits {
            let enclosing = callables
                .iter()
                .filter(|symbol| symbol.start_line <= line && line <= symbol.end_line)
                .min_by_key(|symbol| {
                    (
                        symbol.end_line.saturating_sub(symbol.start_line),
                        std::cmp::Reverse(symbol.start_line),
                    )
                });
            match enclosing {
                Some(symbol) => groups
                    .entry((symbol.start_line, symbol.end_line, symbol.name.clone()))
                    .or_default()
                    .push((line, text)),
                None => notes.push(format!(
                    "{}:{} is outside a function",
                    display(&file, &root),
                    line + 1
                )),
            }
        }
        let lines: Vec<&str> = text.lines().collect();
        for ((start_line, end_line, name), hits) in groups {
            let Some(symbol) = callables
                .iter()
                .find(|symbol| {
                    symbol.start_line == start_line
                        && symbol.end_line == end_line
                        && symbol.name == name
                })
                .copied()
            else {
                continue;
            };
            let mut symbol = symbol.clone();
            session.enrich(&mut symbol);
            let span = (end_line.saturating_sub(start_line) + 1) as usize;
            let body_truncated = span > MAX_BODY_LINES;
            let body = lines
                .iter()
                .skip(start_line as usize)
                .take(span.min(MAX_BODY_LINES))
                .copied()
                .collect::<Vec<_>>()
                .join("\n");
            functions.push(FunctionMatch {
                file: file.strip_prefix(&root).unwrap_or(&file).to_path_buf(),
                name: symbol.name.clone(),
                kind: symbol.kind,
                container: symbol.container.clone(),
                start_line,
                end_line,
                docs: symbol.docs_text(),
                body,
                body_truncated,
                hits,
            });
        }
    }

    functions.sort_by(|a, b| {
        a.file
            .cmp(&b.file)
            .then(a.start_line.cmp(&b.start_line))
            .then(a.name.cmp(&b.name))
    });
    functions.dedup_by(|a, b| {
        a.file == b.file
            && a.start_line == b.start_line
            && a.end_line == b.end_line
            && a.name == b.name
    });
    if functions.len() > MAX_FUNCTIONS {
        notes.push(format!(
            "{} functions match; showing the first {MAX_FUNCTIONS}",
            functions.len()
        ));
        functions.truncate(MAX_FUNCTIONS);
    }
    Ok(Located {
        literal: literal.to_string(),
        functions,
        notes,
    })
}

pub(crate) fn source_files(root: &Path, extension: &str) -> Result<(Vec<PathBuf>, bool), String> {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) => {
                // An unreadable subdirectory should not abort the search.
                let _ = error;
                continue;
            }
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if file_type.is_dir() {
                if name.starts_with('.')
                    || matches!(name.as_str(), "target" | "node_modules" | "vendor")
                {
                    continue;
                }
                stack.push(entry.path());
            } else if file_type.is_file() && name.ends_with(extension) {
                if files.len() >= MAX_FILES {
                    files.sort();
                    return Ok((files, true));
                }
                files.push(entry.path());
            }
        }
    }
    files.sort();
    Ok((files, false))
}

fn display(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_build_and_hidden_directories() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tmpagent")
            .join(format!("lsp-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).expect("src");
        std::fs::create_dir_all(root.join("target")).expect("target");
        std::fs::create_dir_all(root.join(".hidden")).expect("hidden");
        std::fs::write(root.join("src/lib.rs"), "pub fn a() {}\n").expect("lib");
        std::fs::write(root.join("target/built.rs"), "pub fn b() {}\n").expect("built");
        std::fs::write(root.join(".hidden/secret.rs"), "pub fn c() {}\n").expect("secret");
        let (files, truncated) = source_files(&root, ".rs").expect("walk");
        assert!(!truncated);
        assert_eq!(files.len(), 1, "{files:?}");
        assert!(files[0].ends_with("src/lib.rs"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
