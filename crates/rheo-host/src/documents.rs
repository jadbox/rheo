//! Shared document loading: text direct, PDF through the checkout script and
//! a bounded cache.

use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// How an extraction reports progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocProgress {
    /// `--quiet` or `--json`: no progress lines and no script updates.
    Off,
    /// A pipe: one `extracting:` line and one `cache:` line.
    Lines,
    /// A terminal: one throttled updating line owned by the script.
    Tty,
}

impl DocProgress {
    /// Decide once, at the CLI boundary. `--quiet`/`--json` win; otherwise a
    /// terminal gets an updating line and a pipe gets start/finish lines.
    pub fn detect(quiet: bool, json: bool) -> Self {
        if quiet || json {
            Self::Off
        } else if std::io::stderr().is_terminal() {
            Self::Tty
        } else {
            Self::Lines
        }
    }

    fn script_flag(self) -> &'static str {
        if self == Self::Tty { "1" } else { "0" }
    }
}

pub fn load_document(
    path: &str,
    cache_dir: Option<&Path>,
    pdf_script: &Path,
    refresh: bool,
) -> Result<String, String> {
    load_document_with(path, cache_dir, pdf_script, refresh, DocProgress::Lines)
}

pub fn load_document_with(
    path: &str,
    cache_dir: Option<&Path>,
    pdf_script: &Path,
    refresh: bool,
    progress: DocProgress,
) -> Result<String, String> {
    load_document_to(
        path,
        cache_dir,
        pdf_script,
        refresh,
        progress,
        &mut std::io::stderr(),
    )
}

/// The same PDF pipeline, in layout mode: each line keeps its x/y and font
/// metrics. It is a view for document regions, not prose.
pub fn load_layout_document(
    path: &str,
    cache_dir: Option<&Path>,
    pdf_script: &Path,
    refresh: bool,
) -> Result<String, String> {
    load_layout_document_with(path, cache_dir, pdf_script, refresh, DocProgress::Lines)
}

pub fn load_layout_document_with(
    path: &str,
    cache_dir: Option<&Path>,
    pdf_script: &Path,
    refresh: bool,
    progress: DocProgress,
) -> Result<String, String> {
    load_pdf_to(
        path,
        cache_dir,
        pdf_script,
        refresh,
        true,
        progress,
        &mut std::io::stderr(),
    )
}

/// The testable seam: progress is written to `ui`, not directly to stderr.
pub fn load_document_to<W: Write>(
    path: &str,
    cache_dir: Option<&Path>,
    pdf_script: &Path,
    refresh: bool,
    progress: DocProgress,
    ui: &mut W,
) -> Result<String, String> {
    load_pdf_to(path, cache_dir, pdf_script, refresh, false, progress, ui)
}

