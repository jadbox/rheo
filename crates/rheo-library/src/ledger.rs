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
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use crate::dir::ledger_path;

pub const LEDGER_VERSION: u32 = 1;

/// Fast binary sidecar for the same ledger. The JSON file stays the
/// human-readable cache; the sidecar avoids parsing a 150 MB pretty JSON on
/// every query.
const BINARY_MAGIC: &[u8; 8] = b"RHEODB01";
const BINARY_VERSION: u32 = 1;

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

fn sidecar_path(path: &Path) -> PathBuf {
    path.with_extension("bin")
}

fn file_stamp(path: &Path) -> Option<(u64, i64)> {
    let meta = fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let mtime_ns = modified
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos() as i64;
    Some((meta.len(), mtime_ns))
}

fn io_err(path: &Path, error: std::io::Error) -> String {
    format!("{}: {error}", path.display())
}

fn write_u32<W: Write>(writer: &mut W, value: u32, path: &Path) -> Result<(), String> {
    writer
        .write_all(&value.to_le_bytes())
        .map_err(|error| io_err(path, error))
}

fn write_u64<W: Write>(writer: &mut W, value: u64, path: &Path) -> Result<(), String> {
    writer
        .write_all(&value.to_le_bytes())
        .map_err(|error| io_err(path, error))
}

fn write_i64<W: Write>(writer: &mut W, value: i64, path: &Path) -> Result<(), String> {
    writer
        .write_all(&value.to_le_bytes())
        .map_err(|error| io_err(path, error))
}

fn write_f32<W: Write>(writer: &mut W, value: f32, path: &Path) -> Result<(), String> {
    writer
        .write_all(&value.to_le_bytes())
        .map_err(|error| io_err(path, error))
}

fn write_str<W: Write>(writer: &mut W, value: &str, path: &Path) -> Result<(), String> {
    write_u64(writer, value.len() as u64, path)?;
    writer
        .write_all(value.as_bytes())
        .map_err(|error| io_err(path, error))
}

fn read_exact<R: Read>(reader: &mut R, buf: &mut [u8], path: &Path) -> Result<(), String> {
    reader.read_exact(buf).map_err(|error| io_err(path, error))
}

fn read_u32<R: Read>(reader: &mut R, path: &Path) -> Result<u32, String> {
    let mut buf = [0u8; 4];
    read_exact(reader, &mut buf, path)?;
    Ok(u32::from_le_bytes(buf))
}

fn read_u64<R: Read>(reader: &mut R, path: &Path) -> Result<u64, String> {
    let mut buf = [0u8; 8];
    read_exact(reader, &mut buf, path)?;
    Ok(u64::from_le_bytes(buf))
}

fn read_i64<R: Read>(reader: &mut R, path: &Path) -> Result<i64, String> {
    let mut buf = [0u8; 8];
    read_exact(reader, &mut buf, path)?;
    Ok(i64::from_le_bytes(buf))
}

fn read_f32<R: Read>(reader: &mut R, path: &Path) -> Result<f32, String> {
    let mut buf = [0u8; 4];
    read_exact(reader, &mut buf, path)?;
    Ok(f32::from_le_bytes(buf))
}

fn read_len<R: Read>(reader: &mut R, limit: usize, path: &Path) -> Result<usize, String> {
    let value = read_u64(reader, path)?;
    let value = usize::try_from(value)
        .map_err(|_| format!("{}: corrupt ledger length", path.display()))?;
    if value > limit {
        return Err(format!("{}: corrupt ledger length {value}", path.display()));
    }
    Ok(value)
}

fn read_str<R: Read>(reader: &mut R, limit: usize, path: &Path) -> Result<String, String> {
    let len = read_len(reader, limit, path)?;
    let mut buf = vec![0u8; len];
    read_exact(reader, &mut buf, path)?;
    String::from_utf8(buf).map_err(|_| format!("{}: corrupt ledger string", path.display()))
}

