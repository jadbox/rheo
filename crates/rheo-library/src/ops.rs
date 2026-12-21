//! Library operations: build/refresh the ledger and resolve the best document
//! for a question.
//!
//! The files are the source of truth; the ledger is a cache. Sync compares
//! `(size, mtime_ns)` per document and only re-reads/re-embeds what changed.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::bm25::{self, IndexEmbedder};
use crate::entry::{Entry, EntryKind, FolderDoc, enumerate, is_text_path};
use crate::ledger::{self, EmbedderConfig, Ledger, LedgerRecord, SyncOutcome};

/// Relative change in corpus `avgdl` that forces a full reindex. Below it,
/// documents keep the stored average; above it, every document is re-embedded
/// so the length normalization stays honest.
const AVGDL_DRIFT_LIMIT: f32 = 0.35;
const PAGE_MARKER: char = '\u{c}';

/// Sync the library or one entry (incremental).
///
/// `filter` is the library-relative name of an entry (file name or folder
/// symlink name); `None` syncs everything. Only changed documents are re-read
/// and re-embedded. If the corpus average length has drifted past
/// `AVGDL_DRIFT_LIMIT`, the whole corpus is re-embedded under the new average.
pub fn sync_entries(filter: Option<&str>) -> Result<SyncOutcome, String> {
    sync_loaded(filter, false).map(|(outcome, _ledger)| outcome)
}

/// Sync and return the ledger from the same load, so a caller that immediately
/// searches does not parse the (large) ledger JSON twice.
pub fn sync_entries_with_ledger(
    filter: Option<&str>,
) -> Result<(SyncOutcome, Ledger), String> {
    sync_loaded(filter, false)
}

/// Rebuild the ledger from scratch: refit `avgdl` and re-embed every document.
pub fn reindex() -> Result<SyncOutcome, String> {
    sync_loaded(None, true).map(|(outcome, _ledger)| outcome)
}

/// Remove every ledger record for an entry (a file name, or a folder name and
/// its `name/` subtree). Used by `rm`. Does not touch the filesystem.
pub fn forget_entry(name: &str) -> Result<usize, String> {
    let mut ledger = ledger::load_default()?;
    let prefix = format!("{name}/");
    let before = ledger.records.len();
    ledger
        .records
        .retain(|key, _| key != name && !key.starts_with(&prefix));
    let removed = before - ledger.records.len();
    if removed > 0 {
        ledger::save_default(&ledger)?;
    }
    Ok(removed)
}

/// Remove the converted-text mirror for an entry (after `rm`). The cache is
/// derived data, so deleting it is safe; a bad name is a no-op.
pub fn forget_text(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') {
        return Ok(());
    }
    let dir = crate::dir::text_dir().join(name);
    if dir.is_dir() {
        fs::remove_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    }
    Ok(())
}

/// Record where a copied library file came from (provenance). The library
/// directory holds only content, so this lives in the ledger.
pub fn note_source(relpath: &str, source: &str) -> Result<(), String> {
    let mut ledger = ledger::load_default()?;
    if let Some(record) = ledger.records.get_mut(relpath) {
        record.source = source.to_string();
        ledger::save_default(&ledger)?;
    }
    Ok(())
}

