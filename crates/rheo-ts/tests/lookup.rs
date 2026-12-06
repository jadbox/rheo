//! The TypeScript first-match lookup: one `accepted.find(..)` per relation
//! becomes one Map build and a `get`. First element in source order must win;
//! a last-wins `set` is the mutant.

use rheo_reason::adapter::{JoinBody, Shape, Theory, apply_synthesis, synthesize};
use rheo_ts::lookup::{apply_lookup, apply_lookup_with, lookup_site};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const LIB: &str = r#"export type Row = { relation: string; label: string };

export function labelRows(
  relations: [string, number][],
  accepted: Row[],
): [string, string][] {
  const out: [string, string][] = [];
  for (const [relation, cues] of relations) {
    const row = accepted.find((r) => r.relation === relation);
    if (row) out.push([relation, row.label]);
  }
  return out;
}
"#;

const TEST: &str = r#"import test from "node:test";
import assert from "node:assert/strict";
import { labelRows } from "./lookup.ts";

test("a duplicate relation keeps the first label", () => {
  assert.deepEqual(
    labelRows([["kill", 2]], [
      { relation: "kill", label: "first" },
      { relation: "kill", label: "second" },
    ]),
    [["kill", "first"]],
  );
});

test("an unmatched relation is skipped", () => {
  assert.deepEqual(labelRows([["miss", 1]], []), []);
});
"#;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn node_available() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn require_node() -> bool {
    if node_available() {
        return true;
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS is set but node is not installed");
    }
    eprintln!("skip: node not installed");
    false
}

/// The controlled fixture package under `tmpagent/` (gitignored). The test
/// writes it, so a clean checkout has no untracked dependency.
fn write_package(dir: &Path) {
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir.join("src")).expect("package src");
    fs::write(
        dir.join("package.json"),
        r#"{
  "name": "ts-lookup-site",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "scripts": { "test": "node --test" }
}
"#,
    )
    .expect("package.json");
    fs::write(dir.join("src/lookup.ts"), LIB).expect("lookup.ts");
    fs::write(dir.join("src/lookup.test.ts"), TEST).expect("lookup.test.ts");
}

