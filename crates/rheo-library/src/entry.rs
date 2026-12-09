//! Library entry enumeration: plain files plus folder symlinks (recursive).
//!
//! Enumeration is metadata-only. It never reads document contents, so `ask`
//! does not pay a corpus scan just to list entries; page counts are computed
//! when a document is embedded and then live in the ledger.

use std::fs;
use std::path::{Path, PathBuf};

use crate::dir::{library_dir, max_files};

const SUPPORTED_EXTS: [&str; 5] = ["pdf", "txt", "md", "markdown", "rhl"];
const MAX_FOLDER_DEPTH: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Folder,
}

/// One document inside a folder symlink (or a plain file).
#[derive(Debug, Clone)]
pub struct FolderDoc {
    /// Relative path within the library, e.g. "book/chapter-2.md".
    pub relpath: String,
    /// The source file (the PDF, or the text file itself).
    pub path: PathBuf,
    /// Where readable text lives: `path` for text files, the converted-text
    /// mirror for a PDF that was turned into text.
    pub text_path: PathBuf,
    pub size: u64,
    /// True when readable text is available (a text file or a converted PDF).
    pub is_text: bool,
}

#[derive(Debug, Clone)]
pub struct Entry {
    /// Entry name (file name or folder symlink name).
    pub name: String,
    pub kind: EntryKind,
    /// Path to the file, or to the folder symlink itself.
    pub path: PathBuf,
    pub bytes: u64,
    /// Original source (folder: canonical folder path; file: empty until the
    /// ledger records where it came from).
    pub source: String,
    /// A symlink whose target is missing. Kept so `ls` and `rm` can address it.
    pub broken: bool,
    /// For folder entries: the flattened docs (sorted, hidden skipped).
    pub docs: Vec<FolderDoc>,
}

pub fn supported_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| SUPPORTED_EXTS.contains(&extension.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Whether a path is readable as UTF-8 text (PDFs are not).
pub fn is_text_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "txt" | "md" | "markdown" | "rhl"
            )
        })
        .unwrap_or(false)
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// The relative path of a doc within the library, e.g. "book/chapter-2.md".
fn doc_relpath(entry_name: &str, walk_rel: &Path) -> String {
    if walk_rel.as_os_str().is_empty() {
        return entry_name.to_string();
    }
    format!("{entry_name}/{}", walk_rel.to_string_lossy())
}

/// Bump when `scripts/pdf-to-text.sh`'s text extraction changes: mirrors
/// embed the version, so a converter change regenerates every mirror once
/// instead of serving stale plain extraction forever. (v2: column-aware `-bbox` extraction; v3: dense-page gutter
/// threshold lowered so ragged-edge pages split instead of falling
/// back to interleaved plain text.)
pub const CONVERT_VERSION: u64 = 3;

/// Where the converted text for a folder PDF is cached.
///
/// Keyed by library-relative path (`notes/book.pdf` -> `text/notes/book.pdf.v3.txt`)
/// so a mirror can never collide with a real sibling text file.
/// Returns `true` when `mirror_is_fresh(&text_mirror(relpath), source)`.
pub fn text_mirror(relpath: &str) -> PathBuf {
    crate::dir::text_dir().join(format!("{relpath}.v{CONVERT_VERSION}.txt"))
}

/// A sibling text file for a PDF (`book.pdf` -> `book.txt`/`book.md`/`book.markdown`).
/// When one exists it is the document; the PDF is ignored.
fn sibling_text(path: &Path) -> Option<PathBuf> {
    let stem = path.file_stem()?.to_str()?;
    let parent = path.parent()?;
    ["txt", "md", "markdown"].iter().find_map(|extension| {
        let candidate = parent.join(format!("{stem}.{extension}"));
        candidate.is_file().then_some(candidate)
    })
}

/// A converted PDF counts only while its mirror is at least as new as the PDF.
/// A newer PDF makes the mirror stale, so it is indexed as an unindexed
/// placeholder until `rheo add <folder>` converts it again.
fn mirror_is_fresh(mirror: &Path, source: &Path) -> bool {
    let Ok(mirror_time) = fs::metadata(mirror).and_then(|meta| meta.modified()) else {
        return false;
    };
    let Ok(source_time) = fs::metadata(source).and_then(|meta| meta.modified()) else {
        return false;
    };
    mirror_time >= source_time
}

