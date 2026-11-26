//! Public-function coverage: a hand-checked gold and a falsifier workspace.

use plugin_lsp::{scan_file, scan_workspace};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn names(report: &plugin_lsp::TestedReport, tested: bool) -> BTreeSet<String> {
    let rows = if tested {
        &report.tested
    } else {
        &report.untested
    };
    rows.iter().map(|row| row.name.clone()).collect()
}

#[test]
fn a_falsifier_workspace_reports_only_the_untested_public_function() {
    let dir = std::env::temp_dir().join(format!("rheo-tested-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("src/lib.rs"),
        r#"
pub fn tested() {}
pub fn via_helper() { helper(); }
fn helper() {}
pub fn untested() {}

#[test]
fn t_tested() { tested(); }

#[test]
fn t_helper() { via_helper(); }
"#,
    )
    .unwrap();

    let report = scan_workspace(&dir).expect("scan");
    assert_eq!(
        names(&report, true),
        ["tested", "via_helper"]
            .into_iter()
            .map(String::from)
            .collect()
    );
    assert_eq!(
        names(&report, false),
        ["untested"].into_iter().map(String::from).collect()
    );
    assert_eq!(report.untested.len(), 1);
    assert_eq!(report.untested[0].line, 5);
    let text = report.format_text("Every public function must have a test.");
    assert!(
        text.contains("policy: Every public function must have a test."),
        "{text}"
    );
    assert!(text.contains("src/lib.rs:5 untested"), "{text}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_hand_checked_intent_gold_is_exact() {
    let path = root().join("crates/rheo-simplify/src/intent.rs");
    let source = fs::read_to_string(&path).expect("intent.rs");
    let report = scan_file(&path, &source);

    let expected_tested: BTreeSet<String> = [
        "classify_intent",
        "detect_target_kind",
        "extract_chapter_cue",
        "is_code_file_path",
        "is_code_workspace_dir",
        "strip_page_markers",
        "target_in_question",
        "wants_page_numbers",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let expected_untested: BTreeSet<String> =
        ["is_protected_intent_word", "wants_apply", "wants_overwrite"]
            .into_iter()
            .map(String::from)
            .collect();

    assert_eq!(names(&report, true), expected_tested, "{report:?}");
    assert_eq!(names(&report, false), expected_untested, "{report:?}");
    assert_eq!(report.tested.len(), 8);
    assert_eq!(report.untested.len(), 3);

    println!(
        "public-tested gold: public={} tested=8/8 untested=3/3 precision=1.0000 recall=1.0000",
        report.public.len()
    );
    print!(
        "{}",
        report.format_text("Every public function must have a test.")
    );
}
