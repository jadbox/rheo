//! Environment-derived locations for the library and the ledger.

use std::path::PathBuf;

/// Default library directory: `$RHEO_LIBRARY_DIR` > `$XDG_CONFIG_HOME/rheo-llm/library`
/// > `~/.config/rheo-llm/library` > temp fallback.
pub fn library_dir() -> PathBuf {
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

/// Directory for the ledger: `$RHEO_LEDGER_DIR` > the parent of the library
/// directory. When `RHEO_LIBRARY_DIR` is set, the parent of that directory is
/// the default ledger location, so tests stay isolated.
pub fn ledger_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("RHEO_LEDGER_DIR") {
        return PathBuf::from(dir);
    }
    let dir = library_dir();
    match dir.parent() {
        Some(parent) => parent.to_path_buf(),
        None => dir,
    }
}

/// Ledger file path: `$RHEO_LEDGER_DIR/ledger.json` > `<parent of library>/ledger.json`.
pub fn ledger_path() -> PathBuf {
    ledger_dir().join("ledger.json")
}

/// Where folder PDFs are converted to text: `$RHEO_TEXT_DIR` > `<ledger dir>/text`.
/// Kept out of the library directory so the library stays pure content and the
/// user's linked folder is never written to.
pub fn text_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("RHEO_TEXT_DIR") {
        return PathBuf::from(dir);
    }
    ledger_dir().join("text")
}

/// Max documents enumerated per folder (safety valve; a folder with more
/// documents is truncated deterministically).
pub fn max_files() -> usize {
    std::env::var("RHEO_LIBRARY_MAX_FILES")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(500)
}
