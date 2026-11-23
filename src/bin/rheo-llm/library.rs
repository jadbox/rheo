//! Global document library under `~/.config/rheo-llm/library` (or `RHEO_LIBRARY_DIR`).
//!
//! `rheo add <file>` converts a PDF once (or copies a text/markdown/.rhl file)
//! into the global library. `rheo ls` lists stored books. `rheo rm <name>`
//! removes one. When `ask`, `suggest`, or `--agent` is invoked without an
//! explicit file, `resolve_for_question` selects the best matching library book
//! by exact token/name overlap.

use crate::ask;
use rheo_reason::json::Json;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) pages: usize,
    pub(crate) bytes: u64,
    pub(crate) source: String,
}

pub(crate) fn library_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("RHEO_LIBRARY_DIR") {
        return PathBuf::from(dir);
    }
    if let Some(cfg) = std::env::var_os("XDG_CONFIG_HOME") {
        return PathBuf::from(cfg).join("rheo-llm/library");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config/rheo-llm/library");
    }
    std::env::temp_dir().join("rheo-llm-library")
}

pub(crate) fn list_entries() -> Result<Vec<Entry>, String> {
    let dir = library_dir();
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let meta = load_manifest(&dir);
    let mut entries = Vec::new();
    let rd = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for item in rd.flatten() {
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name == "manifest.tsv" || name.starts_with('.') {
            continue;
        }
        let bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let (pages, source) = meta.get(name).cloned().unwrap_or_else(|| {
            let pages = fs::read_to_string(&path)
                .map(|t| t.split('\u{c}').count())
                .unwrap_or(1);
            (pages, String::new())
        });
        entries.push(Entry {
            name: name.to_string(),
            path,
            pages,
            bytes,
            source,
        });
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

pub(crate) fn has_books() -> bool {
    list_entries().is_ok_and(|e| !e.is_empty())
}

pub(crate) fn add_command(args: &[String]) -> Result<ExitCode, String> {
    let mut file: Option<String> = None;
    let mut name_override: Option<String> = None;
    let mut refresh = false;
    let mut cache_dir: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo-llm add <file.pdf|.txt|.md|.rhl> [--name <alias>] [--refresh]\n\
                     \n\
                     Convert a PDF (if needed) or copy a text file into the global\n\
                     library (~/.config/rheo-llm/library) so `ask`, `suggest`, and\n\
                     `--agent` can use it without naming a file."
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--name" => {
                name_override = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--name` requires a name".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--cache-dir" => {
                cache_dir = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--cache-dir` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--refresh" => {
                refresh = true;
                index += 1;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if file.is_some() {
                    return Err("`add` accepts one file at a time".to_string());
                }
                file = Some(value.to_string());
                index += 1;
            }
        }
    }
    let file = file.ok_or_else(|| "`add` requires a file; see `rheo add --help`".to_string())?;
    let source_path = Path::new(&file);
    if !source_path.is_file() {
        return Err(format!("{file}: not a file"));
    }
    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    if !matches!(ext.as_str(), "pdf" | "txt" | "md" | "markdown" | "rhl") {
        return Err(format!("{file}: unsupported extension `.{ext}`"));
    }

    let raw_stem = name_override
        .as_deref()
        .or_else(|| source_path.file_stem().and_then(|s| s.to_str()))
        .unwrap_or("document");
    let stem = sanitize_name(raw_stem);
    let dest_ext = if ext == "pdf" { "txt" } else { ext.as_str() };
    let dest_name = format!("{stem}.{dest_ext}");

    let text = ask::load_document(&file, cache_dir.as_deref(), refresh)?;
    let pages = text.split('\u{c}').count();

    let dir = library_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let dest = dir.join(&dest_name);
    fs::write(&dest, text.as_bytes()).map_err(|e| format!("{}: {e}", dest.display()))?;

    let canonical_src = source_path
        .canonicalize()
        .unwrap_or_else(|_| source_path.to_path_buf());
    let mut meta = load_manifest(&dir);
    meta.insert(
        dest_name.clone(),
        (pages, canonical_src.display().to_string()),
    );
    save_manifest(&dir, &meta)?;

    println!(
        "added: {dest_name} ({pages} pages, {} bytes) -> {}",
        text.len(),
        dest.display()
    );
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn ls_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm ls [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => json = true,
            other => return Err(format!("unknown option `{other}`")),
        }
    }
    let entries = list_entries()?;
    if json {
        let items: Vec<Json> = entries
            .iter()
            .map(|e| {
                Json::object(vec![
                    ("name", Json::string(&e.name)),
                    ("path", Json::string(e.path.display().to_string())),
                    ("pages", Json::number(e.pages)),
                    ("bytes", Json::number(e.bytes)),
                    ("source", Json::string(&e.source)),
                ])
            })
            .collect();
        println!(
            "{}",
            Json::object(vec![
                ("library", Json::string(library_dir().display().to_string())),
                ("books", Json::array(items)),
            ])
            .render()
        );
        return Ok(ExitCode::SUCCESS);
    }
    if entries.is_empty() {
        println!("library is empty ({})", library_dir().display());
        println!("hint: `rheo add <file.pdf|.txt>` adds a book");
        return Ok(ExitCode::SUCCESS);
    }
    println!("library ({}):", library_dir().display());
    for entry in entries {
        let src = if entry.source.is_empty() {
            String::new()
        } else {
            format!("  <- {}", entry.source)
        };
        println!(
            "  {}  ({} pages, {} bytes){src}",
            entry.name, entry.pages, entry.bytes
        );
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn rm_command(args: &[String]) -> Result<ExitCode, String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("usage: rheo-llm rm <name>");
        return Ok(ExitCode::SUCCESS);
    }
    let query = args
        .first()
        .ok_or_else(|| "`rm` requires a book name; see `rheo ls`".to_string())?;
    let entries = list_entries()?;
    let matches: Vec<&Entry> = entries
        .iter()
        .filter(|e| {
            let stem = Path::new(&e.name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&e.name);
            e.name.eq_ignore_ascii_case(query)
                || stem.eq_ignore_ascii_case(query)
                || e.name
                    .to_ascii_lowercase()
                    .starts_with(&query.to_ascii_lowercase())
        })
        .collect();
    if matches.is_empty() {
        return Err(format!("no book matching `{query}` in library"));
    }
    if matches.len() > 1 {
        let exact: Vec<&Entry> = matches
            .iter()
            .copied()
            .filter(|e| {
                let stem = Path::new(&e.name)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or(&e.name);
                e.name.eq_ignore_ascii_case(query) || stem.eq_ignore_ascii_case(query)
            })
            .collect();
        if exact.len() != 1 {
            let names: Vec<&str> = matches.iter().map(|e| e.name.as_str()).collect();
            return Err(format!(
                "`{query}` matches multiple books: {}",
                names.join(", ")
            ));
        }
        return remove_entry(exact[0]);
    }
    remove_entry(matches[0])
}