fn write_config<W: Write>(
    writer: &mut W,
    config: &EmbedderConfig,
    path: &Path,
) -> Result<(), String> {
    write_f32(writer, config.avgdl, path)?;
    write_f32(writer, config.k1, path)?;
    write_f32(writer, config.b, path)?;
    write_str(writer, &config.language, path)
}

fn read_config<R: Read>(reader: &mut R, limit: usize, path: &Path) -> Result<EmbedderConfig, String> {
    Ok(EmbedderConfig {
        avgdl: read_f32(reader, path)?,
        k1: read_f32(reader, path)?,
        b: read_f32(reader, path)?,
        language: read_str(reader, limit, path)?,
    })
}

fn save_binary(path: &Path, ledger: &Ledger) -> Result<(), String> {
    let sidecar = sidecar_path(path);
    let (json_len, json_mtime_ns) =
        file_stamp(path).ok_or_else(|| format!("{}: missing ledger stamp", path.display()))?;
    let tmp = sidecar.with_file_name(format!(
        "{}.tmp-{}",
        sidecar
            .file_name()
            .map_or_else(|| "ledger.bin".to_string(), |name| name.to_string_lossy().into_owned()),
        std::process::id()
    ));
    let file = File::create(&tmp).map_err(|error| io_err(&tmp, error))?;
    let mut writer = BufWriter::with_capacity(64 * 1024, file);
    writer
        .write_all(BINARY_MAGIC)
        .map_err(|error| io_err(&tmp, error))?;
    write_u32(&mut writer, BINARY_VERSION, &tmp)?;
    write_u64(&mut writer, json_len, &tmp)?;
    write_i64(&mut writer, json_mtime_ns, &tmp)?;
    write_u32(&mut writer, ledger.version, &tmp)?;
    write_config(&mut writer, &ledger.config, &tmp)?;
    write_u64(&mut writer, ledger.records.len() as u64, &tmp)?;
    for (key, record) in &ledger.records {
        write_str(&mut writer, key, &tmp)?;
        write_str(&mut writer, &record.relpath, &tmp)?;
        write_str(&mut writer, &record.entry_name, &tmp)?;
        write_str(&mut writer, &record.abs_path, &tmp)?;
        write_u64(&mut writer, record.size, &tmp)?;
        write_i64(&mut writer, record.mtime_ns, &tmp)?;
        write_str(&mut writer, &record.source, &tmp)?;
        write_u64(&mut writer, record.pages as u64, &tmp)?;
        write_u32(&mut writer, record.token_count, &tmp)?;
        let pairs = record.embedding.len();
        write_u64(&mut writer, pairs as u64, &tmp)?;
        for &(index, weight) in &record.embedding {
            write_u32(&mut writer, index, &tmp)?;
            write_f32(&mut writer, weight, &tmp)?;
        }
        write_config(&mut writer, &record.embedder_config, &tmp)?;
    }
    writer.flush().map_err(|error| io_err(&tmp, error))?;
    fs::rename(&tmp, &sidecar).map_err(|error| io_err(&sidecar, error))
}

