//! One tree-sitter traversal for every language adapter.
//!
//! The three AST lenses (Rust, Python, TypeScript) walk the same tree with the
//! same three operations: the named children of a node, the source text a node
//! spans, and the expression a statement wraps. Those are syntax, not a
//! mechanism, so they live once here and each adapter imports them. A new
//! language is a grammar, a node table, and a statement table — not a second
//! traversal.

/// A node's named children, in source order.
pub fn named_children(node: tree_sitter::Node) -> Vec<tree_sitter::Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|child| child.is_named())
        .collect()
}

/// The source text a node spans.
pub fn text<'a>(source: &'a str, node: tree_sitter::Node) -> &'a str {
    &source[node.byte_range()]
}

/// A statement's expression: a parsed statement may wrap its value in an
/// `expression_statement`; the mechanism is the inner expression.
pub fn expression(node: tree_sitter::Node) -> tree_sitter::Node {
    if node.kind() == "expression_statement" {
        named_children(node).into_iter().next().unwrap_or(node)
    } else {
        node
    }
}