fn remove_entry(entry: &Entry) -> Result<ExitCode, String> {
    fs::remove_file(&entry.path).map_err(|e| format!("{}: {e}", entry.path.display()))?;
    let dir = library_dir();
    let mut meta = load_manifest(&dir);
    meta.remove(&entry.name);
    save_manifest(&dir, &meta)?;
    println!("removed: {}", entry.name);
    Ok(ExitCode::SUCCESS)
}

/// Choose the best matching book from the global library for a question.
/// Prints `library: <name>` on stderr so provenance stays visible.
pub(crate) fn resolve_for_question(question: &str) -> Result<String, String> {
    let entries = list_entries()?;
    if entries.is_empty() {
        return Err(
            "no document given and global library is empty (use `rheo add <file>`)".to_string(),
        );
    }
    if entries.len() == 1 || question.trim().is_empty() {
        let chosen = &entries[0];
        eprintln!("library: {}", chosen.name);
        return Ok(chosen.path.display().to_string());
    }

    let q_tokens = content_tokens(question);
    let mut scored: Vec<(usize, &Entry)> = entries
        .iter()
        .map(|entry| (score_entry(entry, &q_tokens), entry))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(&b.1.name)));

    let chosen = scored[0].1;
    eprintln!("library: {}", chosen.name);
    Ok(chosen.path.display().to_string())
}

fn score_entry(entry: &Entry, q_tokens: &[String]) -> usize {
    let name_tokens: BTreeSet<String> = entry
        .name
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| s.len() >= 2)
        .map(str::to_string)
        .collect();
    let mut score = 0usize;
    for tok in q_tokens {
        if name_tokens.contains(tok) {
            score += 20;
        }
    }
    if let Ok(text) = fs::read_to_string(&entry.path) {
        let low = text.to_ascii_lowercase();
        for tok in q_tokens {
            if low.contains(tok.as_str()) {
                score += 2;
            }
        }
    }
    score
}

fn content_tokens(text: &str) -> Vec<String> {
    const SKIP: &[&str] = &[
        "the", "and", "for", "with", "that", "this", "from", "into", "what", "who", "how", "does",
        "did", "can", "could", "should", "would", "many", "much", "are", "was", "were", "file",
        "folder", "create", "make", "using", "use", "about", "tell",
    ];
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        let tok = raw.to_ascii_lowercase();
        if tok.len() >= 3 && !SKIP.contains(&tok.as_str()) && seen.insert(tok.clone()) {
            out.push(tok);
        }
    }
    out
}

fn sanitize_name(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = s.trim_matches('_');
    if trimmed.is_empty() {
        "document".to_string()
    } else {
        trimmed.to_string()
    }
}

fn load_manifest(dir: &Path) -> std::collections::BTreeMap<String, (usize, String)> {
    let mut map = std::collections::BTreeMap::new();
    let path = dir.join("manifest.tsv");
    let Ok(body) = fs::read_to_string(path) else {
        return map;
    };
    for line in body.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() >= 3
            && let Ok(pages) = cols[1].parse::<usize>()
        {
            map.insert(cols[0].to_string(), (pages, cols[2].to_string()));
        }
    }
    map
}

fn save_manifest(
    dir: &Path,
    map: &std::collections::BTreeMap<String, (usize, String)>,
) -> Result<(), String> {
    let mut out = String::new();
    for (name, (pages, source)) in map {
        out.push_str(&format!("{name}\t{pages}\t{source}\n"));
    }
    fs::write(dir.join("manifest.tsv"), out).map_err(|e| format!("{}: {e}", dir.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_name_keeps_alnum_dash_underscore() {
        assert_eq!(
            sanitize_name("Learning the bash Shell"),
            "Learning_the_bash_Shell"
        );
        assert_eq!(sanitize_name("..."), "document");
    }
}
