//! One definition of the read-side ledger helpers: TSV field escaping, row
//! reading, a manifest map, hex-hash parsing, and a slug.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// Flatten tabs and newlines so a value stays one TSV field.
pub(crate) fn clean(text: &str) -> String {
    text.replace(['\t', '\n'], " ")
}

/// Escape a value for a quoted JSON/TSV cell.
pub(crate) fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Encode a cell so tabs and newlines survive a TSV round trip. The reader's
/// claims and sentences can span lines; a flattened cell is a different render.
pub(crate) fn encode_cell(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

/// The inverse of `encode_cell`. An unknown escape is kept verbatim.
pub(crate) fn decode_cell(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

/// Read a TSV file, skipping blank and comment lines.
pub(crate) fn tsv(path: PathBuf) -> Result<Vec<Vec<String>>, String> {
    let input =
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(input
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split('\t').map(str::to_string).collect())
        .collect())
}

/// A two-column TSV as a map.
pub(crate) fn manifest(path: PathBuf) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for line in tsv(path)? {
        if line.len() == 2 {
            out.insert(line[0].clone(), line[1].clone());
        }
    }
    Ok(out)
}

/// A manifest value parsed as a hex hash.
pub(crate) fn parse_hash(manifest: &BTreeMap<String, String>, key: &str) -> Result<u64, String> {
    let value = manifest
        .get(key)
        .ok_or_else(|| format!("manifest: missing {key}"))?;
    u64::from_str_radix(value, 16).map_err(|_| format!("manifest: invalid {key}"))
}

/// A lowercase underscore slug.
pub(crate) fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut last = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last = false;
        } else if !last {
            out.push('_');
            last = true;
        }
    }
    out.trim_matches('_').to_string()
}

#[cfg(test)]
mod tests {
    use super::{decode_cell, encode_cell};

    #[test]
    fn a_tab_and_a_newline_survive_one_tsv_round_trip() {
        let text = "first line\nsecond\tcolumn\\end";
        let encoded = encode_cell(text);
        assert!(!encoded.contains('\n'));
        assert!(!encoded.contains('\t'));
        assert_eq!(decode_cell(&encoded), text);
    }
}
