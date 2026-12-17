//! Exclusivity derived from a natural book, not a declared table.
//!
//! The Rust book states the partition itself: `one of two forms: a binary
//! crate or a library crate`. The derivation is a colon list after a declared
//! kind word; every group is printed so a human can check it.

use rheo_read::exclusive::discover;
use std::path::{Path, PathBuf};

fn read_book(env: &str, data_relative: &str, local_relative: Option<&str>) -> Option<String> {
    let local = local_relative.map(|relative| {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(relative)
    });
    let path = [
        std::env::var_os(env).map(PathBuf::from),
        std::env::var_os("RHEO_DATA").map(|root| PathBuf::from(root).join(data_relative)),
        local,
    ]
    .into_iter()
    .flatten()
    .find(|path| path.is_file());
    let Some(path) = path else {
        if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
            panic!("missing {env} or RHEO_DATA/{data_relative}");
        }
        eprintln!("skip: {data_relative} not present");
        return None;
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(error) => {
            if std::env::var("RHEO_REQUIRE_INPUTS").is_ok() {
                panic!("cannot read {}: {error}", path.display());
            }
            eprintln!("skip: cannot read {}: {error}", path.display());
            None
        }
    }
}

fn book() -> Option<String> {
    read_book("RHEO_RUST_BOOK_TEXT", "rust/rust_book.txt", None)
}

#[test]
fn the_rust_book_partitions_are_derived() {
    let Some(text) = book() else {
        return;
    };
    let groups = discover(&text);
    println!("exclusive-natural: groups={}", groups.len());
    for group in groups.iter().take(20) {
        println!("  {:?} <- {:?}", group.values, group.evidence);
    }
    assert!(
        groups.iter().any(|group| {
            group.contains("binary", "library") && group.evidence.contains("one of two forms")
        }),
        "crate forms not derived"
    );
    assert!(
        groups
            .iter()
            .any(|group| group.contains("null", "not-null")),
        "null states not derived"
    );
    // Every group is a real list of at least two values and cites its sentence.
    for group in &groups {
        assert!(group.values.len() >= 2, "{group:?}");
        assert!(!group.evidence.trim().is_empty(), "{group:?}");
    }
}

fn go_book() -> Option<String> {
    read_book(
        "RHEO_GO_TEXT",
        "go/the-go-programming-language.txt",
        Some("corpora/text/the-go-programming-language.txt"),
    )
}

#[test]
fn the_go_book_partitions_are_derived() {
    let Some(text) = go_book() else {
        return;
    };
    let groups = discover(&text);
    println!("exclusive-go: groups={}", groups.len());
    for group in groups.iter().take(20) {
        println!("  {:?} <- {:?}", group.values, group.evidence);
    }
    assert!(
        groups.iter().any(|group| {
            group.contains("tests", "benchmarks") && group.contains("benchmarks", "examples")
        }),
        "test kinds not derived"
    );
    assert!(
        groups.iter().any(|group| {
            group.contains("var", "const")
                && group.contains("type", "func")
                && group.contains("const", "type")
        }),
        "declaration kinds not derived"
    );
    assert!(
        groups.iter().any(|group| {
            group.contains("basic", "aggregate") && group.contains("reference", "interface")
        }),
        "type categories not derived"
    );
    for group in &groups {
        assert!(group.values.len() >= 2, "{group:?}");
        assert!(!group.evidence.trim().is_empty(), "{group:?}");
    }
}