fn load_pdf_to<W: Write>(
    path: &str,
    cache_dir: Option<&Path>,
    pdf_script: &Path,
    refresh: bool,
    layout: bool,
    progress: DocProgress,
    ui: &mut W,
) -> Result<String, String> {
    let source = Path::new(path);
    if !source.is_file() {
        return Err(format!("{path}: not a file"));
    }
    let is_pdf = source
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"));
    if !is_pdf {
        return fs::read_to_string(source).map_err(|error| format!("{path}: {error}"));
    }

    let cache = cache_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(default_cache_dir);
    fs::create_dir_all(&cache).map_err(|error| format!("{}: {error}", cache.display()))?;
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("document");
    let stem = sanitize(stem);
    let key = file_key(source)?;
    let suffix = if layout { "-layout.txt" } else { ".txt" };
    let output = cache.join(format!("{stem}-{key:016x}{suffix}"));
    if output.is_file() && !refresh {
        // Quiet on a hit: the question's output is the answer, not the cache.
    } else {
        if !pdf_script.is_file() {
            return Err(format!(
                "PDF script not found: {} (set RHEO_PDF_SCRIPT)",
                pdf_script.display()
            ));
        }
        if progress == DocProgress::Lines {
            let _ = writeln!(
                ui,
                "extracting{}: {path}",
                if layout { " layout" } else { "" }
            );
            let _ = ui.flush();
        }
        // Write beside the cache entry, not into it: a killed extraction must
        // not look like a cached document to the next question.
        let partial = PathBuf::from(format!("{}.part", output.display()));
        let _ = fs::remove_file(&partial);
        let mut command = Command::new("bash");
        command
            .arg(pdf_script)
            .arg("--output")
            .arg(&partial)
            .env("RHEO_PDF_PROGRESS", progress.script_flag())
            // The child's stderr is piped (so the host can forward the `\r`
            // updates), so it is not itself a TTY. This flag attests that the
            // host's own stderr was a terminal when it chose `Tty`.
            .env(
                "RHEO_PDF_PROGRESS_HOST_TTY",
                if progress == DocProgress::Tty {
                    "1"
                } else {
                    "0"
                },
            );
        if layout {
            command.arg("--layout");
        }
        let status = if progress == DocProgress::Tty {
            // The script owns the one updating line; forward its raw bytes so
            // the `\r` updates reach the terminal unchanged.
            let mut child = command
                .arg(source)
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .map_err(|error| format!("pdf-to-text.sh: {error}"))?;
            if let Some(mut stderr) = child.stderr.take() {
                let mut buffer = [0u8; 4096];
                loop {
                    match stderr.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(read) => {
                            let _ = ui.write_all(&buffer[..read]);
                            let _ = ui.flush();
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }
            }
            child
                .wait()
                .map_err(|error| format!("pdf-to-text.sh: {error}"))?
        } else {
            command
                .arg(source)
                .stdout(Stdio::null())
                .stderr(Stdio::inherit())
                .status()
                .map_err(|error| format!("pdf-to-text.sh: {error}"))?
        };
        if !status.success() {
            let _ = fs::remove_file(&partial);
            return Err(format!("pdf-to-text.sh failed with {status}"));
        }
        fs::rename(&partial, &output).map_err(|error| {
            let _ = fs::remove_file(&partial);
            format!("{}: {error}", output.display())
        })?;
        trim_cache(&cache, &output, CACHE_LIMIT);
        if progress == DocProgress::Lines {
            let _ = writeln!(ui, "cache: {}", output.display());
            let _ = ui.flush();
        }
    }
    fs::read_to_string(&output).map_err(|error| format!("{}: {error}", output.display()))
}

pub fn default_cache_dir() -> PathBuf {
    if let Some(cache) = std::env::var_os("XDG_CACHE_HOME") {
        return PathBuf::from(cache).join("rheo-llm");
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".cache/rheo-llm");
    }
    std::env::temp_dir().join("rheo-llm-cache")
}

fn sanitize(value: &str) -> String {
    let value: String = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let value = value.trim_matches('_');
    if value.is_empty() {
        "document".to_string()
    } else {
        value.to_string()
    }
}

/// One gigabyte. Text and ledgers are cheap to rebuild next to a scan.
const CACHE_LIMIT: u64 = 1 << 30;

/// Keep the cache directory under `limit`: the oldest entries go first. The
/// entry just written and the lexicon artifact are never evicted.
fn trim_cache(cache: &Path, keep: &Path, limit: u64) {
    let Ok(entries) = fs::read_dir(cache) else {
        return;
    };
    let mut items: Vec<(PathBuf, u64, std::time::SystemTime)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path == keep || name.starts_with("wordnet-ask-") {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let modified = metadata
            .modified()
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        let size = if metadata.is_dir() {
            directory_size(&path)
        } else {
            metadata.len()
        };
        items.push((path, size, modified));
    }
    let mut total: u64 = items.iter().map(|(_, size, _)| *size).sum();
    if total <= limit {
        return;
    }
    items.sort_by_key(|(_, _, modified)| *modified);
    for (path, size, _) in items {
        if total <= limit {
            break;
        }
        let removed = if path.is_dir() {
            fs::remove_dir_all(&path).is_ok()
        } else {
            fs::remove_file(&path).is_ok()
        };
        if removed {
            total = total.saturating_sub(size);
        }
    }
}

fn directory_size(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut total = 0;
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        total += if metadata.is_dir() {
            directory_size(&entry.path())
        } else {
            metadata.len()
        };
    }
    total
}