fn load_binary(path: &Path, stamp: (u64, i64)) -> Result<Ledger, String> {
    let sidecar = sidecar_path(path);
    let file = File::open(&sidecar).map_err(|error| io_err(&sidecar, error))?;
    let file_len = usize::try_from(
        file.metadata()
            .map_err(|error| io_err(&sidecar, error))?
            .len(),
    )
    .unwrap_or(usize::MAX);
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut magic = [0u8; 8];
    read_exact(&mut reader, &mut magic, &sidecar)?;
    if &magic != BINARY_MAGIC {
        return Err(format!("{}: bad binary ledger magic", sidecar.display()));
    }
    if read_u32(&mut reader, &sidecar)? != BINARY_VERSION {
        return Err(format!("{}: stale binary ledger version", sidecar.display()));
    }
    if read_u64(&mut reader, &sidecar)? != stamp.0
        || read_i64(&mut reader, &sidecar)? != stamp.1
    {
        return Err(format!("{}: stale binary ledger", sidecar.display()));
    }
    let version = read_u32(&mut reader, &sidecar)?;
    if version != LEDGER_VERSION {
        return Err(format!(
            "{}: unsupported ledger version {version} (expected {LEDGER_VERSION})",
            path.display()
        ));
    }
    let config = read_config(&mut reader, file_len, &sidecar)?;
    let record_count = read_len(&mut reader, file_len, &sidecar)?;
    let pair_limit = file_len.saturating_div(8).saturating_add(1);
    let mut records = BTreeMap::new();
    for _ in 0..record_count {
        let key = read_str(&mut reader, file_len, &sidecar)?;
        let relpath = read_str(&mut reader, file_len, &sidecar)?;
        let entry_name = read_str(&mut reader, file_len, &sidecar)?;
        let abs_path = read_str(&mut reader, file_len, &sidecar)?;
        let size = read_u64(&mut reader, &sidecar)?;
        let mtime_ns = read_i64(&mut reader, &sidecar)?;
        let source = read_str(&mut reader, file_len, &sidecar)?;
        let pages = read_len(&mut reader, file_len, &sidecar)?;
        let token_count = read_u32(&mut reader, &sidecar)?;
        let pair_count = read_len(&mut reader, pair_limit, &sidecar)?;
        let mut embedding = Vec::with_capacity(pair_count);
        for _ in 0..pair_count {
            let index = read_u32(&mut reader, &sidecar)?;
            let weight = read_f32(&mut reader, &sidecar)?;
            embedding.push((index, weight));
        }
        let embedder_config = read_config(&mut reader, file_len, &sidecar)?;
        records.insert(
            key,
            LedgerRecord {
                relpath,
                entry_name,
                abs_path,
                size,
                mtime_ns,
                source,
                pages,
                token_count,
                embedding,
                embedder_config,
            },
        );
    }
    Ok(Ledger {
        version,
        config,
        records,
    })
}

pub fn load(path: &Path) -> Result<Ledger, String> {
    let stamp = file_stamp(path);
    if let Some(stamp) = stamp
        && sidecar_path(path).exists()
        && let Ok(ledger) = load_binary(path, stamp)
    {
        return Ok(ledger);
    }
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
    // Seed the fast sidecar for the next read; a failed cache write never
    // invalidates the JSON load.
    let _ = save_binary(path, &ledger);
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
    save_binary(path, ledger)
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
    fn binary_sidecar_round_trips_and_stale_bytes_fall_back_to_json() {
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
                pages: 2,
                token_count: 9,
                embedding: vec![(3, 1.5), (8, 0.25)],
                embedder_config: ledger.config.clone(),
            },
        );
        save(&path, &ledger).unwrap();
        assert!(sidecar_path(&path).exists());
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.records["rust.txt"].embedding, vec![(3, 1.5), (8, 0.25)]);
        assert_eq!(loaded.records["rust.txt"].pages, 2);
        // A corrupt sidecar is a cache miss, not a ledger error; the JSON is
        // still the source of truth and the sidecar is repaired.
        fs::write(sidecar_path(&path), b"garbage").unwrap();
        let repaired = load(&path).unwrap();
        assert_eq!(repaired.config.avgdl, 12.0);
        assert_eq!(repaired.records["rust.txt"].token_count, 9);
        // A changed JSON invalidates the sidecar stamp: never serve stale
        // records after a ledger edit.
        let other = Ledger {
            config: EmbedderConfig {
                avgdl: 99.0,
                ..EmbedderConfig::default()
            },
            ..Ledger::default()
        };
        fs::write(&path, serde_json::to_string(&other).unwrap()).unwrap();
        let changed = load(&path).unwrap();
        assert_eq!(changed.config.avgdl, 99.0);
        assert!(changed.records.is_empty());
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
