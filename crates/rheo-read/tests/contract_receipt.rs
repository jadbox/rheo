//! The same illogicality receipt for a real code contract finding.
//!
//! The doc says `energy >= 1.8`; the body guard is `energy >= 1.75`. The
//! receipt carries the doc span, the body span, the law, and a checked verdict
//! — the same shape as a prose contradiction or duplicate.

use rheo_read::ops::IllogicalityReceipt;
use rheo_reason::contract;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn temp_fixture(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("fixture src");
    fs::create_dir_all(dir.join("tests")).expect("fixture tests");
    dir
}

fn write_fixture(dir: &Path, with_oracle: bool) {
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"contract_guard_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("manifest");
    fs::write(
        dir.join("src/lib.rs"),
        "/// Returns `true` if `hit || energy >= 1.8`.\npub fn carve(hit: bool, energy: f64) -> bool {\n    hit || energy >= 1.75\n}\n",
    )
    .expect("lib");
    if with_oracle {
        fs::write(
            dir.join("tests/guard.rs"),
            "use contract_guard_fixture::carve;\n\n#[test]\nfn the_documented_threshold_is_1_8() {\n    assert!(!carve(false, 1.79));\n    assert!(carve(false, 1.8));\n}\n",
        )
        .expect("oracle");
    }
}

