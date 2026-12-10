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
