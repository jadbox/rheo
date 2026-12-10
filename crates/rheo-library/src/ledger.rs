//! Single-file JSON ledger: the cache/index for global library queries.
//!
//! The library directory holds only content (plain files and folder symlinks).
//! The ledger lives next to it and stores, per document, the BM25 embedding and
//! the metadata needed to decide whether that embedding is still valid.
//!
//! Writes are atomic (tmp + rename) and the file carries a schema version so a
//! future format can refuse cleanly rather than misread.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::dir::ledger_path;

pub const LEDGER_VERSION: u32 = 1;

/// BM25 embedder parameters. `avgdl` is the corpus average document length in
/// tokens. It is stored once in the ledger header (BM25 is a corpus-level
/// model) and copied onto each record so a record can describe itself.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EmbedderConfig {
    /// Corpus average document length (tokens). `0.0` means "not fitted yet".
    pub avgdl: f32,
    /// BM25 k1 (term-frequency saturation).
    pub k1: f32,
    /// BM25 b (length normalization).
    pub b: f32,
    /// Language used by the tokenizer, e.g. "english".
    pub language: String,
}

impl Default for EmbedderConfig {
    fn default() -> Self {
        Self {
            avgdl: 0.0,
            k1: 1.2,
            b: 0.75,
            language: "english".to_string(),
        }
    }
}

impl EmbedderConfig {
    /// True once the corpus average length has been fitted.
    /// Returns `true` when `self.avgdl` is greater than 0.
    pub fn is_fitted(&self) -> bool {
        self.avgdl > 0.0
    }
}

/// One indexed document. `relpath` is the key and is relative to the library:
/// plain files use the file name; folder documents use `<folder>/<sub-path>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerRecord {
    /// Relative path within the library (the index key).
    pub relpath: String,
    /// Entry name (file name or folder symlink name).
    pub entry_name: String,
    /// Absolute path to the document as indexed.
    pub abs_path: String,
    /// Size at sync time. With `mtime_ns`, detects a changed file.
    pub size: u64,
    /// mtime nanoseconds at sync time. With `size`, detects a changed file.
    pub mtime_ns: i64,
    /// Provenance: where the entry came from (original file path or folder).
    pub source: String,
    pub pages: usize,
    /// Tokenized document length (BM25's `dl`). Zero for non-text placeholders.
    pub token_count: u32,
    /// Embedding as `[token_index, weight]` pairs; empty for placeholders.
    pub embedding: Vec<(u32, f32)>,
    /// The embedder config that produced `embedding`.
    pub embedder_config: EmbedderConfig,
}

impl LedgerRecord {
    /// A document that was seen but cannot be text-embedded (e.g. a PDF).
    /// Returns `true` when the embedding is not empty.
    pub fn is_searchable(&self) -> bool {
        !self.embedding.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ledger {
    pub version: u32,
    /// Corpus-level embedder parameters (authoritative for queries).
    #[serde(default)]
    pub config: EmbedderConfig,
    pub records: BTreeMap<String, LedgerRecord>,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            version: LEDGER_VERSION,
            config: EmbedderConfig::default(),
            records: BTreeMap::new(),
        }
    }
}

pub fn load(path: &Path) -> Result<Ledger, String> {
    let body = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let ledger: Ledger =
        serde_json::from_str(&body).map_err(|e| format!("{} is corrupt: {e}", path.display()))?;
    if ledger.version != LEDGER_VERSION {
        return Err(format!(
            "{}: unsupported ledger version {} (expected {LEDGER_VERSION})",
            path.display(),
            ledger.version
        ));
    }
    Ok(ledger)
}

/// Load the default ledger, or an empty ledger when it is missing. A corrupt
/// ledger is reported rather than silently discarded: the caller can rebuild
/// it with `rheo ls --index`.
pub fn load_default() -> Result<Ledger, String> {
    let path = ledger_path();
    if !path.exists() {
        return Ok(Ledger::default());
    }
    load(&path)
}

pub fn save(path: &Path, ledger: &Ledger) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    // Per-process tmp name: concurrent saves must not clobber one shared
    // tmp file (two `rheo` processes syncing the same library is normal).
    let tmp = path.with_file_name(format!(
        "{}.tmp-{}",
        path.file_name().map_or_else(|| "ledger".to_string(), |name| name.to_string_lossy().into_owned()),
        std::process::id()
    ));
    let body = serde_json::to_string_pretty(ledger).map_err(|e| format!("{e}"))?;
    fs::write(&tmp, body).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(())
}

pub fn save_default(ledger: &Ledger) -> Result<(), String> {
    save(&ledger_path(), ledger)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SyncOutcome {
    pub embedded: usize,
    /// Documents written as placeholders because no converted text was
    /// available (e.g. a PDF whose mirror does not exist yet). They are
    /// not searchable and not counted as embedded.
    pub pending: usize,
    pub reused: usize,
    pub removed: usize,
    /// True when the corpus average length was refitted and every document was
    /// re-embedded (first index, explicit reindex, or a large length drift).
    pub full_reindex: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "rheo-ledger-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip_through_path() {
        let dir = temp_dir();
        let path = dir.join("ledger.json");
        let mut ledger = Ledger {
            config: EmbedderConfig {
                avgdl: 12.0,
                ..EmbedderConfig::default()
            },
            ..Ledger::default()
        };
        ledger.records.insert(
            "rust.txt".to_string(),
            LedgerRecord {
                relpath: "rust.txt".to_string(),
                entry_name: "rust.txt".to_string(),
                abs_path: "/tmp/rust.txt".to_string(),
                size: 42,
                mtime_ns: 7,
                source: "/tmp/rust-src.txt".to_string(),
                pages: 1,
                token_count: 9,
                embedding: vec![(3, 1.5)],
                embedder_config: ledger.config.clone(),
            },
        );
        save(&path, &ledger).unwrap();
        let loaded = load(&path).unwrap();
        assert_eq!(
            loaded.records.get("rust.txt").unwrap().embedding,
            vec![(3, 1.5)]
        );
        assert_eq!(loaded.config.avgdl, 12.0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_ledger_is_an_error_not_silence() {
        let dir = temp_dir();
        let path = dir.join("ledger.json");
        fs::write(&path, b"{ not json").unwrap();
        assert!(load(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrong_version_is_refused() {
        let dir = temp_dir();
        let path = dir.join("ledger.json");
        fs::write(&path, br#"{"version": 999, "config": {"avgdl": 1.0, "k1": 1.2, "b": 0.75, "language": "english"}, "records": {}}"#).unwrap();
        assert!(load(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
