//! P6.2: the same three-clause spec the Rust adapter composes spells in
//! Python as staticmethods of one class, with one carried unittest per
//! clause. Inverting any clause's condition fails its test.

use rheo_reason::adapter::project_composed_with_verbs;
use std::path::PathBuf;
use std::process::Command;

const SPEC: &str = "If the compiler finds no declaration, it reports an undeclared error. \
The compiler turns on when the pressure is below 10. \
The compiler runs every 2 seconds. \
The compiler skips when the cache is absent.";

fn fixture_verbs(word: &str) -> bool {
    matches!(
        word,
        "skip" | "turn" | "run" | "find" | "report" | "start" | "is" | "are" | "has" | "have"
    )
}

fn run_python(tag: &str, source: &str) -> bool {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("rheo-py-composed-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let file = dir.join("composed.py");
    std::fs::write(&file, source).expect("write source");
    Command::new("python3")
        .arg(&file)
        .output()
        .map(|run| run.status.success())
        .unwrap_or(false)
}

#[test]
fn three_clauses_compose_in_python_and_each_mutant_dies() {
    let composed =
        project_composed_with_verbs("spec", SPEC, &fixture_verbs).expect("fixture projects");
    let made = rheo_py::synth_composed(&composed).expect("fixture composes");
    assert!(made.source.contains("class Compiler:"), "{}", made.source);
    assert!(
        run_python("clean", &made.source),
        "composed python must run green:\n{}",
        made.source
    );
    for (tag, needle, replacement) in [
        ("mut-report", "if not declaration:", "if declaration:"),
        ("mut-guard", "pressure < 10", "pressure > 10"),
        ("mut-period", "return 2", "return 3"),
        ("mut-state", "return not cache", "return cache"),
    ] {
        assert!(
            made.source.contains(needle),
            "mutation site `{needle}` missing from:\n{}",
            made.source
        );
        let mutant = made.source.replacen(needle, replacement, 1);
        assert!(
            !run_python(tag, &mutant),
            "mutant `{needle}` survived its clause test"
        );
    }
}
