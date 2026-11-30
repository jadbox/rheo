use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn add_list_done_and_stdin() {
    let dir = std::env::temp_dir().join(format!("{binary}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("tasks.db");
    let bin = env!("CARGO_BIN_EXE_{binary}");

    let out = Command::new(bin)
        .args(["add", "write docs", "--file"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("added 1: write docs"));

    let mut child = Command::new(bin)
        .args(["add", "--file"])
        .arg(&file)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"from stdin\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("added 2: from stdin"));

    let out = Command::new(bin)
        .args(["done", "1", "--file"])
        .arg(&file)
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("completed 1"));

    let out = Command::new(bin)
        .args(["list", "--file"])
        .arg(&file)
        .output()
        .unwrap();
    let list = String::from_utf8_lossy(&out.stdout);
    assert!(list.contains("x 1 write docs"), "{list}");
    assert!(list.contains("  2 from stdin"), "{list}");

    let out = Command::new(bin)
        .args(["pending", "--file"])
        .arg(&file)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "1");
    let _ = std::fs::remove_dir_all(&dir);
}
