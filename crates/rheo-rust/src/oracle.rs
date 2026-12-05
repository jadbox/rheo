//! The compiled Rust differential oracle.
//!
//! The engine (`rheo-reason`) is CPU-only and executes no process. This is the
//! adapter boundary that compiles the reference and the candidate with `rustc`,
//! runs them over a grid, and returns `Live` or `UnknownWeakOracle`.

pub use rheo_reason::adapter::{OracleDifferential as Differential, OracleVerdict as Verdict};

use rheo_reason::adapter::{DifferentialOracle, OracleKind, install_oracle};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

/// The Rust judge: `rustc` is the compiler the emitted body must satisfy.
pub struct RustOracle;

impl DifferentialOracle for RustOracle {
    fn judge(&self, target: &Differential<'_>) -> Verdict {
        differential(target)
    }
}

static RUST: RustOracle = RustOracle;

/// Install the Rust oracle for this process. The host calls it once; a second
/// call is a no-op.
pub fn install() -> bool {
    install_oracle(OracleKind::Rust, &RUST)
}

/// Compile and run the pair. The program prints one line per case; a single
/// disagreement is enough to refuse.
pub fn differential(target: &Differential<'_>) -> Verdict {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if target.cases.is_empty() {
        return Verdict::UnknownWeakOracle {
            reason: "the grid is empty".to_string(),
        };
    }
    let dir = std::env::temp_dir().join(format!(
        "rheo-text-oracle-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if std::fs::create_dir_all(&dir).is_err() {
        return Verdict::UnknownWeakOracle {
            reason: format!("cannot create {}", dir.display()),
        };
    }
    let mut program = String::from("#![allow(unused)]\n");
    program.push_str(&format!(
        "fn reference(x: {}) -> {} {{\n{}\n}}\n",
        target.input, target.output, target.reference
    ));
    program.push_str(&format!(
        "fn candidate(x: {}) -> {} {{\n{}\n}}\n",
        target.input, target.output, target.candidate
    ));
    program.push_str("fn main() {\n");
    for (at, case) in target.cases.iter().enumerate() {
        program.push_str(&format!(
            "    {{ let r = reference({case}); let c = candidate({case}); println!(\"{{}} {{}}\", {at}, r == c); }}\n"
        ));
    }
    program.push_str("}\n");
    let source = dir.join("main.rs");
    let exe = dir.join("main");
    if std::fs::write(&source, &program).is_err() {
        return Verdict::UnknownWeakOracle {
            reason: "cannot write the program".to_string(),
        };
    }
    let build = Command::new("rustc")
        .arg("--edition")
        .arg("2021")
        .arg("-A")
        .arg("warnings")
        .arg("-o")
        .arg(&exe)
        .arg(&source)
        .output();
    let Ok(build) = build else {
        return Verdict::UnknownWeakOracle {
            reason: "rustc is not available".to_string(),
        };
    };
    if !build.status.success() {
        let error = String::from_utf8_lossy(&build.stderr);
        let _ = std::fs::remove_dir_all(&dir);
        return Verdict::UnknownWeakOracle {
            reason: format!(
                "the body does not compile: {}",
                error.lines().take(3).collect::<Vec<_>>().join(" / ")
            ),
        };
    }
    let run = Command::new(&exe).output();
    let _ = std::fs::remove_dir_all(&dir);
    let Ok(run) = run else {
        return Verdict::UnknownWeakOracle {
            reason: "the compiled program did not run".to_string(),
        };
    };
    let out = String::from_utf8_lossy(&run.stdout);
    let mut seen = 0usize;
    for line in out.lines() {
        let mut parts = line.split_whitespace();
        let (Some(_at), Some(same)) = (parts.next(), parts.next()) else {
            continue;
        };
        seen += 1;
        if same != "true" {
            return Verdict::UnknownWeakOracle {
                reason: format!("case {line} disagreed"),
            };
        }
    }
    if seen != target.cases.len() {
        return Verdict::UnknownWeakOracle {
            reason: format!("{seen} of {} cases ran", target.cases.len()),
        };
    }
    Verdict::Live {
        cases: target.cases.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identity_is_live_and_a_mutant_dies() {
        let cases = vec!["&[(1, 0)]".to_string(), "&[(0, 1), (1, 1)]".to_string()];
        let reference = "(x.iter().filter(|(a, _)| *a != 0).count(), x.iter().filter(|(_, b)| *b != 0).count())";
        let live = differential(&Differential {
            reference,
            candidate: reference,
            input: "&[(i32, i32)]",
            output: "(usize, usize)",
            cases: &cases,
        });
        assert!(matches!(live, Verdict::Live { cases: 2 }), "{live:?}");
        let mutant = differential(&Differential {
            reference,
            candidate: "(x.iter().filter(|(a, _)| *a != 0).count(), x.iter().filter(|(_, b)| *b != 0).count() + 1)",
            input: "&[(i32, i32)]",
            output: "(usize, usize)",
            cases: &cases,
        });
        assert!(
            matches!(mutant, Verdict::UnknownWeakOracle { .. }),
            "{mutant:?}"
        );
    }

    #[test]
    fn installing_the_rust_oracle_is_idempotent() {
        assert!(install() || !install());
        let cases = vec!["&[1]".to_string()];
        let verdict = rheo_reason::adapter::judge_oracle(
            rheo_reason::adapter::OracleKind::Rust,
            &Differential {
            reference: "x.iter().count()",
            candidate: "x.iter().count()",
            input: "&[i32]",
            output: "usize",
            cases: &cases,
        },
        );
        assert!(matches!(verdict, Verdict::Live { cases: 1 }), "{verdict:?}");
    }
}
