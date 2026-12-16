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
    0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D', b'R', 0, 0,
    0, 1, 0, 0, 0, 1,
];

const PANELS: [u8; 144] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x20, 0x08, 0x02, 0x00, 0x00, 0x00, 0x2D, 0xFF, 0xE9, 0xD3, 0x00, 0x00, 0x00, 0x57, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0xD5, 0xCE, 0x01, 0x0D, 0xC0, 0x30, 0x10, 0x80, 0x40, 0x8A, 0x90, 0x97, 0x55, 0x91, 0x53, 0x32, 0x59, 0x15, 0xB1, 0x34, 0x0B, 0x27, 0x80, 0xB0, 0xDE, 0x19, 0x6E, 0xDA, 0x3C, 0x57, 0xFB, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0x12, 0x27, 0x71, 0xFE, 0x3D, 0xF0, 0xD5, 0x01, 0x5B, 0xEB, 0x02, 0x44, 0x38, 0xC2, 0xB0, 0x2E, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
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
    let capture = dir.join("verb-args.txt");
    let verb_first = Command::new(binary())
        .args([
            "ask",
            &format!("assess {} for clipping", image.display()),
        ])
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
fn panel_roles_are_passed_to_each_panel() {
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
    assert!(text.contains("## panel 2/2"), "{text}");
    let seen = fs::read_to_string(&capture).expect("capture");
    assert!(seen.contains("This panel's role: dissolve"), "{seen}");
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
    assert!(seen.contains("region of interest is [0, 0, 1, 1]"), "{seen}");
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
    assert!(text.contains("image assessment needs llama.cpp and Gemma-4-12B"), "{text}");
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
    assert!(
        text.contains("supports .jpg, .jpeg, .png, .mp4, and .webm"),
        "{text}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn panels_split_a_contact_sheet() {
    let (dir, _image, model, mmproj) = fixture("panels");
    let image = dir.join("sheet.png");
    fs::write(&image, PANELS).expect("image");
    let capture = dir.join("panel-args.txt");
    let output = Command::new(binary())
        .args([
            "ask",
            &format!("assess {}", image.display()),
            "--panels",
            "2",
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
    assert!(text.contains("panels: 2 (32x32)"), "{text}");
    assert!(text.contains("## panel 1/2 (32x32)"), "{text}");
    assert!(text.contains("## panel 2/2 (32x32)"), "{text}");
    assert!(text.matches("A test scene").count() >= 2, "{text}");
    let seen = fs::read_to_string(&capture).expect("capture");
    assert!(seen.contains("panel-1.png"), "{seen}");
    assert!(seen.contains("panel-2.png"), "{seen}");
    assert!(seen.contains("coordinates are relative to this panel"), "{seen}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_panel_comparison_is_refused_by_name() {
    let (dir, _image, model, mmproj) = fixture("panel-compare");
    let image = dir.join("sheet.png");
    fs::write(&image, PANELS).expect("image");
    for question in [
        "compare the two panels",
        "Are these the same place?",
        "Do the two crops match?",
        "How do they contrast?",
    ] {
        let output = Command::new(binary())
            .args([
                "ask",
                &format!("assess {} {question}", image.display()),
                "--panels",
                "2",
            ])
            .env("RHEO_VISION_SERVER", "0")
            .env("RHEO_VISION_BIN", dir.join("vision.sh"))
            .env("RHEO_VISION_MODEL", &model)
            .env("RHEO_VISION_MMPROJ", &mmproj)
            .output()
            .expect("assess");
        let text = String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(3), "{question}: {text}");
        assert!(
            text.contains("a pairwise comparison is not supported"),
            "{question}: {text}"
        );
    }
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
fn more_than_two_panels_is_refused() {
    let (dir, image, model, mmproj) = fixture("too-many-panels");
    for panels in ["3", "2x2"] {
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
            text.contains("one or two frames max per request"),
            "{panels}: {text}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}


#[test]
fn a_composite_of_more_than_two_frames_is_refused() {
    let (dir, _image, model, mmproj) = fixture("composite");
    let panels = dir.join("panels.png");
    fs::write(&panels, PANELS).expect("panels");
    let grid = dir.join("grid.png");
    let tiled = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(&panels)
        .args([
            "-vf",
            "tile=2x2",
            "-frames:v",
            "1",
        ])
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
    assert!(
        text.contains("one or two frames max per request"),
        "{text}"
    );
    assert!(text.contains("composite"), "{text}");
    let _ = fs::remove_dir_all(&dir);
}
