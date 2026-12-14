//! `rheo optimize`: the first-class optimizer verb over the ask route.

use std::process::Command;

fn run(args: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("optimize")
        .args(args)
        .output()
        .expect("optimize");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr),
    )
}

#[test]
fn the_verb_names_its_surface() {
    let (code, text) = run(&["--help"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("project|dir|file|fn"), "{text}");
    assert!(text.contains("--write"), "{text}");
}

#[test]
fn a_missing_target_refuses_by_name() {
    let (code, text) = run(&["/nonexistent/optimize-probe"]);
    assert_eq!(code, Some(3), "{text}");
    assert!(text.contains("does not name a file or directory"), "{text}");
}