fn sync_loaded(
    filter: Option<&str>,
    force_full: bool,
) -> Result<(SyncOutcome, ledger::Ledger), String> {
    let entries = enumerate()?;
    let docs = collect_docs(&entries);
    // A full reindex rebuilds a corrupt ledger; an incremental sync reports it
    // so the user can run `rheo ls --index`.
    let mut ledger = if force_full {
        ledger::load_default().unwrap_or_default()
    } else {
        ledger::load_default()?
    };

    let scope = filter.map(|name| (name.to_string(), format!("{name}/")));
    let in_scope = |relpath: &str| match &scope {
        None => true,
        Some((name, prefix)) => relpath == name || relpath.starts_with(prefix.as_str()),
    };

    // Which in-scope documents are new or changed?
    let changed: BTreeSet<&str> = docs
        .iter()
        .filter(|doc| in_scope(&doc.relpath))
        .filter(|doc| {
            ledger.records.get(&doc.relpath).is_none_or(|record| {
                record.size != doc.size
                    || record.mtime_ns != mtime_ns(&doc.text_path)
                    || (doc.is_text && record.embedding.is_empty())
            })
        })
        .map(|doc| doc.relpath.as_str())
        .collect();

    let need_all = force_full || !ledger.config.is_fitted();
    let mut texts: BTreeMap<&str, String> = BTreeMap::new();
    for doc in &docs {
        if doc.is_text
            && (need_all || changed.contains(doc.relpath.as_str()))
            && let Ok(text) = fs::read_to_string(&doc.text_path)
        {
            texts.insert(&doc.relpath, text);
        }
    }

    // Corpus average length: fresh counts where we have text, stored counts
    // otherwise (unchanged documents).
    let (total, count) =
        docs.iter()
            .filter(|doc| doc.is_text)
            .fold((0usize, 0usize), |(total, count), doc| {
                let tokens = texts
                    .get(doc.relpath.as_str())
                    .map(|text| bm25::token_count(text))
                    .or_else(|| {
                        ledger
                            .records
                            .get(&doc.relpath)
                            .map(|record| record.token_count as usize)
                    })
                    .unwrap_or(0);
                (total + tokens, count + 1)
            });
    let candidate_avgdl = bm25::corpus_avgdl(total, count);
    let full = need_all || avgdl_drift(ledger.config.avgdl, candidate_avgdl) > AVGDL_DRIFT_LIMIT;

    // A full pass must have every text, including documents not marked changed.
    if full && !need_all {
        for doc in &docs {
            if doc.is_text
                && !texts.contains_key(doc.relpath.as_str())
                && let Ok(text) = fs::read_to_string(&doc.text_path)
            {
                texts.insert(&doc.relpath, text);
            }
        }
    }

    let config = if full {
        EmbedderConfig {
            avgdl: candidate_avgdl,
            ..ledger.config.clone()
        }
    } else {
        ledger.config.clone()
    };
    let embedder = bm25::build_embedder(config.avgdl);
    let mut outcome = SyncOutcome {
        full_reindex: full,
        ..SyncOutcome::default()
    };

    if full {
        let mut next = BTreeMap::new();
        for doc in &docs {
            let record = record_for(
                doc,
                texts.get(doc.relpath.as_str()).map(String::as_str),
                &embedder,
                &config,
            );
            if record.is_searchable() {
                outcome.embedded += 1;
            } else {
                outcome.pending += 1;
            }
            next.insert(doc.relpath.clone(), record);
            // Progress + incremental saves: a first sync over a large
            // library outlasts casual timeouts, and a kill must not lose
            // the embeddings already computed.
            let processed = outcome.embedded + outcome.pending;
            if processed.is_multiple_of(10) {
                eprintln!("indexing library: {processed}/{} documents", docs.len());
                // Merge over the previous records (for documents still
                // present) so a kill or a concurrent writer can never
                // shrink the saved index below its previous state.
                let mut snapshot = ledger.clone();
                snapshot
                    .records
                    .retain(|relpath, _| docs.iter().any(|doc| &doc.relpath == relpath));
                snapshot
                    .records
                    .extend(next.iter().map(|(k, v)| (k.clone(), v.clone())));
                snapshot.config = config.clone();
                ledger::save_default(&snapshot)?;
            }
        }
        // Keep provenance learned at add time (a copied file's source).
        for (relpath, record) in next.iter_mut() {
            if let Some(old) = ledger.records.get(relpath)
                && old.source != old.abs_path
            {
                record.source = old.source.clone();
            }
        }
        outcome.removed = ledger
            .records
            .keys()
            .filter(|key| !next.contains_key(*key))
            .count();
        ledger.records = next;
        ledger.config = config;
    } else {
        for doc in &docs {
            if !in_scope(&doc.relpath) {
                continue;
            }
            if !changed.contains(doc.relpath.as_str()) {
                outcome.reused += 1;
                continue;
            }
            let mut record = record_for(
                doc,
                texts.get(doc.relpath.as_str()).map(String::as_str),
                &embedder,
                &config,
            );
            if let Some(old) = ledger.records.get(&doc.relpath)
                && old.source != old.abs_path
            {
                record.source = old.source.clone();
            }
            let searchable = record.is_searchable();
            ledger.records.insert(doc.relpath.clone(), record);
            if searchable {
                outcome.embedded += 1;
            } else {
                outcome.pending += 1;
            }
            let processed = outcome.embedded + outcome.pending;
            if processed == 1 {
                eprintln!("indexing library: embedding changed documents…");
            }
            // Same contract as the full pass: progress every 10, and a
            // periodic save so a kill keeps embeddings computed so far.
            if processed.is_multiple_of(10) {
                eprintln!(
                    "indexing library: {processed}/{} changed documents",
                    changed.len()
                );
                ledger::save_default(&ledger)?;
            }
        }
        // Prune records in scope whose document is gone.
        let before = ledger.records.len();
        ledger
            .records
            .retain(|key, _| !in_scope(key) || docs.iter().any(|doc| &doc.relpath == key));
        outcome.removed = before - ledger.records.len();
    }

    // The ledger file is corpus-sized; rewriting it when nothing changed
    // is the single largest cost of a stat-only sync. Save only on change
    // (a full pass always saves: it refits the embedder config).
    let dirty = full || outcome.embedded > 0 || outcome.pending > 0 || outcome.removed > 0;
    if dirty {
        ledger::save_default(&ledger)?;
    }
    Ok((outcome, ledger))
}

