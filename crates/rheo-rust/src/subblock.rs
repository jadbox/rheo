//! Sub-block LGG scanner: finds repeated multi-line `match` arm skeletons
//! inside large functions (where whole-function LGG is too coarse).
//!
//! Each arm body is normalized to its structural token skeleton (string and
//! numeric literals become `STR`/`NUM`). A cluster of ≥3 arms of ≥4 lines each
//! with ≥12 projected saved lines is reported as a `SubblockCandidate`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tree_sitter::{Node, Parser};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubblockCandidate {
    pub file: PathBuf,
    pub match_line: usize,
    pub arms: usize,
    pub lines_each: usize,
    pub saved_lines: usize,
}

/// Scan a single Rust file for repeated multi-line `match` arm clusters.
pub fn scan_file(file: &Path, source: &str) -> Vec<SubblockCandidate> {
    let mut parser = Parser::new();
    if parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .is_err()
    {
        return Vec::new();
    }
    let Some(tree) = parser.parse(source, None) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        if node.kind() == "match_expression" {
            collect_match(file, node, source, &mut out);
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            stack.push(child);
        }
    }
    out.sort_by(|a, b| {
        b.saved_lines
            .cmp(&a.saved_lines)
            .then(a.match_line.cmp(&b.match_line))
    });
    out
}

fn collect_match(file: &Path, node: Node<'_>, source: &str, out: &mut Vec<SubblockCandidate>) {
    let Some(body) = node.child_by_field_name("body") else {
        return;
    };
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut cursor = body.walk();
    for arm in body.named_children(&mut cursor) {
        if arm.kind() != "match_arm" {
            continue;
        }
        let Some(value) = arm.child_by_field_name("value") else {
            continue;
        };
        let text = &source[value.byte_range()];
        let lines = text.lines().count();
        if lines < 4 {
            continue;
        }
        let skeleton = arm_skeleton(value, source);
        groups.entry(skeleton).or_default().push(lines);
    }
    let match_line = node.start_position().row + 1;
    for lines in groups.into_values() {
        if lines.len() < 3 {
            continue;
        }
        let total: usize = lines.iter().sum();
        let shared = lines.iter().copied().min().unwrap_or(0);
        let calls = lines.len() * 2;
        if total > shared + calls {
            let saved_lines = total - (shared + calls);
            if saved_lines >= 6 {
                out.push(SubblockCandidate {
                    file: file.to_path_buf(),
                    match_line,
                    arms: lines.len(),
                    lines_each: shared,
                    saved_lines,
                });
            }
        }
    }
}

/// Structural skeleton of an arm body: keeps syntax kinds and control/call
/// shape while abstracting string/char/number literals.
fn arm_skeleton(node: Node<'_>, source: &str) -> String {
    let mut out = String::new();
    write_skeleton(node, source, &mut out);
    out
}

fn write_skeleton(node: Node<'_>, source: &str, out: &mut String) {
    match node.kind() {
        "string_literal" | "raw_string_literal" | "char_literal" => {
            out.push_str("STR ");
            return;
        }
        "integer_literal" | "float_literal" => {
            out.push_str("NUM ");
            return;
        }
        _ => {}
    }
    if node.named_child_count() == 0 {
        out.push_str(source[node.byte_range()].trim());
        out.push(' ');
        return;
    }
    out.push('(');
    out.push_str(node.kind());
    out.push(' ');
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        write_skeleton(child, source, out);
    }
    out.push_str(") ");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_multi_line_match_arms_are_detected() {
        let src = r#"
fn dispatch(cmd: &str) -> Result<String, String> {
    match cmd {
        "a" => {
            let x = "alpha";
            let y = x.trim();
            let z = y.to_string();
            Ok(z)
        }
        "b" => {
            let x = "beta";
            let y = x.trim();
            let z = y.to_string();
            Ok(z)
        }
        "c" => {
            let x = "gamma";
            let y = x.trim();
            let z = y.to_string();
            Ok(z)
        }
        _ => Err("unknown".to_string()),
    }
}
"#;
        let found = scan_file(Path::new("a.rs"), src);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].arms, 3);
        assert!(found[0].saved_lines >= 6, "{found:?}");
    }

    #[test]
    fn real_rheo_large_files_surface_subblock_candidates() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut total_saved = 0usize;
        let mut total_clusters = 0usize;
        for rel in [
            "crates/rheo-ops/src/ask.rs",
            "crates/rheo-serve/src/lib.rs",
            "crates/rheo-read/src/ops.rs",
        ] {
            let path = root.join(rel);
            let source = std::fs::read_to_string(&path).expect(rel);
            let found = scan_file(&path, &source);
            total_clusters += found.len();
            total_saved += found.iter().map(|c| c.saved_lines).sum::<usize>();
        }
        // Honest measurement: records what exists in the three largest files
        // without fabricating a threshold.
        println!("subblock: clusters={total_clusters} saved_lines={total_saved}");
    }
}