/// Whether a folder PDF already has a fresh converted-text mirror.
/// Returns `true` when `mirror_is_fresh(&text_mirror(relpath), source)`.
pub fn text_mirror_fresh(relpath: &str, source: &Path) -> bool {
    mirror_is_fresh(&text_mirror(relpath), source)
}

/// Build one document from a file. Hidden, unsupported, and sibling-shadowed
/// PDFs return `None`.
fn make_doc(entry_name: &str, path: &Path, walk_rel: &Path) -> Option<FolderDoc> {
    let meta = fs::metadata(path).ok()?;
    let ext = extension(path);
    if !SUPPORTED_EXTS.contains(&ext.as_str()) {
        return None;
    }
    let relpath = doc_relpath(entry_name, walk_rel);
    if ext == "pdf" {
        // A sibling text file wins: ignore the PDF rather than duplicate it.
        if sibling_text(path).is_some() {
            return None;
        }
        let mirror = text_mirror(&relpath);
        let (text_path, is_text) = if mirror_is_fresh(&mirror, path) {
            (mirror, true)
        } else {
            (path.to_path_buf(), false)
        };
        // Validate against the text we embed (the mirror), not the source PDF,
        // so a reconverted mirror is re-embedded.
        let size = fs::metadata(&text_path).map_or(meta.len(), |meta| meta.len());
        return Some(FolderDoc {
            relpath,
            path: path.to_path_buf(),
            text_path,
            size,
            is_text,
        });
    }
    Some(FolderDoc {
        relpath,
        path: path.to_path_buf(),
        text_path: path.to_path_buf(),
        size: meta.len(),
        is_text: true,
    })
}

/// Walk a folder (or folder symlink), returning `(relative, absolute)` files.
///
/// Depth-limited, cycle-safe (canonical-path visited set), hidden entries
/// skipped, deterministic order, capped for safety.
fn walk_files(folder: &Path) -> Vec<(PathBuf, PathBuf)> {
    let limit = max_files().saturating_mul(8).max(max_files());
    let mut files = Vec::new();
    let mut seen_dirs = std::collections::HashSet::new();
    let mut queue: std::collections::VecDeque<(PathBuf, PathBuf, usize)> =
        std::collections::VecDeque::new();
    queue.push_back((folder.to_path_buf(), PathBuf::new(), 0));
    while let Some((dir, rel, depth)) = queue.pop_front() {
        if depth >= MAX_FOLDER_DEPTH || files.len() >= limit {
            continue;
        }
        let canonical = dir.canonicalize().unwrap_or_else(|_| dir.clone());
        if !seen_dirs.insert(canonical) {
            continue;
        }
        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };
        let mut items: Vec<fs::DirEntry> = read_dir.flatten().collect();
        items.sort_by_key(|item| item.file_name());
        for item in items {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue; // hidden file or directory
            }
            let is_broken_symlink = fs::symlink_metadata(&path)
                .map(|meta| meta.file_type().is_symlink() && !path.exists())
                .unwrap_or(false);
            if is_broken_symlink {
                continue;
            }
            if path.is_dir() {
                queue.push_back((path, rel.join(&name), depth + 1));
                continue;
            }
            if path.is_file() {
                files.push((rel.join(&name), path));
                if files.len() >= limit {
                    break;
                }
            }
        }
    }
    files
}

/// Walk a folder and flatten its supported documents.
pub fn scan_folder(entry_name: &str, folder: &Path) -> Vec<FolderDoc> {
    let mut docs: Vec<FolderDoc> = walk_files(folder)
        .into_iter()
        .filter_map(|(rel, path)| make_doc(entry_name, &path, &rel))
        .take(max_files())
        .collect();
    docs.sort_by(|a, b| a.relpath.cmp(&b.relpath));
    docs
}

