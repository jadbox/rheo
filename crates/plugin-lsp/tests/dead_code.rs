//! One dead-code ledger fixture: only guarded private free functions and
//! private whole files become removable.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn rust_analyzer_available() -> bool {
    Command::new("rust-analyzer")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn scratch(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("rheo-ledger-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src")).expect("src");
    root
}

#[test]
fn guarded_items_and_whole_files_are_refused() {
    if !rust_analyzer_available() {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!("RHEO_REQUIRE_INPUTS is set but rust-analyzer is not installed");
        }
        eprintln!("skip: rust-analyzer not installed");
        return;
    }
    let root = scratch("guards");
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"ledger_guards\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    fs::write(
        root.join("src/lib.rs"),
        r#"mod dead_file;
use std::fmt::Display;

fn dead_free() -> i32 {
    1
}

pub fn pub_api() -> i32 {
    2
}

#[no_mangle]
pub extern "C" fn ffi_kept() -> i32 {
    3
}

#[cfg(target_os = "macos")]
fn mac_only() -> i32 {
    4
}

struct Thing;
impl Thing {
    fn dead_method(&self) -> i32 {
        5
    }
}
impl Display for Thing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "x")
    }
}

macro_rules! call_target {
    () => {
        macro_target()
    };
}
fn macro_target() -> i32 {
    6
}
pub fn live() -> i32 {
    call_target!();
    7
}

#[cfg(test)]
mod tests {
    fn test_helper() -> i32 {
        8
    }
    #[test]
    fn runs() {
        assert_eq!(test_helper(), 8);
    }
}
"#,
    )
    .expect("lib");
    fs::write(
        root.join("src/dead_file.rs"),
        "fn dead_file_fn() -> i32 {\n    9\n}\n",
    )
    .expect("dead file");
    let ledger = plugin_lsp::analyze_dead_code(&root, true, None);
    let removable: Vec<&str> = ledger
        .removable_functions()
        .map(|item| item.name.as_str())
        .collect();
    assert!(removable.contains(&"dead_free"), "{ledger:?}");
    assert!(removable.contains(&"dead_file_fn"), "{ledger:?}");
    assert_eq!(removable.len(), 2, "{ledger:?}");
    for refused in [
        "pub_api",
        "ffi_kept",
        "mac_only",
        "dead_method",
        "fmt",
        "macro_target",
        "test_helper",
    ] {
        assert!(
            !removable.contains(&refused),
            "{refused} was removable: {ledger:?}"
        );
    }
    let removable_files: Vec<&str> = ledger
        .removable_files()
        .map(|item| item.module_name.as_str())
        .collect();
    assert_eq!(removable_files, vec!["dead_file"], "{ledger:?}");
    let _ = fs::remove_dir_all(&root);
}