/// A searchable record when text is available, otherwise a placeholder.
fn record_for(
    doc: &FolderDoc,
    text: Option<&str>,
    embedder: &IndexEmbedder,
    config: &EmbedderConfig,
) -> LedgerRecord {
    // The embedding has one entry per token occurrence, so its length is the
    // document length BM25 normalizes by; no second tokenization is needed.
    let (embedding, token_count, pages) = match text {
        Some(text) => {
            let embedding = bm25::embed(embedder, text);
            let token_count = embedding.len() as u32;
            (embedding, token_count, pages_of(text))
        }
        None => (Vec::new(), 0, 1),
    };
    LedgerRecord {
        relpath: doc.relpath.clone(),
        entry_name: entry_name(&doc.relpath).to_string(),
        // The searchable content lives in the mirror for a converted PDF.
        abs_path: doc.text_path.display().to_string(),
        size: doc.size,
        mtime_ns: mtime_ns(&doc.text_path),
        // Provenance is the source file (the PDF), not the mirror.
        source: doc.path.display().to_string(),
        pages,
        token_count,
        embedding,
        embedder_config: config.clone(),
    }
}

fn collect_docs(entries: &[Entry]) -> Vec<FolderDoc> {
    entries
        .iter()
        .flat_map(|entry| match entry.kind {
            EntryKind::File => vec![FolderDoc {
                relpath: entry.name.clone(),
                path: entry.path.clone(),
                text_path: entry.path.clone(),
                size: entry.bytes,
                is_text: is_text_path(&entry.path),
            }],
            EntryKind::Folder => entry.docs.clone(),
        })
        .collect()
}

fn entry_name(relpath: &str) -> &str {
    relpath.split_once('/').map_or(relpath, |(entry, _)| entry)
}

fn pages_of(text: &str) -> usize {
    text.split(PAGE_MARKER).count().max(1)
}

/// Fresh mtime in nanoseconds (0 when unavailable).
fn mtime_ns(path: &Path) -> i64 {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_nanos() as i64)
        .unwrap_or(0)
}

fn avgdl_drift(stored: f32, candidate: f32) -> f32 {
    if stored <= 0.0 {
        return 1.0;
    }
    (stored - candidate).abs() / stored.max(candidate).max(1.0)
}

/// The winner plus the ranked candidates behind it.
#[derive(Debug, Clone)]
pub struct AskOutcome {
    /// Absolute path of the document that will be loaded.
    pub winner_path: PathBuf,
    /// Library-relative name of the loaded document.
    pub winner_relpath: String,
    /// Ranked `(relpath, score)` candidates, winner first.
    pub candidates: Vec<(String, f32)>,
    /// Whether this query triggered a full reindex.
    pub full_reindex: bool,
}

/// Stat-sync the ledger, rank every searchable record, and return the winner.
/// The retrieval hint for a library guess: the question's content words
/// without its interrogative frame (`what is the difference between …`,
/// `how does … differ from …`). BM25 over the framed question can crown a
/// book that merely relishes the frame's rhetoric over the document that
/// defines the content words; the frame carries no retrieval signal.
pub fn retrieval_hint(question: &str) -> String {
    const FRAME: &[&str] = &[
        "what",
        "is",
        "are",
        "was",
        "were",
        "the",
        "a",
        "an",
        "difference",
        "between",
        "how",
        "does",
        "do",
        "differ",
        "differs",
        "different",
        "from",
        "to",
        "compare",
        "tell",
        "me",
        "about",
        "define",
        "please",
        "say",
        "says",
        "and",
        "or",
        "of",
        "in",
        "on",
        "for",
        "with",
    ];
    let hint: Vec<String> = question
        .split_whitespace()
        .map(|word| {
            let trimmed = word
                .trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_lowercase();
            let base = trimmed
                .strip_suffix("'s")
                .or_else(|| trimmed.strip_suffix("\u{2019}s"))
                .unwrap_or(&trimmed);
            base.trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_string()
        })
        .filter(|word| !word.is_empty() && !FRAME.contains(&word.as_str()))
        .collect();
    if hint.is_empty() {
        question.to_string()
    } else {
        hint.join(" ")
    }
}

