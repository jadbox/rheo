//! The pure Python update proposal: splice and oracle gate in memory.

use rheo_host::update::propose_apply_update_py;
use std::fs;
use std::path::PathBuf;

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
fn a_python_update_proposal_splices_and_requires_a_covering_test() {
    let (root, file) = case("ok");
    let proposal = propose_apply_update_py(
        &file,
        "update function sum_of in math.py to return the sum of values",
    )
    .expect("proposal");
    assert_eq!(proposal.name, "sum_of");
    assert!(
        proposal.proposal.after.contains("return sum(values)"),
        "{}",
        proposal.proposal.after
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), LIB, "proposal is pure");
    let _ = fs::remove_dir_all(&root);

    let (root, file) = case("untested");
    fs::remove_file(root.join("test_math.py")).unwrap();
    let original = fs::read_to_string(&file).unwrap();
    let error = propose_apply_update_py(
        &file,
        "update function sum_of in math.py to return the sum of values",
    )
    .expect_err("no test names sum_of");
    assert!(error.contains("no test names"), "{error}");
    assert_eq!(fs::read_to_string(&file).unwrap(), original);
    let _ = fs::remove_dir_all(&root);

    let (root, file) = case("change");
    let proposal = propose_apply_update_py(
        &file,
        "update function sum_of in math.py to return the product of values",
    )
    .expect("changed proposal");
    assert_eq!(proposal.name, "sum_of");
    assert!(
        proposal.proposal.after.contains("return total"),
        "{}",
        proposal.proposal.after
    );
    let _ = fs::remove_dir_all(&root);
}
