//! The typed exact duplicate quotient over every built body, not only the
//! classified operations.

use std::path::PathBuf;

use rheo_rust::census::{BodyFact, Class, duplicate_groups};

const BODY: &str = "pub fn a() -> i64 {\n    let x = 1;\n    x\n}\n";
const CTOR: &str = "pub fn new() -> Self {\n    Self::default()\n}\n";

fn fact(file: &str, name: &str, source: &str, ret: &str, owner: Option<&str>) -> BodyFact {
    let core = rheo_rust::code_prose::core_of(source).expect("core");
    BodyFact {
        file: PathBuf::from(file),
        name: name.to_string(),
        class: Class::NonOperation("sequence"),
        key: None,
        ret: Some(ret.to_string()),
        owner: owner.map(str::to_string),
        chars: 0,
        kinds: Vec::new(),
        core: Some(core),
        site: None,
        guards: Default::default(),
        fusion: None,
        fusion_guards: Default::default(),
        source_lines: source.lines().count(),
    }
}

#[test]
fn a_non_operation_duplicate_is_one_group() {
    let facts = vec![
        fact("crates/demo/src/a.rs", "a", BODY, "i64", None),
        fact("crates/demo/src/b.rs", "b", BODY, "i64", None),
    ];
    let groups = duplicate_groups(&facts);
    assert_eq!(groups.len(), 1, "{groups:?}");
    assert_eq!(groups[0].artifact, "demo");
    assert_eq!(groups[0].members.len(), 2);
}

#[test]
fn different_owners_do_not_merge() {
    let facts = vec![
        fact("crates/demo/src/a.rs", "new", CTOR, "Self", Some("Alpha")),
        fact("crates/demo/src/b.rs", "new", CTOR, "Self", Some("Beta")),
    ];
    assert!(duplicate_groups(&facts).is_empty());
}

#[test]
fn different_artifacts_do_not_merge() {
    let facts = vec![
        fact("crates/one/src/a.rs", "a", BODY, "i64", None),
        fact("crates/two/src/b.rs", "b", BODY, "i64", None),
    ];
    assert!(duplicate_groups(&facts).is_empty());
}
