//! Python oracle for the Python emitter: write the synthesized function and a
//! `unittest` file, run `python3 -m unittest`, and require success.
//!
//! Ignored by default (it needs `python3`): run
//! `cargo test -p rheo-reason --test py_oracle -- --ignored --nocapture`.

use rheo_py::synthesize;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn case(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-py-oracle-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_numeric_digit_count_reads_and_writes_in_python() {
    let made = synthesize(
        "add a function named digits(n: int) -> int that returns how many digits `n` has",
    )
    .expect("digit count");
    assert!(
        made.source.contains("def digits(n: int) -> int:"),
        "{}",
        made.source
    );
    let explanation = rheo_py::explain_function(&made.source, "digits").expect("explain");
    assert!(
        explanation.contains("returns the count of `str(abs(n))`"),
        "{explanation}"
    );
    let spec = rheo_reason::adapter::project_prose("digits", &explanation).expect("project");
    let back =
        rheo_py::synthesize_spec_with("digits", "n: int", Some("int"), false, &spec).expect("emit");
    assert_eq!(back.source, made.source);
    if Command::new("python3").arg("--version").output().is_ok() {
        let dir = case("digits");
        let file = dir.join("digits.py");
        fs::write(&file, &made.source).unwrap();
        let out = Command::new("python3")
            .args(["-m", "py_compile"])
            .arg(&file)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_bound_fallback_reads_and_writes_in_python() {
    // The shared builder once spelled \`??\` here, which is TypeScript's. The
    // tail is now the mechanism body, so Python writes its own \`or\`.
    let source = "def pick(a, b):\n    x = a\n    return x or b\n";
    let explanation = rheo_py::explain_function(source, "pick").expect("explain");
    assert!(
        explanation.contains("binds `x` to `a`")
            && explanation.contains("when present; otherwise `b`"),
        "{explanation}"
    );
    let spec = rheo_reason::adapter::project_prose("pick", &explanation).expect("project");
    let made = rheo_py::synthesize_spec("pick", "a, b", &spec).expect("emit");
    assert!(!made.source.contains("??"), "{}", made.source);
    assert_eq!(made.source, source);
}

#[test]
fn a_fallback_reads_and_writes_as_one_value() {
    let made = synthesize(
        "add a function named pick that returns `a` when present; otherwise `b` when present; otherwise `\"none\"`",
    )
    .expect("fallback");
    assert!(made.source.contains("def pick(a, b):"), "{}", made.source);
    assert!(
        made.source.contains("return a or b or \"none\""),
        "{}",
        made.source
    );
    let explanation = rheo_py::explain_function(&made.source, "pick").expect("explain");
    assert!(
        explanation.contains("when present; otherwise")
            && explanation.contains("otherwise `\"none\"`"),
        "{explanation}"
    );
    // The sentence projects back to the same value: one law, two directions.
    let spec = rheo_reason::adapter::project_prose("pick", &explanation).expect("project");
    let back = rheo_py::synthesize_spec("pick", "a, b", &spec).expect("emit");
    assert_eq!(back.source, made.source);
    if Command::new("python3").arg("--version").output().is_ok() {
        let dir = case("fallback");
        let file = dir.join("pick.py");
        fs::write(&file, &made.source).unwrap();
        let out = Command::new("python3")
            .args(["-m", "py_compile"])
            .arg(&file)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_delimiter_scan_is_a_python_loop() {
    let made = synthesize(
        "add a function named last_fence that counts the code fences in text and returns the index of the last fence when the count is odd; otherwise returns null",
    )
    .expect("scan");
    assert!(
        made.source.contains("def last_fence(text):"),
        "{}",
        made.source
    );
    assert!(
        made.source.contains("text.find('```', start)"),
        "{}",
        made.source
    );
    assert!(made.source.contains("else None"), "{}", made.source);
    if Command::new("python3").arg("--version").output().is_ok() {
        let dir = case("scan");
        let file = dir.join("scan.py");
        fs::write(&file, &made.source).unwrap();
        let out = Command::new("python3")
            .args(["-m", "py_compile"])
            .arg(&file)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
#[ignore = "runs python3; execute explicitly"]
fn python_synthesis_passes_a_unittest_oracle() {
    if Command::new("python3").arg("--version").output().is_err() {
        eprintln!("skip: python3 not found");
        return;
    }
    let cases: [(&str, &str); 11] = [
        (
            "add a function named total that returns the sum of values",
            "self.assertEqual(total([2, 3, 4]), 9)\n        self.assertEqual(total([]), 0)",
        ),
        (
            "add a function named product that returns the product of values",
            "self.assertEqual(product([2, 3, 4]), 24)\n        self.assertEqual(product([]), 1)",
        ),
        (
            "add a function named positives that keeps the values when x > 0",
            "self.assertEqual(positives([-1, 2, 3]), [2, 3])",
        ),
        (
            "add a function named doubled that maps each x in values to x * 2",
            "self.assertEqual(doubled([-1, 2, 3]), [-2, 4, 6])",
        ),
        (
            "add a function named kept that keeps the values when x > 0 and maps each x to x * 2",
            "self.assertEqual(kept([-1, 2, 3]), [4, 6])",
        ),
        (
            "add a function named wrap that returns 1 when value < 0, otherwise 0",
            "self.assertEqual(wrap(-1), 1)\n        self.assertEqual(wrap(2), 0)",
        ),
        (
            "add a function named grow that appends head to xs",
            "xs = [1]\n        grow(xs, 2)\n        self.assertEqual(xs, [1, 2])",
        ),
        (
            "add a function named advance that inserts head at the front of xs and drops the last xs element when grow is false",
            "xs = [1, 2]\n        advance(xs, 3, False)\n        self.assertEqual(xs, [3, 1])\n        advance(xs, 4, True)\n        self.assertEqual(xs, [4, 3, 1])",
        ),
        (
            "add a function named twice that returns a + b",
            "self.assertEqual(twice(2, 3), 5)",
        ),
        (
            "add a function named kept_total that keeps the values when x > 0 and maps each x to x * 2 and returns the sum of them",
            "self.assertEqual(kept_total([-1, 2, 3]), 10)",
        ),
        (
            "add a function named count_lines that returns the count of `text.splitlines()`",
            "self.assertEqual(count_lines(\"a\\nb\"), 2)",
        ),
    ];
    for (tag, (request, checks)) in cases.iter().enumerate() {
        let generated = synthesize(request).unwrap_or_else(|error| panic!("{request}: {error}"));
        let dir = case(&format!("{tag}"));
        fs::write(dir.join("math.py"), &generated.source).unwrap();
        let test = format!(
            "import unittest\n\nfrom math import {}\n\n\nclass TestMath(unittest.TestCase):\n    def test_oracle(self):\n        {}\n\n\nif __name__ == \"__main__\":\n    unittest.main()\n",
            generated.name, checks
        );
        fs::write(dir.join("test_math.py"), test).unwrap();
        let output = Command::new("python3")
            .args(["-m", "unittest", "discover", "-p", "test_*.py"])
            .current_dir(&dir)
            .output()
            .expect("run python3");
        assert!(
            output.status.success(),
            "{request}\n--- source ---\n{}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            generated.source,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let _ = fs::remove_dir_all(&dir);
    }
    println!("py-oracle: 10/10 passed");
}
