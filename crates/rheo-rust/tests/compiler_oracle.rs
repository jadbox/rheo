//! The compiler as the semantic oracle for derived bodies and update splices.
//!
//! The evaluator proves what it can run. This gate writes the derived code into
//! a real crate and lets `cargo test` decide. A compile or test failure is a
//! wrong; a case that cannot be assembled refuses before the compiler.
//!
//! Run: `cargo test -p rheo-reason --test compiler_oracle -- --nocapture`

use std::path::Path;
use std::process::{Command, Output};

use rheo_reason::spec::project_prose;
use rheo_rust::{synth_with, update_request};

fn derived(name: &str, prose: &str, signature: &str) -> String {
    let spec = project_prose("oracle", prose).unwrap_or_else(|reason| panic!("{name}: {reason}"));
    synth_with(&spec, Some(signature))
        .unwrap_or_else(|reason| panic!("{name}: {reason}"))
        .source
}

fn write_crate(dir: &Path, lib: &str) {
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"oracle\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("manifest");
    std::fs::write(dir.join("src/lib.rs"), lib).expect("lib");
}

fn cargo_test(dir: &Path) -> Output {
    Command::new(env!("CARGO"))
        .arg("test")
        .arg("--quiet")
        .current_dir(dir)
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .expect("cargo test")
}

fn assert_green(dir: &Path, output: &Output) {
    assert!(
        output.status.success(),
        "cargo test failed in {}:\nstdout:\n{}\nstderr:\n{}",
        dir.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn derived_bodies_compile_and_pass() {
    let mut lib = String::new();
    for (name, prose, signature) in [
        (
            "sign",
            "returns `-1` when `x < 0`; otherwise `1`",
            "pub fn sign(x: i64) -> i64",
        ),
        (
            "product",
            "returns the product of xs",
            "pub fn product(xs: &[i64]) -> i64",
        ),
        (
            "sum",
            "returns the sum of xs",
            "pub fn sum_all(xs: &[i64]) -> i64",
        ),
        (
            "count",
            "returns the count of xs",
            "pub fn tally(xs: &[i64]) -> usize",
        ),
        (
            "filter",
            "keeps the xs when x > 0",
            "pub fn positives(xs: &[i64]) -> Vec<i64>",
        ),
        (
            "map",
            "maps each x in xs to x * 2",
            "pub fn doubled(xs: &[i64]) -> Vec<i64>",
        ),
        (
            "fold",
            "binds `sum` to `0`; for each `x` in `xs`, adds `x` to `sum`; returns `sum`",
            "pub fn fold_total(xs: &[i64]) -> i64",
        ),
        (
            "option_map",
            "`stringify_first` maps each v in x to `v.to_string()`.",
            "pub fn stringify_first(x: Option<i64>) -> Option<String>",
        ),
        (
            "option_filter",
            "`positive` keeps the x when v > 0.",
            "pub fn positive(x: Option<i64>) -> Option<i64>",
        ),
        (
            "fallible_collect",
            "`parse_all` maps each x in `xs` to `x.parse::<i64>().map_err(|e| e.to_string())`.",
            "pub fn parse_all(xs: &[&str]) -> Result<Vec<i64>, String>",
        ),
        (
            "lazy",
            "`evens<'a>` keeps each copied v in `values` when `v % 2 == 0`.",
            "pub fn evens<'a>(values: &'a [i64]) -> impl Iterator<Item = i64> + 'a",
        ),
    ] {
        lib.push_str(&derived(name, prose, signature));
        lib.push('\n');
    }
    lib.push_str(
        r#"
#[cfg(test)]
mod oracle {
    use super::*;
    #[test]
    fn values() {
        assert_eq!(product(&[2, 3, 4]), 24);
        assert_eq!(sum_all(&[1, 2, 3]), 6);
        assert_eq!(tally(&[1, 2, 3]), 3);
        assert_eq!(positives(&[-1, 2, 3]), vec![2, 3]);
        assert_eq!(doubled(&[1, 2, 3]), vec![2, 4, 6]);
        assert_eq!(fold_total(&[1, 2, 3]), 6);
        assert_eq!(stringify_first(Some(42)), Some("42".to_string()));
        assert_eq!(positive(Some(5)), Some(5));
        assert_eq!(positive(Some(-1)), None);
        assert_eq!(parse_all(&["1", "2"]), Ok(vec![1, 2]));
        assert!(parse_all(&["x"]).is_err());
        assert_eq!(evens(&[1, 2, 3, 4]).collect::<Vec<_>>(), vec![2, 4]);
    }
}
"#,
    );
    let dir = std::env::temp_dir().join(format!("rheo-compiler-oracle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    write_crate(&dir, &lib);
    let output = cargo_test(&dir);
    assert_green(&dir, &output);
    let _ = std::fs::remove_dir_all(&dir);
}

fn cargo_test_filter(dir: &Path, filter: &str) -> Output {
    Command::new(env!("CARGO"))
        .arg("test")
        .arg("--quiet")
        .arg(filter)
        .current_dir(dir)
        .env_remove("CARGO_TARGET_DIR")
        .output()
        .expect("cargo test")
}

#[test]
fn change_mode_admits_a_new_test_and_reports_the_old() {
    let source = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n\n#[cfg(test)]\nmod old_tests {\n    use super::*;\n    #[test]\n    fn sums() {\n        assert_eq!(total(&[2, 3, 4]), 9);\n    }\n}\n";
    let update = update_request(
        "update function total in src/lib.rs to return the product of xs",
        source,
    )
    .expect("update");
    let (start, end) = update.range;
    let spliced = format!(
        "{}{}{}{}",
        &source[..start],
        update.source,
        update.test,
        &source[end..]
    );
    assert!(spliced.contains("old_tests"), "the old test is preserved");
    let dir = std::env::temp_dir().join(format!("rheo-change-oracle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    write_crate(&dir, &spliced);
    let new = cargo_test_filter(&dir, "total_tests");
    assert_green(&dir, &new);
    let old = cargo_test_filter(&dir, "old_tests");
    assert!(
        !old.status.success(),
        "the old test must fail after a verified behavior change"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_update_splice_compiles_and_preserves_the_test() {
    let source = "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n";
    let update = update_request(
        "update function total in src/lib.rs to return the sum of xs",
        source,
    )
    .expect("update");
    let (start, end) = update.range;
    let spliced = format!("{}{}{}", &source[..start], update.source, &source[end..]);
    let lib = format!(
        "{spliced}\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn total_sums() {{\n        assert_eq!(total(&[1, 2, 3]), 6);\n    }}\n}}\n"
    );
    let dir = std::env::temp_dir().join(format!("rheo-update-oracle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    write_crate(&dir, &lib);
    let output = cargo_test(&dir);
    assert_green(&dir, &output);
    let _ = std::fs::remove_dir_all(&dir);
}
