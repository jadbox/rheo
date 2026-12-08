//! P6.2: the same three-clause spec the Rust and Python adapters compose
//! spells in TypeScript as static methods of one exported class. The
//! driver asserts each clause; inverting any clause's condition fails it.

use rheo_reason::adapter::project_composed;
use std::path::PathBuf;
use std::process::Command;

const SPEC: &str = "If the compiler finds no declaration, it reports an undeclared error. \
The compiler turns on when the pressure is below 10. \
The compiler runs every 2 seconds.";

const DRIVER: &str = "import assert from 'node:assert/strict';\n\
import { Compiler } from './composed.ts';\n\
assert.equal(Compiler.compiler__report_undeclared(false), \"undeclared\");\n\
assert.equal(Compiler.compiler__report_undeclared(true), \"\");\n\
assert.equal(Compiler.compiler_on(9), true);\n\
assert.equal(Compiler.compiler_on(11), false);\n\
assert.equal(Compiler.compiler_running(), true);\n\
assert.equal(Compiler.compiler_running_period(), 2);\n\
console.log('ok');\n";

fn run_node(tag: &str, source: &str) -> bool {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("rheo-ts-composed-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    std::fs::write(dir.join("composed.ts"), source).expect("write source");
    std::fs::write(dir.join("driver.mjs"), DRIVER).expect("write driver");
    Command::new("node")
        .arg(dir.join("driver.mjs"))
        .output()
        .map(|run| run.status.success())
        .unwrap_or(false)
}

#[test]
fn three_clauses_compose_in_typescript_and_each_mutant_dies() {
    let composed = project_composed("spec", SPEC).expect("fixture projects");
    let made = rheo_ts::synth_composed(&composed).expect("fixture composes");
    assert!(made.source.contains("export class Compiler"), "{}", made.source);
    assert!(
        run_node("clean", &made.source),
        "composed typescript must run green:\n{}",
        made.source
    );
    for (tag, needle, replacement) in [
        ("mut-report", "if (!declaration)", "if (declaration)"),
        ("mut-guard", "pressure < 10", "pressure > 10"),
        ("mut-period", "return 2;", "return 3;"),
    ] {
        assert!(
            made.source.contains(needle),
            "mutation site `{needle}` missing from:\n{}",
            made.source
        );
        let mutant = made.source.replacen(needle, replacement, 1);
        assert!(
            !run_node(tag, &mutant),
            "mutant `{needle}` survived its clause test"
        );
    }
}
