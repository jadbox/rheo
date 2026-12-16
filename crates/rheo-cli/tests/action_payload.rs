//! Literal named-file actions own their quoted payload: route scanners must not
//! turn code words into spec/build prompts or double a relative root.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn scratch(name: &str) -> PathBuf {
    let dir = workspace()
        .join("tmpagent")
        .join(format!("action-payload-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn run(cwd: &Path, root: &str, yes: bool, prompt: &str) -> Output {
    let mut command = Command::new(binary());
    command
        .current_dir(cwd)
        .args(["ask", "--root", root, "--json"]);
    if yes {
        command.arg("--yes");
    }
    command.arg(prompt).output().expect("rheo ask")
}

#[test]
fn relative_root_literal_file_action_previews_then_writes_exact_payload() {
    let dir = scratch("relative");
    let relative = dir
        .strip_prefix(workspace())
        .expect("under workspace")
        .to_string_lossy()
        .to_string();
    let body = "fn main() {\n    let text = \"match using update for cli\";\n    for x in 0..1 { println!(\"{x}\"); }\n    match x { _ => {} }\n}\n";
    let prompt = format!(
        "create a folder called src and create a file named src/main.rs with the text '{body}'"
    );
    let preview = run(&workspace(), &relative, false, &prompt);
    assert_eq!(preview.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&preview.stdout).contains("confirmation_required"),
        "{}",
        String::from_utf8_lossy(&preview.stdout)
    );
    assert!(!dir.join("src/main.rs").exists(), "preview wrote a file");

    let applied = run(&workspace(), &relative, true, &prompt);
    let stdout = String::from_utf8_lossy(&applied.stdout);
    let stderr = String::from_utf8_lossy(&applied.stderr);
    assert!(applied.status.success(), "{stdout}{stderr}");
    let written = fs::read_to_string(dir.join("src/main.rs")).expect("written source");
    assert_eq!(written, body);
    assert!(
        !dir.join(&relative).join("src/main.rs").exists(),
        "relative root was double-prefixed"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn write_file_alias_and_fresh_cwd_route_to_the_action_planner() {
    let base = scratch("fresh");
    let cwd = base.join("cwd");
    let root = base.join("target");
    fs::create_dir_all(&cwd).expect("cwd");
    fs::create_dir_all(&root).expect("root");
    let relative_root = "../target";
    let prompt = "write a file named note.txt with the text 'cli match using update for text'";
    let output = run(&cwd, relative_root, true, prompt);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    let written = fs::read_to_string(root.join("note.txt")).expect("written note");
    assert_eq!(written.trim_end(), "cli match using update for text");
    assert!(!cwd.join("note.txt").exists(), "wrote in the caller cwd");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn create_program_honors_root_when_cwd_is_a_crate() {
    let base = scratch("create-root");
    let relative = base
        .strip_prefix(workspace())
        .expect("under workspace")
        .join("generated")
        .to_string_lossy()
        .to_string();
    let output = run(
        &workspace(),
        &relative,
        true,
        "create a cli that counts non-empty lines",
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    assert!(base.join("generated/Cargo.toml").is_file(), "{stdout}");
    assert!(base.join("generated/src/main.rs").is_file(), "{stdout}");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn book_search_cli_is_not_a_spec_document_or_line_counter() {
    let base = scratch("cli-route");
    let relative = base
        .strip_prefix(workspace())
        .expect("under workspace")
        .to_string_lossy()
        .to_string();
    let output = run(
        &workspace(),
        &relative,
        false,
        "create a CLI that searches a file for a query",
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stdout.contains("no document named `a`"),
        "{stdout}{stderr}"
    );
    assert!(!stdout.contains("needs a predicate"), "{stdout}{stderr}");
    assert!(
        !stderr.contains("no document named `a`"),
        "{stdout}{stderr}"
    );
    assert!(!stderr.contains("needs a predicate"), "{stdout}{stderr}");
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn the_rheo_binary_runs_the_embedded_reader_cli() {
    let output = Command::new(binary())
        .env("RHEO_READER_MODE", "1")
        .arg("--help")
        .output()
        .expect("rheo reader mode");
    assert!(output.status.success(), "{output:?}");
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("rheo-read"), "{text}");
}
