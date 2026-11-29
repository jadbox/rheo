//! `optimize` rewrites only a body the laws built. A quoted block is a copy,
//! so the verb refuses it by name and leaves the file untouched.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const SOURCE: &str = r#"pub fn skip(text: &str) -> usize {
    let mut index = 0;
    while index < text.len() {
        if !text.as_bytes()[index].is_ascii_whitespace() {
            break;
        }
        index += 1;
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips() {
        assert_eq!(skip("  x"), 2);
    }
}
"#;

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-opt-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::write(dir.join("src/lib.rs"), SOURCE).unwrap();
    dir
}

#[test]
fn a_quoted_block_that_round_trips_is_canonical() {
    let dir = fixture("quoted");
    let file = dir.join("src/lib.rs");
    let before = fs::read_to_string(&file).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("optimize {}", file.display()))
        .output()
        .expect("run");
    let report = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        report.contains("already canonical"),
        "a faithful copy is canonical: {report:?}"
    );
    assert!(
        !report.contains("quotes a block"),
        "no false refusal: {report:?}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}
