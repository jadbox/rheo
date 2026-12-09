//! The typed exact duplicate quotient over every built body, not only the
//! classified operations.

use std::path::PathBuf;

use rheo_rust::census::{BodyFact, Class, cascade_sites, cross_owner_groups, duplicate_groups};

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
        trait_impl: false,
        touches_private: false,
        cascade: None,
        chars: 0,
        kinds: Vec::new(),
        core: Some(core),
        site: None,
        guards: Default::default(),
        fusion: None,
        fusion_guards: Default::default(),
        source_lines: source.lines().count(),
        effects: rheo_rust::census::Effects::of(source),
        callees: Vec::new(),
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

/// The typed key includes the owner, so a real cross-owner duplicate (the same
/// pure body on three types) is three size-1 groups. The cross-owner class
/// surfaces it; a trait impl is required scaffolding and is skipped.
#[test]
fn a_cross_owner_duplicate_is_visible_but_a_trait_impl_is_not() {
    let inherent = vec![
        fact(
            "crates/demo/src/a.rs",
            "geometric_norm",
            BODY,
            "f64",
            Some("Point"),
        ),
        fact(
            "crates/demo/src/a.rs",
            "geometric_norm",
            BODY,
            "f64",
            Some("Line"),
        ),
        fact(
            "crates/demo/src/a.rs",
            "geometric_norm",
            BODY,
            "f64",
            Some("Plane"),
        ),
    ];
    let groups = cross_owner_groups(&inherent);
    assert_eq!(groups.len(), 1, "{groups:?}");
    assert_eq!(groups[0].owners, vec!["Line", "Plane", "Point"]);
    assert_eq!(groups[0].members.len(), 3);
    // The gap: the typed quotient still reports no group at all.
    assert!(duplicate_groups(&inherent).is_empty());

    // A trait impl must exist per type; it is not a hoist.
    let mut trait_impls = vec![
        fact("crates/demo/src/a.rs", "eq", BODY, "bool", Some("Bulk")),
        fact("crates/demo/src/a.rs", "eq", BODY, "bool", Some("Unit")),
    ];
    for fact in &mut trait_impls {
        fact.trait_impl = true;
    }
    assert!(cross_owner_groups(&trait_impls).is_empty());

    // Two bodies of one owner are the typed quotient's job.
    let same_owner = vec![
        fact("crates/demo/src/a.rs", "a", BODY, "i64", Some("Alpha")),
        fact("crates/demo/src/b.rs", "b", BODY, "i64", Some("Alpha")),
    ];
    assert!(cross_owner_groups(&same_owner).is_empty());

    // A per-type private-field accessor is scaffolding, not a hoist.
    let mut accessors = vec![
        fact("crates/demo/src/a.rs", "as_inner", BODY, "&T", Some("Bulk")),
        fact("crates/demo/src/a.rs", "as_inner", BODY, "&T", Some("Unit")),
    ];
    for fact in &mut accessors {
        fact.touches_private = true;
    }
    assert!(cross_owner_groups(&accessors).is_empty());
}

/// A body that reads as a finite boolean cascade is a site when the table
/// driver needs fewer checks than the source order; a non-cascade is absent.
#[test]
fn a_branch_cascade_is_one_cascade_site() {
    let source = r#"
const IRON: &str = "iron";
const SKIN: &str = "skin";
fn glove(heavy_armor: bool, clothed: bool) -> &'static str {
    let glove_mat = if heavy_armor { IRON } else if clothed { SKIN } else { SKIN };
    glove_mat
}
"#;
    let cascade = rheo_rust::core_ast::branch_cascade(source, "glove").expect("cascade");
    let facts = vec![BodyFact {
        cascade: Some(cascade),
        ..fact("crates/demo/src/a.rs", "glove", BODY, "&str", None)
    }];
    let sites = cascade_sites(&facts);
    assert_eq!(sites.len(), 1, "{sites:?}");
    assert!(sites[0].checks_after < sites[0].checks_before);

    // A body with no cascade field is not a site.
    assert!(cascade_sites(&[fact("crates/demo/src/a.rs", "a", BODY, "i64", None)]).is_empty());
}
