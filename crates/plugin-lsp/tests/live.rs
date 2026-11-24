//! Live rust-analyzer integration. Skips when the server is not installed.
//!
//! The test project lives under `tmpagent/` and is removed afterwards.

use plugin_lsp::{FUNCTION, Position, Session};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

fn rust_analyzer_available() -> bool {
    Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Live LSP tests spawn real servers (seconds each). They run only when asked
/// (`RHEO_LIVE_TESTS=1`) or under the strict gate (`RHEO_REQUIRE_INPUTS=1`),
/// so the default workspace test stays fast without losing coverage on demand.
fn live_tests_enabled() -> bool {
    std::env::var_os("RHEO_LIVE_TESTS").is_some()
        || std::env::var_os("RHEO_REQUIRE_INPUTS").is_some()
}

/// Skip when the server is absent; a strict gate (`RHEO_REQUIRE_INPUTS=1`)
/// turns that skip into a failure, matching the corpus tests.
fn require_rust_analyzer() -> bool {
    if !live_tests_enabled() {
        eprintln!("skip: live LSP test (set RHEO_LIVE_TESTS=1 to run)");
        return false;
    }
    if rust_analyzer_available() {
        return true;
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS is set but rust-analyzer is not installed");
    }
    eprintln!("skip: rust-analyzer not installed");
    false
}

fn project(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmpagent")
        .join(format!("lsp-live-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).expect("src");
    std::fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"livedemo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    std::fs::write(
        root.join("src/lib.rs"),
        "//! Demo.\n\n/// Add.\npub fn add(left: i32, right: i32) -> i32 {\n    left + right\n}\n\n/// Subtract.\npub fn subtract(left: i32, right: i32) -> i32 {\n    left - right\n}\n\npub struct Calculator {\n    pub total: i32,\n}\n\nimpl Calculator {\n    pub fn new() -> Self {\n        Self { total: 0 }\n    }\n\n    pub fn add(&mut self, value: i32) {\n        self.total = add(self.total, value);\n    }\n}\n",
    )
    .expect("lib");
    std::fs::OpenOptions::new()
        .append(true)
        .open(root.join("src/lib.rs"))
        .expect("open lib")
        .write_all(
            b"\n/// Say hello in a console.\npub fn greet() {\n    println!(\"hello world\");\n}\n\n/// Save the report.\npub fn save_report(report: &str) -> std::io::Result<()> {\n    Ok(())\n}\n",
        )
        .expect("greet");
    std::fs::write(
        root.join("src/main.rs"),
        "use livedemo::add;\n\nfn main() {\n    println!(\"{}\", add(2, 3));\n}\n",
    )
    .expect("main");
    root
}

#[test]
fn live_rust_analyzer_symbols_and_rename() {
    if !require_rust_analyzer() {
        return;
    }
    let root = project("rename").canonicalize().expect("canonical root");
    let lib = root.join("src/lib.rs");
    let mut session = Session::open(&root).expect("session");

    let symbols = session.document_symbols(&lib).expect("symbols");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert!(names.contains(&"add"), "{names:?}");
    assert!(names.contains(&"subtract"), "{names:?}");

    let add = symbols
        .iter()
        .find(|symbol| {
            symbol.name == "add" && symbol.kind == FUNCTION && symbol.container.is_none()
        })
        .expect("free add");
    assert!(
        add.detail.as_deref().unwrap_or("").contains("left: i32"),
        "{:?}",
        add.detail
    );
    let hover = session
        .hover(
            &lib,
            Position {
                line: add.line,
                character: add.character,
            },
        )
        .expect("hover")
        .expect("hover contents");
    assert!(
        hover
            .signature
            .as_deref()
            .unwrap_or("")
            .contains("pub fn add"),
        "{:?}",
        hover.signature
    );
    assert!(
        hover.docs.as_deref().unwrap_or("").contains("Add"),
        "{:?}",
        hover.docs
    );
    let position = Position {
        line: add.line,
        character: add.character,
    };
    let edits = session.rename(&lib, position, "sum").expect("rename edits");
    assert!(edits.iter().any(|file| file.path == lib));
    session.shutdown();

    let step = plugin_lsp::EditStep {
        title: "rename add to sum".to_string(),
        files: edits,
        basis: None,
    };
    let applied = plugin_lsp::apply(&root, &step).expect("apply");
    assert!(applied.edits >= 3, "{:?}", applied);
    assert!(applied.files.len() >= 2, "{:?}", applied);
    let text = std::fs::read_to_string(&lib).expect("lib");
    assert!(text.contains("pub fn sum("), "{text}");
    assert!(!text.contains("pub fn add(left"), "{text}");
    assert!(text.contains("pub fn add(&mut self"), "{text}");
    let main = std::fs::read_to_string(root.join("src/main.rs")).expect("main");
    assert!(main.contains("use livedemo::sum;"), "{main}");
    let status = Command::new("cargo")
        .args(["check", "--quiet"])
        .current_dir(&root)
        .status()
        .expect("cargo check");
    assert!(status.success());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn live_rust_analyzer_locates_function_by_literal() {
    if !require_rust_analyzer() {
        return;
    }
    let root = project("locate").canonicalize().expect("canonical root");
    let mut session = Session::open(&root).expect("session");
    let located =
        plugin_lsp::find_functions(&mut session, &root, "hello world", false).expect("locate");
    let upper = plugin_lsp::find_functions(&mut session, &root, "HELLO WORLD", true)
        .expect("locate ignoring case");
    session.shutdown();

    assert_eq!(located.functions.len(), 1, "{located:?}");
    let greet = &located.functions[0];
    assert_eq!(greet.file, PathBuf::from("src/lib.rs"));
    assert_eq!(greet.name, "greet");
    assert!(greet.start_line < greet.end_line, "{greet:?}");
    assert!(
        greet.body.contains("println!(\"hello world\")"),
        "{}",
        greet.body
    );
    assert!(
        greet.docs.as_deref().unwrap_or("").contains("Say hello"),
        "{:?}",
        greet.docs
    );
    assert!(
        located.lines().iter().any(|line| line.contains("greet")),
        "{:?}",
        located.lines()
    );
    assert_eq!(upper.functions.len(), 1, "{upper:?}");
    assert_eq!(upper.functions[0].name, "greet");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn live_rust_analyzer_format_applies() {
    if !require_rust_analyzer() {
        return;
    }
    let root = project("format").canonicalize().expect("canonical root");
    let lib = root.join("src/lib.rs");
    std::fs::write(&lib, "pub fn add(a:i32,b:i32)->i32{a+b}\n").expect("compact lib");
    let mut session = Session::open(&root).expect("session");
    let files = session.format(&lib).expect("format edits");
    session.shutdown();
    assert!(!files.is_empty(), "rustfmt returned no edits");
    let step = plugin_lsp::EditStep {
        title: "format".to_string(),
        files,
        basis: None,
    };
    plugin_lsp::apply(&root, &step).expect("apply format");
    let text = std::fs::read_to_string(&lib).expect("lib");
    assert!(
        text.contains("pub fn add(a: i32, b: i32) -> i32 {"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn live_rust_analyzer_mutates_functions() {
    if !require_rust_analyzer() {
        return;
    }
    let root = project("mutate").canonicalize().expect("canonical root");
    let plan = |clause: &str| -> Result<plugin_lsp::EditStep, String> {
        let mut session = Session::open(&root).expect("session");
        let plan = plugin_lsp::plan_clause(&mut session, clause, &root)
            .expect("recognized clause")
            .expect("plan");
        session.shutdown();
        plan.into_iter()
            .next()
            .and_then(|step| step.as_edit().cloned())
            .ok_or_else(|| "expected an edit step".to_string())
    };

    let create = plan("add a function square to src/lib.rs").expect("create");
    plugin_lsp::apply(&root, &create).expect("apply create");
    let replace = plan(
        "replace the function subtract in src/lib.rs with \"pub fn subtract(a: i32, b: i32) -> i32 { a - b }\"",
    )
    .expect("replace");
    plugin_lsp::apply(&root, &replace).expect("apply replace");
    let remove = plan("remove the method add from src/lib.rs").expect("remove");
    plugin_lsp::apply(&root, &remove).expect("apply remove");

    let mut session = Session::open(&root).expect("session");
    let refused =
        plugin_lsp::plan_clause(&mut session, "add a function square to src/lib.rs", &root)
            .expect("recognized clause")
            .expect_err("duplicate must refuse");
    session.shutdown();
    assert!(refused.contains("already exists"), "{refused}");

    let lib = std::fs::read_to_string(root.join("src/lib.rs")).expect("lib");
    assert!(lib.contains("fn square()"), "{lib}");
    assert!(lib.contains("pub fn subtract(a: i32"), "{lib}");
    assert!(!lib.contains("pub fn add(&mut self"), "{lib}");
    let status = Command::new("cargo")
        .args(["check", "--quiet"])
        .current_dir(&root)
        .status()
        .expect("cargo check");
    assert!(status.success());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn live_rust_analyzer_moves_a_function() {
    if !require_rust_analyzer() {
        return;
    }
    let root = project("move").canonicalize().expect("canonical root");
    let math = root.join("src/math.rs");
    std::fs::write(
        &math,
        "pub fn multiply(left: i32, right: i32) -> i32 {\n    left * right\n}\n",
    )
    .expect("math");
    let lib = root.join("src/lib.rs");
    let text = std::fs::read_to_string(&lib).expect("lib");
    let text = text.replace("//! Demo.\n", "//! Demo.\n\npub mod math;\n");
    std::fs::write(&lib, text).expect("mod math");

    let mut session = Session::open(&root).expect("session");
    let plan = plugin_lsp::plan_clause(
        &mut session,
        "move the function subtract from src/lib.rs to src/math.rs",
        &root,
    )
    .expect("recognized clause")
    .expect("plan");
    session.shutdown();
    let edits: Vec<plugin_lsp::EditStep> = plan
        .into_iter()
        .filter_map(|step| step.as_edit().cloned())
        .collect();
    assert_eq!(edits.len(), 2, "remove and create");
    plugin_lsp::apply_many(&root, &[&edits[0], &edits[1]]).expect("apply move");

    let lib = std::fs::read_to_string(&lib).expect("lib");
    let math = std::fs::read_to_string(&math).expect("math");
    assert!(!lib.contains("pub fn subtract"), "{lib}");
    assert!(math.contains("pub fn subtract"), "{math}");
    assert!(math.contains("pub fn multiply"), "{math}");
    let status = Command::new("cargo")
        .args(["check", "--quiet"])
        .current_dir(&root)
        .status()
        .expect("cargo check");
    assert!(status.success());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn live_rust_analyzer_discovers_and_uses_a_write_api() {
    if !require_rust_analyzer() {
        return;
    }
    let root = project("api").canonicalize().expect("canonical root");
    let candidates =
        plugin_lsp::discover_api(&root, "write", &["file".to_string()], None).expect("discover");
    let fs_write = candidates
        .iter()
        .find(|candidate| candidate.import_path.as_deref() == Some("std::fs::write"))
        .expect("std::fs::write candidate");
    assert!(
        fs_write.docs.as_deref().unwrap_or("").contains("file"),
        "{:?}",
        fs_write.docs
    );

    let mut session = Session::open(&root).expect("session");
    let step = plugin_lsp::plan_clause(
        &mut session,
        "make save_report write the report to \"report.txt\" in src/lib.rs",
        &root,
    )
    .expect("recognized clause")
    .expect("plan");
    session.shutdown();
    let edit = step
        .into_iter()
        .next()
        .and_then(|step| step.as_edit().cloned())
        .expect("expected an edit step");
    plugin_lsp::apply(&root, &edit).expect("apply");
    let lib = std::fs::read_to_string(root.join("src/lib.rs")).expect("lib");
    assert!(lib.contains("use std::fs::write;"), "{lib}");
    assert!(lib.contains("write(\"report.txt\", report)?;"), "{lib}");
    let status = Command::new("cargo")
        .args(["check", "--quiet"])
        .current_dir(&root)
        .status()
        .expect("cargo check");
    assert!(status.success());
    let _ = std::fs::remove_dir_all(&root);
}

fn gopls_available() -> bool {
    Command::new("gopls")
        .arg("version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn require_gopls() -> bool {
    if !live_tests_enabled() {
        eprintln!("skip: live LSP test (set RHEO_LIVE_TESTS=1 to run)");
        return false;
    }
    if gopls_available() {
        return true;
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS is set but gopls is not installed");
    }
    eprintln!("skip: gopls not installed");
    false
}

fn typescript_server_available() -> bool {
    Command::new("typescript-language-server")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn require_typescript_server() -> bool {
    if !live_tests_enabled() {
        eprintln!("skip: live LSP test (set RHEO_LIVE_TESTS=1 to run)");
        return false;
    }
    if typescript_server_available() {
        return true;
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS is set but typescript-language-server is not installed");
    }
    eprintln!("skip: typescript-language-server not installed");
    false
}

fn go_project(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmpagent")
        .join(format!("lsp-live-go-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("go root");
    std::fs::write(root.join("go.mod"), "module livedemo\n\ngo 1.21\n").expect("go.mod");
    std::fs::write(
        root.join("main.go"),
        "package main\n\nfunc add(a, b int) int { return a + b }\n\nfunc main() { _ = add(1, 2) }\n",
    )
    .expect("main.go");
    root
}

fn ts_project(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmpagent")
        .join(format!("lsp-live-ts-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("ts root");
    std::fs::write(
        root.join("package.json"),
        "{\"name\":\"livedemo\",\"version\":\"1.0.0\"}\n",
    )
    .expect("package.json");
    std::fs::write(
        root.join("tsconfig.json"),
        "{\"compilerOptions\":{\"strict\":true}}\n",
    )
    .expect("tsconfig.json");
    std::fs::write(
        root.join("lib.ts"),
        "export function greet(name: string): string {\n  return `Hello, ${name}`;\n}\n\nfunction helper(): number { return 42 }\n",
    )
    .expect("lib.ts");
    root
}

#[test]
fn live_gopls_symbols_and_rename() {
    if !require_gopls() {
        return;
    }
    let root = go_project("rename").canonicalize().expect("root");
    assert_eq!(plugin_lsp::detect(&root).name, "go");
    let lib = root.join("main.go");
    let mut session = Session::open_with(&root, plugin_lsp::GO).expect("session");
    let symbols = session.document_symbols(&lib).expect("symbols");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert!(names.contains(&"add"), "{names:?}");
    let add = symbols
        .iter()
        .find(|symbol| symbol.name == "add" && symbol.kind == FUNCTION)
        .expect("add");
    let edits = session
        .rename(
            &lib,
            Position {
                line: add.line,
                character: add.character,
            },
            "sum",
        )
        .expect("rename");
    assert!(edits.iter().any(|file| file.path == lib));
    session.shutdown();

    let step = plugin_lsp::EditStep {
        title: "rename add to sum".to_string(),
        files: edits,
        basis: None,
    };
    let applied = plugin_lsp::apply(&root, &step).expect("apply");
    assert!(applied.edits >= 2, "{applied:?}");
    let text = std::fs::read_to_string(&lib).expect("main.go");
    assert!(text.contains("func sum("), "{text}");
    assert!(!text.contains("func add("), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn live_typescript_symbols_and_rename() {
    if !require_typescript_server() {
        return;
    }
    let root = ts_project("rename").canonicalize().expect("root");
    assert_eq!(plugin_lsp::detect(&root).name, "typescript");
    let lib = root.join("lib.ts");
    let mut session = Session::open_with(&root, plugin_lsp::TYPESCRIPT).expect("session");
    plugin_lsp::warm_up(&mut session, &root);
    let symbols = session.document_symbols(&lib).expect("symbols");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    assert!(names.contains(&"greet"), "{names:?}");
    let greet = symbols
        .iter()
        .find(|symbol| symbol.name == "greet" && symbol.kind == FUNCTION)
        .expect("greet");
    let edits = session
        .rename(
            &lib,
            Position {
                line: greet.line,
                character: greet.character,
            },
            "hello",
        )
        .expect("rename");
    assert!(edits.iter().any(|file| file.path == lib));
    session.shutdown();

    let step = plugin_lsp::EditStep {
        title: "rename greet to hello".to_string(),
        files: edits,
        basis: None,
    };
    let applied = plugin_lsp::apply(&root, &step).expect("apply");
    assert!(applied.edits >= 1, "{applied:?}");
    let text = std::fs::read_to_string(&lib).expect("lib.ts");
    assert!(text.contains("function hello("), "{text}");
    assert!(!text.contains("function greet("), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn merge_patch_reconstructs_a_complete_program() {
    if !require_rust_analyzer() {
        return;
    }
    let root = project("merge").canonicalize().expect("canonical root");
    // The Rust book builds one server across listings: 20-2 is the complete
    // base (main calls handle_connection), 20-5 is the patch (elided main,
    // handle_connection now serves hello.html).
    let base = "use std::{\nio::{prelude::*, BufReader},\nnet::{TcpListener, TcpStream},\n};\nfn main() {\nlet listener = TcpListener::bind(\"127.0.0.1:7878\").unwrap();\nfor stream in listener.incoming() {\nlet stream = stream.unwrap();\nhandle_connection(stream);\n}\n}\nfn handle_connection(mut stream: TcpStream) {\nlet buf_reader = BufReader::new(&mut stream);\nprintln!(\"echo\");\n}\n";
    let patch = "use std::{\nfs,\nio::{prelude::*, BufReader},\nnet::{TcpListener, TcpStream},\n};\n// --snip-fn handle_connection(mut stream: TcpStream) {\nlet buf_reader = BufReader::new(&mut stream);\nlet contents = fs::read_to_string(\"hello.html\").unwrap();\nstream.write_all(contents.as_bytes()).unwrap();\n}\n";

    let merged = plugin_lsp::merge_patch(&root, "src/main.rs", base, patch).expect("merge");

    // The entry point is restored; the patched handler wins; the old body is gone.
    assert!(merged.contains("fn main()"), "{merged}");
    assert!(
        merged.contains("fs::read_to_string(\"hello.html\")"),
        "{merged}"
    );
    assert!(!merged.contains("println!(\"echo\")"), "{merged}");
    assert!(merged.contains("fs,\n"), "{merged}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn bind_symbol_renames_a_named_struct() {
    if !require_rust_analyzer() {
        return;
    }
    let root = project("bind-struct")
        .canonicalize()
        .expect("canonical root");
    let source = "struct User {\n    name: String,\n}\n";
    let block = plugin_lsp::bind_symbol(
        &root,
        "src/main.rs",
        source,
        &["struct".to_string(), "point".to_string()],
        "Point",
    )
    .expect("bind struct");
    assert!(block.contains("struct Point"), "{block}");
    assert!(!block.contains("struct User"), "{block}");
    let _ = std::fs::remove_dir_all(&root);
}
