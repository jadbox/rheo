//! The compiled TypeScript/JavaScript differential oracle.
//!
//! The engine (`rheo-reason`) is CPU-only and executes no process. This is the
//! adapter boundary that runs `node` on the reference and the candidate over a
//! grid, and returns `Live` or `UnknownWeakOracle`. The engine's
//! `Differential` is language-neutral text; this adapter reads it as JS.

pub use rheo_reason::adapter::{OracleDifferential as Differential, OracleVerdict as Verdict};

use rheo_reason::adapter::{DifferentialOracle, OracleKind, install_oracle};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

/// The TypeScript judge: `node` is the runtime the emitted body must satisfy.
pub struct NodeOracle;

impl DifferentialOracle for NodeOracle {
    fn judge(&self, target: &Differential<'_>) -> Verdict {
        differential(target)
    }
}

static NODE: NodeOracle = NodeOracle;

/// Install the Node oracle for this process. A second call is a no-op, and a
/// process that already installed the Rust oracle keeps it.
/// Returns `true` when `install_oracle(OracleKind::Ts, &NODE)`.
pub fn install() -> bool {
    install_oracle(OracleKind::Ts, &NODE)
}

/// Compile-free JS is still a real runtime: the program is written, `node`
/// runs it, and a single disagreement is enough to refuse.
pub fn differential(target: &Differential<'_>) -> Verdict {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if target.cases.is_empty() {
        return Verdict::UnknownWeakOracle {
            reason: "the grid is empty".to_string(),
        };
    }
    let dir = std::env::temp_dir().join(format!(
        "rheo-node-oracle-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if std::fs::create_dir_all(&dir).is_err() {
        return Verdict::UnknownWeakOracle {
            reason: format!("cannot create {}", dir.display()),
        };
    }
    let mut program = String::from("function reference(x) {\n");
    program.push_str(target.reference);
    program.push_str("\n}\nfunction candidate(x) {\n");
    program.push_str(target.candidate);
    program.push_str("\n}\nconst cases = [\n");
    for case in target.cases {
        program.push_str(case);
        program.push_str(",\n");
    }
    program.push_str("];\n");
    program.push_str(
        "const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);\n",
    );
    program.push_str(
        "cases.forEach((x, i) => { console.log(i, same(reference(x), candidate(x))); });\n",
    );
    let source = dir.join("main.mjs");
    if std::fs::write(&source, &program).is_err() {
        let _ = std::fs::remove_dir_all(&dir);
        return Verdict::UnknownWeakOracle {
            reason: "cannot write the program".to_string(),
        };
    }
    let run = Command::new("node").arg(&source).output();
    let _ = std::fs::remove_dir_all(&dir);
    let Ok(run) = run else {
        return Verdict::UnknownWeakOracle {
            reason: "node is not available".to_string(),
        };
    };
    if !run.status.success() {
        let error = String::from_utf8_lossy(&run.stderr);
        return Verdict::UnknownWeakOracle {
            reason: format!(
                "the body does not run: {}",
                error.lines().take(3).collect::<Vec<_>>().join(" / ")
            ),
        };
    }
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
