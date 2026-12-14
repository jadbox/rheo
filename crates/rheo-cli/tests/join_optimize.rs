//! The join applier through the CLI: `optimize <file>` previews the certified
//! plan, `and overwrite` writes it, and the crate's covering test stays green.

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

const LIB: &str = r#"use std::collections::BTreeSet;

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
        let holds = vec![("s1".to_string(), "c1".to_string())];
        let asserts = vec![("a1".to_string(), "c1".to_string())];
        let mut scopes = BTreeSet::new();
        assert_eq!(count_orphaned_holds(&holds, &asserts, &scopes), 1);
        scopes.insert(("a1".to_string(), "s1".to_string()));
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
fn the_cli_previews_and_writes_the_join_plan_behind_its_test() {
    let dir = root()
        .join("tmpagent")
        .join(format!("join-cli-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("scratch");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"join_cli_probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let file = dir.join("src/lib.rs");
    fs::write(&file, LIB).expect("lib");
    assert!(
        run_test(&dir),
        "the covering test is red before the rewrite"
    );

    let binary = env!("CARGO_BIN_EXE_rheo");
    let preview = Command::new(binary)
        .current_dir(root())
        .args(["optimize", file.to_str().unwrap()])
        .output()
        .expect("preview runs");
    let stdout = String::from_utf8_lossy(&preview.stdout);
    assert!(stdout.contains("1 rewrite proposed"), "{stdout}");
    assert!(
        stdout.contains("1 certified"),
        "a join certificate is not a peephole: {stdout}"
    );
    assert!(stdout.contains("equi-join"), "{stdout}");
    assert!(stdout.contains("HashMap"), "{stdout}");
    assert!(stdout.contains("Quad -> Linear"), "{stdout}");
    assert!(
        stdout.contains("certificate: count_orphaned_holds:"),
        "the certified rewrite carries its per-rewrite receipt: {stdout}"
    );
    assert!(stdout.contains("red-before"), "{stdout}");
    assert!(
        fs::read_to_string(&file)
            .expect("source")
            .contains("for (scope, claim) in holds"),
        "a preview must not write"
    );

    let written = Command::new(binary)
        .current_dir(root())
        .args(["optimize", file.to_str().unwrap(), "--write"])
        .output()
        .expect("write runs");
    assert!(written.status.success(), "{:?}", written);
    let rewritten = fs::read_to_string(&file).expect("rewritten");
    assert!(rewritten.contains("HashMap"), "{rewritten}");
    assert!(rewritten.contains("index.get"), "{rewritten}");
    assert!(
        run_test(&dir),
        "the covering test is green after the rewrite"
    );

    let _ = fs::remove_dir_all(&dir);
}
