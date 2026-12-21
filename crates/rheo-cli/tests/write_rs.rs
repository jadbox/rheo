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
    rheo_host::test_support::temp_crate(
        &format!("write-rs-{tag}"),
        &[
            (
                "Cargo.toml",
                &rheo_host::test_support::cargo_toml("probe-write"),
            ),
            ("src/lib.rs", LIB),
        ],
    )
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
        "add a function named total_negative(items: &[i64]) -> i64 that keeps each item in items when item < 0 and maps each item to item * 2 and returns the sum of them to {}",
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
        made.contains("items.iter().copied().filter(|item| *item < 0).map(|item| item * 2).sum()"),
        "{made}"
    );
    // The CLI wires the new module in, so the file is reachable and the crate
    // verifies as it will be used.
    let wired = fs::read_to_string(&lib).unwrap();
    assert!(wired.contains("pub mod more;"), "{wired}");
    assert_ne!(wired, before);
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

/// A module that names a crate type without its `use` cannot verify as a
/// module: the create path refuses and leaves nothing behind. The root-module
/// spelling is the user's choice (`use crate::Item;` in the new file).
#[test]
fn a_new_module_that_needs_a_crate_use_is_refused() {
    let dir = fixture("newfile-type");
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
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "must refuse: {stderr}");
    assert!(stderr.contains("does not compile"), "{stderr}");
    assert!(
        !dir.join("src/more.rs").exists(),
        "the refused file is reverted"
    );
    assert_eq!(fs::read_to_string(&lib).unwrap(), before);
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

