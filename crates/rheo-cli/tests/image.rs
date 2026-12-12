//! `assess`/`inspect` route a local image to the advisory Qwen3VL tool.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

const PNG: [u8; 24] = [
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D', b'R', 0, 0,
    0, 1, 0, 0, 0, 1,
];

fn fixture(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("rheo-image-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let image = dir.join("shot.png");
    fs::write(&image, PNG).expect("image");
    let model = dir.join("model.gguf");
    fs::write(&model, b"model").expect("model");
    let mmproj = dir.join("mmproj.gguf");
    fs::write(&mmproj, b"mmproj").expect("mmproj");
    let script = dir.join("vision.sh");
    fs::write(
        &script,
        "#!/bin/sh\nif [ -n \"${RHEO_TEST_ARGS:-}\" ]; then printf '%s\\n' \"$@\" > \"$RHEO_TEST_ARGS\"; fi\necho 'A test scene: a red door and a window.'\n",
    )
    .expect("script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod");
    (dir, image, model, mmproj)
}

#[test]
fn assess_reads_an_image_with_the_local_tool() {
    let (dir, image, model, mmproj) = fixture("assess");
    for prompt in [
        format!("assess {}", image.display()),
        format!("inspect {}", image.display()),
    ] {
        let output = Command::new(binary())
            .args(["ask", &prompt])
            .env("RHEO_VISION_BIN", dir.join("vision.sh"))
            .env("RHEO_VISION_MODEL", &model)
            .env("RHEO_VISION_MMPROJ", &mmproj)
            .output()
            .expect("assess");
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{prompt}: {text}");
        assert!(text.contains("A test scene: a red door and a window."), "{text}");
        assert!(text.contains("advisory, not attested"), "{text}");
        assert!(text.contains("(1x1)"), "{text}");
    }
    let capture = dir.join("args.txt");
    let source_first = Command::new(binary())
        .args([
            "ask",
            image.to_str().expect("image"),
            "Analyze the door for clipping.",
        ])
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&source_first.stdout).into_owned()
        + &String::from_utf8_lossy(&source_first.stderr);
    assert!(source_first.status.success(), "{text}");
    assert!(text.contains("A test scene"), "{text}");
    let seen = fs::read_to_string(&capture).expect("capture");
    assert!(seen.contains("Analyze the door for clipping."), "{seen}");
    assert!(seen.contains("OVERALL"), "{seen}");
    let capture = dir.join("verb-args.txt");
    let verb_first = Command::new(binary())
        .args([
            "ask",
            &format!("assess {} for clipping", image.display()),
        ])
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&verb_first.stdout).into_owned()
        + &String::from_utf8_lossy(&verb_first.stderr);
    assert!(verb_first.status.success(), "{text}");
    let seen = fs::read_to_string(&capture).expect("capture");
    assert!(seen.contains("for clipping"), "{seen}");
    assert!(seen.contains("OVERALL"), "{seen}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_vision_tool_names_the_install() {
    let (dir, image, model, mmproj) = fixture("missing");
    let output = Command::new(binary())
        .args(["ask", &format!("assess {}", image.display())])
        .env("RHEO_VISION_BIN", "/nope/llama-mtmd-cli")
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("image assessment needs llama.cpp and Qwen3VL"), "{text}");
    assert!(text.contains("missing binary"), "{text}");
    assert!(text.contains("RHEO_VISION_BIN"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_existing_non_image_is_refused_by_name() {
    let dir = std::env::temp_dir().join(format!("rheo-image-doc-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let doc = dir.join("doc.md");
    fs::write(&doc, "The door is open.\n").expect("doc");
    let output = Command::new(binary())
        .args(["ask", &format!("assess {}", doc.display())])
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("supports .jpg and .png"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
