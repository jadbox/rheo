//! `edit` reaches a clause inside a `then`-quoted block (a restated loop).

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
    let dir = std::env::temp_dir().join(format!("rheo-quoted-edit-{}-{tag}", std::process::id()));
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
fn a_clause_inside_a_quoted_block_is_editable() {
    let dir = fixture("edit");
    let prompt = format!(
        "edit {}:skip with 'index += 1' -> 'index = index + 1'",
        dir.join("src/lib.rs").display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(prompt)
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stdout.contains("edited skip"), "{stdout:?} {stderr:?}");
    let body = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
    assert!(body.contains("index = index + 1;"), "{body}");
    let _ = fs::remove_dir_all(&dir);
}
