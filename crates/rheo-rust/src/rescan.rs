//! 1-hop interprocedural rescan detector: finds `O(N²)` patterns where a
//! `for`/`while` loop appends to a buffer (`buf.push(...)`) and calls a local
//! helper `f(&buf)` that linearly scans its parameter.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tree_sitter::{Node, Parser};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RescanCandidate {
    pub file: PathBuf,
    pub loop_line: usize,
    pub buffer: String,
    pub callee: String,
}

/// Scan one Rust source file for 1-hop buffer-growth + linear-scan rescans.
pub fn scan_file(file: &Path, source: &str) -> Vec<RescanCandidate> {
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
    let root = tree.root_node();
    let scanners = linear_scanners(root, source);
    if scanners.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if matches!(node.kind(), "for_expression" | "while_expression") {
            let text = &source[node.byte_range()];
            for buf in pushed_buffers(node, source) {
                for callee in &scanners {
                    let needle = format!("{callee}(&{buf})");
                    let needle_plain = format!("{callee}({buf})");
                    if text.contains(&needle) || text.contains(&needle_plain) {
                        out.push(RescanCandidate {
                            file: file.to_path_buf(),
                            loop_line: node.start_position().row + 1,
                            buffer: buf.clone(),
                            callee: callee.clone(),
                        });
                    }
                }
            }
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            stack.push(child);
        }
    }
    out.sort_by(|a, b| a.loop_line.cmp(&b.loop_line).then(a.callee.cmp(&b.callee)));
    out.dedup();
    out
}

/// Local functions whose body performs a linear scan (`.iter()`, `for `, or
/// `.contains(`) over a slice/vec parameter.
fn linear_scanners(root: Node<'_>, source: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == "function_item"
            && let Some(name) = node.child_by_field_name("name")
            && let Some(body) = node.child_by_field_name("body")
        {
            let body_text = &source[body.byte_range()];
            if body_text.contains(".iter()")
                || body_text.contains("for ")
                || body_text.contains(".contains(")
            {
                out.insert(source[name.byte_range()].trim().to_string());
            }
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            stack.push(child);
        }
    }
    out
}

fn pushed_buffers(loop_node: Node<'_>, source: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut stack = vec![loop_node];
    while let Some(node) = stack.pop() {
        if node.kind() == "call_expression"
            && let Some(func) = node.child_by_field_name("function")
            && func.kind() == "field_expression"
            && let Some(field) = func.child_by_field_name("field")
            && &source[field.byte_range()] == "push"
            && let Some(value) = func.child_by_field_name("value")
        {
            let name = source[value.byte_range()].trim();
            if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                out.insert(name.to_string());
            }
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            stack.push(child);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_one_hop_buffer_growth_rescan() {
        let src = r#"
fn has_match(lines: &[String]) -> bool {
    lines.iter().any(|line| line.contains("needle"))
}

fn stream(items: &[String]) -> bool {
    let mut buf = Vec::new();
    for item in items {
        buf.push(item.clone());
        if has_match(&buf) {
            return true;
        }
    }
    false
}
"#;
        let found = scan_file(Path::new("stream.rs"), src);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].buffer, "buf");
        assert_eq!(found[0].callee, "has_match");
    }
}
