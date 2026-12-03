//! The ledger cache must round-trip awkward fields. A field with a tab or a
//! newline used to split a row, and the loader then rebuilt in silence.

use rheo_read::graph::{ClaimRow, EventRow, GraphReport};
use rheo_read::index::{Entity, IdentityCandidate, IndexReport, Mention, Term};
use rheo_read::structure::DocScope;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-ledger-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp");
    dir
}

#[test]
fn index_round_trips_tabs_and_newlines() {
    let dir = temp("index");
    let entity = Entity {
        id: "e1".to_string(),
        display: "Odd\tName".to_string(),
        kind: "person".to_string(),
        status: "admitted".to_string(),
        aliases: ["we\nre".to_string(), "second".to_string()]
            .into_iter()
            .collect::<BTreeSet<_>>(),
        mentions: vec![Mention {
            page: 1,
            surface: "odd\tsurface".to_string(),
            sentence: "a\nsentence".to_string(),
        }],
    };
    let report = IndexReport {
        document_hash: 7,
        pages: 1,
        sentences: 1,
        entities: vec![entity],
        identity_candidates: vec![IdentityCandidate {
            left: "a\tb".to_string(),
            right: "c".to_string(),
            reason: "d".to_string(),
            pages: "1".to_string(),
        }],
        terms: vec![Term {
            term: "t\tx".to_string(),
            count: 1,
        }],
        pronouns: Vec::new(),
        structure: vec![DocScope {
            level: "chapter".to_string(),
            number: "1".to_string(),
            title: "CHAPTER\t1".to_string(),
            start: 1,
            end: 3,
        }],
    };
    report.write(&dir).expect("write");
    let loaded = IndexReport::load(&dir).expect("load");
    assert_eq!(loaded.entities.len(), 1);
    assert_eq!(loaded.terms.len(), 1);
    assert_eq!(loaded.structure.len(), 1);
    assert_eq!(loaded.structure[0].start, 1);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn graph_round_trips_tabs_and_newlines() {
    let dir = temp("graph");
    let report = GraphReport {
        document_hash: 7,
        events: vec![EventRow {
            id: "e1".to_string(),
            kind: "kill".to_string(),
            page: 1,
            sentence: "a\tb\nc".to_string(),
            roles: BTreeMap::new(),
            voice: "active".to_string(),
            status: "admitted".to_string(),
        }],
        claims: vec![ClaimRow {
            id: "c1".to_string(),
            pattern: "definition".to_string(),
            subject: "a\tb".to_string(),
            verb: "is".to_string(),
            object: "c\nd".to_string(),
            page: 1,
            sentence: "x\ty".to_string(),
            clause: "x\ty".to_string(),
            status: "admitted".to_string(),
        }],
    };
    report.write(&dir).expect("write");
    let loaded = GraphReport::load(&dir).expect("load");
    assert_eq!(loaded.events.len(), 1);
    assert_eq!(loaded.claims.len(), 1);
    let _ = fs::remove_dir_all(dir);
}
