//! V26.2 paired refactor witness over Rust source: region move preserves the
//! folded transform digest; semantic rename preserves `PSet` relations; a
//! non-equivalent edit changes the digest and breaks the relation.

use rheo_reason::field::Cell;
use rheo_reason::transform_field::{Arrangement, TransformField};
use rheo_rust::core_ast::core_ir;
use std::collections::BTreeMap;

const SOURCE: &str =
    "fn total(xs: &[i64]) -> i64 { let mut sum = 0; for x in xs { sum += x; } sum }";
const RENAMED: &str =
    "fn total(xs: &[i64]) -> i64 { let mut acc = 0; for x in xs { acc += x; } acc }";
const CHANGED: &str =
    "fn total(xs: &[i64]) -> i64 { let mut sum = 0; for x in xs { sum += x + 1; } sum }";

fn cell(label: &str, source: &str, line: usize) -> Cell {
    Cell::new(vec!["rust".to_string(), "function".to_string()], label).with_span(source, line)
}

fn field_for(
    label: &str,
    context: &str,
    region: &str,
    source: &str,
    line: usize,
) -> TransformField {
    let mut field = TransformField::new();
    field
        .observe(Arrangement::new(context, region), cell(label, source, line))
        .unwrap();
    field
}

#[test]
fn region_move_preserves_folded_transform_digest_and_dual_psets() {
    let core = core_ir(SOURCE, "total").expect("rust source lowers");
    let key = core.key();
    let original = field_for(&key, "rust:function:total", "src/a.rs:1", "src/a.rs", 1);
    let moved = field_for(
        &key,
        "rust:function:total",
        "src/nested/b.rs:40",
        "src/nested/b.rs",
        40,
    );
    assert_eq!(original.folded_digest(), moved.folded_digest());
    assert_ne!(original.p_sets(), moved.p_sets(), "region moved");

    let map = BTreeMap::from([("src/a.rs:1".to_string(), "src/nested/b.rs:40".to_string())]);
    let transformed = original.region_transform(&map).unwrap();
    assert_eq!(transformed.folded_digest(), original.folded_digest());
    assert_eq!(transformed.p_sets(), moved.p_sets());
    assert!(transformed.preserves_pset_relations(&moved, &BTreeMap::new(), &BTreeMap::new()));
    assert!(original.region_transform(&BTreeMap::new()).is_err());
}

#[test]
fn semantic_rename_preserves_pset_relations_while_changed_body_breaks_it() {
    let original_core = core_ir(SOURCE, "total").expect("original lowers");
    let renamed_core = core_ir(RENAMED, "total").expect("renamed lowers");
    let changed_core = core_ir(CHANGED, "total").expect("changed lowers");
    let region = "src/a.rs:1";
    let original = field_for(
        &original_core.key(),
        "rust:function:total",
        region,
        "src/a.rs",
        1,
    );
    let renamed = field_for(
        &renamed_core.key(),
        "rust:function:total",
        region,
        "src/a.rs",
        1,
    );
    let changed = field_for(
        &changed_core.key(),
        "rust:function:total",
        region,
        "src/a.rs",
        1,
    );
    let form_map = BTreeMap::from([(original_core.key(), renamed_core.key())]);
    assert!(original.preserves_pset_relations(&renamed, &form_map, &BTreeMap::new()));
    assert_ne!(original.folded_digest(), changed.folded_digest());
    assert!(!original.preserves_pset_relations(&changed, &form_map, &BTreeMap::new()));
    assert_ne!(renamed_core.key(), changed_core.key());
}
