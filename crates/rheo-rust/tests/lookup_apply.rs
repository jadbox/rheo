//! The first-match lookup applier: the same `accepted.iter().find(..)` scan
//! runs twice per relation. The engine's `JoinBody::First` builds one index and
//! probes it. First element in source order must win; `insert` is a mutant.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

/// Two rows share a relation with different labels. `.find` returns the first;
/// a last-wins map returns the second, so the fixture distinguishes them.
const LIB: &str = r#"
use std::collections::BTreeMap;

#[derive(Clone)]
struct Row {
    relation: String,
    label: String,
}

fn labels(relations: &BTreeMap<String, u32>, accepted: &[Row]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (relation, _count) in relations {
        let label = accepted
            .iter()
            .find(|row| &row.relation == relation)
            .map(|row| row.label.as_str())
            .unwrap_or(relation.as_str());
        out.push((relation.clone(), label.to_string()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_relation_wins() {
        let relations = BTreeMap::from([("kill".to_string(), 2u32)]);
        let accepted = vec![
            Row { relation: "kill".into(), label: "kill events".into() },
            Row { relation: "kill".into(), label: "second".into() },
        ];
        assert_eq!(
            labels(&relations, &accepted),
            vec![("kill".to_string(), "kill events".to_string())]
        );
    }
}
"#;

fn run_test(dir: &Path) -> bool {
    // The fixture is its own crate: sharing the host's target dir let another
    // test's build decide this probe's oracle.
    // The mutant is meant to fail; its output would read as a gate failure.
    Command::new("cargo")
        .args(["test", "--quiet"])
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn scratch(tag: &str) -> PathBuf {
    let dir = root()
        .join("tmpagent")
        .join(format!("lookup-apply-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("scratch");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"lookup_apply_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(dir.join("src/lib.rs"), LIB).expect("lib");
    dir
}

#[test]
fn the_lookup_applier_keeps_the_first_match_and_the_mutant_dies() {
    let dir = scratch("first");
    assert!(
        run_test(&dir),
        "the covering test is green before the rewrite"
    );

    let applied = rheo_rust::join_apply::apply_lookup(LIB, "labels").expect("applied");
    println!("{}", applied.receipt());
    println!("{}", applied.after);
    assert!(applied.after.contains("or_insert"), "{}", applied.after);
    assert!(
        applied.after.contains("by_relation.get"),
        "{}",
        applied.after
    );
    assert!(
        applied.reread.is_ok(),
        "re-read refused: {:?}",
        applied.reread
    );
    let receipt = applied.receipt();
    assert!(receipt.contains("Quad -> Linear"), "{receipt}");
    assert!(receipt.contains("body first"), "{receipt}");
    assert!(receipt.contains("obligations 6/6"), "{receipt}");

    fs::write(dir.join("src/lib.rs"), &applied.source).expect("write the plan");
    assert!(
        run_test(&dir),
        "the covering test is green after the rewrite"
    );

    // The seeded mutant: last wins. The duplicate-relation fixture must die.
    let mutant = applied.source.replace(
        "by_relation\n            .entry(row.relation.as_str())\n            .or_insert(row);",
        "by_relation.insert(row.relation.as_str(), row);",
    );
    assert_ne!(mutant, applied.source, "the mutant changed the plan");
    fs::write(dir.join("src/lib.rs"), mutant).expect("write the mutant");
    assert!(
        !run_test(&dir),
        "the last-wins mutant survived the duplicate-relation fixture"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_disabled_prover_returns_no_rewrite() {
    let refused = rheo_rust::join_apply::apply_lookup_with(LIB, "labels", |_shape, _guards| None);
    assert!(refused.is_err(), "a disabled prover must refuse");
}

#[test]
fn a_non_independent_inner_refuses() {
    // The inner collection names the outer key, so the scan is correlated and
    // the index would be stale; the guard refuses, not the driver.
    let source = r#"
use std::collections::BTreeMap;

struct Row { relation: String, label: String }

fn labels(relations: &BTreeMap<String, u32>, by_relation: &BTreeMap<String, Vec<Row>>) -> Vec<String> {
    let mut out = Vec::new();
    for (relation, _count) in relations {
        let label = by_relation
            .get(relation)
            .iter()
            .find(|row| &row.relation == relation)
            .map(|row| row.label.as_str())
            .unwrap_or(relation.as_str());
        out.push(label.to_string());
    }
    out
}
"#;
    assert!(rheo_rust::join_apply::apply_lookup(source, "labels").is_err());
}
