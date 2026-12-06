//! A binary-safe download: the agent fetches the bytes, Rheo validates the URL,
//! the size, and the content/extension pair, writes under the root, and
//! re-reads the file to verify the hash. Nothing is written on a refusal.

use crate::policy::{guard_content, guard_path, guard_url};
use std::path::{Path, PathBuf};

/// The largest download this chain accepts.
pub const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub detail: String,
}

impl Refusal {
    fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.detail)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub url: String,
    pub file: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub url: String,
    pub file: String,
    pub path: PathBuf,
    pub bytes: usize,
    pub hash: u64,
}

impl Written {
    /// The one envelope for a download: `External` bytes, the file, size, hash.
    pub fn envelope(&self) -> String {
        rheo_effect::Envelope::rows(
            Some(self.file.clone()),
            rheo_effect::Basis::External {
                tool: "download".to_string(),
                uri: Some(self.url.clone()),
            },
            vec![
                rheo_effect::row("written", self.file.clone()),
                rheo_effect::row("bytes", self.bytes.to_string()),
                rheo_effect::row("sha", format!("{:016x}", self.hash)),
            ],
        )
        .render()
    }

    pub fn describe(&self) -> String {
        format!(
            "written: {} ({} bytes, sha {:016x})",
            self.file, self.bytes, self.hash
        )
    }
}

/// Validate a fetched body before any write.
pub fn prepare(url: &str, file: &str, content: &str) -> Result<Download, Refusal> {
    guard_url(url).map_err(refusal)?;
    let bytes = content.as_bytes().to_vec();
    if bytes.len() > MAX_BYTES {
        return Err(Refusal::new(
            "too_large",
            format!("{} bytes exceeds the {MAX_BYTES}-byte cap", bytes.len()),
        ));
    }
    guard_content(Path::new(file), &bytes).map_err(refusal)?;
    Ok(Download {
        url: url.to_string(),
        file: file.to_string(),
        bytes,
    })
}

/// Write under the root and verify by re-reading the bytes.
pub fn write(root: &Path, download: &Download) -> Result<Written, Refusal> {
    let path = guard_path(root, Path::new(&download.file)).map_err(refusal)?;
    std::fs::write(&path, &download.bytes)
        .map_err(|error| Refusal::new("write", format!("{}: {error}", path.display())))?;
    let current = std::fs::read(&path)
        .map_err(|error| Refusal::new("verify", format!("{}: {error}", path.display())))?;
    let hash = fnv(&download.bytes);
    if current != download.bytes || fnv(&current) != hash {
        return Err(Refusal::new(
            "verify",
            format!("{} does not match the fetched bytes", download.file),
        ));
    }
    Ok(Written {
        url: download.url.clone(),
        file: download.file.clone(),
        path,
        bytes: download.bytes.len(),
        hash,
    })
}

/// Strip the policy's own `code: ` prefix so the CLI prints it once.
fn refusal(reason: String) -> Refusal {
    let code = code(&reason);
    let prefix = format!("{code}: ");
    Refusal {
        code,
        detail: reason.strip_prefix(&prefix).unwrap_or(&reason).to_string(),
    }
}

fn code(reason: &str) -> &'static str {
    for code in [
        "private_url",
        "url_scheme",
        "url",
        "content_mismatch",
        "path_escape",
        "path",
    ] {
        if reason.starts_with(code) {
            return code;
        }
    }
    "download"
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_private_url_or_a_content_mismatch_refuses() {
        assert_eq!(
            prepare("http://127.0.0.1/", "a.md", "hello").unwrap_err().code,
            "private_url"
        );
        assert_eq!(
            prepare("https://example.com/a.png", "a.png", "hello")
                .unwrap_err()
                .code,
            "content_mismatch"
        );
    }

    /// 9.3: ten URL/path variants write and verify; text-as-PNG refuses.
    #[test]
    fn ten_url_path_variants_write_and_text_as_png_refuses() {
        let root = std::env::temp_dir().join(format!(
            "rheo-download-ten-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("root");
        let variants = [
            ("txt", "hello"),
            ("md", "# hi"),
            ("rhl", "a(b)."),
            ("rheom", "cert"),
            ("rs", "fn main() {}"),
            ("ts", "const a = 1;"),
            ("tsx", "const a = <b />;"),
            ("py", "print(1)"),
            ("json", "{\"a\":1}"),
            ("toml", "a = 1"),
        ];
        for (index, (extension, content)) in variants.iter().enumerate() {
            let url = format!("https://example.com/{index}/doc.{extension}");
            let file = format!("doc-{index}.{extension}");
            let download = prepare(&url, &file, content).unwrap_or_else(|error| {
                panic!("{extension}: {error}");
            });
            let written = write(&root, &download).expect(extension);
            assert_eq!(written.file, file);
            assert_eq!(
                std::fs::read_to_string(root.join(&file)).expect("read"),
                *content,
                "{extension}"
            );
        }
        assert_eq!(
            prepare("https://example.com/a.png", "a.png", "hello")
                .unwrap_err()
                .code,
            "content_mismatch"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_page_writes_and_verifies() {
        let root = std::env::temp_dir().join(format!("rheo-download-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("root");
        let download = prepare("https://example.com/a.html", "a.html", "<h1>hi</h1>").expect("prep");
        let written = write(&root, &download).expect("write");
        assert_eq!(written.bytes, 11);
        assert_eq!(
            std::fs::read_to_string(root.join("a.html")).expect("read"),
            "<h1>hi</h1>"
        );
        assert!(written.envelope().contains(r#""kind":"external""#));
        let _ = std::fs::remove_dir_all(&root);
    }
}