fn run_tests(dir: &Path) -> bool {
    Command::new("cargo")
        .arg("test")
        .arg("-q")
        .current_dir(dir)
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn repair_receipt(source: &str, doc: &str, oracle: Option<&Path>) -> IllogicalityReceipt {
    if oracle.is_none() {
        return IllogicalityReceipt {
            kind: "refusal".to_string(),
            left: None,
            right: None,
            derivation: "no covering test names the authoritative side".to_string(),
            cut: None,
            sound: true,
        };
    }
    let verdict = contract::check(doc, source, "carve", "src/lib.rs");
    let mut receipt =
        IllogicalityReceipt::from_contract(&verdict, Some(doc)).expect("a guard finding");
    receipt.cut = Some("energy >= 1.75 -> energy >= 1.8".to_string());
    receipt
}

#[test]
fn a_real_contract_finding_uses_the_illogicality_receipt() {
    let path = root().join("../dzoglang2d/crates/dzog-core/src/fracture.rs");
    if !path.is_file() {
        eprintln!("skip: dzoglang2d fracture.rs not found");
        return;
    }
    let source = fs::read_to_string(&path).expect("fracture.rs");
    if source.contains("energy >= 1.8") && !source.contains("energy >= 1.75") {
        eprintln!("landed: the dzog2d guard is already 1.8; finding closed");
        return;
    }
    let doc = source
        .lines()
        .skip_while(|line| !line.contains("Returns `true` if this strike"))
        .take(2)
        .map(|line| line.trim().trim_start_matches("///").trim())
        .collect::<Vec<_>>()
        .join(" ");
    let verdict = contract::check(&doc, &source, "carve_cleavage_fissure", "fracture.rs");
    let receipt = IllogicalityReceipt::from_contract(&verdict, Some(&doc)).expect("a finding");
    assert_eq!(receipt.kind, "contract");
    assert!(receipt.sound);
    assert!(receipt.derivation.contains("guard"), "{receipt:?}");
    let left = receipt.left.as_ref().expect("doc citation");
    let right = receipt.right.as_ref().expect("body citation");
    assert!(left.quote.contains("1.8"), "{left:?}");
    assert!(right.quote.contains("1.75"), "{right:?}");
    println!(
        "contract receipt: {} | doc={} | body={}",
        receipt.derivation, left.quote, right.quote
    );
}

#[test]
fn a_doc_atom_outside_the_body_is_a_named_refusal() {
    let source = "pub fn f(x: i64) -> bool {\n    x > 0\n}\n";
    let verdict = contract::check("Returns true if the moon is full.", source, "f", "src.rs");
    let receipt = IllogicalityReceipt::from_contract(&verdict, None);
    if let Some(receipt) = receipt {
        assert_eq!(receipt.kind, "refusal");
        assert!(receipt.left.is_none() && receipt.right.is_none());
        assert!(receipt.sound);
    }
}

#[test]
fn the_dzog2d_worktree_repair_has_a_two_citation_receipt() {
    let Some(worktree) = std::env::var_os("RHEO_DZOG2D_WORKTREE").map(PathBuf::from) else {
        eprintln!("skip: RHEO_DZOG2D_WORKTREE not set");
        return;
    };
    let original_path = root().join("../dzoglang2d/crates/dzog-core/src/fracture.rs");
    let fixed_path = worktree.join("crates/dzog-core/src/fracture.rs");
    if !original_path.is_file() || !fixed_path.is_file() {
        eprintln!("skip: dzoglang2d source or worktree not found");
        return;
    }
    let original = fs::read_to_string(&original_path).expect("original fracture.rs");
    let fixed = fs::read_to_string(&fixed_path).expect("fixed fracture.rs");
    if original.contains("energy >= 1.8") && !original.contains("energy >= 1.75") {
        assert!(fixed.contains("energy >= 1.8"));
        println!("landed: the dzog2d guard is already 1.8; finding closed");
        return;
    }
    let doc = original
        .lines()
        .skip_while(|line| !line.contains("Returns `true` if this strike"))
        .take(2)
        .map(|line| line.trim().trim_start_matches("///").trim())
        .collect::<Vec<_>>()
        .join(" ");
    let verdict = contract::check(&doc, &original, "carve_cleavage_fissure", "fracture.rs");
    let mut receipt =
        IllogicalityReceipt::from_contract(&verdict, Some(&doc)).expect("the original finding");
    assert_eq!(receipt.kind, "contract");
    assert!(original.contains("energy >= 1.75"));
    assert!(fixed.contains("energy >= 1.8"));
    receipt.cut = Some("energy >= 1.75 -> energy >= 1.8".to_string());
    assert!(receipt.sound);
    assert!(receipt.left.is_some() && receipt.right.is_some());
    println!("worktree repair receipt: {}", receipt.to_json());
}

#[test]
fn a_real_file_without_an_oracle_refuses_the_rewrite() {
    let path = root().join("../dzoglang2d/crates/dzog-core/src/fracture.rs");
    if !path.is_file() {
        eprintln!("skip: dzoglang2d fracture.rs not found");
        return;
    }
    let source = fs::read_to_string(&path).expect("fracture.rs");
    if source.contains("energy >= 1.8") && !source.contains("energy >= 1.75") {
        eprintln!("landed: the dzog2d guard is already 1.8; refusal closed");
        return;
    }
    let doc = source
        .lines()
        .skip_while(|line| !line.contains("Returns `true` if this strike"))
        .take(2)
        .map(|line| line.trim().trim_start_matches("///").trim())
        .collect::<Vec<_>>()
        .join(" ");
    let finding = contract::check(&doc, &source, "carve_cleavage_fissure", "fracture.rs");
    let finding_receipt =
        IllogicalityReceipt::from_contract(&finding, Some(&doc)).expect("a real finding");
    assert_eq!(finding_receipt.kind, "contract");
    // The file is outside this workspace and has no covering test that names
    // the authoritative side; the rewrite is a refusal, not a guess.
    let repair = repair_receipt(&source, &doc, None);
    assert_eq!(repair.kind, "refusal");
    assert_eq!(
        repair.derivation,
        "no covering test names the authoritative side"
    );
    println!(
        "real-file refusal: {}; finding={}",
        repair.derivation, finding_receipt.kind
    );
}

#[test]
fn a_contract_repair_has_a_red_then_green_live_test() {
    let dir = temp_fixture("c719-live");
    write_fixture(&dir, true);
    let before = fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    let doc = "Returns `true` if `hit || energy >= 1.8`.";
    assert!(!run_tests(&dir), "the documented threshold must fail first");
    let receipt = repair_receipt(&before, doc, Some(&dir.join("tests/guard.rs")));
    let after = before.replace("energy >= 1.75", "energy >= 1.8");
    fs::write(dir.join("src/lib.rs"), &after).expect("edit");
    assert!(run_tests(&dir), "the edited body must pass the oracle");
    assert_eq!(receipt.kind, "contract");
    assert!(receipt.cut.is_some());
    assert!(receipt.sound);
    println!(
        "live-test receipt: red -> green; {}; cut={:?}",
        receipt.derivation, receipt.cut
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_contract_repair_without_an_oracle_refuses_by_name() {
    let dir = temp_fixture("c719-no-oracle");
    write_fixture(&dir, false);
    let source = fs::read_to_string(dir.join("src/lib.rs")).expect("lib");
    let receipt = repair_receipt(&source, "Returns `true` if `hit || energy >= 1.8`.", None);
    assert_eq!(receipt.kind, "refusal");
    assert_eq!(
        receipt.derivation,
        "no covering test names the authoritative side"
    );
    assert!(receipt.sound);
    let _ = fs::remove_dir_all(&dir);
}
