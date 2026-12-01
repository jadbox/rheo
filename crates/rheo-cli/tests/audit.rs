//! `rheo audit <file>`: the function inventory, with named verdicts.

use std::fs;
use std::process::Command;

#[test]
fn plan_selects_components_by_effect_signature() {
    let ask = |request: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .arg("ask")
            .arg(format!("plan {request}"))
            .output()
            .expect("run");
        assert!(output.status.success(), "{output:?}");
        String::from_utf8_lossy(&output.stdout).to_string()
    };
    let snake = ask("a 30x15 snake that wraps, eats food, grows, keeps score, wasd controls");
    let frobnicator =
        ask("a 30x15 frobnicator that wraps, eats food, grows, keeps score, wasd controls");
    assert!(
        snake.contains("plan `snake`: 5 derived, 3 template, 0 missing"),
        "{snake}"
    );
    assert!(snake.contains("motion"), "{snake}");
    assert!(snake.contains("growth"), "{snake}");
    // The name is a label; the components come from the effects.
    let kinds = |text: &str| {
        text.lines()
            .skip(1)
            .filter_map(|line| line.split_whitespace().next())
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(kinds(&snake), kinds(&frobnicator), "{snake}\n{frobnicator}");
}

// The accumulator loop is a law (`optimize::fold_loops`), not the writer's
// craft: the optimizer edits the source, so the rewrite must come from a law.
#[test]
fn optimize_folds_a_covered_loop_in_one_prompt() {
    let dir = std::env::temp_dir().join(format!("rheo-opt-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"case\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    let lib = dir.join("src/lib.rs");
    fs::write(
        &lib,
        "pub fn total(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n    #[test]\n    fn sums() { assert_eq!(total(&[2, 3, 4]), 9); }\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("optimize {} and overwrite", lib.display()))
        .output()
        .expect("run");
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("1 rewritten"), "{stdout}");
    assert!(stdout.contains("total"), "{stdout}");
    let after = fs::read_to_string(&lib).unwrap();
    assert!(after.contains("values.iter().copied().sum()"), "{after}");
    assert!(dir.join("src/lib.rs.rheo-backup").is_file());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn optimize_routes_a_typescript_file_to_its_own_pass() {
    let dir = std::env::temp_dir().join(format!("rheo-opt-ts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lib.ts");
    fs::write(
        &file,
        "export function sumOf(xs: number[]): number {\n  return 0;\n}\n",
    )
    .unwrap();
    // A preview routes to the TypeScript pass and needs no package: nothing is
    // written and nothing runs.
    let preview = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("optimize {}", file.display()))
        .output()
        .expect("run");
    assert!(preview.status.success(), "{preview:?}");
    let stdout = String::from_utf8_lossy(&preview.stdout);
    assert!(stdout.contains("lib.ts"), "{stdout}");

    // The write pass needs the package that runs its covering test, and the
    // refusal names that.
    let write = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("optimize {} and overwrite", file.display()))
        .output()
        .expect("run");
    assert!(!write.status.success());
    let stderr = String::from_utf8_lossy(&write.stderr);
    assert!(stderr.contains("package.json"), "{stderr}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn optimize_rewrites_a_typescript_source_binding() {
    let dir = std::env::temp_dir().join(format!("rheo-opt-ts-src-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("package.json"), "{\"type\":\"module\"}\n").unwrap();
    let file = dir.join("lib.ts");
    fs::write(
        &file,
        "function paint(_value: number): void {}\n\nexport function draw(width: number): void {\n  const w = width;\n  paint(w);\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("lib.test.ts"),
        "import test from \"node:test\";\nimport assert from \"node:assert/strict\";\nimport { draw } from \"./lib.ts\";\ntest(\"draw\", () => { assert.equal(draw(-3), undefined); });\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("optimize {} and overwrite", file.display()))
        .output()
        .expect("run");
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("1 rewritten"), "{stdout}");
    let after = fs::read_to_string(&file).unwrap();
    assert!(after.contains("paint(width)"), "{after}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn audit_of_a_directory_summarises_each_file_and_the_total() {
    let dir = std::env::temp_dir().join(format!("rheo-audit-dir-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("math.ts"),
        "export function sumOf(values: number[]): number {\n  let total = 0;\n  for (const value of values) {\n    total += value;\n  }\n  return total;\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("more.py"),
        "def sum_of(values):\n    return sum(values)\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("review {}", dir.display()))
        .output()
        .expect("run");
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("math.ts: 1 functions, 1 explained"),
        "{stdout}"
    );
    assert!(
        stdout.contains("more.py: 1 functions, 1 explained"),
        "{stdout}"
    );
    assert!(
        stdout.contains("total: 2 functions, 2 explained, 0 refused"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn audit_lists_every_function_with_a_verdict() {
    let dir = std::env::temp_dir().join(format!("rheo-audit-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("math.ts");
    fs::write(
        &path,
        r#"export function sumOf(values: number[]): number {
  let total = 0;
  for (const value of values) {
    total += value;
  }
  return total;
}

export function opaque(text: string): number {
  return text.split("\n").length - 1;
}
"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("audit {}", path.display()))
        .output()
        .expect("run");
    assert!(output.status.success(), "{output:?}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    // A code-shaped value is read even when no law names it: `opaque`
    // returns `text.split("\n").length - 1`.
    assert!(
        stdout.contains("2 functions, 2 explained, 0 refused"),
        "{stdout}"
    );
    assert!(stdout.contains("sumOf"), "{stdout}");
    // The audit states the contract, not the clause echo: the arity and the
    // declared return, then the sentence's own mechanism.
    assert!(
        stdout
            .contains("explained: takes 1 argument; returns `number`; mechanism: sum of `values`"),
        "{stdout}"
    );
    assert!(stdout.contains("opaque"), "{stdout}");
    assert!(
        stdout.contains("explained: takes 1 argument; returns `number`; mechanism: a call"),
        "{stdout}"
    );
    assert!(!stdout.contains("explained: `sumOf`"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn explain_and_summarize_a_code_path_are_the_audit() {
    let dir = std::env::temp_dir().join(format!("rheo-audit-alias-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("a.rs");
    fs::write(&path, "fn main() {\n    println!(\"hi\");\n}\n").unwrap();
    let run = |verb: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .arg("ask")
            .arg(format!("{verb} {}", path.display()))
            .output()
            .expect("run");
        assert!(output.status.success(), "{output:?}");
        String::from_utf8_lossy(&output.stdout).to_string()
    };
    let audit = run("audit");
    assert_eq!(run("explain"), audit);
    assert_eq!(run("summarize"), audit);
    assert!(
        audit.contains("1 functions, 1 explained, 0 refused"),
        "{audit}"
    );
    let described = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("describe main in {}", path.display()))
        .output()
        .expect("run");
    assert!(described.status.success(), "{described:?}");
    let stdout = String::from_utf8_lossy(&described.stdout);
    assert!(stdout.contains("main: `main` then"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}

fn target_fixture(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-target-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::create_dir_all(dir.join("tests")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"targetfix\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/lib.rs"),
        "fn paint(_value: i64) {}\n\npub fn draw(width: i64) {\n    let w = width;\n    paint(w);\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("tests/run.rs"),
        "#[test]\nfn draw_runs() {\n    targetfix::draw(3);\n}\n",
    )
    .unwrap();
    dir
}

#[test]
fn optimize_accepts_function_file_and_directory_targets() {
    let dir = target_fixture("forms");
    let source = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
    for form in [
        "optimize draw in src/lib.rs and overwrite",
        "optimize src/lib.rs function draw and overwrite",
        "optimize src/lib.rs and overwrite",
        "improve src/lib.rs and overwrite",
    ] {
        fs::write(dir.join("src/lib.rs"), &source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
            .arg("ask")
            .arg(form)
            .current_dir(&dir)
            .output()
            .expect("run");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("1 rewritten"), "{form}: {stdout}");
        let after = fs::read_to_string(dir.join("src/lib.rs")).unwrap();
        assert!(after.contains("paint(width)"), "{form}: {after}");
    }
    fs::write(dir.join("src/lib.rs"), &source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg("optimize . and overwrite")
        .current_dir(&dir)
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("1 rewritten"), "{stdout}");
    assert!(stdout.contains("total:"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn check_accepts_a_function_target() {
    let dir = target_fixture("check");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg("check draw in src/lib.rs")
        .current_dir(&dir)
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("`draw`"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_directory_audit_explains_when_asked_and_a_check_skips_prose() {
    let dir = std::env::temp_dir().join(format!("rheo-audit-explain-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("lib.rs"),
        "pub fn add(a: i64, b: i64) -> i64 {\n    a + b\n}\n",
    )
    .unwrap();
    fs::write(dir.join("notes.md"), "# notes\n").unwrap();
    let run = |verb: &str, explain: bool| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rheo"));
        command.arg("ask").arg(format!("{verb} {}", dir.display()));
        if explain {
            command.arg("--explain");
        }
        let output = command.output().expect("run");
        (
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
            output.status.code(),
        )
    };
    let (stdout, stderr, code) = run("audit", true);
    // The explained line is the declaration's contract and the sentence's
    // mechanism, never the clause echo.
    assert!(
        stdout.contains(
            "explained: takes 2 arguments; returns `i64`; mechanism: an arithmetic value"
        ),
        "{stdout:?} {stderr:?}"
    );
    assert!(!stdout.contains("explained: `add` returns"), "{stdout:?}");
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    let (stdout, stderr, code) = run("check", false);
    assert!(!stdout.contains("notes.md"), "{stdout:?} {stderr:?}");
    assert_eq!(code, Some(0), "{stdout:?} {stderr:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_directory_optimize_keeps_prose_out_of_the_code_totals() {
    let dir = std::env::temp_dir().join(format!("rheo-opt-prose-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"case\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/lib.rs"),
        "pub fn add(a: i64, b: i64) -> i64 {\n    a + b\n}\n",
    )
    .unwrap();
    fs::write(dir.join("notes.md"), "the value is 1.\nthe value is 2.\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("optimize {} and overwrite", dir.display()))
        .output()
        .expect("run");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("prose: 1 docs"), "{stdout}");
    assert!(
        stdout.contains("total: 0 rewritten, 1 unchanged"),
        "{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_check_fails_on_a_refusal_and_on_a_prose_only_directory() {
    let dir = std::env::temp_dir().join(format!("rheo-check-refused-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("src/lib.rs"),
        "pub fn h() {\n    let _x = { a(); b() };\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("check {}", dir.join("src/lib.rs").display()))
        .output()
        .expect("run");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let prose = dir.join("prose");
    fs::create_dir_all(&prose).unwrap();
    fs::write(prose.join("README.md"), "# notes\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("check {}", prose.display()))
        .output()
        .expect("run");
    assert_ne!(output.status.code(), Some(0), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("no code file"), "{stderr:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn audit_names_a_body_the_writer_would_refuse() {
    let dir = std::env::temp_dir().join(format!("rheo-audit-emit-{}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    let file = dir.join("lib.rs");
    fs::write(
        &file,
        // Still refused by the writer: a filter-only chain cannot yield a
        // `Result<Vec<_>>` element. The read succeeds; the emit note must fire.
        "pub fn parse_all(xs: &[&str]) -> Result<Vec<i64>, String> {\n    xs.iter().filter(|x| x.len() > 0).collect()\n}\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("audit {}", file.display()))
        .output()
        .expect("run");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("emit"), "{stderr}");
    assert!(stderr.contains("1 refused"), "{stderr}");
    let _ = fs::remove_dir_all(dir);
}
