//! The project report reads a TypeScript service, not only Rust crates.

use std::process::Command;

#[test]
fn the_project_report_reads_typescript_bodies() {
    let dir = std::env::temp_dir().join(format!("rheo-ts-census-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("src");
    std::fs::write(
        dir.join("package.json"),
        "{\"name\":\"ts-fixture\",\"type\":\"module\"}\n",
    )
    .expect("package");
    std::fs::write(
        dir.join("src/main.ts"),
        "export function add(a: number, b: number): number {\n  return a + b;\n}\n\nexport function double(n: number): number {\n  return n * 2;\n}\n",
    )
    .expect("source");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "report ."])
        .current_dir(&dir)
        .output()
        .expect("run rheo");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains("bodies: 2 accepted"),
        "the report did not read the two TS bodies:\n{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_project_report_reads_a_go_operation() {
    let dir = std::env::temp_dir().join(format!("rheo-go-op-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("go.mod"), "module fixture\n\ngo 1.22\n").expect("mod");
    std::fs::write(
        dir.join("main.go"),
        "package main\n\nfunc total(xs []int) int {\n\tsum := 0\n\tfor _, x := range xs {\n\t\tsum += x\n\t}\n\treturn sum\n}\n\nfunc main() {}\n",
    )
    .expect("go");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "report ."])
        .current_dir(&dir)
        .output()
        .expect("run rheo");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains("bodies: 2 accepted, 1 operations"),
        "the Go sum loop was not an operation:\n{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_project_report_reads_go_bodies() {
    let dir = std::env::temp_dir().join(format!("rheo-go-census-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("go.mod"), "module fixture\n\ngo 1.22\n").expect("mod");
    std::fs::write(
        dir.join("main.go"),
        "package main\n\nfunc add(a int, b int) int { return a + b }\n\nfunc double(n int) int { return n * 2 }\n\nfunc main() {}\n",
    )
    .expect("go");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(["ask", "report ."])
        .current_dir(&dir)
        .output()
        .expect("run rheo");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains("bodies: 3 accepted"),
        "the report did not read the three Go bodies:\n{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
