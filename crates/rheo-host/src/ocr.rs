//! Shared image OCR: one Tesseract helper for PDF pages and HUD/frame captures.

use crate::learn::{normalize_text, ocr_noise_reason};
use rheo_code::test_plan::OcrObservation;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OcrOptions {
    pub lang: String,
    pub psm: u8,
}

impl Default for OcrOptions {
    fn default() -> Self {
        Self {
            lang: "eng".to_string(),
            psm: 3,
        }
    }
}

impl OcrOptions {
    pub fn hud() -> Self {
        Self {
            lang: "eng".to_string(),
            psm: 11,
        }
    }
}

/// Resolve the shared helper: explicit env, sibling of `RHEO_PDF_SCRIPT`,
/// current `scripts/`, then the repository path beside this crate.
pub fn default_script() -> PathBuf {
    if let Some(path) = std::env::var_os("RHEO_OCR_SCRIPT") {
        return PathBuf::from(path);
    }
    if let Some(pdf) = std::env::var_os("RHEO_PDF_SCRIPT") {
        let sibling = PathBuf::from(&pdf).with_file_name("ocr-image.sh");
        if sibling.is_file() {
            return sibling;
        }
    }
    let local = PathBuf::from("scripts/ocr-image.sh");
    if local.is_file() {
        return local;
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scripts/ocr-image.sh")
}

/// OCR one image through the shared helper and normalize the result.
pub fn read_image(image: &Path, options: &OcrOptions) -> Result<OcrObservation, String> {
    read_image_with(&default_script(), image, options)
}

pub fn read_image_with(
    script: &Path,
    image: &Path,
    options: &OcrOptions,
) -> Result<OcrObservation, String> {
    if !script.is_file() {
        return Err(format!(
            "OCR helper not found: {} (set RHEO_OCR_SCRIPT)",
            script.display()
        ));
    }
    if !image.is_file() {
        return Err(format!("OCR image not found: {}", image.display()));
    }
    let output = Command::new("bash")
        .arg(script)
        .arg("--lang")
        .arg(&options.lang)
        .arg("--psm")
        .arg(options.psm.to_string())
        .arg(image)
        .output()
        .map_err(|error| format!("ocr-image.sh: {error}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let reason = stderr.trim();
        return Err(if reason.is_empty() {
            format!("ocr-image.sh failed with {}", output.status)
        } else {
            reason.to_string()
        });
    }
    let raw_text = String::from_utf8_lossy(&output.stdout).into_owned();
    Ok(observation(options, raw_text))
}

pub fn observation(options: &OcrOptions, raw_text: String) -> OcrObservation {
    let normalized = normalize_text(&raw_text);
    let normalized_text = normalized
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let noise_lines = normalized
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            ocr_noise_reason(trimmed).map(|reason| format!("{reason}: {trimmed}"))
        })
        .collect();
    OcrObservation {
        engine: "tesseract".to_string(),
        lang: options.lang.clone(),
        psm: options.psm,
        raw_text,
        normalized_text,
        noise_lines,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn have(program: &str) -> bool {
        Command::new(program).arg("--version").output().is_ok()
    }

    #[test]
    fn missing_image_refuses() {
        let error = read_image(Path::new("/definitely/missing.png"), &OcrOptions::hud())
            .expect_err("missing image");
        assert!(error.contains("OCR image not found"), "{error}");
    }

    #[test]
    fn shared_helper_reads_a_hud_image() {
        if !have("tesseract") || !have("convert") {
            eprintln!("skip: tesseract or ImageMagick convert unavailable");
            return;
        }
        let dir = std::env::temp_dir().join(format!("rheo-ocr-hud-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let image = dir.join("hud.png");
        let made = Command::new("convert")
            .args([
                "-size",
                "360x90",
                "xc:black",
                "-fill",
                "white",
                "-pointsize",
                "44",
                "-gravity",
                "center",
                "-annotate",
                "0",
                "SCORE 42",
            ])
            .arg(&image)
            .output()
            .expect("convert");
        assert!(
            made.status.success(),
            "convert: {}",
            String::from_utf8_lossy(&made.stderr)
        );
        let obs = read_image(&image, &OcrOptions::hud()).expect("ocr hud");
        assert_eq!(obs.engine, "tesseract");
        assert_eq!(obs.psm, 11);
        assert!(
            obs.normalized_text.contains("SCORE 42"),
            "normalized: {:?} raw: {:?}",
            obs.normalized_text,
            obs.raw_text
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
