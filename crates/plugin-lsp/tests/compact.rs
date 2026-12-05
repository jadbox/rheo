use plugin_lsp::json::Value;
use plugin_lsp::{
    ImplDiffKind, ReachabilityStatus, compact_file, compact_workspace, compact_workspace_with,
};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn scratch_dir(name: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmpagent")
        .join(format!("compact-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("create scratch dir");
    root
}

struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn rust_analyzer_available() -> bool {
    Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn require_rust_analyzer() -> bool {
    if rust_analyzer_available() {
        return true;
    }
    if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
        panic!("RHEO_REQUIRE_INPUTS is set but rust-analyzer is not installed");
    }
    eprintln!("skip: rust-analyzer not installed");
    false
}

#[test]
fn a_budgeted_workspace_audit_falls_back_without_writing() {
    let root = scratch_dir("budget-fallback");
    let _cleanup = Cleanup(root.clone());

    write_file(
        &root.join("Cargo.toml"),
        "[package]\nname = \"scratch_budget\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    );
    let source = "pub fn active() -> i32 {\n    1\n}\n";
    write_file(&root.join("src/lib.rs"), source);
    // A build script that outlives the budget, so the timeout is deterministic.
    write_file(
        &root.join("build.rs"),
        "fn main() { std::thread::sleep(std::time::Duration::from_secs(3)); }\n",
    );

    let report = compact_workspace_with(&root, false, Some(Duration::from_millis(200)))
        .expect("the timeout is a note, not an error");
    let notes = report.notes.join("\n");
    assert!(notes.contains("phase=cargo-check"), "{notes}");
    assert!(notes.contains("elapsed="), "{notes}");
    assert!(report.dead_code.is_empty(), "{:?}", report.dead_code);
    assert!(
        report.total_functions >= 1,
        "the structural scan did not continue: {report:?}"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("src/lib.rs")).expect("source"),
        source,
        "a timeout wrote the source"
    );
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent");
    }
    std::fs::write(path, content).expect("write file");
}

#[test]
fn dead_code_and_unknown_pub_without_lsp() {
    let root = scratch_dir("dead-lints");
    let _cleanup = Cleanup(root.clone());

    write_file(
        &root.join("Cargo.toml"),
        "[package]\nname = \"scratch_dead\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    );
    write_file(
        &root.join("src/lib.rs"),
        r#"use std::collections::HashMap;

fn dead_helper() -> i32 {
    42
}

pub fn active(flag: bool) -> i32 {
    if flag {
        return 1;
        let _after = 2;
    }
    0
}
"#,
    );

    let report = compact_workspace(&root, false).expect("compact_workspace");
    assert!(!report.lsp_used);
    assert!(
        report.compile_errors.is_empty(),
        "{:?}",
        report.compile_errors
    );

    let codes: Vec<&str> = report.dead_code.iter().map(|d| d.code.as_str()).collect();
    assert!(
        codes.contains(&"unused_imports"),
        "missing unused_imports: {codes:?}"
    );
    assert!(codes.contains(&"dead_code"), "missing dead_code: {codes:?}");
    assert!(
        codes.contains(&"unreachable_code"),
        "missing unreachable_code: {codes:?}"
    );

    let unused_import = report
        .dead_code
        .iter()
        .find(|d| d.code == "unused_imports")
        .expect("unused_imports item");
    assert_eq!(unused_import.file, PathBuf::from("src/lib.rs"));
    assert_eq!(unused_import.line, 1);
    assert!(
        unused_import.fixes.iter().any(|f| f.machine_applicable),
        "expected machine-applicable fix for unused_imports: {:?}",
        unused_import.fixes
    );

    // Without LSP, `pub fn active` must be classified Unknown (never guessed).
    let active_pub = report
        .pub_reachability
        .iter()
        .find(|p| p.name == "active")
        .expect("pub active item");
    assert_eq!(active_pub.status, ReachabilityStatus::Unknown);

    // JSON and text projections must be valid and non-empty.
    let json_text = report.to_json();
    let parsed = Value::parse(&json_text).expect("valid json");
    assert_eq!(
        parsed.get("kind").and_then(Value::as_str),
        Some("code_compact")
    );
    let text = report.format_text();
    assert!(text.contains("Compiler-attested dead code:"));
    assert!(text.contains("src/lib.rs:1"));
}

#[test]
fn falsifier_live_cross_crate_pub_fn_is_reachable() {
    if !require_rust_analyzer() {
        return;
    }
    let root = scratch_dir("cross-crate");
    let _cleanup = Cleanup(root.clone());

    write_file(
        &root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"core_lib\", \"app_bin\"]\nresolver = \"2\"\n",
    );
    write_file(
        &root.join("core_lib/Cargo.toml"),
        "[package]\nname = \"core_lib\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    write_file(
        &root.join("core_lib/src/lib.rs"),
        r#"pub fn live_api(x: i32) -> i32 {
    x + 1
}

pub fn orphan_api(x: i32) -> i32 {
    x - 1
}
"#,
    );
    write_file(
        &root.join("app_bin/Cargo.toml"),
        "[package]\nname = \"app_bin\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\ncore_lib = { path = \"../core_lib\" }\n",
    );
    write_file(
        &root.join("app_bin/src/main.rs"),
        "fn main() {\n    println!(\"{}\", core_lib::live_api(41));\n}\n",
    );

    let report = compact_workspace(&root, true).expect("compact_workspace with lsp");
    assert!(
        report.lsp_used,
        "expected lsp_used=true: {:?}",
        report.notes
    );

    let live = report
        .pub_reachability
        .iter()
        .find(|p| p.name == "live_api")
        .expect("live_api in pub_reachability");
    assert_eq!(
        live.status,
        ReachabilityStatus::Reachable,
        "live cross-crate pub fn must be Reachable, got: {live:?}"
    );
    assert!(live.reference_count >= 1);

    let orphan = report
        .pub_reachability
        .iter()
        .find(|p| p.name == "orphan_api")
        .expect("orphan_api in pub_reachability");
    assert_eq!(
        orphan.status,
        ReachabilityStatus::Unreachable,
        "unused pub fn must be Unreachable, got: {orphan:?}"
    );
}

#[test]
fn falsifier_literals_only_trait_impl_refuses_parameterization_and_dispatch_detected() {
    let root = scratch_dir("shapes");
    let _cleanup = Cleanup(root.clone());

    let file = root.join("sample.rs");
    write_file(
        &file,
        r#"trait Plugin {
    fn name(&self) -> &'static str;
}
struct Alpha;
impl Plugin for Alpha {
    fn name(&self) -> &'static str { "alpha" }
}
struct Beta;
impl Plugin for Beta {
    fn name(&self) -> &'static str { "beta" }
}

trait Area {
    fn area(&self) -> i32;
}
struct SqA(i32);
impl Area for SqA {
    fn area(&self) -> i32 { self.0 * self.0 }
}
struct SqB(i32);
impl Area for SqB {
    fn area(&self) -> i32 { self.0 * self.0 }
}

fn dup_one(x: i32) -> i32 { x + 1 }
fn dup_two(y: i32) -> i32 { y + 2 }
fn unique_fn(z: i32) -> i32 { z * z + 10 }

fn dispatch(mode: u8, x: i32) -> i32 {
    if mode == 1 {
        let a = x + 1;
        return a;
    }
    if mode == 2 {
        println!("log");
    }
    x
}
"#,
    );

    let report = compact_file(&file).expect("compact_file");
    assert_eq!(report.mode, "file");

    let plugin_group = report
        .impl_groups
        .iter()
        .find(|g| g.trait_name == "Plugin")
        .expect("Plugin impl group");
    assert_eq!(plugin_group.diff_kind, ImplDiffKind::LiteralsOnly);
    assert!(
        !plugin_group.parameterization_allowed,
        "literals-only trait impl must refuse parameterization"
    );
    assert!(plugin_group.refusal_reason.is_some());

    let area_group = report
        .impl_groups
        .iter()
        .find(|g| g.trait_name == "Area")
        .expect("Area impl group");
    assert_eq!(area_group.diff_kind, ImplDiffKind::Identical);
    assert!(area_group.parameterization_allowed);

    assert!(
        !report.skeletons.is_empty(),
        "expected shared skeletons for dup_one/dup_two and impls"
    );
    assert!(
        report
            .residual_functions
            .iter()
            .any(|f| f.name == "unique_fn"),
        "expected unique_fn in residual: {:?}",
        report.residual_functions
    );

    let disp = report
        .dispatch_functions
        .iter()
        .find(|d| d.function == "dispatch")
        .expect("dispatch function detected");
    assert_eq!(disp.total_branches, 2);
    assert_eq!(disp.handler_shaped_branches, 1);
}