/// PDFs in a folder that need conversion, as `(relative, absolute)` pairs.
/// PDFs shadowed by a sibling text file are omitted.
pub fn folder_pdfs(folder: &Path) -> Vec<(PathBuf, PathBuf)> {
    walk_files(folder)
        .into_iter()
        .filter(|(_, path)| extension(path) == "pdf")
        .filter(|(_, path)| sibling_text(path).is_none())
        .take(max_files())
        .collect()
}

/// The original source stored for a folder entry: the canonical folder path.
fn canonical_source(folder: &Path) -> String {
    folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf())
        .display()
        .to_string()
}

fn entry_from_file(path: &Path, name: String) -> Option<Entry> {
    if !supported_extension(path) {
        return None;
    }
    let bytes = fs::metadata(path).ok()?.len();
    Some(Entry {
        name,
        kind: EntryKind::File,
        path: path.to_path_buf(),
        bytes,
        source: String::new(),
        broken: false,
        docs: Vec::new(),
    })
}

/// Cheap check for a usable library: reads the directory, never a folder tree.
/// Returns `true` when `read_dir.flatten().any(|item| { let name = item.file_name().to_string_lossy().to_string(); if name.starts_with('.') || name == "ledger.json" || name == "manifest.tsv" { return false; } supported_extension(&item.path()) || item.file_type().is_ok_and(|kind| kind.is_symlink()) })`.
pub fn has_entries() -> bool {
    let Ok(read_dir) = fs::read_dir(library_dir()) else {
        return false;
    };
    read_dir.flatten().any(|item| {
        let name = item.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name == "ledger.json" || name == "manifest.tsv" {
            return false;
        }
        supported_extension(&item.path()) || item.file_type().is_ok_and(|kind| kind.is_symlink())
    })
}

/// Enumerate the library: plain files and (recursive) folder symlinks.
pub fn enumerate() -> Result<Vec<Entry>, String> {
    let dir = library_dir();
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let read_dir = fs::read_dir(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut entries = Vec::new();
    for item in read_dir.flatten() {
        let path = item.path();
        let name = item.file_name().to_string_lossy().to_string();
        if name == "ledger.json" || name == "manifest.tsv" || name.starts_with('.') {
            continue; // never treat ledger/hidden files as entries
        }
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        let is_symlink = meta.file_type().is_symlink();
        if is_symlink && !path.exists() {
            // Broken link: keep it addressable for `ls` and `rm`.
            let source = fs::read_link(&path)
                .map(|target| target.display().to_string())
                .unwrap_or_default();
            entries.push(Entry {
                name,
                kind: EntryKind::Folder,
                path,
                bytes: 0,
                source,
                broken: true,
                docs: Vec::new(),
            });
            continue;
        }
        if is_symlink && path.is_dir() {
            let docs = scan_folder(&name, &path);
            let bytes = docs.iter().map(|doc| doc.size).sum();
            let source = canonical_source(&path);
            entries.push(Entry {
                name,
                kind: EntryKind::Folder,
                path,
                bytes,
                source,
                broken: false,
                docs,
            });
            continue;
        }
        if let Some(entry) = entry_from_file(&path, name) {
            entries.push(entry);
        }
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_extension_matches_case_insensitively() {
        assert!(supported_extension(Path::new("a.pdf")));
        assert!(supported_extension(Path::new("a.MD")));
        assert!(!supported_extension(Path::new("a.tsv")));
    }

    #[test]
    fn is_text_path_admits_only_text_sources() {
        assert!(is_text_path(Path::new("notes.MD")));
        assert!(is_text_path(Path::new("book.rhl")));
        assert!(is_text_path(Path::new("chapter.markdown")));
        assert!(!is_text_path(Path::new("scan.pdf")));
        assert!(!is_text_path(Path::new("no-extension")));
    }

    #[test]
    fn doc_relpath_joins_without_a_double_separator() {
        assert_eq!(doc_relpath("notes", Path::new("a.md")), "notes/a.md");
        assert_eq!(doc_relpath("notes", Path::new("")), "notes");
    }
}