/// Bump when `scripts/pdf-to-text.sh`'s text extraction changes: cache
/// entries embed the version, so a converter change re-extracts once
/// instead of serving stale plain extraction forever. (v2: column-aware
/// `-bbox` extraction replaces interleaved plain `pdftotext`.) Mirrors
/// `rheo_library::entry::CONVERT_VERSION`.
const PDF_TEXT_VERSION: u64 = 2;

fn file_key(path: &Path) -> Result<u64, String> {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("{}: {error}", path.display()))?;
    canonical.hash(&mut hasher);
    PDF_TEXT_VERSION.hash(&mut hasher);
    // Path plus size, not mtime: OCR is expensive and `touch` must not re-run
    // it. An in-place replacement of the same size is the price; `--refresh`
    // is the escape hatch.
    if let Ok(metadata) = fs::metadata(path) {
        metadata.len().hash(&mut hasher);
    }
    Ok(hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_key_ignores_mtime() {
        let path = std::env::temp_dir().join(format!("rheo-key-{}.pdf", std::process::id()));
        fs::write(&path, b"first body").expect("write");
        let first = file_key(&path).expect("key");
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&path, b"other body").expect("rewrite");
        assert_eq!(file_key(&path).expect("key"), first);
        fs::write(&path, b"a longer body").expect("grow");
        assert_ne!(file_key(&path).expect("key"), first);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn layout_uses_its_own_cache_entry() {
        let dir = std::env::temp_dir().join(format!("rheo-layout-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let pdf = dir.join("resume.pdf");
        fs::write(&pdf, b"not a real pdf").expect("pdf");
        let script = dir.join("pdf.sh");
        fs::write(
            &script,
            "out=''\n\
             while [ $# -gt 0 ]; do\n\
               case \"$1\" in --output) out=$2; shift 2 ;; *) shift ;; esac\n\
             done\n\
             printf '=== page 1 ===\\n=== line left=1 top=1 width=1 height=2 font=1 ===\\nSKILLS\\n' > \"$out\"\n",
        )
        .expect("script");
        let text = load_layout_document(pdf.to_str().expect("path"), Some(&dir), &script, true)
            .expect("layout");
        assert!(text.contains("SKILLS"), "{text}");
        let names: Vec<String> = fs::read_dir(&dir)
            .expect("entries")
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        assert!(
            names.iter().any(|name| name.ends_with("-layout.txt")),
            "{names:?}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn trim_evicts_the_oldest_entries_first() {
        let cache = std::env::temp_dir().join(format!("rheo-trim-{}", std::process::id()));
        let _ = fs::remove_dir_all(&cache);
        fs::create_dir_all(&cache).expect("cache");
        for (name, size) in [("old.txt", 600usize), ("new.txt", 600), ("keep.txt", 100)] {
            fs::write(cache.join(name), vec![b'x'; size]).expect("entry");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        fs::write(cache.join("wordnet-ask-deadbeef.lex"), b"xx").expect("lexicon");
        trim_cache(&cache, &cache.join("keep.txt"), 800);
        assert!(
            cache.join("keep.txt").is_file(),
            "the entry in use survives"
        );
        assert!(
            cache.join("wordnet-ask-deadbeef.lex").is_file(),
            "lexicon survives"
        );
        assert!(!cache.join("old.txt").exists(), "oldest goes first");
        let _ = fs::remove_dir_all(cache);
    }

    #[test]
    fn a_text_document_loads_directly_and_a_missing_path_refuses() {
        let dir = std::env::temp_dir().join(format!("rheo-host-doc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("notes.txt");
        fs::write(&path, "hello\n").unwrap();
        let text = load_document(
            path.to_str().unwrap(),
            None,
            Path::new("/nonexistent/pdf.sh"),
            false,
        )
        .expect("text document");
        assert_eq!(text, "hello\n");
        assert!(
            load_document(
                dir.join("missing.txt").to_str().unwrap(),
                None,
                Path::new("/nonexistent/pdf.sh"),
                false,
            )
            .is_err()
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
