//! Live rust-analyzer integration. Skips when the server is not installed.
//!
//! The test project lives under `tmpagent/` and is removed afterwards.

use plugin_lsp::{FUNCTION, Position, Session};
use std::path::PathBuf;
use std::process::Command;

fn rust_analyzer_available() -> bool {
    Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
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
    std::fs::write(
        root.join("src/main.rs"),
        "use livedemo::add;\n\nfn main() {\n    println!(\"{}\", add(2, 3));\n}\n",
    )
    .expect("main");
    root
}

#[test]
fn live_rust_analyzer_symbols_and_rename() {
    if !rust_analyzer_available() {
        eprintln!("skip: rust-analyzer not installed");
        return;
    }
    let root = project("rename").canonicalize().expect("canonical root");
    let lib = root.join("src/lib.rs");
    let mut session = Session::open(&root).expect("session");

    let symbols = session.document_symbols(&lib).expect("symbols");
    let names: Vec<&str> = symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    eprintln!(
        "symbols: {:?}",
        symbols
            .iter()
            .map(|symbol| (
                symbol.name.as_str(),
                symbol.kind,
                symbol.container.as_deref(),
                symbol.line
            ))
            .collect::<Vec<_>>()
    );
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
    eprintln!(
        "chosen {} kind={} at {}:{}",
        add.name, add.kind, add.line, add.character
    );
    let position = Position {
        line: add.line,
        character: add.character,
    };
    let edits = session.rename(&lib, position, "sum").expect("rename edits");
    eprintln!(
        "edits: {:?}",
        edits
            .iter()
            .map(|file| (file.path.display().to_string(), file.previews.clone()))
            .collect::<Vec<_>>()
    );
    assert!(edits.iter().any(|file| file.path == lib));
    session.shutdown();

    let step = plugin_lsp::EditStep {
        title: "rename add to sum".to_string(),
        files: edits,
        basis: None,
    };
    let applied = plugin_lsp::apply(&root, &step).expect("apply");
    eprintln!("applied {} edits", applied.edits);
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
