use std::process::Command;

fn run(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo-lint"))
        .args(args)
        .output()
        .expect("rheo-lint runs");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn an_inert_binding_is_a_finding_and_a_resolved_one_is_not() {
    let (code, out, _) = run(&["tests/fixtures/bad"]);
    assert_eq!(code, 1, "{out}");
    assert!(
        out.contains("key `debug` binds to undefined flag `debug`"),
        "{out}"
    );
    assert!(!out.contains("key `known`"), "{out}");
}

#[test]
fn a_clean_package_has_no_findings() {
    let (code, out, _) = run(&["tests/fixtures/clean"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.is_empty(), "{out}");
}

#[test]
fn fix_removes_the_dead_line_and_the_second_run_is_clean() {
    let dir = std::env::temp_dir().join(format!("rheo-lint-fix-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let source = std::fs::read_to_string("tests/fixtures/bad/main.go").expect("fixture");
    std::fs::write(dir.join("main.go"), source).expect("fixture copy");
    let (code, _, err) = run(&[&dir.display().to_string(), "--fix"]);
    assert_eq!(code, 0, "{err}");
    let fixed = std::fs::read_to_string(dir.join("main.go")).expect("fixed file");
    assert!(!fixed.contains("BindPFlag(\"debug\""), "{fixed}");
    let (code, out, _) = run(&[&dir.display().to_string()]);
    assert_eq!(code, 0, "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_test_fixture_is_not_a_production_finding() {
    let (code, out, _) = run(&["tests/fixtures/testonly"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.is_empty(), "{out}");
    let (code, out, _) = run(&["--tests", "tests/fixtures/testonly"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("key `testvalue`"), "{out}");
}
