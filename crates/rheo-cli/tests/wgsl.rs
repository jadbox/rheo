//! `audit` reads a WGSL shader through the thin adapter; `check` refuses the
//! verbs the adapter does not have, by name.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

fn shader(name: &str) -> (PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("rheo-wgsl-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("room.wgsl");
    let source = "struct Camera { position: vec4<f32>, }\n\nfn distance_to(p: vec3<f32>) -> f32 {\n    return length(p - camera.position.xyz);\n}\n\n@compute @workgroup_size(4, 4, 4)\nfn update(@builtin(global_invocation_id) id: vec3<u32>) {\n    let d = distance_to(vec3<f32>(f32(id.x), 0.0, 0.0));\n    if (d > 1.0) { return; }\n}\n";
    fs::write(&file, source).expect("shader");
    (dir, file.display().to_string())
}

#[test]
fn audit_reads_a_wgsl_file() {
    let (dir, file) = shader("audit");
    let output = Command::new(binary())
        .arg(format!("audit {file}"))
        .output()
        .expect("audit");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(
        text.contains("2 functions, 2 explained, 0 refused"),
        "{text}"
    );
    assert!(text.contains("line 3"), "{text}");
    assert!(text.contains("distance_to"), "{text}");
    assert!(text.contains("update"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn check_reviews_a_wgsl_file_without_claiming_a_round_trip() {
    let (dir, file) = shader("check");
    let output = Command::new(binary())
        .arg(format!("check {file}:distance_to"))
        .output()
        .expect("check");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.contains("reviewed"), "{text}");
    assert!(text.contains("static WGSL review only"), "{text}");
    assert!(text.contains("distance_to"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn optimize_cuts_unreachable_wgsl_and_duplicate_lets() {
    let dir = std::env::temp_dir().join(format!("rheo-wgsl-optimize-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("room.wgsl");
    let source = r#"
struct Camera { position: vec4<f32>, }
@group(0) @binding(0) var<uniform> camera: Camera;

fn dead() -> f32 {
    return 1.0;
}

@compute @workgroup_size(1)
fn main() {
    let d = 2.0;
    let a = d * d;
    let b = d * d;
    let c = a + b;
}
"#;
    fs::write(&file, source).expect("shader");
    let preview = Command::new(binary())
        .args(["optimize", &file.display().to_string()])
        .output()
        .expect("optimize");
    let text = String::from_utf8_lossy(&preview.stdout).into_owned()
        + &String::from_utf8_lossy(&preview.stderr);
    assert_eq!(preview.status.code(), Some(0), "{text}");
    assert!(text.contains("unused fn dead"), "{text}");
    assert!(text.contains("duplicate let b -> a"), "{text}");
    assert!(text.contains("certified"), "{text}");
    assert_eq!(fs::read_to_string(&file).expect("source"), source);

    let written = Command::new(binary())
        .args(["optimize", &file.display().to_string(), "--write"])
        .output()
        .expect("optimize write");
    let text = String::from_utf8_lossy(&written.stdout).into_owned()
        + &String::from_utf8_lossy(&written.stderr);
    assert_eq!(written.status.code(), Some(0), "{text}");
    let edited = fs::read_to_string(&file).expect("edited");
    assert!(!edited.contains("fn dead"), "{edited}");
    assert!(edited.contains("let b = a;"), "{edited}");
    assert!(edited.contains("let c = a + b;"), "{edited}");
    assert!(dir.join("room.wgsl.rheo-backup").is_file());
    let receipts = dir.join(".rheo").join("plans").join("default");
    let receipt = fs::read_dir(&receipts)
        .expect("plan receipts")
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "json"))
        .expect("plan receipt");
    let verify = Command::new(binary())
        .args(["receipt", "--verify", receipt.to_str().expect("receipt")])
        .output()
        .expect("verify");
    assert!(
        verify.status.success(),
        "{}",
        String::from_utf8_lossy(&verify.stdout)
    );
    let undo = Command::new(binary())
        .args([
            "undo",
            "--root",
            dir.to_str().expect("dir"),
            "--session",
            "default",
        ])
        .output()
        .expect("undo");
    assert!(
        undo.status.success(),
        "{}",
        String::from_utf8_lossy(&undo.stdout)
    );
    assert_eq!(fs::read_to_string(&file).expect("restored"), source);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn optimize_without_a_wgsl_entry_point_refuses_by_name() {
    let dir = std::env::temp_dir().join(format!("rheo-wgsl-no-root-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("lib.wgsl");
    fs::write(&file, "fn helper() -> f32 { return 1.0; }\n").expect("shader");
    let output = Command::new(binary())
        .args(["optimize", &file.display().to_string()])
        .output()
        .expect("optimize");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("no @vertex/@fragment/@compute"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn heal_refuses_a_wgsl_write_by_name() {
    let (dir, file) = shader("heal");
    let new = dir.join("new.wgsl");
    fs::write(&new, "fn update() {}\n").expect("new");
    let output = Command::new(binary())
        .args(["heal", &file, "--from"])
        .arg(&new)
        .output()
        .expect("heal");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("WGSL reads"), "{text}");
    assert!(text.contains("no write pass"), "{text}");
    assert!(text.contains("edit the file outside Rheo"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn audit_cross_checks_a_binding_against_the_host_const() {
    let dir = std::env::temp_dir().join(format!("rheo-wgsl-bindings-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let shader = dir.join("room.wgsl");
    let host = dir.join("room.rs");
    fs::write(&host, "pub const MAX_SPHERES: usize = 128;\n").expect("host");
    let source = |bound: usize| {
        format!(
            "// The buffer is MAX_SPHERES = 128 records; the shader window must match it.\n@group(0) @binding(9) var<uniform> spheres: array<Sphere, {bound}>;\n\n@compute @workgroup_size(1)\nfn main() {{}}\n"
        )
    };
    fs::write(&shader, source(32)).expect("shader");
    let output = Command::new(binary())
        .arg(format!("audit {}", shader.display()))
        .output()
        .expect("audit");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("bindings:"), "{text}");
    assert!(text.contains("MISMATCH"), "{text}");
    assert!(text.contains("MAX_SPHERES = 128"), "{text}");
    assert!(text.contains("room.rs:1"), "{text}");
    fs::write(&shader, source(128)).expect("shader");
    let output = Command::new(binary())
        .arg(format!("audit {}", shader.display()))
        .output()
        .expect("audit");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(
        text.contains("host MAX_SPHERES = 128 (room.rs:1); match"),
        "{text}"
    );
    assert!(!text.contains("MISMATCH"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_wgsl_prose_question_focuses_the_named_function() {
    let (dir, file) = shader("focus");
    let output = Command::new(binary())
        .args([
            "ask",
            &file,
            "Review the sphere metal path in distance_to for a flat reflection.",
        ])
        .output()
        .expect("ask");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("code focus:"), "{text}");
    assert!(text.contains("matched: distance_to"), "{text}");
    assert!(text.contains("note: WGSL has no contract reader"), "{text}");
    assert!(text.contains("distance_to:"), "{text}");
    assert!(!text.contains("spec_not_found"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn audit_reviews_a_large_wgsl_file() {
    let dir = std::env::temp_dir().join(format!("rheo-wgsl-review-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("big.wgsl");
    let mut source = String::from(
        "fn unused_helper() -> u32 { return 1u; }\n\n@compute @workgroup_size(1)\nfn main() {\n    var x = 0u;\n",
    );
    for _ in 0..120 {
        source.push_str("    x = x + 1u;\n");
    }
    source.push_str("}\n");
    fs::write(&file, source).expect("shader");
    let output = Command::new(binary())
        .arg(format!("audit {}", file.display()))
        .output()
        .expect("audit");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("review (compile-time factors)"), "{text}");
    assert!(text.contains("unreachable from an entry point"), "{text}");
    assert!(text.contains("unused_helper"), "{text}");
    assert!(text.contains("largest: main"), "{text}");
    let check = Command::new(binary())
        .arg(format!("check {}", file.display()))
        .output()
        .expect("check");
    let check_text = String::from_utf8_lossy(&check.stdout).into_owned()
        + &String::from_utf8_lossy(&check.stderr);
    assert_eq!(check.status.code(), Some(0), "{check_text}");
    assert!(check_text.contains("reviewed"), "{check_text}");
    assert!(
        check_text.contains("review (compile-time factors)"),
        "{check_text}"
    );
    assert!(check_text.contains("unused_helper"), "{check_text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_source_plus_an_audit_question_reads_the_source() {
    let (dir, file) = shader("source-question");
    for args in [
        vec![
            "ask".to_string(),
            file.clone(),
            "Audit this WGSL file.".to_string(),
        ],
        vec![
            "ask".to_string(),
            file.clone(),
            "-p".to_string(),
            "Audit this WGSL file.".to_string(),
        ],
        vec![
            "ask".to_string(),
            file.clone(),
            "Audit this WGSL file. Focus on distance_to.".to_string(),
        ],
    ] {
        let output = Command::new(binary()).args(&args).output().expect("ask");
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{args:?}: {text}");
        assert!(
            text.contains("2 functions, 2 explained"),
            "{args:?}: {text}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_source_under_root_is_resolved_for_audit() {
    let (dir, _file) = shader("root");
    let output = Command::new(binary())
        .current_dir(std::env::temp_dir())
        .args([
            "ask",
            "audit room.wgsl",
            "--root",
            dir.to_str().expect("root"),
        ])
        .output()
        .expect("ask");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("2 functions, 2 explained"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