pub fn resolve_question(question: &str, top: usize) -> Result<AskOutcome, String> {
    let (outcome, ledger) = sync_loaded(None, false)?;
    let config = ledger.config.clone();
    let path_by_relpath: BTreeMap<String, String> = ledger
        .records
        .iter()
        .map(|(relpath, record)| (relpath.clone(), record.abs_path.clone()))
        .collect();
    let searchable: Vec<LedgerRecord> = ledger.records.into_values().collect();

    if searchable.is_empty() {
        // Nothing is text-embeddable. If the library has documents at all,
        // pick the first deterministically so a single-PDF library still works.
        if let Some((relpath, path)) = first_document()? {
            return Ok(AskOutcome {
                winner_path: path,
                winner_relpath: relpath.clone(),
                candidates: vec![(relpath, 0.0)],
                full_reindex: outcome.full_reindex,
            });
        }
        return Err(
            "no document given and global library is empty (use `rheo add <file>`)".to_string(),
        );
    }

    let ranked = bm25::query_ranked(&searchable, question, &config, top);
    let winner_relpath = ranked
        .first()
        .map(|(relpath, _)| relpath.clone())
        .ok_or_else(|| "ledger has no searchable documents".to_string())?;
    let winner_path = path_by_relpath
        .get(&winner_relpath)
        .map(PathBuf::from)
        .filter(|path| path.exists())
        .or_else(|| resolve_relpath(&winner_relpath))
        .ok_or_else(|| {
            format!("library document `{winner_relpath}` is missing; run `rheo ls --index`")
        })?;
    Ok(AskOutcome {
        winner_path,
        winner_relpath,
        candidates: ranked,
        full_reindex: outcome.full_reindex,
    })
}

/// Rank the text documents inside an arbitrary folder for `question`.
///
/// This is the ledger-free path used by `ask <folder> "q"`: the folder is
/// scanned in memory and scored with the same BM25 pipeline, so a folder named
/// on the command line behaves like a one-entry library.
pub fn resolve_in_folder(folder: &Path, question: &str, top: usize) -> Result<AskOutcome, String> {
    let name = folder
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("folder");
    let docs = crate::entry::scan_folder(name, folder);
    if docs.is_empty() {
        return Err(format!(
            "{}: no supported documents to search",
            folder.display()
        ));
    }

    let mut texts: Vec<(&FolderDoc, String)> = Vec::new();
    let mut total = 0usize;
    for doc in &docs {
        if !doc.is_text {
            continue;
        }
        let Ok(text) = fs::read_to_string(&doc.text_path) else {
            continue;
        };
        total += bm25::token_count(&text);
        texts.push((doc, text));
    }
    if texts.is_empty() {
        let first = &docs[0];
        return Ok(AskOutcome {
            winner_path: first.path.clone(),
            winner_relpath: first.relpath.clone(),
            candidates: vec![(first.relpath.clone(), 0.0)],
            full_reindex: false,
        });
    }

    let config = EmbedderConfig {
        avgdl: bm25::corpus_avgdl(total, texts.len()),
        ..EmbedderConfig::default()
    };
    let embedder = bm25::build_embedder(config.avgdl);
    let records: Vec<LedgerRecord> = texts
        .iter()
        .map(|(doc, text)| record_for(doc, Some(text.as_str()), &embedder, &config))
        .collect();

    let ranked = bm25::query_ranked(&records, question, &config, top);
    let winner_relpath = ranked
        .first()
        .map(|(relpath, _)| relpath.clone())
        .ok_or_else(|| format!("{}: no searchable documents", folder.display()))?;
    let winner_path = records
        .iter()
        .find(|record| record.relpath == winner_relpath)
        .map(|record| PathBuf::from(&record.abs_path))
        .ok_or_else(|| format!("{}: winner disappeared", folder.display()))?;
    Ok(AskOutcome {
        winner_path,
        winner_relpath,
        candidates: ranked,
        full_reindex: false,
    })
}

/// The alphabetically first document across the library.
fn first_document() -> Result<Option<(String, PathBuf)>, String> {
    let entries = enumerate()?;
    for entry in &entries {
        if entry.kind == EntryKind::File {
            return Ok(Some((entry.name.clone(), entry.path.clone())));
        }
        if let Some(doc) = entry.docs.first() {
            return Ok(Some((doc.relpath.clone(), doc.path.clone())));
        }
    }
    Ok(None)
}

