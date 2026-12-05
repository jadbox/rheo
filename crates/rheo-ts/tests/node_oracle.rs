//! The Node differential oracle: a TS/JS candidate is compiled and run over a
//! grid, and a mutant that disagrees on one case is refused.

use rheo_ts::oracle::{Differential, Verdict, differential};
use std::process::Command;

fn node_available() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn require_node() -> bool {
    if node_available() {
        return true;
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS is set but node is not installed");
    }
    eprintln!("skip: node not installed");
    false
}

#[test]
fn a_ts_candidate_is_live_and_mutants_die() {
    if !require_node() {
        return;
    }
    let cases = vec![
        "[]".to_string(),
        "[[0, 0]]".to_string(),
        "[[1, 0], [0, 1], [1, 1]]".to_string(),
        "[[1, 1], [1, 1], [0, 0]]".to_string(),
        // Asymmetric columns: a wrong-column mutant cannot hide on a
        // symmetric grid.
        "[[1, 0], [1, 0], [0, 0]]".to_string(),
    ];
    let reference =
        "let a = 0; let b = 0; for (const r of x) { if (r[0] !== 0) a += 1; if (r[1] !== 0) b += 1; } return [a, b];";
    let candidate =
        "return [x.filter((r) => r[0] !== 0).length, x.filter((r) => r[1] !== 0).length];";
    let live = differential(&Differential {
        reference,
        candidate,
        input: "",
        output: "",
        cases: &cases,
    });
    assert!(matches!(live, Verdict::Live { .. }), "{live:?}");

    for (name, mutant) in [
        (
            "wrong column",
            "return [x.filter((r) => r[0] !== 0).length, x.filter((r) => r[0] !== 0).length];",
        ),
        (
            "doubled",
            "return [x.filter((r) => r[0] !== 0).length, 2 * x.filter((r) => r[1] !== 0).length];",
        ),
    ] {
        let verdict = differential(&Differential {
            reference,
            candidate: mutant,
            input: "",
            output: "",
            cases: &cases,
        });
        assert!(
            matches!(verdict, Verdict::UnknownWeakOracle { .. }),
            "the {name} mutant survived: {verdict:?}"
        );
    }
}

#[test]
fn installing_the_node_oracle_is_live() {
    if !require_node() {
        return;
    }
    let _ = rheo_ts::oracle::install();
    let cases = vec!["[1, 2, 3]".to_string(), "[]".to_string()];
    let verdict = rheo_reason::adapter::judge_oracle(
        rheo_reason::adapter::OracleKind::Ts,
        &Differential {
            reference: "return x.reduce((a, b) => a + b, 0);",
            candidate: "return x.reduce((a, b) => a + b, 0);",
            input: "",
            output: "",
            cases: &cases,
        },
    );
    assert!(matches!(verdict, Verdict::Live { cases: 2 }), "{verdict:?}");
}
