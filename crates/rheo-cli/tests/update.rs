//! The CLI applies an update through the guarded write/test/revert boundary.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rheo"))
}

#[test]
fn the_cli_applies_a_sum_update() {
    let root = std::env::temp_dir().join(format!("rheo-cli-update-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"case\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src/lib.rs"),
        "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn sums() { assert_eq!(total(&[2, 3, 4]), 9); }\n}\n",
    )
    .unwrap();
    let output = Command::new(binary())
        .arg("update")
        .arg("src/lib.rs")
        .arg("update function total in src/lib.rs to return the sum of xs")
        .arg("--root")
        .arg(&root)
        .output()
        .expect("run");
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let after = fs::read_to_string(root.join("src/lib.rs")).unwrap();
    assert!(after.contains("values.iter().copied().sum()"), "{after}");
    assert!(root.join("src/lib.rs.rheo-backup").is_file());
    let _ = fs::remove_dir_all(&root);
}
