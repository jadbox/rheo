//! Dogfood: create a real Rust CLI only through Rheo's preview/write route and
//! verify the corpus-learned program shapes/domain laws that support it.

use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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

fn scratch() -> PathBuf {
    let dir = workspace()
        .join("tmpagent")
        .join(format!("rust-cli-dogfood-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn rheo(root: &Path, yes: bool, prompt: &str) -> std::process::Output {
    let mut command = Command::new(binary());
    command.args(["ask", "--root"]).arg(root).arg("--json");
    if yes {
        command.arg("--yes");
    }
    command.arg(prompt).output().expect("rheo ask")
}

fn write_via_rheo(root: &Path, relative: &str, content: &str) {
    let prompt = format!("create a file named {relative} with the text '{content}'");
    let target = root.join(relative);
    let preview = rheo(root, false, &prompt);
    let preview_out = String::from_utf8_lossy(&preview.stdout);
    assert_eq!(preview.status.code(), Some(1), "{preview_out}");
    assert!(
        preview_out.contains("confirmation_required"),
        "{preview_out}"
    );
    assert!(!target.exists(), "preview wrote {relative}");
    let applied = rheo(root, true, &prompt);
    let stdout = String::from_utf8_lossy(&applied.stdout);
    let stderr = String::from_utf8_lossy(&applied.stderr);
    assert!(applied.status.success(), "{stdout}{stderr}");
    assert_eq!(fs::read_to_string(&target).expect("written file"), content);
}

const MANIFEST: &str = "[package]
name = \"hello_world\"
version = \"0.1.0\"
edition = \"2021\"

[[bin]]
name = \"hello_world\"
path = \"src/main.rs\"

[workspace]
";

const MAIN: &str = "use std::env;
use std::fs;
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_FILE: &str = \"Cargo.toml\";
const USAGE: &str = \"hello_world - print hello world and show file metadata\\n\\nUsage:\\n  hello_world\\n  hello_world metadata [FILE]\\n  hello_world --help\\n\\nCommands:\\n  metadata [FILE]  Print path, size in bytes, and last-modified time. Default: Cargo.toml\\n\\nOptions:\\n  -h, --help       Show this help\\n\";

fn format_timestamp(time: SystemTime) -> String {
    if let Ok(duration) = time.duration_since(UNIX_EPOCH) {
        format!(\"{}.{:09} seconds since Unix epoch\", duration.as_secs(), duration.subsec_nanos())
    } else {
        let behind = time.duration_since(UNIX_EPOCH).unwrap_err();
        format!(\"{} seconds before Unix epoch\", behind.duration().as_secs())
    }
}

fn show_metadata(path: &str) -> Result<(), String> {
    let metadata = fs::metadata(path).map_err(|error| format!(\"metadata: {path}: {error}\"))?;
    let modified = metadata.modified().map_err(|error| format!(\"metadata: {path}: {error}\"))?;
    println!(\"path: {path}\");
    println!(\"size: {} bytes\", metadata.len());
    println!(\"modified: {}\", format_timestamp(modified));
    Ok(())
}

fn main() {
    let mut args = env::args().skip(1);
    let Some(command) = args.next() else {
        println!(\"hello world\");
        return;
    };
    if command == \"metadata\" {
        let path = args.next().unwrap_or_else(|| DEFAULT_FILE.to_string());
        if let Some(extra) = args.next() {
            eprintln!(\"metadata: unexpected argument `{extra}`\");
            process::exit(1);
        }
        if let Err(error) = show_metadata(&path) {
            eprintln!(\"{error}\");
            process::exit(1);
        }
    } else if command == \"help\" || command == \"-h\" || command == \"--help\" {
        print!(\"{USAGE}\");
    } else {
        eprintln!(\"unknown command: {command}\");
        eprintln!(\"Try --help.\");
        process::exit(1);
    }
}
";

const BOOK: &str = "Rust
=== page 1 ===
Overview
Rust is a systems programming language with functions and types.

=== page 2 ===
Arguments
The program reads command line arguments and prints to standard output.
Filename: src/main.rs
use std::env;
fn main() {
let args: Vec<String> = env::args().collect();
println!(\"{:?}\", args);
}
Listing 2-1: Collecting command line arguments.

=== page 3 ===
Files
Read the file contents and write errors to standard error.
Filename: src/main.rs
use std::fs;
fn load(path: &str) -> String {
let text = fs::read_to_string(path).unwrap();
eprintln!(\"{text}\");
text
}
Listing 2-2: Reading a file.

=== page 4 ===
Concurrency
Listen for TCP connections with a thread pool.
Filename: src/main.rs
use std::net::TcpListener;
fn serve() {
let listener = TcpListener::bind(\"127.0.0.1:7878\").unwrap();
thread::spawn(|| {});
}
Listing 2-3: Listening for TCP connections.

=== page 5 ===
Types
Type layout describes the memory shape of values.
struct Widget

=== page 6 ===
Functions
Functions declare inputs and outputs in this reference.
fn alpha(x: i32) -> i32
fn beta(x: i32) -> i32

=== page 7 ===
Modules
Modules group declarations into packages for reuse.
fn gamma() -> i32
fn delta() -> i32
";

#[test]
fn rust_cli_is_written_and_verified_through_rheo_while_forms_are_learned() {
    let base = scratch();
    let corpus = base.join("corpus");
    let app = base.join("app");
    let models = base.join("models");
    fs::create_dir_all(&corpus).expect("corpus");
    fs::create_dir_all(app.join("src")).expect("app");

    // The fixture is written through the same literal-file route as the app.
    let relative_corpus = corpus
        .strip_prefix(workspace())
        .expect("under workspace")
        .to_string_lossy()
        .to_string();
    let relative_doc = format!("{relative_corpus}/book.md");
    let prompt = format!("create a file named {relative_doc} with the text '{BOOK}'");
    let output = rheo(&workspace(), true, &prompt);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );

    // Learn both models from the book's code listings plus prose spans.
    let shape_train = Command::new(binary())
        .args(["train", &relative_corpus, "--model-dir"])
        .arg(&models)
        .arg("--json")
        .current_dir(workspace())
        .output()
        .expect("train shape");
    assert!(
        shape_train.status.success(),
        "{}",
        String::from_utf8_lossy(&shape_train.stderr)
    );
    let domain_train = Command::new(binary())
        .args(["train", "domains", &relative_corpus, "--model-dir"])
        .arg(&models)
        .arg("--json")
        .current_dir(workspace())
        .output()
        .expect("train domains");
    assert!(
        domain_train.status.success(),
        "{}",
        String::from_utf8_lossy(&domain_train.stderr)
    );
    let verify = Command::new(binary())
        .args(["model", "verify", "--model-dir"])
        .arg(&models)
        .arg("--json")
        .output()
        .expect("verify models");
    assert!(
        verify.status.success(),
        "{}",
        String::from_utf8_lossy(&verify.stdout)
    );
    let shape_model: Value = serde_json::from_str(
        &fs::read_to_string(models.join("shape-model.rheom")).expect("shape model"),
    )
    .expect("shape json");
    assert!(
        shape_model["shapes"]
            .as_array()
            .expect("shapes")
            .iter()
            .any(|shape| shape["scheme"] == "construction"),
        "no learned construction shape"
    );
    assert!(
        shape_model["shapes"]
            .as_array()
            .expect("shapes")
            .iter()
            .any(|shape| shape["scheme"] == "operation"),
        "no learned operation shape"
    );
    assert!(
        shape_model["surface_bindings"]
            .as_array()
            .expect("bindings")
            .iter()
            .any(|binding| binding["surface"] == "env::args"),
        "no attested env::args surface"
    );
    let domain_model: Value = serde_json::from_str(
        &fs::read_to_string(models.join("domain-model.rheom")).expect("domain model"),
    )
    .expect("domain json");
    let rust = domain_model["domains"]
        .as_array()
        .expect("domains")
        .iter()
        .find(|domain| domain["name"] == "rust")
        .expect("rust domain");
    assert!(
        rust["laws"]
            .as_array()
            .expect("laws")
            .iter()
            .any(|law| law["name"] == "provides_role")
    );
    assert!(
        rust["relations"]
            .as_array()
            .expect("relations")
            .iter()
            .any(|relation| {
                relation["kind"] == "has_effect"
                    && relation["from"] == "env_args"
                    && relation["to"] == "command_line_arguments"
            })
    );

    // Write and verify the app only through Rheo's preview/write action gate.
    write_via_rheo(&app, "Cargo.toml", MANIFEST);
    write_via_rheo(&app, "src/main.rs", MAIN);
    let run = |args: &[&str]| {
        Command::new("cargo")
            .current_dir(&app)
            .arg("run")
            .arg("--quiet")
            .arg("--manifest-path")
            .arg(app.join("Cargo.toml"))
            .arg("--")
            .args(args)
            .output()
            .expect("cargo run")
    };
    let hello = run(&[]);
    assert_eq!(hello.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&hello.stdout).trim(), "hello world");
    let help = run(&["--help"]);
    let help_out = String::from_utf8_lossy(&help.stdout);
    assert_eq!(help.status.code(), Some(0));
    assert!(
        help_out.contains("hello_world metadata [FILE]"),
        "{help_out}"
    );
    let meta = run(&["metadata", "Cargo.toml"]);
    let meta_out = String::from_utf8_lossy(&meta.stdout);
    assert_eq!(meta.status.code(), Some(0), "{meta_out}");
    let size = fs::metadata(app.join("Cargo.toml")).expect("stat").len();
    assert!(
        meta_out.contains(&format!("size: {size} bytes")),
        "{meta_out}"
    );
    assert!(meta_out.contains("modified:"), "{meta_out}");
    let missing = run(&["metadata", "missing-file.txt"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("missing-file.txt"));
    let tests = Command::new("cargo")
        .current_dir(&app)
        .arg("test")
        .arg("--quiet")
        .arg("--manifest-path")
        .arg(app.join("Cargo.toml"))
        .output()
        .expect("cargo test");
    assert!(tests.status.success());
    let audit = Command::new(binary())
        .args(["ask", "--root"])
        .arg(&app)
        .arg(format!("audit {}", app.display()))
        .output()
        .expect("audit");
    let audit_out = String::from_utf8_lossy(&audit.stdout);
    let audit_err = String::from_utf8_lossy(&audit.stderr);
    assert!(audit.status.success(), "{audit_out}{audit_err}");
    assert!(
        audit_out.contains("3 functions, 3 explained, 0 refused"),
        "{audit_out}{audit_err}"
    );
    let _ = fs::remove_dir_all(&base);
}
