//! Typed API resolution fixtures: project, dependency, standard library,
//! ambiguity, and unavailable LSP.

use plugin_lsp::resolve::{ApiNeed, ApiScope, resolve_api, resolve_best};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn rust_analyzer_available() -> bool {
    Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn live_enabled() -> bool {
    rust_analyzer_available()
}

fn scratch(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rheo-resolve-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("root");
    root
}

fn write_crate(root: &Path, name: &str, files: &[(&str, &str)]) {
    fs::write(
        root.join("Cargo.toml"),
        format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n"
        ),
    )
    .expect("manifest");
    for (path, text) in files {
        let target = root.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(target, text).expect("source");
    }
}

fn need(actions: &[&str], context: &[&str], output: Option<&str>) -> ApiNeed {
    ApiNeed {
        actions: actions.iter().map(|word| word.to_string()).collect(),
        context: context.iter().map(|word| word.to_string()).collect(),
        output_type: output.map(str::to_string),
        error_policy: output
            .filter(|output| output.contains("Result"))
            .map(|_| "result".to_string()),
        file: Some(PathBuf::from("src/lib.rs")),
    }
}

#[test]
fn resolves_a_project_utility_before_other_tiers() {
    if !live_enabled() {
        eprintln!("skip: rust-analyzer not installed");
        return;
    }
    let root = scratch("project");
    write_crate(
        &root,
        "resolve_project",
        &[
            (
                "src/util.rs",
                "/// Sum values.\npub fn values_sum(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n",
            ),
            (
                "src/lib.rs",
                "mod util;\n\npub fn total(values: &[i64]) -> i64 {\n    0\n}\n",
            ),
        ],
    );
    let found =
        resolve_best(&root, &need(&["sum"], &["values"], Some("i64"))).expect("project utility");
    assert_eq!(found.scope, ApiScope::Project, "{found:?}");
    assert_eq!(found.name, "values_sum", "{found:?}");
    assert_eq!(
        found.import_path.as_deref(),
        Some("crate::util::values_sum")
    );
    assert!(!found.import_edits.is_empty(), "{found:?}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn resolves_a_standard_library_api_through_completion() {
    if !live_enabled() {
        eprintln!("skip: rust-analyzer not installed");
        return;
    }
    let root = scratch("std");
    write_crate(
        &root,
        "resolve_std",
        &[(
            "src/lib.rs",
            "pub fn read_text(path: &str) -> Result<String, std::io::Error> {\n    Ok(String::new())\n}\n",
        )],
    );
    let found = resolve_best(
        &root,
        &need(
            &["reads"],
            &["file", "path", "string"],
            Some("Result<String, std::io::Error>"),
        ),
    )
    .expect("std api");
    assert_eq!(found.scope, ApiScope::Standard, "{found:?}");
    assert_eq!(
        found.import_path.as_deref(),
        Some("std::fs::read_to_string"),
        "{found:?}"
    );
    assert!(!found.import_edits.is_empty(), "{found:?}");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn resolves_an_installed_dependency_crate_only() {
    if !live_enabled() {
        eprintln!("skip: rust-analyzer not installed");
        return;
    }
    let scratch_root = scratch("dependency");
    let root = scratch_root.join("project");
    let helper = scratch_root.join("helper_api");
    fs::create_dir_all(root.join("src")).expect("root src");
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"resolve_dependency\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nhelper_api = { path = \"../helper_api\" }\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(
        root.join("src/lib.rs"),
        "pub fn total(values: &[i64]) -> i64 {\n    0\n}\n",
    )
    .expect("lib");
    fs::create_dir_all(helper.join("src")).expect("helper src");
    fs::write(
        helper.join("Cargo.toml"),
        "[package]\nname = \"helper_api\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("helper manifest");
    fs::write(
        helper.join("src/lib.rs"),
        "/// Sum values.\npub fn values_sum(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n",
    )
    .expect("helper lib");
    let found =
        resolve_best(&root, &need(&["sum"], &["values"], Some("i64"))).expect("dependency api");
    assert_eq!(found.scope, ApiScope::Dependency, "{found:?}");
    assert_eq!(found.name, "values_sum", "{found:?}");
    assert_eq!(found.import_path.as_deref(), Some("helper_api::values_sum"));
    let _ = fs::remove_dir_all(&scratch_root);
}

#[test]
fn ambiguous_project_utilities_return_unknown() {
    if !live_enabled() {
        eprintln!("skip: rust-analyzer not installed");
        return;
    }
    let root = scratch("ambiguous");
    write_crate(
        &root,
        "resolve_ambiguous",
        &[
            (
                "src/util.rs",
                "pub fn values_sum_one(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n\npub fn values_sum_two(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n",
            ),
            (
                "src/lib.rs",
                "mod util;\n\npub fn total(values: &[i64]) -> i64 {\n    0\n}\n",
            ),
        ],
    );
    let resolved = resolve_api(&root, &need(&["sum"], &["values"], Some("i64")));
    assert!(resolved.len() >= 2, "{resolved:?}");
    assert!(resolve_best(&root, &need(&["sum"], &["values"], Some("i64"))).is_none());
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn an_unavailable_lsp_is_unknown_not_a_guess() {
    let root = scratch("unavailable");
    write_crate(
        &root,
        "resolve_unavailable",
        &[(
            "src/lib.rs",
            "pub fn total(values: &[i64]) -> i64 {\n    0\n}\n",
        )],
    );
    let profile = plugin_lsp::LanguageProfile {
        name: "missing",
        server: "rheo-missing-lsp",
        server_args: &[],
        server_env: "RHEO_MISSING_LSP",
        language_id: "rust",
        extension: ".rs",
        index_label: "missing",
        symbol_prefix: "#",
        ready_token: None,
        probe_open: "fn probe() {",
        probe_indent: "    ",
        probe_close: "}",
    };
    let resolved = plugin_lsp::resolve_api_with_profile(
        &root,
        &need(&["sum"], &["values"], Some("i64")),
        profile,
        None,
    );
    assert!(resolved.is_empty(), "{resolved:?}");
    let _ = fs::remove_dir_all(&root);
}
