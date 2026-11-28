//! The guarded Python apply: splice, run `python3 -m unittest`, revert on
//! failure. Ignored by default (it needs `python3`):
//! `cargo test -p rheo-host --test update_py -- --ignored --nocapture`.

use rheo_host::update::apply_update_py;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const LIB: &str = r#"def sum_of(values):
    total = 0
    for value in values:
        total += value
    return total


def product_of(values):
    total = 1
    for value in values:
        total *= value
    return total
"#;

const TEST: &str = r#"import unittest

from math import sum_of, product_of


class TestMath(unittest.TestCase):
    def test_sums(self):
        self.assertEqual(sum_of([2, 3, 4]), 9)

    def test_products(self):
        self.assertEqual(product_of([2, 3, 4]), 24)
"#;

fn case(tag: &str) -> (PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("rheo-py-apply-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("math.py");
    fs::write(&file, LIB).unwrap();
    fs::write(root.join("test_math.py"), TEST).unwrap();
    (root, file)
}

#[test]
#[ignore = "runs python3; execute explicitly"]
fn a_python_update_splices_and_a_failure_reverts() {
    if Command::new("python3").arg("--version").output().is_err() {
        eprintln!("skip: python3 not found");
        return;
    }
    let (root, file) = case("ok");
    let applied = apply_update_py(
        &root,
        "math.py",
        "update function sum_of in math.py to return the sum of values",
    )
    .expect("apply");
    assert_eq!(applied.name, "sum_of");
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("return sum(values)"), "{after}");
    assert!(applied.backup.exists());
    let _ = fs::remove_dir_all(&root);

    let (root, file) = case("untested");
    fs::remove_file(root.join("test_math.py")).unwrap();
    let original = fs::read_to_string(&file).unwrap();
    let error = apply_update_py(
        &root,
        "math.py",
        "update function sum_of in math.py to return the sum of values",
    )
    .expect_err("no test names sum_of");
    assert!(error.contains("no test names"), "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    let _ = fs::remove_dir_all(&root);

    let (root, file) = case("revert");
    let original = fs::read_to_string(&file).unwrap();
    let error = apply_update_py(
        &root,
        "math.py",
        "update function sum_of in math.py to return the product of values",
    )
    .expect_err("the sum test fails on a product");
    assert!(error.contains("python3 -m unittest failed"), "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    let _ = fs::remove_dir_all(&root);
}
