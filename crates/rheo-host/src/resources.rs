//! Workspace and global-library resources. Both are read-only views over the
//! same host; the adapters decide whether to expose them.

use crate::{Host, documents::load_document};
use rheo_library as lib;
use rheo_reason::rheom::read_rheom;
use std::fs;
use std::path::{Component, Path, PathBuf};

const MAX_RESOURCES: usize = 1000;
const LIBRARY_URI: &str = "rheo-library:///";
const DOCUMENT_EXTENSIONS: &[&str] = &["rhl", "rheom", "txt", "md", "pdf", "json", "tsv", "lex"];

#[derive(Debug, Clone)]
pub struct Resource {
    pub uri: String,
    pub name: String,
    pub mime: &'static str,
}

#[derive(Debug, Clone)]
pub struct Document {
    pub uri: String,
    pub name: String,
    pub text: String,
    pub mime: &'static str,
}

impl Host {
    pub fn resources(&self) -> Result<Vec<Resource>, String> {
        let mut paths = Vec::new();
        collect_resources(self.root(), self.root(), &mut paths)?;
        paths.sort();
        let mut resources: Vec<Resource> = paths
            .into_iter()
            .map(|relative| Resource {
                uri: resource_uri(&relative),
                mime: mime_type(Path::new(&relative)),
                name: relative,
            })
            .collect();
        if self.library_enabled() {
            resources.extend(self.library_resources()?);
        }
        Ok(resources)
    }

    pub fn read_resource(&self, uri: &str) -> Result<Document, String> {
        if let Some(relative) = uri.strip_prefix(LIBRARY_URI) {
            let relative = decode_uri(relative).ok_or_else(|| "invalid library uri".to_string())?;
            return self.library_document(&relative);
        }
        let relative = uri_path(uri).unwrap_or_else(|| uri.to_string());
        self.document(&relative)
    }

    pub fn document(&self, path: &str) -> Result<Document, String> {
        let path = self.resolve(path, DOCUMENT_EXTENSIONS)?;
        self.document_at_path(&path)
    }

    pub fn document_at_path(&self, path: &Path) -> Result<Document, String> {
        let canonical = path
            .canonicalize()
            .map_err(|error| format!("{}: {error}", path.display()))?;
        if !canonical.starts_with(self.root()) {
            return Err("documents must stay inside the workspace root".to_string());
        }
        let relative = canonical
            .strip_prefix(self.root())
            .unwrap_or(&canonical)
            .display()
            .to_string();
        let text = load_document(
            &canonical.to_string_lossy(),
            Some(self.cache_dir()),
            &self.pdf_script,
            false,
        )?;
        Ok(Document {
            uri: resource_uri(&relative),
            mime: mime_type(&canonical),
            name: relative,
            text,
        })
    }

    pub fn check(&self, path: &str) -> Result<(), String> {
        let path = self.resolve(path, &["rheom"])?;
        let text =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        read_rheom(&text).map_err(|error| error.to_string())?;
        Ok(())
    }

    fn resolve(&self, path: &str, extensions: &[&str]) -> Result<PathBuf, String> {
        let relative = Path::new(path);
        if relative.is_absolute() {
            return Err("absolute paths are not allowed".to_string());
        }
        for component in relative.components() {
            match component {
                Component::Normal(_) | Component::CurDir => {}
                _ => return Err("paths must stay inside the workspace root".to_string()),
            }
        }
        let candidate = self.root().join(relative);
        let canonical = candidate
            .canonicalize()
            .map_err(|error| format!("{}: {error}", candidate.display()))?;
        if !canonical.starts_with(self.root()) {
            return Err("paths must stay inside the workspace root".to_string());
        }
        allowed_extension(&canonical, extensions)?;
        Ok(canonical)
    }

    pub(crate) fn library_resources(&self) -> Result<Vec<Resource>, String> {
        let mut resources = Vec::new();
        for entry in lib::enumerate()? {
            match entry.kind {
                lib::EntryKind::File => {
                    if lib::entry::supported_extension(&entry.path) {
                        resources.push(library_resource(&entry.name));
                    }
                }
                lib::EntryKind::Folder => {
                    for doc in entry.docs {
                        if lib::entry::supported_extension(&doc.path) {
                            resources.push(library_resource(&doc.relpath));
                        }
                    }
                }
            }
            if resources.len() >= MAX_RESOURCES {
                break;
            }
        }
        resources.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(resources)
    }

