//! End-to-end test of domain-adaptive BookLaw -> CoreIR -> compiled Rust
//! across two distinct domains (Clifford algebra and Calculus) with zero
//! domain-specific logic in the engine.

use rheo_reason::compose::{BookLaw, extract_laws_from_text};
use rheo_reason::core_ir::Node;
use std::process::Command;

fn compile_and_test(tag: &str, rust_source: &str) {
    let dir = std::env::temp_dir().join(format!("rheo-compose-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let src = dir.join("lib.rs");
    let bin = dir.join("runner");
    std::fs::write(&src, rust_source).expect("write");
    let compile = Command::new("rustc")
        .args(["--test", "--edition=2021"])
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .expect("rustc");
    assert!(
        compile.status.success(),
        "rustc failed for {tag}:\n{}\n---\n{rust_source}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(&bin).output().expect("run");
    assert!(
        run.status.success(),
        "generated tests failed for {tag}:\n{}",
        String::from_utf8_lossy(&run.stdout)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clifford_and_calculus_book_laws_lower_emit_and_pass_compiled_tests() {
    // Domain 1: Clifford / Geometric Algebra (Hestenes, 1984, p21/p99)
    let clifford = BookLaw {
        name: "geometric_product_2d".into(),
        source_doc: "1984_Book_CliffordAlgebraToGeometricCalc.pdf".into(),
        page: 21,
        quote: "An element of the Geometric Algebra will be called a multivector.".into(),
        params: vec![
            ("a1".into(), "f64".into()),
            ("a2".into(), "f64".into()),
            ("b1".into(), "f64".into()),
            ("b2".into(), "f64".into()),
        ],
        return_type: "(f64, f64)".into(),
        bindings: vec![
            ("scalar".into(), "a1 * b1 + a2 * b2".into()),
            ("bivector".into(), "a1 * b2 - a2 * b1".into()),
        ],
        result_expr: "(scalar, bivector)".into(),
        assertions: vec![
            (
                "basis_vectors_square_to_one".into(),
                "assert_eq!(geometric_product_2d(1.0, 0.0, 1.0, 0.0), (1.0, 0.0));\n        assert_eq!(geometric_product_2d(0.0, 1.0, 0.0, 1.0), (1.0, 0.0));".into(),
            ),
            (
                "orthogonal_vectors_anticommute".into(),
                "let e12 = geometric_product_2d(1.0, 0.0, 0.0, 1.0);\n        let e21 = geometric_product_2d(0.0, 1.0, 1.0, 0.0);\n        assert_eq!(e12, (0.0, 1.0));\n        assert_eq!(e21, (0.0, -1.0));".into(),
            ),
        ],
    };
    let clifford_ir = clifford.lower();
    assert!(matches!(clifford_ir.node, Node::Law(_)));
    let clifford_rs = clifford.emit_rust().expect("emit clifford");
    assert!(clifford_rs.contains("1984_Book_CliffordAlgebraToGeometricCalc.pdf p21"));
    compile_and_test("clifford", &clifford_rs);

    // Domain 2: Calculus (OpenStax Calculus Volume 1, p248)
    let calculus = BookLaw {
        name: "power_rule_derivative".into(),
        source_doc: "OpenStax-Calculus-Volume-1.txt".into(),
        page: 248,
        quote: "The new function obtained by differentiating the derivative is called the second derivative.".into(),
        params: vec![
            ("coeff".into(), "f64".into()),
            ("exp".into(), "f64".into()),
            ("x".into(), "f64".into()),
        ],
        return_type: "f64".into(),
        bindings: vec![("new_coeff".into(), "coeff * exp".into())],
        result_expr: "if exp == 0.0 { 0.0 } else { new_coeff * x.powf(exp - 1.0) }".into(),
        assertions: vec![
            (
                "derivative_of_x_cubed_at_2_is_12".into(),
                "assert!((power_rule_derivative(1.0, 3.0, 2.0) - 12.0).abs() < 1e-12);".into(),
            ),
            (
                "derivative_of_constant_is_zero".into(),
                "assert_eq!(power_rule_derivative(5.0, 0.0, 7.0), 0.0);".into(),
            ),
        ],
    };
    let calc_ir = calculus.lower();
    assert!(matches!(calc_ir.node, Node::Law(_)));
    let calc_rs = calculus.emit_rust().expect("emit calculus");
    assert!(calc_rs.contains("OpenStax-Calculus-Volume-1.txt p248"));
    compile_and_test("calculus", &calc_rs);
}

#[test]
fn a_book_law_without_provenance_refuses() {
    let uncited = BookLaw {
        name: "mystery".into(),
        source_doc: String::new(),
        page: 0,
        quote: String::new(),
        params: Vec::new(),
        return_type: "f64".into(),
        bindings: Vec::new(),
        result_expr: "0.0".into(),
        assertions: Vec::new(),
    };
    assert!(uncited.emit_rust().is_err());
}

#[test]
fn extracts_and_compiles_equations_across_stem_domains_and_rejects_prose() {
    let book = "\
Newton's second law states:
F = m * a
Kinetic energy is given by:
E = 0.5 * m * v * v
\x0c
In 2D Clifford algebra:
scalar = a1 * b1 + a2 * b2
bivector = a1 * b2 - a2 * b1
In economics:
profit = revenue - cost
This sentence has an = sign in prose words.
x = 5
x = x + 1
a == b
";
    let laws = extract_laws_from_text("stem-textbook.txt", book);
    let names: Vec<&str> = laws.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "compute_f",
            "compute_e",
            "compute_scalar",
            "compute_bivector",
            "compute_profit"
        ],
        "{names:?}"
    );
    assert_eq!(laws[0].page, 1);
    assert_eq!(laws[2].page, 2);

    // Emit every extracted law into one Rust module, compile, and run tests!
    let mut module = String::new();
    for law in &laws {
        assert!(matches!(law.lower().node, Node::Law(_)));
        module.push_str(&law.emit_rust().expect("emit"));
        module.push('\n');
    }
    module.push_str(
        "#[cfg(test)]\nmod check {\n    use super::*;\n    #[test]\n    fn all_laws_compute() {\n        assert_eq!(compute_f(2.0, 3.0), 6.0);\n        assert_eq!(compute_e(2.0, 4.0), 16.0);\n        assert_eq!(compute_scalar(1.0, 1.0, 0.0, 0.0), 1.0);\n        assert_eq!(compute_bivector(1.0, 1.0, 0.0, 0.0), 1.0);\n        assert_eq!(compute_profit(100.0, 65.0), 35.0);\n    }\n}\n",
    );
    compile_and_test("stem-extracted", &module);
}