#[test]
fn a_quantifier_writes_its_covering_test() {
    let dir = fixture("quant");
    let file = dir.join("src/has_positive.rs");
    let prompt = format!(
        "add a function named has_positive(xs: &[i64]) -> bool that returns whether any `x` in `xs` satisfies `*x > 0` to {}",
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
        text.contains("pub fn has_positive(xs: &[i64]) -> bool"),
        "{text}"
    );
    assert!(text.contains("xs.iter().any(|x| *x > 0)"), "{text}");
    assert!(
        text.contains("#[cfg(test)]\nmod has_positive_tests"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(has_positive(&[]), false);"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(has_positive(&[1]), true);"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(has_positive(&[0]), false);"),
        "{text}"
    );
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_quantifier_in_an_existing_file_splices_its_test() {
    let dir = fixture("quant-existing");
    let file = dir.join("src/lib.rs");
    let prompt = format!(
        "add a function named has_positive(xs: &[i64]) -> bool that returns whether any `x` in `xs` satisfies `*x > 0` to {}",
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
        text.contains("pub fn has_positive(xs: &[i64]) -> bool"),
        "{text}"
    );
    assert!(text.contains("xs.iter().any(|x| *x > 0)"), "{text}");
    assert!(
        text.contains("#[cfg(test)]\nmod has_positive_tests"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(has_positive(&[]), false);"),
        "{text}"
    );
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_all_quantifier_writes_its_covering_test() {
    let dir = fixture("quant-all-new");
    let file = dir.join("src/all_positive.rs");
    let prompt = format!(
        "add a function named all_positive(xs: &[i64]) -> bool that returns whether all `x` in `xs` satisfy `*x > 0` to {}",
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
        text.contains("pub fn all_positive(xs: &[i64]) -> bool"),
        "{text}"
    );
    assert!(text.contains("xs.iter().all(|x| *x > 0)"), "{text}");
    assert!(
        text.contains("#[cfg(test)]\nmod all_positive_tests"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(all_positive(&[]), true);"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(all_positive(&[1]), true);"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(all_positive(&[0]), false);"),
        "{text}"
    );
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_all_quantifier_in_an_existing_file_splices_its_test() {
    let dir = fixture("quant-all-existing");
    let file = dir.join("src/lib.rs");
    let prompt = format!(
        "add a function named all_positive(xs: &[i64]) -> bool that returns whether all `x` in `xs` satisfy `*x > 0` to {}",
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
        text.contains("pub fn all_positive(xs: &[i64]) -> bool"),
        "{text}"
    );
    assert!(
        text.contains("#[cfg(test)]\nmod all_positive_tests"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(all_positive(&[]), true);"),
        "{text}"
    );
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_first_shape_writes_its_covering_test() {
    let dir = fixture("first-new");
    let file = dir.join("src/first_positive.rs");
    let prompt = format!(
        "add a function named first_positive(xs: &[i64]) -> Option<&i64> that returns the first `x` in `xs` by reference when `*x > 0`, or nothing when there is none to {}",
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
        text.contains("pub fn first_positive(xs: &[i64]) -> Option<&i64>"),
        "{text}"
    );
    assert!(text.contains("xs.iter().find(|&x| *x > 0)"), "{text}");
    assert!(
        text.contains("#[cfg(test)]\nmod first_positive_tests"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(first_positive(&[]), None);"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(first_positive(&[1]), Some(&1));"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(first_positive(&[0, 1]), Some(&1));"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(first_positive(&[0]), None);"),
        "{text}"
    );
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_first_shape_in_an_existing_file_splices_its_test() {
    let dir = fixture("first-existing");
    let file = dir.join("src/lib.rs");
    let prompt = format!(
        "add a function named first_positive(xs: &[i64]) -> Option<&i64> that returns the first `x` in `xs` by reference when `*x > 0`, or nothing when there is none to {}",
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
        text.contains("pub fn first_positive(xs: &[i64]) -> Option<&i64>"),
        "{text}"
    );
    assert!(
        text.contains("#[cfg(test)]\nmod first_positive_tests"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(first_positive(&[0, 1]), Some(&1));"),
        "{text}"
    );
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_group_by_shape_writes_its_covering_test() {
    let dir = fixture("group-new");
    let file = dir.join("src/group_by_parity.rs");
    let prompt = format!(
        "add a function named group_by_parity(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>> that groups each x in xs by x % 2 to {}",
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
        text.contains(
            "pub fn group_by_parity(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>>"
        ),
        "{text}"
    );
    assert!(text.contains("for &x in xs"), "{text}");
    assert!(
        text.contains("groups.entry(x % 2).or_default().push(x);"),
        "{text}"
    );
    assert!(
        text.contains("#[cfg(test)]\nmod group_by_parity_tests"),
        "{text}"
    );
    assert!(
        text.contains("let inputs = [0, 1, 2, 3, 4, 5, 6, 7];"),
        "{text}"
    );
    assert!(text.contains("assert_eq!(key, value % 2);"), "{text}");
    assert!(text.contains("seen.sort_unstable();"), "{text}");
    assert!(text.contains("assert_eq!(seen, expected);"), "{text}");
    assert!(text.contains("group_by_parity(&[]).is_empty()"), "{text}");
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_group_by_shape_in_an_existing_file_splices_its_test() {
    let dir = fixture("group-existing");
    let file = dir.join("src/lib.rs");
    let prompt = format!(
        "add a function named group_by_parity(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>> that groups each x in xs by x % 2 to {}",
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
        text.contains(
            "pub fn group_by_parity(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>>"
        ),
        "{text}"
    );
    assert!(
        text.contains("#[cfg(test)]\nmod group_by_parity_tests"),
        "{text}"
    );
    assert!(text.contains("assert_eq!(key, value % 2);"), "{text}");
    assert!(text.contains("assert_eq!(seen, expected);"), "{text}");
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_group_by_property_follows_a_non_parity_key() {
    let dir = fixture("group-decade");
    let file = dir.join("src/group_by_decade.rs");
    let prompt = format!(
        "add a function named group_by_decade(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>> that groups each x in xs by x / 10 to {}",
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
        text.contains("groups.entry(x / 10).or_default().push(x);"),
        "{text}"
    );
    assert!(text.contains("assert_eq!(key, value / 10);"), "{text}");
    assert!(text.contains("assert_eq!(seen, expected);"), "{text}");
    assert!(text.contains("group_by_decade(&[]).is_empty()"), "{text}");
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_dedup_shape_writes_its_covering_test() {
    let dir = fixture("dedup-new");
    let file = dir.join("src/dedup.rs");
    let prompt = format!(
        "add a function named dedup(xs: &[i64]) -> Vec<i64> that keeps the first occurrence of each x in xs to {}",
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
        text.contains("pub fn dedup(xs: &[i64]) -> Vec<i64>"),
        "{text}"
    );
    assert!(text.contains("if seen.insert(x)"), "{text}");
    assert!(text.contains("out.push(x);"), "{text}");
    assert!(text.contains("#[cfg(test)]\nmod dedup_tests"), "{text}");
    assert!(
        text.contains("let mut expected: Vec<i64> = Vec::new();"),
        "{text}"
    );
    assert!(text.contains("assert_eq!(out, expected);"), "{text}");
    assert!(text.contains("dedup(&[]).is_empty()"), "{text}");
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_dedup_shape_in_an_existing_file_splices_its_test() {
    let dir = fixture("dedup-existing");
    let file = dir.join("src/lib.rs");
    let prompt = format!(
        "add a function named dedup(xs: &[i64]) -> Vec<i64> that keeps the first occurrence of each x in xs to {}",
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
        text.contains("pub fn dedup(xs: &[i64]) -> Vec<i64>"),
        "{text}"
    );
    assert!(text.contains("#[cfg(test)]\nmod dedup_tests"), "{text}");
    assert!(text.contains("assert_eq!(out, expected);"), "{text}");
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_composite_request_writes_two_derived_tests() {
    let dir = fixture("composite-tests");
    let file = dir.join("src/composite.rs");
    let prompt = format!(
        "add a function named total_negative(items: &[i64]) -> i64 that keeps each item in items when item < 0 and maps each item to item * 2 and returns the sum of them to {}",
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
    let text = fs::read_to_string(&file).expect("composite file");
    assert!(
        text.contains("mod total_negative_composite_tests"),
        "{text}"
    );
    assert!(text.contains("fn sums_the_mapped_negatives"), "{text}");
    assert!(text.contains("fn excludes_the_positive"), "{text}");
    assert!(
        text.contains("assert_eq!(total_negative(&[1, -2, -3]), -10);"),
        "{text}"
    );
    assert!(
        text.contains("assert_eq!(total_negative(&[1]), 0);"),
        "{text}"
    );
    let test = Command::new("cargo")
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    let test_err = String::from_utf8_lossy(&test.stderr);
    assert!(test.status.success(), "{test_err}");
    let _ = fs::remove_dir_all(&dir);
}
