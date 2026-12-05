//! The join applier: the real `count_orphaned_holds` is rewritten to the
//! inner-build/outer-probe plan behind its covering test, with a red-before
//! digest and a re-read of the emitted function.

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
    assert!(run_test(&dir), "the covering test is red before the rewrite");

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
    assert!(applied.reread.is_ok(), "re-read refused: {:?}", applied.reread);

    fs::write(dir.join("src/lib.rs"), &applied.source).expect("write the plan");
    assert!(run_test(&dir), "the covering test is green after the rewrite");
    let _ = fs::remove_dir_all(&dir);
}
