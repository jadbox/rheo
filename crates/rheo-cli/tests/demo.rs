//! `rheo demo examples/demo`: the six acts on a fresh clone. The fixture is
//! copied to a temp crate so the demo's heal and generate writes do not touch
//! the committed example.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn the_demo_runs_the_six_acts_on_the_bundled_fixture() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let dir = std::env::temp_dir().join(format!("rheo-demo-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("demo dir");
    for file in ["Cargo.toml", "demo.json", "src/lib.rs"] {
        fs::copy(source.join(file), dir.join(file)).expect("copy fixture");
    }

    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("demo")
        .arg(&dir)
        .output()
        .expect("run demo");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stdout}{stderr}");
    assert!(stdout.contains("acts: 6/6"), "{stdout}");
    assert!(stdout.contains("verify: finding"), "{stdout}");
    assert!(stdout.contains("heal: admitted"), "{stdout}");
    assert!(stdout.contains("generate: ok"), "{stdout}");

    // The demo healed `total` and generated `has_positive`; the crate is green.
    let test = Command::new("cargo")
        .args(["test", "-q"])
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    assert!(
        test.status.success(),
        "{}",
        String::from_utf8_lossy(&test.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}
