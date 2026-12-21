//! `assess`/`inspect` route a local image to the advisory Gemma-4-12B tool.

use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo")
}

const PNG: [u8; 24] = [
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D', b'R', 0, 0, 0,
    1, 0, 0, 0, 1,
];

const PANELS: [u8; 144] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x20, 0x08, 0x02, 0x00, 0x00, 0x00, 0x2D, 0xFF, 0xE9,
    0xD3, 0x00, 0x00, 0x00, 0x57, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0xD5, 0xCE, 0x01, 0x0D, 0xC0,
    0x30, 0x10, 0x80, 0x40, 0x8A, 0x90, 0x97, 0x55, 0x91, 0x53, 0x32, 0x59, 0x15, 0xB1, 0x34, 0x0B,
    0x27, 0x80, 0xB0, 0xDE, 0x19, 0x6E, 0xDA, 0x3C, 0x57, 0xFB, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71,
    0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12,
    0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27,
    0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0xFE, 0x3D, 0xF0, 0xD5, 0x01, 0x5B, 0xEB, 0x02, 0x44,
    0x38, 0xC2, 0xB0, 0x2E, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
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
        "#!/bin/sh\nif [ -n \"${RHEO_TEST_ARGS:-}\" ]; then printf '%s\\n' \"$@\" >> \"$RHEO_TEST_ARGS\"; fi\necho 'A test scene: a red door and a window.'\n",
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
            .env("RHEO_VISION_SERVER", "0")
            .env("RHEO_VISION_BIN", dir.join("vision.sh"))
            .env("RHEO_VISION_MODEL", &model)
            .env("RHEO_VISION_MMPROJ", &mmproj)
            .output()
            .expect("assess");
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{prompt}: {text}");
        assert!(
            text.contains("A test scene: a red door and a window."),
            "{text}"
        );
        assert!(text.contains("advisory, not attested"), "{text}");
        assert!(text.contains("(1x1)"), "{text}");
        assert!(text.contains("DESCRIPTION"), "{text}");
        assert!(text.contains("REVIEW"), "{text}");
    }
    let capture = dir.join("args.txt");
    let source_first = Command::new(binary())
        .args([
            "ask",
            image.to_str().expect("image"),
            "Analyze the door for clipping.",
        ])
        .env("RHEO_VISION_SERVER", "0")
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
    assert!(seen.contains("FOCUS CHECK"), "{seen}");
    assert!(seen.contains("sketchable scene paragraph"), "{seen}");
    assert!(seen.contains("Critical review rule"), "{seen}");
    assert!(seen.contains("ANSWER:"), "{seen}");
    let capture = dir.join("verb-args.txt");
    let verb_first = Command::new(binary())
        .args(["ask", &format!("assess {} for clipping", image.display())])
        .env("RHEO_VISION_SERVER", "0")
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
    assert!(seen.contains("FOCUS CHECK"), "{seen}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn two_panel_roles_run_on_an_explicit_tile_grid() {
    let (dir, _image, model, mmproj) = fixture("roles");
    let image = dir.join("sheet.png");
    fs::write(&image, PANELS).expect("image");
    let capture = dir.join("role-args.txt");
    let output = Command::new(binary())
        .args([
            "ask",
            &format!("assess {}", image.display()),
            "--panels",
            "2",
            "--roles",
            "observed,dissolve",
        ])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("panels: 2"), "{text}");
    assert!(capture.exists(), "vision should run on the explicit grid");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_region_focuses_the_assessment() {
    let (dir, image, model, mmproj) = fixture("region");
    let capture = dir.join("region-args.txt");
    let output = Command::new(binary())
        .args([
            "ask",
            &format!("assess {} for clipping", image.display()),
            "--region",
            "0,0,1,1",
        ])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    let seen = fs::read_to_string(&capture).expect("capture");
    assert!(
        seen.contains("region of interest is [0, 0, 1, 1]"),
        "{seen}"
    );
    assert!(seen.contains("outside the region"), "{seen}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_region_outside_the_frame_is_refused() {
    let (dir, image, model, mmproj) = fixture("region-out");
    let output = Command::new(binary())
        .args([
            "ask",
            &format!("assess {}", image.display()),
            "--region",
            "0,0,2,2",
        ])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("outside the 1x1 frame"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_vision_tool_names_the_install() {
    let (dir, image, model, mmproj) = fixture("missing");
    let output = Command::new(binary())
        .args(["ask", &format!("assess {}", image.display())])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", "/nope/llama-mtmd-cli")
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(
        text.contains("image assessment needs llama.cpp and Gemma-4-12B"),
        "{text}"
    );
    assert!(text.contains("missing binary"), "{text}");
    assert!(text.contains("RHEO_VISION_BIN"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_model_env_names_the_override() {
    let (dir, image, _model, _mmproj) = fixture("no-model-env");
    let output = Command::new(binary())
        .args(["ask", &format!("assess {}", image.display())])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_CONFIG", "off")
        .env("RHEO_VISION_MODEL", dir.join("missing-model.gguf"))
        .env("RHEO_VISION_MMPROJ", dir.join("missing-mmproj.gguf"))
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("missing model"), "{text}");
    assert!(text.contains("missing mmproj"), "{text}");
    assert!(text.contains("RHEO_VISION_MODEL"), "{text}");
    assert!(text.contains("RHEO_VISION_MMPROJ"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_shared_server_requires_model_and_mmproj_env() {
    let (dir, image, _model, _mmproj) = fixture("server-no-model-env");
    let missing_model = dir.join("missing-model.gguf");
    let missing_mmproj = dir.join("missing-mmproj.gguf");
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let port = listener.local_addr().expect("addr").port();
    drop(listener);
    let output = Command::new(binary())
        .args(["ask", &format!("assess {}", image.display())])
        .env("RHEO_VISION_PORT", port.to_string())
        .env("RHEO_VISION_DIR", dir.join("vision"))
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_SERVER_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_CONFIG", "off")
        .env_remove("RHEO_VISION_SERVER")
        .env_remove("RHEO_VISION_URL")
        .env("RHEO_VISION_MODEL", &missing_model)
        .env("RHEO_VISION_MMPROJ", &missing_mmproj)
        .env_remove("RHEO_VISION_DRAFT")
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(
        text.contains("the shared vision server needs Gemma-4-12B"),
        "{text}"
    );
    assert!(text.contains("missing model"), "{text}");
    assert!(text.contains("missing mmproj"), "{text}");
    assert!(text.contains("RHEO_VISION_MODEL"), "{text}");
    assert!(text.contains("RHEO_VISION_MMPROJ"), "{text}");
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
    assert!(
        text.contains("supports .jpg, .jpeg, .png, .mp4, and .webm"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn single_frame_and_tile_grid_panels_are_accepted() {
    let (dir, image, model, mmproj) = fixture("panels");
    let capture = dir.join("panel-args.txt");
    let single = Command::new(binary())
        .args([
            "ask",
            &format!("assess {}", image.display()),
            "--panels",
            "1",
        ])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&single.stdout).into_owned()
        + &String::from_utf8_lossy(&single.stderr);
    assert!(single.status.success(), "{text}");
    assert!(!text.contains("panels:"), "{text}");
    let sheet = dir.join("sheet.png");
    fs::write(&sheet, PANELS).expect("sheet");
    for panels in ["2", "2x1"] {
        let capture = dir.join(format!("panel-{panels}-args.txt"));
        let output = Command::new(binary())
            .args([
                "ask",
                &format!("assess {}", sheet.display()),
                "--panels",
                panels,
            ])
            .env("RHEO_VISION_SERVER", "0")
            .env("RHEO_VISION_BIN", dir.join("vision.sh"))
            .env("RHEO_VISION_MODEL", &model)
            .env("RHEO_VISION_MMPROJ", &mmproj)
            .env("RHEO_TEST_ARGS", &capture)
            .output()
            .expect("assess");
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{panels}: {text}");
        assert!(text.contains("panels: 2"), "{panels}: {text}");
        assert!(capture.exists(), "vision should run for {panels}");
    }
    let env_capture = dir.join("panel-env-args.txt");
    let env_output = Command::new(binary())
        .args(["ask", &format!("assess {}", sheet.display())])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_VISION_PANELS", "2")
        .env("RHEO_TEST_ARGS", &env_capture)
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&env_output.stdout).into_owned()
        + &String::from_utf8_lossy(&env_output.stderr);
    assert!(env_output.status.success(), "{text}");
    assert!(
        env_capture.exists(),
        "vision should run from RHEO_VISION_PANELS"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_panel_comparison_returns_per_panel_descriptions() {
    let (dir, _image, model, mmproj) = fixture("panel-compare");
    let image = dir.join("sheet.png");
    fs::write(&image, PANELS).expect("image");
    let capture = dir.join("compare-args.txt");
    let question = "Compare the game source frame vs inferred render: room variety, wall/floor/lighting, artifacts, glitches, holes, or posterization.";
    let output = Command::new(binary())
        .args([
            "ask",
            &format!("assess {} {question}", image.display()),
            "--panels",
            "2",
            "--roles",
            "source,render",
        ])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("panels: 2"), "{text}");
    assert!(text.contains("roles: source, render"), "{text}");
    assert!(text.contains("## panel 1/2, role: source"), "{text}");
    assert!(text.contains("## panel 2/2, role: render"), "{text}");
    assert!(!text.contains("pairwise comparison"), "{text}");
    assert!(capture.exists(), "vision should run per panel");
    let captured = fs::read_to_string(&capture).expect("capture");
    assert_eq!(
        captured.lines().filter(|line| *line == "--image").count(),
        4,
        "two passes per panel (two panels): {captured}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn still_review_uses_two_passes_by_default_and_combined_is_opt_in() {
    let (dir, image, model, mmproj) = fixture("combine-calls");
    let default_capture = dir.join("default-args.txt");
    let output = Command::new(binary())
        .args(["ask", &format!("assess {}", image.display())])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &default_capture)
        .output()
        .expect("assess default");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("DESCRIPTION"), "{text}");
    assert!(text.contains("REVIEW"), "{text}");
    let captured = fs::read_to_string(&default_capture).expect("default capture");
    assert_eq!(
        captured.lines().filter(|line| *line == "--image").count(),
        2,
        "default review keeps description and review passes: {captured}"
    );

    let combined_capture = dir.join("combined-args.txt");
    let output = Command::new(binary())
        .args(["ask", &format!("assess {}", image.display())])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_VISION_COMBINE", "1")
        .env("RHEO_TEST_ARGS", &combined_capture)
        .output()
        .expect("assess combined");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    let captured = fs::read_to_string(&combined_capture).expect("combined capture");
    assert_eq!(
        captured.lines().filter(|line| *line == "--image").count(),
        1,
        "RHEO_VISION_COMBINE=1 uses one combined call: {captured}"
    );
    assert!(captured.contains("Write the first pass under the exact heading `DESCRIPTION`"));
    assert!(captured.contains("Write the second pass under the exact heading `REVIEW`"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn comparison_prompts_return_independent_descriptions_without_refusal() {
    let (dir, image, model, mmproj) = fixture("comparison-allowed");
    for (index, question) in [
        "show these two frames side by side",
        "Compare the source and render.",
    ]
    .iter()
    .enumerate()
    {
        let capture = dir.join(format!("allowed-{index}-args.txt"));
        let output = Command::new(binary())
            .args(["ask", image.to_str().expect("image"), question])
            .env("RHEO_VISION_SERVER", "0")
            .env("RHEO_VISION_BIN", dir.join("vision.sh"))
            .env("RHEO_VISION_MODEL", &model)
            .env("RHEO_VISION_MMPROJ", &mmproj)
            .env("RHEO_TEST_ARGS", &capture)
            .output()
            .expect("assess");
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{question}: {text}");
        assert!(text.contains("A test scene"), "{question}: {text}");
        let seen = fs::read_to_string(&capture).expect("capture");
        assert!(seen.contains(question), "{seen}");
        assert!(seen.contains("do not compare"), "{seen}");
        assert!(seen.contains("other image not visible"), "{seen}");
    }
    let second = dir.join("second.png");
    fs::write(&second, PNG).expect("second image");
    let capture = dir.join("two-images-args.txt");
    let output = Command::new(binary())
        .args([
            "inspect-media",
            image.to_str().expect("image"),
            second.to_str().expect("second"),
            "Compare the two images side by side.",
            "--roles",
            "source,render",
            "--root",
            dir.to_str().expect("root"),
        ])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env("RHEO_TEST_ARGS", &capture)
        .output()
        .expect("inspect");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("images: 2"), "{text}");
    assert!(text.contains("roles: source, render"), "{text}");
    assert!(text.contains("## image 1/2, role: source"), "{text}");
    assert!(text.contains("## image 2/2, role: render"), "{text}");
    assert!(
        text.contains("question: Compare the two images side by side."),
        "{text}"
    );
    let captured = fs::read_to_string(&capture).expect("capture");
    assert_eq!(
        captured.lines().filter(|line| *line == "--image").count(),
        4,
        "two passes per image (two images): {captured}"
    );
    assert!(captured.contains("image 1 of 2"), "{captured}");
    assert!(captured.contains("image 2 of 2"), "{captured}");
    assert!(captured.contains("do not compare"), "{captured}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_text_only_shared_server_is_refused_by_name() {
    let (dir, image, model, mmproj) = fixture("text-only");
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let port = listener.local_addr().expect("addr").port();
    listener.set_nonblocking(true).expect("nonblocking");
    let stop = Arc::new(AtomicBool::new(false));
    let server_stop = stop.clone();
    let server = std::thread::spawn(move || {
        while !server_stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(200)));
                    let mut request = [0u8; 1024];
                    let n = stream.read(&mut request).unwrap_or(0);
                    let request = String::from_utf8_lossy(&request[..n]);
                    let body = if request.starts_with("GET /props ") {
                        r#"{"vision": false}"#
                    } else {
                        r#"{"status":"ok"}"#
                    };
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = stream.write_all(response.as_bytes());
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    let output = Command::new(binary())
        .args(["ask", &format!("assess {}", image.display())])
        .env("RHEO_VISION_PORT", port.to_string())
        .env("RHEO_VISION_DIR", dir.join("vision"))
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .env_remove("RHEO_VISION_SERVER")
        .env_remove("RHEO_VISION_URL")
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    stop.store(true, Ordering::Relaxed);
    let _ = TcpStream::connect(("127.0.0.1", port));
    let _ = server.join();
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("has no image support"), "{text}");
}

#[test]
fn more_than_three_or_mixed_panels_are_refused() {
    let (dir, image, model, mmproj) = fixture("too-many-panels");
    for panels in ["2x2", "4", "4x4", "5", "5x1", "3x2"] {
        let output = Command::new(binary())
            .args([
                "ask",
                &format!("assess {}", image.display()),
                "--panels",
                panels,
            ])
            .env("RHEO_VISION_SERVER", "0")
            .env("RHEO_VISION_BIN", dir.join("vision.sh"))
            .env("RHEO_VISION_MODEL", &model)
            .env("RHEO_VISION_MMPROJ", &mmproj)
            .output()
            .expect("assess");
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{panels}: {text}");
        assert!(
            text.contains("at most 3 panels per call"),
            "{panels}: {text}"
        );
        assert!(
            text.contains("single horizontal or vertical strip"),
            "{panels}: {text}"
        );
        assert!(
            text.contains("max 3 panels, single strip only"),
            "{panels}: {text}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_composite_sheet_asks_for_an_explicit_tile_grid_and_then_runs() {
    let (dir, _image, model, mmproj) = fixture("composite");
    let panels = dir.join("panels.png");
    fs::write(&panels, PANELS).expect("panels");
    let grid = dir.join("grid.png");
    let tiled = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(&panels)
        .args(["-vf", "tile=2x2", "-frames:v", "1"])
        .arg(&grid)
        .output();
    match tiled {
        Ok(output) if output.status.success() => {}
        _ => {
            eprintln!("skip: ffmpeg tiling unavailable");
            let _ = fs::remove_dir_all(&dir);
            return;
        }
    }
    let output = Command::new(binary())
        .args(["ask", &format!("assess {}", grid.display())])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_MODEL", &model)
        .env("RHEO_VISION_MMPROJ", &mmproj)
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(3), "{text}");
    assert!(text.contains("composite"), "{text}");
    assert!(text.contains("`2x2` is unsupported"), "{text}");
    assert!(!text.contains("panels:\"2x2\""), "{text}");
    let strip = dir.join("strip3.png");
    let tiled3 = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(&panels)
        .args(["-i"])
        .arg(&panels)
        .args(["-i"])
        .arg(&panels)
        .args(["-filter_complex", "[0:v][1:v][2:v]hstack=inputs=3"])
        .arg(&strip)
        .output();
    if let Ok(output) = tiled3
        && output.status.success()
    {
        let capture = dir.join("tiled-args.txt");
        let output = Command::new(binary())
            .args([
                "ask",
                &format!("assess {}", strip.display()),
                "--panels",
                "3x1",
                "--roles",
                "left,mid,right",
            ])
            .env("RHEO_VISION_SERVER", "0")
            .env("RHEO_VISION_BIN", dir.join("vision.sh"))
            .env("RHEO_VISION_MODEL", &model)
            .env("RHEO_VISION_MMPROJ", &mmproj)
            .env("RHEO_TEST_ARGS", &capture)
            .output()
            .expect("assess strip");
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{text}");
        assert!(text.contains("panels: 3"), "{text}");
        assert!(capture.exists(), "vision should run on the labelled strip");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_global_queue_runs_two_inspections_and_holds_the_rest() {
    use std::process::Stdio;
    use std::sync::atomic::AtomicUsize;

    let (dir, image, model, mmproj) = fixture("inspect-queue");
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let port = listener.local_addr().expect("addr").port();
    listener.set_nonblocking(true).expect("nonblocking");
    let url = format!("http://127.0.0.1:{port}");
    let stop = Arc::new(AtomicBool::new(false));
    let active = Arc::new(AtomicUsize::new(0));
    let max_active = Arc::new(AtomicUsize::new(0));
    let total = Arc::new(AtomicUsize::new(0));

    let server_stop = stop.clone();
    let server_active = active.clone();
    let server_max = max_active.clone();
    let server_total = total.clone();
    let server = std::thread::spawn(move || {
        while !server_stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let active = server_active.clone();
                    let max_active = server_max.clone();
                    let total = server_total.clone();
                    std::thread::spawn(move || {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut buf = Vec::new();
                        let mut chunk = [0u8; 4096];
                        let header_end = loop {
                            let n = stream.read(&mut chunk).unwrap_or(0);
                            if n == 0 {
                                break 0;
                            }
                            buf.extend_from_slice(&chunk[..n]);
                            if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                                break at + 4;
                            }
                        };
                        if header_end > 0 {
                            let head =
                                String::from_utf8_lossy(&buf[..header_end]).to_ascii_lowercase();
                            let length = head
                                .lines()
                                .find_map(|line| {
                                    line.strip_prefix("content-length:")
                                        .and_then(|value| value.trim().parse::<usize>().ok())
                                })
                                .unwrap_or(0);
                            while buf.len() < header_end + length {
                                let n = stream.read(&mut chunk).unwrap_or(0);
                                if n == 0 {
                                    break;
                                }
                                buf.extend_from_slice(&chunk[..n]);
                            }
                        }
                        total.fetch_add(1, Ordering::SeqCst);
                        let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                        max_active.fetch_max(now, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(400));
                        active.fetch_sub(1, Ordering::SeqCst);
                        let body = r#"{"choices":[{"message":{"content":"QUEUED OK"}}]}"#;
                        let response = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                            body.len()
                        );
                        let _ = stream.write_all(response.as_bytes());
                        let _ = stream.flush();
                    });
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });

    let vision_dir = dir.join("vision");
    let mut children = Vec::new();
    for _ in 0..4 {
        let child = Command::new(binary())
            .args([
                "inspect-media",
                image.to_str().expect("image"),
                "Describe this image.",
            ])
            .env("RHEO_VISION_URL", &url)
            .env("RHEO_VISION_DIR", &vision_dir)
            .env("RHEO_VISION_BIN", dir.join("vision.sh"))
            .env("RHEO_VISION_MODEL", &model)
            .env("RHEO_VISION_MMPROJ", &mmproj)
            .env_remove("RHEO_VISION_SERVER")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn inspect-media");
        children.push(child);
    }
    for child in children {
        let output = child.wait_with_output().expect("wait");
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{text}");
        assert!(text.contains("QUEUED OK"), "{text}");
    }

    stop.store(true, Ordering::Relaxed);
    let _ = TcpStream::connect(("127.0.0.1", port));
    let _ = server.join();
    assert_eq!(
        total.load(Ordering::SeqCst),
        8,
        "four commands, each running description and review passes"
    );
    assert_eq!(
        max_active.load(Ordering::SeqCst),
        2,
        "two inspections may run at once, never more"
    );
    assert_eq!(active.load(Ordering::SeqCst), 0);
    let leftovers = fs::read_dir(vision_dir.join("queue"))
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| {
                    entry
                        .file_name()
                        .to_str()
                        .is_some_and(|name| name.ends_with(".entry"))
                })
                .count()
        })
        .unwrap_or(0);
    assert_eq!(
        leftovers, 0,
        "completed inspections must leave no queue entries"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_vision_config_file_supplies_assets_when_env_is_absent() {
    let (dir, image, model, mmproj) = fixture("vision-config");
    let config = dir.join("vision.env");
    fs::write(
        &config,
        format!(
            "# explicit user config\nexport RHEO_VISION_MODEL=\"{}\"\nRHEO_VISION_MMPROJ={}\n",
            model.display(),
            mmproj.display()
        ),
    )
    .expect("config");
    let output = Command::new(binary())
        .args(["ask", &format!("assess {}", image.display())])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", dir.join("vision.sh"))
        .env("RHEO_VISION_CONFIG", &config)
        .env_remove("RHEO_VISION_MODEL")
        .env_remove("RHEO_VISION_MMPROJ")
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(text.contains("A test scene"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn default_vision_assets_are_used_without_env_or_config() {
    let dir = std::env::temp_dir().join(format!("rheo-image-defaults-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let image = dir.join("shot.png");
    fs::write(&image, PNG).expect("image");
    let script = dir.join("vision.sh");
    fs::write(&script, "#!/bin/sh\nprintf '%s\\n' \"$@\"\n").expect("script");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod");
    if !std::path::Path::new(
        "/mnt/storage/models/llama.cpp/gemma4/gemma-4-12B-it-qat-UD-Q4_K_XL.gguf",
    )
    .is_file()
    {
        eprintln!("skip: default Gemma model not installed");
        let _ = fs::remove_dir_all(&dir);
        return;
    }
    let output = Command::new(binary())
        .args(["ask", &format!("assess {}", image.display())])
        .env("RHEO_VISION_SERVER", "0")
        .env("RHEO_VISION_BIN", &script)
        .env("RHEO_VISION_CONFIG", "off")
        .env_remove("RHEO_VISION_MODEL")
        .env_remove("RHEO_VISION_MMPROJ")
        .env_remove("RHEO_VISION_DRAFT")
        .output()
        .expect("assess");
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(
        text.contains("/mnt/storage/models/llama.cpp/gemma4/gemma-4-12B-it-qat-UD-Q4_K_XL.gguf"),
        "{text}"
    );
    assert!(
        text.contains("/mnt/storage/models/llama.cpp/gemma4/mmproj-BF16.gguf"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&dir);
}
