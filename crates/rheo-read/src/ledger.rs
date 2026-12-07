//! One definition of the read-side ledger helpers: TSV field escaping, row
//! reading, a manifest map, hex-hash parsing, and a slug.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// Flatten tabs and newlines so a value stays one TSV field. A hyphen at
/// a line end is a wrap, not a word boundary (`organ-\nisms` is one word):
/// join it before flattening, the same convention as `split_words` and
/// the support normalize, so a cleaned sentence still contains the words
/// its claims were tokenized from.
pub(crate) fn clean(text: &str) -> String {
    text.replace("-\r\n", "")
        .replace("-\n", "")
        .replace(['\t', '\n'], " ")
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

/// Read a TSV file, skipping blank and comment lines. Large files split
/// their rows into contiguous chunks parsed in parallel; chunk order is
/// preserved, so the rows are identical to the sequential read.
pub(crate) fn tsv(path: PathBuf) -> Result<Vec<Vec<String>>, String> {
    let input =
        fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let lines: Vec<&str> = input
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let threads = rheo_effect::max_threads();
    if threads <= 1 || input.len() < 256 * 1024 {
        return Ok(lines
            .iter()
            .map(|line| line.split('\t').map(str::to_string).collect())
            .collect());
    }
    let effective = threads.min(lines.len().max(1));
    let chunk = lines.len().div_ceil(effective);
    let mut parts: Vec<Vec<Vec<String>>> = Vec::new();
    std::thread::scope(|scope| {
        let mut handles = Vec::new();
        for piece in lines.chunks(chunk) {
            handles.push(scope.spawn(move || {
                piece
                    .iter()
                    .map(|line| line.split('\t').map(str::to_string).collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            }));
        }
        for handle in handles {
            parts.push(handle.join().expect("tsv worker"));
        }
    });
    Ok(parts.concat())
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
    fn clean_joins_a_wrap_hyphen_before_flattening() {
        assert_eq!(
            super::clean("pathogenic organ-\nisms, or their\ttoxins\n"),
            "pathogenic organisms, or their toxins "
        );
    }

    #[test]
    fn a_tab_and_a_newline_survive_one_tsv_round_trip() {
        let text = "first line\nsecond\tcolumn\\end";
        let encoded = encode_cell(text);
        assert!(!encoded.contains('\n'));
        assert!(!encoded.contains('\t'));
        assert_eq!(decode_cell(&encoded), text);
    }
}
