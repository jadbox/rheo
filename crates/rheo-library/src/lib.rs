//! rheo-library — global library support for the `rheo` CLI.
//!
//! The library directory holds only content: plain files and folder symlinks.
//! A single JSON ledger (BM25 embeddings + per-document metadata) sits next to
//! it and caches what global queries need; a `text/` mirror holds converted
//! folder PDFs. The files are the source of truth; both caches are deletable.
//!
//! `rheo add <path>` ingests a file or symlinks a folder, then syncs the
//! ledger. `ask` stat-syncs on entry and ranks every searchable document.
//! Enumeration is metadata-only; page counts and token counts live in the
//! ledger, computed when a document is embedded.

pub mod bm25;
pub mod dir;
pub mod entry;
pub mod ledger;
pub mod ops;

pub use dir::library_dir;
pub use entry::{
    Entry, EntryKind, FolderDoc, enumerate, folder_pdfs, has_entries, is_text_path,
    scan_folder, supported_extension, text_mirror, text_mirror_fresh,
};
pub use ledger::{Ledger, SyncOutcome, load_default};
pub use ops::{
    AskOutcome, forget_entry, forget_text, note_source, reindex, resolve_in_folder,
    resolve_question, retrieval_hint, sync_entries, sync_entries_with_ledger,
};
