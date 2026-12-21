//! Movement premise: form:game_loop -> parse:derived: line stream parse; mirror receipt: 69 omission(s), 1 revision trigger(s); graph 897026f39b2939de
#[test]
fn counts_the_sample() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_linecount"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"a\n\nb\n")
        .expect("write");
    let out = child.wait_with_output().expect("wait");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "2"
    );
}

#[test]
fn counts_a_file_argument() {
    use std::process::Command;
    let path = std::env::temp_dir().join(format!("rheo-linecount-{}.txt", std::process::id()));
    std::fs::write(&path, b"a\n\nb\n").expect("write");
    let out = Command::new(env!("CARGO_BIN_EXE_linecount"))
        .arg(&path)
        .output()
        .expect("run");
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "2"
    );
}
