//! Entry-point routing: the same prompt shape reaches the same family through
//! `-p` and `ask`, and an unsupported code request refuses instead of becoming
//! a document question.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-route-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("route root");
    dir
}

fn run(args: &[&str]) -> Output {
    Command::new(binary())
        .args(args)
        .env(
            "RHEO_LIBRARY_DIR",
            root().join("tmpagent/empty-route-library"),
        )
        .output()
        .expect("route command")
}

#[test]
fn a_build_request_the_grammar_does_not_know_refuses_in_one_envelope() {
    let json = run(&["ask", "--json", "build a react login form"]);
    let stdout = String::from_utf8_lossy(&json.stdout);
    let stderr = String::from_utf8_lossy(&json.stderr);
    assert_eq!(json.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
    assert!(stdout.contains("\"status\":\"refused\""), "{stdout}");
    assert!(
        stdout.contains("\"reason_code\":\"unsupported_request\""),
        "{stdout}"
    );
    // Decision 0179: a refusal's body is empty; the text is the reason.
    assert!(stdout.contains("\"rows\":[]"), "{stdout}");
    assert!(stdout.contains("names no constructible goal"), "{stdout}");

    // Text mode keeps the same sentence and writes nothing to stderr.
    let text = run(&["ask", "build a react login form"]);
    let stdout = String::from_utf8_lossy(&text.stdout);
    let stderr = String::from_utf8_lossy(&text.stderr);
    assert_eq!(text.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stderr.is_empty(), "{stderr}");
    assert!(stdout.contains("names no constructible goal"), "{stdout}");
}

#[test]
fn golden_entry_point_routes() {
    let dir = temp("entry");
    let root_arg = dir.to_str().expect("path");

    // Unsupported code: a refusal about the code plan, not `missing input`.
    let unsupported = run(&[
        "-p",
        "Import Bevy crate in a new rust project that creates a window",
        "--root",
        root_arg,
    ]);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&unsupported.stdout),
        String::from_utf8_lossy(&unsupported.stderr)
    );
    assert!(text.contains("no attested code plan"), "{text}");
    assert!(!text.contains("missing input file"), "{text}");

    // Action: a shell plan, executed with explicit approval.
    let action = run(&[
        "-p",
        "create a folder called test",
        "--root",
        root_arg,
        "--yes",
        "--allow-unsandboxed",
    ]);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&action.stdout),
        String::from_utf8_lossy(&action.stderr)
    );
    assert_eq!(action.status.code(), Some(0), "{text}");
    assert!(dir.join("test").is_dir(), "{text}");

    // Construct: an attested HTML-to-Rust artifact.
    let construct = run(&[
        "-p",
        "make a rust function named list_html that returns a string that contains an html list with items cat, dog in src/lib.rs",
        "--root",
        root_arg,
        "--yes",
        "--allow-unsandboxed",
    ]);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&construct.stdout),
        String::from_utf8_lossy(&construct.stderr)
    );
    assert_eq!(construct.status.code(), Some(0), "{text}");
    let source = fs::read_to_string(dir.join("src/lib.rs")).expect("constructed source");
    assert!(source.contains("fn list_html"), "{source}");

    // Repair: `ask` owns the repair route and refuses without a root.
    let repair = run(&["ask", "Fix the failing request"]);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&repair.stdout),
        String::from_utf8_lossy(&repair.stderr)
    );
    assert_ne!(repair.status.code(), Some(0), "{text}");
    assert!(text.contains("repair request needs"), "{text}");

    let _ = fs::remove_dir_all(&dir);
}
