//! `check` on a Python `while` loop: a conditional loop is a statement in the
//! shared grammar (`while c [ … ]`), not an unknown control shape.

use std::fs;
use std::process::Command;

#[test]
fn a_while_loop_is_read_and_re_emitted() {
    let dir = std::env::temp_dir().join(format!("rheo-py-while-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("sample.py"),
        "def collect(tokens):\n    out = []\n    while True:\n        token = next(tokens, None)\n        if token is None:\n            break\n        out.append(token)\n    return out\n\n\ndef drain(queue):\n    while queue:\n        queue.pop()\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("check {}", dir.display()))
        .output()
        .expect("run");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{text}");
    // Both loops round-trip: the `while True` + `break` form and a loop whose
    // body is one mutation (`while queue: queue.pop()`).
    assert!(text.contains("2 exact"), "{text}");
    assert!(
        !text.lines().any(|line| line.contains("refused:")),
        "{text}"
    );
    let _ = fs::remove_dir_all(&dir);
}
