//! `check cut <certificate.json>`: replay the recorded spans, oracle/suite,
//! and digest without re-running the cut.

use rheo_reason::cut_certificate::{CutCertificate, CutSpan};
use serde_json::json;
use std::fs;
use std::process::Command;

const RETAINED: &str = "pub fn total_a(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}";

const REMOVED: &str = "pub fn total_b(values: &[i64]) -> i64 {\n    let mut sum = 0;\n    for value in values {\n        sum += value;\n    }\n    sum\n}";

fn fixture() -> (std::path::PathBuf, std::path::PathBuf, serde_json::Value) {
    let dir = std::env::temp_dir().join(format!("rheo-cut-cli-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("dir");
    fs::write(dir.join("src/lib.rs"), format!("{RETAINED}\n")).expect("source");
    let certificate = CutCertificate::new(
        "duplicate-body",
        CutSpan::new("src/lib.rs", 1, "total_b", REMOVED),
        CutSpan::new("src/lib.rs", 9, "total_a", RETAINED),
        "a covering test names the retained owner",
        "cargo test -p probe",
        "8 lines",
    );
    let value = json!({
        "kind": certificate.kind,
        "removed": {
            "source": certificate.removed.source,
            "line": certificate.removed.line,
            "name": certificate.removed.name,
            "text": certificate.removed.text,
        },
        "retained": {
            "source": certificate.retained.source,
            "line": certificate.retained.line,
            "name": certificate.retained.name,
            "text": certificate.retained.text,
        },
        "oracle": certificate.oracle,
        "suite": certificate.suite,
        "reduction": certificate.reduction,
        "digest": certificate.digest,
    });
    let path = dir.join("cut.json");
    fs::write(&path, serde_json::to_string_pretty(&value).expect("json")).expect("cert");
    (dir, path, value)
}

fn run(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(args)
        .output()
        .expect("rheo runs");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn a_recorded_cut_replays_and_tampering_goes_stale() {
    let (dir, cert, value) = fixture();
    let (code, out, err) = run(&["ask", &format!("check cut {}", cert.display())]);
    assert_eq!(code, 0, "{out}\n{err}");
    assert!(out.contains("cut certificate: verified"), "{out}");
    assert!(out.contains("removed: src/lib.rs:1 `total_b`"), "{out}");
    assert!(out.contains("retained: src/lib.rs:9 `total_a`"), "{out}");
    assert!(
        out.contains("oracle: a covering test names the retained owner"),
        "{out}"
    );
    assert!(
        out.contains("cargo test -p probe (named, not run)"),
        "{out}"
    );
    assert!(out.contains("digest: "), "{out}");

    let (code, out, err) = run(&["ask", "--json", &format!("check cut {}", cert.display())]);
    assert_eq!(code, 0, "{out}\n{err}");
    let receipt: serde_json::Value = serde_json::from_str(out.trim()).expect("json receipt");
    assert_eq!(receipt["status"], "verified", "{out}");
    assert!(
        receipt["removed"].as_str().unwrap().contains("total_b"),
        "{out}"
    );
    assert!(receipt["digest"].as_str().is_some(), "{out}");

    // A tampered record: the text changes, the digest does not.
    let mut tampered = value.clone();
    tampered["removed"]["text"] = json!(REMOVED.replace("total_b", "total_c"));
    let tampered_path = dir.join("tampered.json");
    fs::write(
        &tampered_path,
        serde_json::to_string_pretty(&tampered).expect("json"),
    )
    .expect("cert");
    let (code, out, _) = run(&["ask", &format!("check cut {}", tampered_path.display())]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("cut certificate: tampered"), "{out}");

    // The removed function returns: the cut is not applied.
    fs::write(dir.join("src/lib.rs"), format!("{REMOVED}\n\n{RETAINED}\n")).expect("source");
    let (code, out, _) = run(&["ask", &format!("check cut {}", cert.display())]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("cut certificate: stale"), "{out}");
    let _ = fs::remove_dir_all(&dir);
}