/// Look up the live path for a library-relative path.
pub fn resolve_relpath(relpath: &str) -> Option<PathBuf> {
    let entries = enumerate().ok()?;
    for entry in &entries {
        if entry.kind == EntryKind::File && entry.name == relpath {
            return Some(entry.path.clone());
        }
        for doc in &entry.docs {
            if doc.relpath == relpath {
                return Some(doc.path.clone());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retrieval_hint_drops_the_interrogative_frame() {
        assert_eq!(
            retrieval_hint("What is the difference between the liver and the kidney?"),
            "liver kidney"
        );
        assert_eq!(
            retrieval_hint("how does dialysis differ from kidney transplant?"),
            "dialysis kidney transplant"
        );
        assert_eq!(retrieval_hint(""), "");
        assert_eq!(
            retrieval_hint("what is Newton's second law?"),
            "newton second law"
        );
        assert_eq!(
            retrieval_hint("what is Newton\u{2019}s second law?"),
            "newton second law"
        );
    }

    #[test]
    fn avgdl_drift_is_relative_and_bounded() {
        assert_eq!(avgdl_drift(0.0, 100.0), 1.0);
        assert!(avgdl_drift(100.0, 100.0) < f32::EPSILON);
        assert!(avgdl_drift(100.0, 110.0) < 0.35);
        assert!(avgdl_drift(100.0, 200.0) > 0.35);
    }

    #[test]
    fn pages_of_counts_markers_with_one_floor() {
        assert_eq!(pages_of("no marker"), 1);
        assert_eq!(pages_of("a\u{c}b\u{c}c"), 3);
    }

    #[test]
    fn forget_note_and_reindex_use_the_isolated_ledger() {
        let root = std::env::temp_dir().join(format!(
            "rheo-library-ops-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let library = root.join("library");
        let text = root.join("text");
        fs::create_dir_all(&library).unwrap();
        fs::create_dir_all(&text).unwrap();
        // SAFETY: no other test in this binary reads these variables, and they
        // are removed before the test ends.
        unsafe {
            std::env::set_var("RHEO_LIBRARY_DIR", &library);
            std::env::set_var("RHEO_LEDGER_DIR", root.join("ledger"));
            std::env::set_var("RHEO_TEXT_DIR", &text);
        }

        let record = |relpath: &str| LedgerRecord {
            relpath: relpath.to_string(),
            entry_name: relpath.to_string(),
            abs_path: format!("/tmp/{relpath}"),
            size: 1,
            mtime_ns: 1,
            source: String::new(),
            pages: 1,
            token_count: 1,
            embedding: Vec::new(),
            embedder_config: EmbedderConfig::default(),
        };
        let mut seeded = ledger::Ledger::default();
        seeded
            .records
            .insert("shelf/a.txt".to_string(), record("shelf/a.txt"));
        seeded
            .records
            .insert("note.txt".to_string(), record("note.txt"));
        ledger::save_default(&seeded).unwrap();

        // A folder name removes its subtree; an unrelated file survives.
        assert_eq!(forget_entry("shelf").unwrap(), 1);
        let after = ledger::load_default().unwrap();
        assert!(!after.records.contains_key("shelf/a.txt"));
        assert!(after.records.contains_key("note.txt"));

        note_source("note.txt", "/src/note.txt").unwrap();
        let noted = ledger::load_default().unwrap();
        assert_eq!(noted.records["note.txt"].source, "/src/note.txt");
        // An unknown key is a no-op, not an error.
        note_source("missing.txt", "/src/missing.txt").unwrap();

        // The text mirror of the removed entry is deleted; a path with a
        // separator is refused as a no-op.
        let mirror = text.join("shelf");
        fs::create_dir_all(&mirror).unwrap();
        fs::write(mirror.join("a.txt"), "text").unwrap();
        forget_text("shelf").unwrap();
        assert!(!mirror.exists());
        forget_text("bad/name").unwrap();

        // A forced reindex reports a full rebuild and drops records whose
        // files are gone.
        let outcome = reindex().unwrap();
        assert!(outcome.full_reindex);
        let rebuilt = ledger::load_default().unwrap();
        assert!(!rebuilt.records.contains_key("shelf/a.txt"));

        // SAFETY: same single-threaded ownership as the set above.
        unsafe {
            std::env::remove_var("RHEO_LIBRARY_DIR");
            std::env::remove_var("RHEO_LEDGER_DIR");
            std::env::remove_var("RHEO_TEXT_DIR");
        }
        let _ = fs::remove_dir_all(&root);
    }
}
