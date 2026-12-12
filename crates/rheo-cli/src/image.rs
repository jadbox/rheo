//! Local image assessment: an advisory tool, not an engine act.
//!
//! The engine does not read pixels. A local Qwen3VL model (through
//! `llama-mtmd-cli`) describes the image; the text is a hypothesis, never an
//! attested claim. JPG and PNG only.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const DEFAULT_MODEL: &str =
    "/mnt/storage/models/llama.cpp/Qwen3VL-8B-Instruct-Q4_K_M.gguf";
const DEFAULT_MMPROJ: &str =
    "/mnt/storage/models/llama.cpp/mmproj-Qwen3VL-8B-Instruct-Q8_0.gguf";
const DEFAULT_TIMEOUT: u64 = 180;

const PROMPT: &str = "You are a careful visual scene analyst. Assess this image for a general reader.

1. OVERALL: What kind of image is it (screenshot, photograph, 3D render, UI capture, document)? Describe the setting, composition, and the overall visual impression in 2-4 sentences.

2. OBJECTS: List every distinct object, person, creature, text block, UI element, or region you can identify. For each, give a short description and an approximate pixel bounding box [x1, y1, x2, y2] when you can.

3. ODDITIES: Report anything that looks wrong or notable: rendering artifacts, broken layout, clipping, missing or duplicated elements, inconsistent lighting or shadows, unreadable or corrupted text, aliasing, impossible geometry, watermarks or logos. If none, say \"clean\" and note incidental overlays.

Be concrete and do not invent detail. Mark uncertain identifications as uncertain. Do not transcribe long text; summarize it.";

/// `rheo ask "assess image.jpg"` and `rheo ask image.png "inspect this"`.
pub(crate) fn maybe_image_prompt(args: &[String]) -> Result<Option<ExitCode>, String> {
    let json = args.iter().any(|arg| arg == "--json");
    let timeout = timeout_seconds(args);
    let root = args
        .windows(2)
        .find(|pair| pair[0] == "--root")
        .map(|pair| PathBuf::from(&pair[1]));
    // Verb-first: `assess <path>` or `inspect <path>`.
    for arg in args {
        let trimmed = arg.trim();
        let lower = trimmed.to_lowercase();
        for verb in ["assess ", "inspect "] {
            if !lower.starts_with(verb) {
                continue;
            }
            let path = trimmed[verb.len()..]
                .trim()
                .trim_matches('"')
                .trim_matches('\'');
            if path.is_empty() {
                continue;
            }
            if has_image_extension(path) {
                return run(path, root.as_deref(), json, timeout).map(Some);
            }
            // An existing non-image after the verb is a named refusal, not a
            // prose fall-through: the user asked for an image assessment.
            if Path::new(path).is_file() {
                return Err(format!(
                    "`{}` supports .jpg and .png; `{path}` is not an image",
                    verb.trim()
                ));
            }
        }
    }
    // Source-first: an image positional plus a verb in the question.
    let image = args.iter().find(|arg| {
        let path = arg.trim().trim_matches('"');
        has_image_extension(path)
    });
    let verb = args.iter().any(|arg| {
        let lower = arg.trim().to_lowercase();
        lower == "assess"
            || lower == "inspect"
            || lower.starts_with("assess ")
            || lower.starts_with("inspect ")
    });
    if let Some(image) = image
        && verb
    {
        return run(image.trim(), root.as_deref(), json, timeout).map(Some);
    }
    Ok(None)
}

fn has_image_extension(path: &str) -> bool {
    matches!(
        Path::new(path)
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("jpg" | "jpeg" | "png")
    )
}

fn timeout_seconds(args: &[String]) -> u64 {
    if let Some(at) = args.iter().position(|arg| arg == "--timeout")
        && let Some(value) = args.get(at + 1)
        && let Ok(seconds) = value.parse::<u64>()
        && seconds > 0
    {
        return seconds;
    }
    std::env::var("RHEO_VISION_TIMEOUT")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .unwrap_or(DEFAULT_TIMEOUT)
}

fn command_exists(program: &str) -> bool {
    if program.contains('/') {
        return Path::new(program).is_file();
    }
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| dir.join(program).is_file())
    })
}

struct Vision {
    bin: String,
    model: PathBuf,
    mmproj: PathBuf,
}

fn vision() -> Result<Vision, String> {
    let bin = std::env::var("RHEO_VISION_BIN").unwrap_or_else(|_| "llama-mtmd-cli".to_string());
    let model = std::env::var("RHEO_VISION_MODEL")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_MODEL));
    let mmproj = std::env::var("RHEO_VISION_MMPROJ")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(DEFAULT_MMPROJ));
    let mut missing = Vec::new();
    if !command_exists(&bin) {
        missing.push(format!(
            "binary `{bin}` (install llama.cpp, or set RHEO_VISION_BIN)"
        ));
    }
    if !model.is_file() {
        missing.push(format!(
            "model `{}` (set RHEO_VISION_MODEL; Qwen3VL-8B-Instruct Q4_K_M)",
            model.display()
        ));
    }
    if !mmproj.is_file() {
        missing.push(format!(
            "mmproj `{}` (set RHEO_VISION_MMPROJ; the matching Qwen3VL projector)",
            mmproj.display()
        ));
    }
    if !missing.is_empty() {
        return Err(format!(
            "image assessment needs llama.cpp and Qwen3VL:\n  missing {}",
            missing.join("\n  missing ")
        ));
    }
    Ok(Vision { bin, model, mmproj })
}

