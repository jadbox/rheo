//! Held-out prose feature requests: request -> code -> compiler + derived test.
//!
//! The mechanisms were authored before this corpus; the requests are new names,
//! thresholds, and operators. A request that refuses is counted as such; a
//! request whose generated crate fails to compile or whose derived test fails is
//! a wrong. Run: `cargo test -p rheo-reason --test prose_corpus -- --nocapture`

use std::path::Path;
use std::process::{Command, Output};

use rheo_reason::spec_rust::request_loop;
use rheo_reason::spec::project_request;
use rheo_reason::spec_rust::synth_with;

const REQUESTS: [&str; 21] = [
    "add a function named classify that returns 1 when x > 10, otherwise 0 to src/lib.rs",
    "add a function named below that returns -1 when x < -5, otherwise 5 to src/lib.rs",
    "add a function named total_positive that returns the sum of xs to src/lib.rs",
    "add a function named product_positive that returns the product of xs to src/lib.rs",
    "add a function named biggest that returns the largest of xs to src/lib.rs",
    "add a function named smallest that returns the smallest of xs to src/lib.rs",
    "add a function named count_all that returns the count of xs to src/lib.rs",
    "add a function named positives that keeps the xs when x > 0 to src/lib.rs",
    "add a function named tripled that maps each x in xs to x * 3 to src/lib.rs",
    "add a function named add_them that returns a + b to src/lib.rs",
    "add a function named gap that returns a - b to src/lib.rs",
    "add a function named scale that returns a times b to src/lib.rs",
    "add a function named ratio that returns a divided by b to src/lib.rs",
    "add a function named sum_positive that keeps the xs when x > 0 and returns the sum of them to src/lib.rs",
    "add a function named product_positive that keeps the xs when x > 0 and returns the product of them to src/lib.rs",
    "add a function named biggest_positive that keeps the xs when x > 0 and returns the largest of them to src/lib.rs",
    "add a function named count_negative that keeps the xs when x < 0 and returns the count of them to src/lib.rs",
    "add a function named doubled_total that maps each x in xs to x * 2 and returns the sum of them to src/lib.rs",
    "add a function named shifted_biggest that maps each x in xs to x + 1 and returns the largest of them to src/lib.rs",
    "add a function named positive_doubled that keeps the xs when x > 0 and maps each x to x * 2 and returns the sum of them to src/lib.rs",
    "add a function named negative_shifted that keeps the xs when x < 0 and maps each x to x + 1 and returns the largest of them to src/lib.rs",
];

fn write_crate(dir: &Path, source: &str) {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"corpus\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/lib.rs"), source).unwrap();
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

#[test]
fn held_out_requests_are_code_with_tests() {
    let (mut exact, mut refused, mut wrong) = (0usize, 0usize, 0usize);
    for (index, prompt) in REQUESTS.iter().enumerate() {
        let Ok((made, _, _)) = request_loop(prompt) else {
            refused += 1;
            println!("refused\t{prompt}");
            continue;
        };
        let dir =
            std::env::temp_dir().join(format!("rheo-prose-corpus-{}-{index}", std::process::id()));
        write_crate(&dir, &made.source);
        let output = cargo_test(&dir);
        if output.status.success() {
            exact += 1;
        } else {
            wrong += 1;
            println!(
                "wrong\t{prompt}\n{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    println!(
        "prose-corpus: requests={} exact={exact} refused={refused} wrong={wrong}",
        REQUESTS.len()
    );
    assert_eq!(wrong, 0, "a held-out request produced failing code");
}

#[test]
fn a_binary_return_needs_two_distinct_parameter_slots() {
    for request in [
        "add a function named k that returns 1 + 2 to src/lib.rs",
        "add a function named same that returns a + a to src/lib.rs",
        "add a function named half that returns a divided to src/lib.rs",
    ] {
        assert!(request_loop(request).is_err(), "{request}");
    }
}

#[test]
fn a_declared_signature_binds_binary_slots_by_position() {
    let (_, spec) = project_request(
        "r",
        "add a function named add_them that returns a + b to src/lib.rs",
    )
    .unwrap();
    let made = synth_with(&spec, Some("pub fn sum2(x: i64, y: i64) -> i64")).unwrap();
    assert_eq!(made.body, "x + y");
    // One parameter cannot host a binary law.
    assert!(synth_with(&spec, Some("pub fn sum2(x: i64) -> i64")).is_err());
}
