//! P11.6 witness leg: a ledger record is searchable only with an embedding.

use rheo_library::ledger::LedgerRecord;

fn record(embedding: Vec<(u32, f32)>) -> LedgerRecord {
    LedgerRecord {
        relpath: "doc.md".to_string(),
        entry_name: "doc".to_string(),
        abs_path: "/tmp/doc.md".to_string(),
        size: 10,
        mtime_ns: 0,
        source: "file".to_string(),
        pages: 1,
        token_count: 3,
        embedding,
        embedder_config: Default::default(),
    }
}

#[test]
fn a_record_is_searchable_only_with_a_non_empty_embedding() {
    // `!self.embedding.is_empty()`
    assert!(record(vec![(1, 0.5)]).is_searchable());
    assert!(!record(Vec::new()).is_searchable());
}