fn run_node_test(dir: &Path) -> bool {
    Command::new("node")
        .args(["--test", "src/lookup.test.ts"])
        .current_dir(dir)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

#[test]
fn the_reader_mints_the_six_guards_and_the_emitter_probes() {
    let site = lookup_site(LIB, "labelRows").expect("site");
    assert_eq!(site.outer_key, "relation");
    assert_eq!(site.inner, "accepted");
    assert_eq!(site.binder, "r");
    assert_eq!(site.index_key, "r.relation");
    assert_eq!(site.finds.len(), 1);
    assert!(site.guards.all(), "{:?}", site.guards);
    assert_eq!(site.shape.body, JoinBody::First);

    let applied = apply_lookup(LIB, "labelRows").expect("applied");
    let receipt = applied.receipt();
    println!("{receipt}");
    println!("{}", applied.after);
    assert!(
        applied.after.contains("const byRelation = new Map();"),
        "{}",
        applied.after
    );
    assert!(
        applied
            .after
            .contains("if (!byRelation.has(r.relation)) byRelation.set(r.relation, r);"),
        "{}",
        applied.after
    );
    assert!(
        applied
            .after
            .contains("const row = byRelation.get(relation);"),
        "{}",
        applied.after
    );
    assert!(!applied.after.contains(".find("), "{}", applied.after);
    assert!(
        applied.reread.is_ok(),
        "re-read refused: {:?}",
        applied.reread
    );
    assert!(receipt.contains("Quad -> Linear"), "{receipt}");
    assert!(receipt.contains("body first"), "{receipt}");
    assert!(receipt.contains("obligations 6/6"), "{receipt}");

    // The two shapes are the same function: only the loop region changed.
    assert!(applied.source.contains("export function labelRows"));
    assert!(applied.source.contains("return out;"));
}

#[test]
fn a_disabled_certifier_refuses_and_never_edits() {
    let refused = apply_lookup_with(LIB, "labelRows", |_shape, _guards| None);
    let reason = refused.expect_err("a disabled certifier must refuse");
    assert!(reason.contains("not certified"), "{reason}");

    // A live join synthesis carries only the join certificate.
    let site = lookup_site(LIB, "labelRows").expect("site");
    let synthesis = synthesize(&Shape::Join(site.shape, site.guards));
    assert!(
        apply_synthesis(&synthesis, Theory::Join).is_ok(),
        "{}",
        synthesis.receipt()
    );
    let wrong = apply_synthesis(&synthesis, Theory::EGraph).expect_err("wrong theory");
    assert!(wrong.contains("not egraph"), "{wrong}");
}

#[test]
fn a_differing_predicate_and_a_non_find_body_refuse_by_name() {
    // Same key and binder, reversed operand order: the predicate is a second
    // shape and the scans do not share it.
    let reversed = LIB.replace(
        "const row = accepted.find((r) => r.relation === relation);",
        "const row = accepted.find((r) => relation === r.relation);\n    const other = accepted.find((r) => r.relation === relation);",
    );
    let reason = lookup_site(&reversed, "labelRows").expect_err("a differing predicate refuses");
    assert!(reason.contains("predicate"), "{reason}");

    let keyed = LIB.replace(
        "const row = accepted.find((r) => r.relation === relation);",
        "const row = accepted.find((r) => r.relation === relation);\n    const other = accepted.find((r) => r.label === relation);",
    );
    let reason = lookup_site(&keyed, "labelRows").expect_err("a differing key refuses");
    assert!(reason.contains("disagree"), "{reason}");

    let filtered = LIB.replace(
        "accepted.find((r) => r.relation === relation)",
        "accepted.filter((r) => r.relation === relation)[0]",
    );
    let reason = lookup_site(&filtered, "labelRows").expect_err("a filter is not a find");
    assert!(reason.contains("no `.find(..)` scan"), "{reason}");
}

#[test]
fn the_lookup_is_green_before_and_after_the_mutant_dies() {
    if !require_node() {
        return;
    }
    let dir = root()
        .join("tmpagent")
        .join(format!("ts-lookup-run-{}", std::process::id()));
    write_package(&dir);
    assert!(run_node_test(&dir), "the covering test is green before");

    let applied = apply_lookup(LIB, "labelRows").expect("applied");
    fs::write(dir.join("src/lookup.ts"), &applied.source).expect("write the plan");
    assert!(run_node_test(&dir), "the covering test is green after");

    // The seed: last wins. The duplicate-relation fixture must die.
    let mutant = applied.source.replace(
        "if (!byRelation.has(r.relation)) byRelation.set(r.relation, r);",
        "byRelation.set(r.relation, r);",
    );
    fs::write(dir.join("src/lookup.ts"), &mutant).expect("write the mutant");
    assert!(!run_node_test(&dir), "the last-wins mutant survived");
}

#[test]
fn the_compiled_differential_is_live_and_the_last_wins_mutant_dies() {
    if !require_node() {
        return;
    }
    let site = lookup_site(LIB, "labelRows").expect("site");
    let applied = apply_lookup(LIB, "labelRows").expect("applied");
    let cases = vec![
        r#"{relations: [], accepted: []}"#.to_string(),
        r#"{relations: [["kill", 2]], accepted: [{relation: "kill", label: "first"}, {relation: "kill", label: "second"}]}"#.to_string(),
        r#"{relations: [["a", 1], ["b", 2]], accepted: [{relation: "b", label: "bee"}, {relation: "a", label: "ay"}]}"#.to_string(),
        r#"{relations: [["no", 1]], accepted: [{relation: "other", label: "x"}]}"#.to_string(),
        r#"{relations: [["dup", 1], ["dup", 2]], accepted: [{relation: "dup", label: "first"}, {relation: "dup", label: "second"}]}"#.to_string(),
    ];
    let reference = format!(
        "const {{ relations, accepted }} = x;\nconst out = [];\n{}\nreturn out;",
        site_loop(LIB, &site).expect("source loop")
    );
    let candidate = format!(
        "const {{ relations, accepted }} = x;\nconst out = [];\n{}\nreturn out;",
        applied.after
    );
    let target = rheo_ts::oracle::Differential {
        reference: &reference,
        candidate: &candidate,
        input: "",
        output: "",
        cases: &cases,
    };
    let live = rheo_ts::oracle::differential(&target);
    assert!(
        matches!(live, rheo_ts::oracle::Verdict::Live { .. }),
        "{live:?}"
    );

    let mutant = candidate.replace(
        "if (!byRelation.has(r.relation)) byRelation.set(r.relation, r);",
        "byRelation.set(r.relation, r);",
    );
    let target = rheo_ts::oracle::Differential {
        reference: &reference,
        candidate: &mutant,
        input: "",
        output: "",
        cases: &cases,
    };
    let dead = rheo_ts::oracle::differential(&target);
    assert!(
        matches!(dead, rheo_ts::oracle::Verdict::UnknownWeakOracle { .. }),
        "{dead:?}"
    );
    let _ = site;
}

fn site_loop<'a>(source: &'a str, site: &rheo_ts::lookup::LookupSite) -> Option<&'a str> {
    source.get(site.span.0..site.span.1)
}
