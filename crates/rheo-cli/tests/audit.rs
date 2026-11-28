//! `rheo audit <file>`: the function inventory, with named verdicts.

use std::fs;
use std::process::Command;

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
    assert!(
        stdout.contains("2 functions, 1 explained, 1 refused"),
        "{stdout}"
    );
    assert!(stdout.contains("sumOf"), "{stdout}");
    assert!(stdout.contains("explained"), "{stdout}");
    assert!(stdout.contains("opaque"), "{stdout}");
    assert!(stdout.contains("refused:"), "{stdout}");
    let _ = fs::remove_dir_all(dir);
}
