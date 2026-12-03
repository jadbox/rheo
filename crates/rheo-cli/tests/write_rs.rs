//! A Rust construct is verified in the crate it will live in: a body that
//! names the crate's own types must be checked against them, and a new file's
//! construct must not go through the in-place mutation.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const LIB: &str = r#"pub struct Item {
    pub label: String,
    pub cents: i64,
}

pub fn total(items: &[Item]) -> i64 {
    let mut sum = 0;
    for item in items {
        if item.cents > 0 {
            sum += item.cents;
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums() {
        let items = [Item { label: "a".to_string(), cents: 2 }];
        assert_eq!(total(&items), 2);
    }
}
"#;

fn fixture(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-write-rs-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"probe-write\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::write(dir.join("src/lib.rs"), LIB).unwrap();
    dir
}

#[test]
fn a_high_product_writes_the_limb_algorithm() {
    let dir = fixture("wide");
    let file = dir.join("src/wide.rs");
    let prompt = format!(
        "add a function named mulhi that returns the high 128 bits of x times y to {}",
        file.display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(&prompt)
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("pub fn mulhi(x: u128, y: u128) -> u128"),
        "{text}"
    );
    assert!(text.contains("let carry = (x_lo * y_lo) >> 64;"), "{text}");
    assert!(text.contains("x_hi * y_hi + high1 + high2"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_guard_chain_with_stated_arithmetic_writes() {
    let dir = fixture("guard");
    let file = dir.join("src/guard.rs");
    let prompt = format!(
        "add a function named write_exponent2 that returns the sign plus two digits when k is at least 10; otherwise the sign plus one digit to {}",
        file.display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(&prompt)
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("fn write_exponent2(k: i64, sign: i64) -> i64"),
        "{text}"
    );
    assert!(text.contains("if k >= 10"), "{text}");
    assert!(text.contains("2 + sign"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_quotient_and_remainder_writes_a_tuple() {
    let dir = fixture("divmod");
    let file = dir.join("src/divmod.rs");
    let prompt = format!(
        "add a function named divmod100 that returns the quotient and remainder of value divided by 100 to {}",
        file.display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(&prompt)
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("fn divmod100(value: i64) -> (i64, i64)"),
        "{text}"
    );
    assert!(text.contains("((value) / 100, (value) % 100)"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_quoted_tail_infers_its_signature() {
    let dir = fixture("quoted-infer");
    let file = dir.join("src/infer.rs");
    let prompt = format!(
        "add a function named count_positive that returns `values.iter().filter(|value| **value > 0).count()` to {}",
        file.display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(&prompt)
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let text = fs::read_to_string(&file).unwrap();
    // The signature is the mechanism's: the quote reads as a filter and a
    // count, so the collection is a slice and the count is a usize.
    assert!(
        text.contains("pub fn count_positive(values: &[i64]) -> usize"),
        "{text}"
    );
    assert!(
        text.contains("values.iter().filter(|value| **value > 0).count()"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_quoted_tail_is_written_whole() {
    let dir = fixture("quoted");
    let file = dir.join("src/quoted.rs");
    let prompt = format!(
        "add a function named count_positive(values: &[i64]) -> usize that returns `values.iter().filter(|value| **value > 0).count()` to {}",
        file.display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(&prompt)
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("values.iter().filter(|value| **value > 0).count()"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_new_rust_file_is_written_and_verified_against_the_crate() {
    let dir = fixture("newfile");
    let lib = dir.join("src/lib.rs");
    let before = fs::read_to_string(&lib).unwrap();
    let prompt = format!(
        "add a function named total_negative(items: &[Item]) -> i64 that keeps each item in items when item.cents < 0 and maps each item to item.cents and returns the sum of them to {}",
        dir.join("src/more.rs").display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(prompt)
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout:?} {stderr:?}");
    let made = fs::read_to_string(dir.join("src/more.rs")).expect("new file");
    assert!(
        made.contains("items.iter().filter(|item| item.cents < 0).map(|item| item.cents).sum()"),
        "{made}"
    );
    // The verification occurs in the crate's root module and puts it back.
    assert_eq!(fs::read_to_string(&lib).unwrap(), before);
    // The construct type-checks where it will live: declare the module and
    // bring the crate's type into its scope, as the user would.
    let mut declared = before.clone();
    declared.push_str("\nmod more;\n");
    fs::write(&lib, declared).unwrap();
    let more = dir.join("src/more.rs");
    let text = fs::read_to_string(&more).unwrap();
    fs::write(&more, format!("use crate::Item;\n{text}")).unwrap();
    let checked = Command::new(env!("CARGO"))
        .arg("check")
        .current_dir(&dir)
        .output()
        .expect("cargo check");
    assert!(
        checked.status.success(),
        "{}{}",
        String::from_utf8_lossy(&checked.stdout),
        String::from_utf8_lossy(&checked.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_function_added_to_an_existing_file_keeps_its_lines() {
    // The quoted-source transport carries layout as `\n` escapes: the inserted
    // function and its test are lines, not one long line.
    let dir = fixture("append");
    let lib = dir.join("src/lib.rs");
    let prompt = format!(
        "add a function named positives that keeps the values when value > 0 to {}",
        lib.display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(prompt)
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout:?} {stderr:?}");
    let made = fs::read_to_string(&lib).expect("lib");
    assert!(
        made.contains("pub fn positives(values: &[i64]) -> Vec<i64> {"),
        "{made}"
    );
    assert!(
        made.contains("\n#[cfg(test)]\nmod positives_tests {"),
        "{made}"
    );
    // The generated test runs.
    let tested = Command::new(env!("CARGO"))
        .args(["test", "-q", "positives_tests"])
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    assert!(
        tested.status.success(),
        "{}{}",
        String::from_utf8_lossy(&tested.stdout),
        String::from_utf8_lossy(&tested.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_json_construct_prints_one_value() {
    // `--json` is machine output: the claim is prose and must not precede the
    // plan result, or the caller cannot parse one value.
    let dir = fixture("json");
    let lib = dir.join("src/lib.rs");
    let prompt = format!(
        "add a function named negatives that keeps the values when value < 0 to {}",
        lib.display()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--json")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(prompt)
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    assert!(stdout.trim_start().starts_with('{'), "{stdout}");
    let value: serde_json::Value = serde_json::from_str(stdout.trim()).expect("one json value");
    // The one envelope: the answer is `rows[0]`, the plan's steps follow.
    assert_eq!(value["status"], "ok");
    assert_eq!(value["reason_code"], "applied");
    assert_eq!(value["rows"][0]["label"], "answer", "{stdout}");
    assert!(value["rows"][0]["detail"].as_str().is_some(), "{stdout}");
    assert!(
        value["rows"].as_array().expect("rows").len() >= 2,
        "{stdout}"
    );
    // A refused mutation is the same envelope, with an empty body (0179).
    let again = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-y")
        .arg("--json")
        .arg("--root")
        .arg(&dir)
        .arg("-p")
        .arg(format!(
            "add a function named negatives that keeps the values when value < 0 to {}",
            lib.display()
        ))
        .output()
        .expect("run again");
    let stdout = String::from_utf8_lossy(&again.stdout);
    assert_eq!(again.status.code(), Some(1), "{stdout}");
    let refused: serde_json::Value = serde_json::from_str(stdout.trim()).expect("one json value");
    assert_eq!(refused["status"], "refused", "{stdout}");
    assert_eq!(
        refused["rows"].as_array().expect("rows").len(),
        0,
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}
