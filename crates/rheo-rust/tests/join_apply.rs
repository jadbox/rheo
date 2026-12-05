//! The join applier: the real `count_orphaned_holds` is rewritten to the
//! inner-build/outer-probe plan behind its covering test, with a red-before
//! digest and a re-read of the emitted function.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use rheo_reason::text_oracle::{Differential, Verdict};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

const LIB: &str = r#"
use std::collections::BTreeSet;

pub fn count_orphaned_holds(
    holds: &[(String, String)],
    asserts: &[(String, String)],
    scopes: &BTreeSet<(String, String)>,
) -> usize {
    let mut orphaned = 0;
    for (scope, claim) in holds {
        for (argument, asserted_claim) in asserts {
            if asserted_claim == claim && !scopes.contains(&(argument.clone(), scope.clone())) {
                orphaned += 1;
            }
        }
    }
    orphaned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_unlicensed_pairs() {
        let holds = vec![
            ("s1".to_string(), "c1".to_string()),
            ("s2".to_string(), "c2".to_string()),
        ];
        let asserts = vec![
            ("a1".to_string(), "c1".to_string()),
            ("a2".to_string(), "c2".to_string()),
            ("a3".to_string(), "c3".to_string()),
        ];
        let mut scopes = BTreeSet::new();
        assert_eq!(count_orphaned_holds(&holds, &asserts, &scopes), 2);
        scopes.insert(("a1".to_string(), "s1".to_string()));
        assert_eq!(count_orphaned_holds(&holds, &asserts, &scopes), 1);
        scopes.insert(("a2".to_string(), "s2".to_string()));
        assert_eq!(count_orphaned_holds(&holds, &asserts, &scopes), 0);
    }
}
"#;

/// A push-shaped join: the output order is the nested-loop order (outer, then
/// inner), so this fixture is order-sensitive where the count fixture is not.
const PUSH_LIB: &str = r#"
pub fn matching(xs: &[(u32, u32)], ys: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for (xk, _xv) in xs {
        for (yk, yv) in ys {
            if xk == yk {
                out.push((*xk, *yv));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_by_key_in_source_order() {
        let xs = vec![(0, 9), (1, 8)];
        let ys = vec![(1, 10), (0, 20), (0, 30)];
        assert_eq!(matching(&xs, &ys), vec![(0, 20), (0, 30), (1, 10)]);
    }
}
"#;

fn run_test(dir: &Path) -> bool {
    Command::new("cargo")
        .args(["test", "--quiet"])
        .current_dir(dir)
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[test]
fn the_join_applier_rewrites_the_real_helper_behind_its_test() {
    let dir = root()
        .join("tmpagent")
        .join(format!("join-apply-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("scratch");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"join_apply_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(dir.join("src/lib.rs"), LIB).expect("lib");
    assert!(
        run_test(&dir),
        "the covering test is red before the rewrite"
    );

    let applied = rheo_rust::join_apply::apply_join(LIB, "count_orphaned_holds").expect("applied");
    assert!(
        applied.after.contains("HashMap") && applied.after.contains("index.get"),
        "{}",
        applied.after
    );
    let receipt = applied.receipt();
    println!("{receipt}");
    println!("{}", applied.after);
    assert!(receipt.contains("lines"), "{receipt}");
    assert!(receipt.contains("red-before"), "{receipt}");
    assert!(receipt.contains("Quad -> Linear"), "{receipt}");
    assert!(receipt.contains("obligations 6/6"), "{receipt}");
    assert!(
        applied.reread.is_ok(),
        "re-read refused: {:?}",
        applied.reread
    );

    fs::write(dir.join("src/lib.rs"), &applied.source).expect("write the plan");
    assert!(
        run_test(&dir),
        "the covering test is green after the rewrite"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_push_join_applier_rewrites_behind_its_test_and_the_differential() {
    let dir = root()
        .join("tmpagent")
        .join(format!("join-push-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("scratch");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"join_push_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(dir.join("src/lib.rs"), PUSH_LIB).expect("lib");
    assert!(
        run_test(&dir),
        "the covering test is green before the rewrite"
    );

    let applied = rheo_rust::join_apply::apply_join(PUSH_LIB, "matching").expect("applied");
    assert!(
        applied.after.contains("HashMap") && applied.after.contains(".push("),
        "{}",
        applied.after
    );
    let receipt = applied.receipt();
    println!("{receipt}");
    println!("{}", applied.after);
    assert!(receipt.contains("Quad -> Linear"), "{receipt}");
    assert!(receipt.contains("obligations 6/6"), "{receipt}");
    assert!(
        applied.reread.is_ok(),
        "re-read refused: {:?}",
        applied.reread
    );
    fs::write(dir.join("src/lib.rs"), &applied.source).expect("write the plan");
    assert!(
        run_test(&dir),
        "the covering test is green after the rewrite"
    );

    // The compiled differential: the nested loop vs the emitted plan over a
    // grid of pair lists. The push output is order-sensitive, so a reversed
    // inner probe or a wrong value must die (UnknownWeakOracle).
    let elements = ["(0u32, 0u32)", "(0, 1)", "(1, 2)"];
    let mut lists = vec!["&[]".to_string()];
    for a in &elements {
        lists.push(format!("&[{a}]"));
    }
    for a in &elements {
        for b in &elements {
            lists.push(format!("&[{a}, {b}]"));
        }
    }
    let mut cases = Vec::new();
    for left in &lists {
        for right in &lists {
            cases.push(format!("({left}, {right})"));
        }
    }
    let reference = "let (xs, ys) = x; let mut out = Vec::new(); for (xk, _xv) in xs { for (yk, yv) in ys { if xk == yk { out.push((*xk, *yv)); } } } out";
    let candidate = format!("let (xs, ys) = x;\n{}\nout", applied.after);
    let live = rheo_rust::oracle::differential(&Differential {
        reference,
        candidate: &candidate,
        input: "(&[(u32, u32)], &[(u32, u32)])",
        output: "Vec<(u32, u32)>",
        cases: &cases,
    });
    assert!(matches!(live, Verdict::Live { .. }), "{live:?}");

    for (name, mutant) in [
        (
            "wrong value",
            "let (xs, ys) = x; let mut out = Vec::new(); for (xk, _xv) in xs { for (yk, _yv) in ys { if xk == yk { out.push((*xk, *xk)); } } } out",
        ),
        (
            "reversed inner",
            "let (xs, ys) = x; let mut out = Vec::new(); for (xk, _xv) in xs { for (yk, yv) in ys.iter().rev() { if xk == yk { out.push((*xk, *yv)); } } } out",
        ),
    ] {
        let verdict = rheo_rust::oracle::differential(&Differential {
            reference,
            candidate: mutant,
            input: "(&[(u32, u32)], &[(u32, u32)])",
            output: "Vec<(u32, u32)>",
            cases: &cases,
        });
        assert!(
            matches!(verdict, Verdict::UnknownWeakOracle { .. }),
            "the {name} mutant survived: {verdict:?}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}
