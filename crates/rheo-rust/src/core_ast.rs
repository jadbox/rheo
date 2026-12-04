//! The Rust AST lens: the two loop shapes the sentence reader can lose.
//!
//! - an accumulator (`let mut sum = 0; for value in values { sum += value; } sum`)
//!   is the engine's `Reduce`;
//! - a build map (`let mut out = Vec::new(); for value in values { out.push(e); } out`)
//!   is the engine's `Transform`.
//!
//! The adapter owns the syntax (tree-sitter-rust); the engine owns the
//! mechanism. A body of any other shape refuses by name.

use rheo_reason::adapter::{Body, CoreIR, Reduction, Transform};

/// The neutral `Body` the tree states, before lowering.
pub fn body_from_ast(source: &str, name: &str) -> Result<Body, String> {
    let tree = tree(source).ok_or_else(|| "the file does not parse".to_string())?;
    let function = function_node(tree.root_node(), source, name)
        .ok_or_else(|| format!("no function `{name}`"))?;
    let body = function
        .child_by_field_name("body")
        .ok_or_else(|| "the function has no body".to_string())?;
    if body.kind() != "block" {
        return Err("a loop body is a block".to_string());
    }
    let statements = named_children(body);
    if let Some(body) = accumulator(&statements, source) {
        return Ok(body);
    }
    if let Some(body) = build_map(&statements, source) {
        return Ok(body);
    }
    Err("not an accumulator or build loop".to_string())
}

/// The same body lowered to the one algebra.
pub fn core_ir(source: &str, name: &str) -> Result<CoreIR, String> {
    body_from_ast(source, name).map(|body| body.lower())
}

fn tree(source: &str) -> Option<tree_sitter::Tree> {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .ok()?;
    parser.parse(source, None)
}

fn function_node<'t>(
    node: tree_sitter::Node<'t>,
    source: &str,
    name: &str,
) -> Option<tree_sitter::Node<'t>> {
    if node.kind() == "function_item"
        && node
            .child_by_field_name("name")
            .is_some_and(|found| text(source, found).trim() == name)
    {
        return Some(node);
    }
    for child in named_children(node) {
        if let Some(found) = function_node(child, source, name) {
            return Some(found);
        }
    }
    None
}

fn named_children(node: tree_sitter::Node) -> Vec<tree_sitter::Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|child| child.is_named())
        .collect()
}

fn text<'a>(source: &'a str, node: tree_sitter::Node) -> &'a str {
    &source[node.byte_range()]
}

fn operator(source: &str, node: tree_sitter::Node) -> String {
    node.child_by_field_name("operator")
        .map(|node| text(source, node).trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| {
            (0..node.child_count())
                .filter_map(|index| node.child(index))
                .map(|child| text(source, child).trim().to_string())
                .find(|text| matches!(text.as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "+" | "*"))
                .unwrap_or_default()
        })
}

fn identity(text: &str, want: &str) -> bool {
    let text = text.trim();
    let digits: String = text.chars().take_while(|ch| ch.is_ascii_digit()).collect();
    !digits.is_empty()
        && digits == want
        && text[digits.len()..]
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// A statement's expression: tree-sitter wraps a `for` and a call in an
/// `expression_statement`; the mechanism is the inner expression.
fn expression(node: tree_sitter::Node) -> tree_sitter::Node {
    if node.kind() == "expression_statement" {
        named_children(node).into_iter().next().unwrap_or(node)
    } else {
        node
    }
}

fn let_binding(source: &str, node: tree_sitter::Node) -> Option<(String, String)> {
    if node.kind() != "let_declaration" {
        return None;
    }
    let pattern = node.child_by_field_name("pattern")?;
    let value = node.child_by_field_name("value")?;
    Some((
        text(source, pattern).trim().to_string(),
        text(source, value).trim().to_string(),
    ))
}

fn loop_parts<'t>(
    source: &str,
    node: tree_sitter::Node<'t>,
) -> Option<(String, String, Vec<tree_sitter::Node<'t>>)> {
    if node.kind() != "for_expression" {
        return None;
    }
    let pattern = node.child_by_field_name("pattern")?;
    let iter = node.child_by_field_name("value")?;
    let body = node.child_by_field_name("body")?;
    Some((
        text(source, pattern).trim().to_string(),
        text(source, iter).trim().to_string(),
        named_children(body),
    ))
}