fn run(
    path: &str,
    root: Option<&Path>,
    json: bool,
    timeout: u64,
) -> Result<ExitCode, String> {
    let mut file = PathBuf::from(path);
    if !file.is_file() {
        let Some(root) = root else {
            return Err(format!("image not found: {path}"));
        };
        let candidate = root.join(path);
        if !candidate.is_file() {
            return Err(format!("image not found: {path} (or under {})", root.display()));
        }
        file = candidate;
    }
    let shown = file.display().to_string();
    let vision = vision()?;
    let bytes = std::fs::read(&file).map_err(|error| format!("{shown}: {error}"))?;
    let dimensions = dimensions(&bytes);
    let size = dimensions
        .map(|(width, height)| {
            format!("Image size: {width}x{height} (width={width}px, height={height}px).\n\n")
        })
        .unwrap_or_default();
    let prompt = format!("{size}{PROMPT}");
    let arguments = vec![
        "-m".to_string(),
        vision.model.display().to_string(),
        "--mmproj".to_string(),
        vision.mmproj.display().to_string(),
        "--image".to_string(),
        shown.clone(),
        "-p".to_string(),
        prompt,
        "-n".to_string(),
        "1024".to_string(),
        "--temp".to_string(),
        "0.1".to_string(),
        "-ngl".to_string(),
        "999".to_string(),
        "-fa".to_string(),
        "on".to_string(),
        "--image-min-tokens".to_string(),
        "1024".to_string(),
        "-c".to_string(),
        "32768".to_string(),
    ];
    let mut command = if timeout > 0 && command_exists("timeout") {
        let mut command = Command::new("timeout");
        command.args([
            "--signal=TERM",
            "--kill-after=5",
            &timeout.to_string(),
            &vision.bin,
        ]);
        command.args(&arguments);
        command
    } else {
        let mut command = Command::new(&vision.bin);
        command.args(&arguments);
        command
    };
    let output = command
        .output()
        .map_err(|error| format!("{}: {error}", vision.bin))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let assessment = stdout.trim();
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail = stderr
            .lines()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        let reason = if output.status.code() == Some(124) {
            format!("timed out after {timeout}s")
        } else {
            format!("exit {}", output.status)
        };
        return Err(format!(
            "the vision model failed ({reason}){}",
            if tail.is_empty() {
                String::new()
            } else {
                format!(":\n{tail}")
            }
        ));
    }
    if assessment.is_empty() {
        return Err("the vision model returned no text".to_string());
    }
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "status": "assessed",
                "image": shown,
                "width": dimensions.map(|(width, _)| width),
                "height": dimensions.map(|(_, height)| height),
                "model": "Qwen3VL-8B",
                "runtime": "llama.cpp",
                "advisory": true,
                "assessment": assessment,
            }))
            .map_err(|error| format!("image: {error}"))?
        );
    } else {
        match dimensions {
            Some((width, height)) => println!("image: {shown} ({width}x{height})"),
            None => println!("image: {shown}"),
        }
        println!(
            "model: Qwen3VL-8B via llama.cpp (local; advisory, not attested; boxes are estimates)"
        );
        println!();
        println!("{assessment}");
    }
    Ok(ExitCode::SUCCESS)
}

/// PNG or JPEG dimensions from the header; a named image with an unreadable
/// header is still assessed (the model can read it), just without a size line.
fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    png_size(bytes).or_else(|| jpeg_size(bytes))
}

fn png_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() >= 24
        && &bytes[..8] == b"\x89PNG\r\n\x1a\n"
        && &bytes[12..16] == b"IHDR"
    {
        let width = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
        let height = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
        return Some((width, height));
    }
    None
}

fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let mut at = 2usize;
    while at + 9 < bytes.len() {
        if bytes[at] != 0xFF {
            at += 1;
            continue;
        }
        let marker = bytes[at + 1];
        if (0xD0..=0xD9).contains(&marker) || marker == 0x01 {
            at += 2;
            continue;
        }
        let length = u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]) as usize;
        if matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        ) {
            let height = u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]) as u32;
            let width = u16::from_be_bytes([bytes[at + 7], bytes[at + 8]]) as u32;
            return Some((width, height));
        }
        at += 2 + length;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_dimensions_are_read_from_the_header() {
        let bytes = [
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, b'I', b'H', b'D',
            b'R', 0, 0, 0, 7, 0, 0, 0, 5,
        ];
        assert_eq!(dimensions(&bytes), Some((7, 5)));
    }

    #[test]
    fn jpeg_dimensions_are_read_from_sof() {
        let bytes = [
            0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 0x05, 0x00, 0x07, 0x03,
        ];
        assert_eq!(dimensions(&bytes), Some((7, 5)));
    }
}
