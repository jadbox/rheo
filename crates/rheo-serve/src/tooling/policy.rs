//! The external-call policy. A URL, a path, and a content class are checked
//! before a tool executes; the result is labelled `External`, never `Observed`.

use std::net::{IpAddr, Ipv4Addr};
use std::path::{Component, Path, PathBuf};

/// The content class a tool may write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    Text,
    Binary,
}

/// Only `http`/`https` to a public host. A loopback, private, link-local, or
/// metadata address refuses by name.
pub fn guard_url(url: &str) -> Result<(), String> {
    let url = url.trim();
    if url.is_empty() {
        return Err("url: empty".to_string());
    }
    if url.chars().any(char::is_whitespace) {
        return Err("url: contains whitespace".to_string());
    }
    let Some((scheme, rest)) = url.split_once("://") else {
        return Err("url_scheme: a URL needs http or https".to_string());
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return Err(format!("url_scheme: `{scheme}` is not http or https"));
    }
    let mut authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if let Some((_, host)) = authority.rsplit_once('@') {
        authority = host;
    }
    let host = if let Some(rest) = authority.strip_prefix('[') {
        let Some(end) = rest.find(']') else {
            return Err("url: an IPv6 literal is not closed".to_string());
        };
        &rest[..end]
    } else {
        authority.split(':').next().unwrap_or_default()
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return Err("url: missing host".to_string());
    }
    if host == "localhost" || host.ends_with(".localhost") {
        return Err(format!("private_url: `{host}` is local"));
    }
    if let Ok(address) = host.parse::<IpAddr>() {
        return guard_ip(address);
    }
    // A decimal IPv4 literal (`2130706433`) is still an address.
    if host.chars().all(|ch| ch.is_ascii_digit())
        && let Ok(value) = host.parse::<u32>()
    {
        return guard_ip(IpAddr::V4(Ipv4Addr::from(value)));
    }
    Ok(())
}

fn guard_ip(address: IpAddr) -> Result<(), String> {
    let private = match address {
        IpAddr::V4(address) => {
            address.is_loopback()
                || address.is_private()
                || address.is_link_local()
                || address.is_unspecified()
                || address.is_multicast()
                || address.is_broadcast()
        }
        IpAddr::V6(address) => {
            address.is_loopback()
                || address.is_unspecified()
                || address.is_multicast()
                || address.segments()[0] & 0xfe00 == 0xfc00
                || address.segments()[0] & 0xffc0 == 0xfe80
                || address
                    .to_ipv4_mapped()
                    .is_some_and(|mapped| guard_ip(IpAddr::V4(mapped)).is_err())
        }
    };
    if private {
        Err(format!("private_url: `{address}` is not a public address"))
    } else {
        Ok(())
    }
}

/// Canonicalize a path under `root`; a `..` or an escaping symlink refuses.
pub fn guard_path(root: &Path, path: &Path) -> Result<PathBuf, String> {
    let root = root
        .canonicalize()
        .map_err(|error| format!("root: {}: {error}", root.display()))?;
    let relative = safe_relative(path)?;
    let target = root.join(&relative);
    let parent = target
        .parent()
        .ok_or_else(|| format!("path: {} has no parent", target.display()))?
        .canonicalize()
        .map_err(|error| format!("path: {}: {error}", target.display()))?;
    if !parent.starts_with(&root) {
        return Err(format!("path_escape: {} escapes the root", path.display()));
    }
    if target.exists() {
        let existing = target
            .canonicalize()
            .map_err(|error| format!("path: {}: {error}", target.display()))?;
        if !existing.starts_with(&root) {
            return Err(format!("path_escape: {} escapes the root", path.display()));
        }
    }
    Ok(target)
}

fn safe_relative(path: &Path) -> Result<PathBuf, String> {
    if path.is_absolute() {
        return Err(format!("path_escape: {} is absolute", path.display()));
    }
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(value) => out.push(value),
            Component::CurDir => {}
            _ => {
                return Err(format!(
                    "path_escape: {} must stay inside the root",
                    path.display()
                ));
            }
        }
    }
    if out.as_os_str().is_empty() {
        return Err("path: empty".to_string());
    }
    Ok(out)
}

/// UTF-8 with no NUL is text; everything else is binary.
pub fn classify(bytes: &[u8]) -> Content {
    if bytes.contains(&0) || std::str::from_utf8(bytes).is_err() {
        Content::Binary
    } else {
        Content::Text
    }
}

/// Never write text as an image. A known image extension requires binary
/// content; a text document requires text.
pub fn guard_content(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let content = classify(bytes);
    let image = matches!(
        extension.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "avif"
    );
    if image && content == Content::Text {
        return Err(format!(
            "content_mismatch: text content is not a `{extension}`"
        ));
    }
    let text = matches!(
        extension.as_str(),
        "txt" | "md" | "rhl" | "rheom" | "rs" | "ts" | "tsx" | "py" | "json" | "toml"
    );
    if text && content == Content::Binary {
        return Err(format!(
            "content_mismatch: binary content is not a `{extension}`"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn public_http_urls_pass() {
        assert!(guard_url("https://example.com/a?b=1").is_ok());
        assert!(guard_url("HTTP://example.com").is_ok());
        assert!(guard_url("https://[2606:4700::1111]/").is_ok());
    }

    #[test]
    fn local_and_private_urls_refuse_by_name() {
        for url in [
            "file:///etc/passwd",
            "ftp://example.com",
            "http://localhost/",
            "http://127.0.0.1/",
            "http://10.0.0.1/",
            "http://192.168.1.1/",
            "http://169.254.169.254/latest/meta-data",
            "http://[::1]/",
            "http://[fe80::1]/",
            "http://2130706433/",
        ] {
            let error = guard_url(url).unwrap_err();
            assert!(
                error.starts_with("private_url") || error.starts_with("url_scheme"),
                "{url}: {error}"
            );
        }
    }

    #[test]
    fn a_path_cannot_escape_its_root() {
        let root = std::env::temp_dir().join(format!(
            "rheo-policy-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).expect("root");
        fs::write(root.join("ok.txt"), "hello").expect("file");
        assert!(guard_path(&root, Path::new("ok.txt")).is_ok());
        for path in ["../x", "/etc/passwd", "", "a/../../x"] {
            assert!(guard_path(&root, Path::new(path)).is_err(), "{path}");
        }
        #[cfg(unix)]
        {
            let outside = root.with_extension("outside");
            fs::write(&outside, "secret").expect("outside");
            std::os::unix::fs::symlink(&outside, root.join("link")).expect("symlink");
            let error = guard_path(&root, Path::new("link")).unwrap_err();
            assert!(error.contains("path_escape"), "{error}");
            let _ = fs::remove_file(&outside);
        }
        fs::remove_dir_all(&root).expect("cleanup");
    }

    #[test]
    fn text_cannot_be_written_as_an_image() {
        assert_eq!(classify(b"hello"), Content::Text);
        assert_eq!(classify(&[0x89, b'P', b'N', b'G', 0]), Content::Binary);
        assert!(guard_content(Path::new("a.png"), b"hello").is_err());
        assert!(guard_content(Path::new("a.png"), &[0x89, b'P', b'N', b'G']).is_ok());
        assert!(guard_content(Path::new("a.md"), b"hello").is_ok());
        assert!(guard_content(Path::new("a.md"), &[0xff, 0x00]).is_err());
    }
}