    fn library_document(&self, relpath: &str) -> Result<Document, String> {
        if !self.library_enabled() {
            return Err("global library access is disabled".to_string());
        }
        for entry in lib::enumerate()? {
            if entry.kind == lib::EntryKind::File && entry.name == relpath {
                return self.library_document_at(&entry.path, relpath);
            }
            for doc in &entry.docs {
                if doc.relpath == relpath {
                    let path = if doc.is_text {
                        &doc.text_path
                    } else {
                        &doc.path
                    };
                    return self.library_document_at(path, relpath);
                }
            }
        }
        Err(format!("library resource not found: {relpath}"))
    }

    fn library_document_at(&self, path: &Path, relpath: &str) -> Result<Document, String> {
        let text = load_document(
            &path.to_string_lossy(),
            Some(self.cache_dir()),
            &self.pdf_script,
            false,
        )?;
        Ok(Document {
            uri: library_uri(relpath),
            name: format!("library/{relpath}"),
            text,
            mime: "text/plain",
        })
    }
}

fn collect_resources(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    if out.len() >= MAX_RESOURCES {
        return Ok(());
    }
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(Result::ok)
        .collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if out.len() >= MAX_RESOURCES {
            break;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || matches!(name.as_str(), "target" | "node_modules" | "vendor") {
            continue;
        }
        let path = entry.path();
        let file_type = entry.file_type().map_err(|error| error.to_string())?;
        if file_type.is_dir() {
            collect_resources(root, &path, out)?;
        } else if file_type.is_file()
            && allowed_extension(&path, DOCUMENT_EXTENSIONS).is_ok()
            && let Ok(relative) = path.strip_prefix(root)
        {
            out.push(relative.display().to_string());
        }
    }
    Ok(())
}

fn allowed_extension(path: &Path, extensions: &[&str]) -> Result<(), String> {
    let extension = path.extension().and_then(|value| value.to_str());
    if extension.is_some_and(|extension| extensions.contains(&extension)) {
        Ok(())
    } else {
        Err(format!("not an allowed resource: {}", path.display()))
    }
}

pub fn mime_type(path: &Path) -> &'static str {
    match path.extension().and_then(|value| value.to_str()) {
        Some("json") => "application/json",
        Some("pdf") => "application/pdf",
        Some("rhl" | "rheom" | "txt" | "md" | "tsv" | "lex") | None => "text/plain",
        _ => "application/octet-stream",
    }
}

fn resource_uri(relative: &str) -> String {
    format!("rheo:///{}", encode_uri(relative))
}

fn library_resource(relative: &str) -> Resource {
    Resource {
        uri: library_uri(relative),
        name: format!("library/{relative}"),
        mime: "text/plain",
    }
}

fn library_uri(relative: &str) -> String {
    format!("{LIBRARY_URI}{}", encode_uri(relative))
}

fn encode_uri(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn decode_uri(value: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut chars = value.bytes();
    while let Some(byte) = chars.next() {
        if byte == b'%' {
            let hi = chars.next()?;
            let lo = chars.next()?;
            let value = u8::from_str_radix(&format!("{}{}", hi as char, lo as char), 16).ok()?;
            bytes.push(value);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

fn uri_path(uri: &str) -> Option<String> {
    let rest = uri
        .strip_prefix("rheo:///")
        .or_else(|| uri.strip_prefix("rheo://"))?;
    decode_uri(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resource_uris_round_trip() {
        let uri = resource_uri("a b/c.rhl");
        assert_eq!(uri, "rheo:///a%20b/c.rhl");
        assert_eq!(uri_path(&uri).as_deref(), Some("a b/c.rhl"));
    }

    #[test]
    fn a_workspace_resource_is_listed_read_and_checked() {
        let root = std::env::temp_dir().join(format!("rheo-host-res-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("sub/notes.txt"), "body\n").unwrap();
        fs::write(root.join("program.rhl"), "sort a.\n").unwrap();
        fs::write(root.join("bad.rheom"), "not a certificate\n").unwrap();
        let host = Host::new(crate::HostOptions {
            root: root.clone(),
            cache_dir: root.join("cache"),
            pdf_script: root.join("pdf.sh"),
            library: false,
        });
        let resources = host.resources().expect("resources");
        let uris: Vec<&str> = resources.iter().map(|item| item.uri.as_str()).collect();
        assert!(uris.contains(&"rheo:///sub/notes.txt"), "{uris:?}");
        assert!(uris.contains(&"rheo:///program.rhl"), "{uris:?}");
        let document = host.read_resource("rheo:///sub/notes.txt").expect("read");
        assert_eq!(document.text, "body\n");
        assert_eq!(document.name, "sub/notes.txt");
        let direct = host.document("sub/notes.txt").expect("document");
        assert_eq!(direct.text, "body\n");
        assert!(host.check("bad.rheom").is_err());
        assert!(host.document("../escape.txt").is_err());
        let _ = fs::remove_dir_all(&root);
    }
}