fn tail(source: &str, statements: &[tree_sitter::Node], last: usize) -> Option<String> {
    let node = *statements.get(last)?;
    Some(text(source, node).trim().to_string())
}

fn accumulator(statements: &[tree_sitter::Node], source: &str) -> Option<Body> {
    if statements.len() != 3 {
        return None;
    }
    let (acc, init) = let_binding(source, statements[0])?;
    let (pattern, iter, inner) = loop_parts(source, expression(statements[1]))?;
    if inner.len() != 1 {
        return None;
    }
    let statement = if inner[0].kind() == "expression_statement" {
        named_children(inner[0]).into_iter().next()?
    } else {
        inner[0]
    };
    if !matches!(
        statement.kind(),
        "assignment_expression" | "compound_assignment_expr"
    ) {
        return None;
    }
    let left = statement.child_by_field_name("left")?;
    let right = statement.child_by_field_name("right")?;
    if text(source, left).trim() != acc {
        return None;
    }
    let op = operator(source, statement);
    let (reduction, value, want) = match op.as_str() {
        "+=" => {
            let value = text(source, right).trim().to_string();
            let reduction = if value == "1" {
                Reduction::Count
            } else {
                Reduction::Sum
            };
            (reduction, value, "0")
        }
        "*=" => (
            Reduction::Product,
            text(source, right).trim().to_string(),
            "1",
        ),
        "=" => {
            if right.kind() != "binary_expression" {
                return None;
            }
            let inner_left = right.child_by_field_name("left")?;
            let inner_right = right.child_by_field_name("right")?;
            if text(source, inner_left).trim() != acc {
                return None;
            }
            let value = text(source, inner_right).trim().to_string();
            match operator(source, right).as_str() {
                "+" if value == "1" => (Reduction::Count, value, "0"),
                "+" => (Reduction::Sum, value, "0"),
                "*" => (Reduction::Product, value, "1"),
                _ => return None,
            }
        }
        _ => return None,
    };
    if !identity(&init, want) {
        return None;
    }
    let returned = tail(source, statements, 2)?;
    if returned != acc {
        return None;
    }
    let map = (value != pattern).then(|| (pattern.clone(), value.clone()));
    Some(Body::Reduce {
        collection: iter.clone(),
        reduction,
        transform: Transform {
            collection: iter,
            filter: None,
            map,
            map_ref: false,
            fallible: false,
            copied: false,
            cloned: false,
            prefix: Vec::new(),
            binders: None,
        },
        identity: Some(init),
    })
}

fn build_map(statements: &[tree_sitter::Node], source: &str) -> Option<Body> {
    if statements.len() != 3 {
        return None;
    }
    let (out, init) = let_binding(source, statements[0])?;
    if init != "Vec::new()" && !init.starts_with("Vec::with_capacity(") {
        return None;
    }
    let (pattern, iter, inner) = loop_parts(source, expression(statements[1]))?;
    if inner.len() != 1 {
        return None;
    }
    let statement = if inner[0].kind() == "expression_statement" {
        named_children(inner[0]).into_iter().next()?
    } else {
        inner[0]
    };
    if statement.kind() != "call_expression" {
        return None;
    }
    let function = statement.child_by_field_name("function")?;
    if function.kind() != "field_expression" {
        return None;
    }
    let receiver = function.child_by_field_name("value")?;
    let field = function.child_by_field_name("field")?;
    if text(source, receiver).trim() != out || text(source, field).trim() != "push" {
        return None;
    }
    let arguments = statement.child_by_field_name("arguments")?;
    let values = named_children(arguments);
    if values.len() != 1 {
        return None;
    }
    let value = text(source, values[0]).trim().to_string();
    if tail(source, statements, 2)? != out {
        return None;
    }
    let map = (value != pattern).then(|| (pattern.clone(), value.clone()));
    Some(Body::Transform(Transform {
        collection: iter,
        filter: None,
        map,
        map_ref: false,
        fallible: false,
        copied: false,
        cloned: false,
        prefix: Vec::new(),
        binders: None,
    }))
}
