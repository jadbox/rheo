//! The Python AST lens: the two loop shapes the sentence reader can lose.
//!
//! - an accumulator (`total = 0; for x in xs: total += x; return total`) is the
//!   engine's `Reduce`;
//! - a build map (`out = []; for x in xs: out.append(e); return out`) is the
//!   engine's `Transform`.
//!
//! The adapter owns the syntax (tree-sitter-python); the engine owns the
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
    let statements = named_children(body);
    // A leading docstring documents the function; it is not a body step and
    // must not hide the loop shape under it.
    let statements = if statements.first().is_some_and(|first| {
        first.kind() == "expression_statement"
            && named_children(*first).first().is_some_and(|child| {
                matches!(child.kind(), "string" | "concatenated_string")
                    && named_children(*first).len() == 1
            })
    }) {
        &statements[1..]
    } else {
        &statements[..]
    };
    if let Some(body) = accumulator(statements, source) {
        return Ok(body);
    }
    if let Some(body) = build_map(statements, source) {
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
        .set_language(&tree_sitter_python::LANGUAGE.into())
        .ok()?;
    parser.parse(source, None)
}

fn function_node<'t>(
    node: tree_sitter::Node<'t>,
    source: &str,
    name: &str,
) -> Option<tree_sitter::Node<'t>> {
    if node.kind() == "function_definition"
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

use rheo_syntax::{expression, named_children, text};

fn binding(source: &str, node: tree_sitter::Node) -> Option<(String, String)> {
    let node = expression(node);
    if node.kind() != "assignment" {
        return None;
    }
    let left = node.child_by_field_name("left")?;
    let right = node.child_by_field_name("right")?;
    Some((
        text(source, left).trim().to_string(),
        text(source, right).trim().to_string(),
    ))
}

fn loop_parts<'t>(
    source: &str,
    node: tree_sitter::Node<'t>,
) -> Option<(String, String, Vec<tree_sitter::Node<'t>>)> {
    let node = expression(node);
    if node.kind() != "for_statement" {
        return None;
    }
    let pattern = node.child_by_field_name("left")?;
    let iter = node.child_by_field_name("right")?;
    let body = node.child_by_field_name("body")?;
    Some((
        text(source, pattern).trim().to_string(),
        text(source, iter).trim().to_string(),
        named_children(body),
    ))
}

fn returned(source: &str, node: tree_sitter::Node) -> Option<String> {
    if node.kind() != "return_statement" {
        return None;
    }
    named_children(node)
        .into_iter()
        .next()
        .map(|value| text(source, value).trim().to_string())
}

fn identity(text: &str, want: &str) -> bool {
    text.trim() == want
}

fn accumulator(statements: &[tree_sitter::Node], source: &str) -> Option<Body> {
    if statements.len() != 3 {
        return None;
    }
    let (acc, init) = binding(source, statements[0])?;
    let (pattern, iter, inner) = loop_parts(source, statements[1])?;
    if inner.len() != 1 {
        return None;
    }
    let step = expression(inner[0]);
    let (value, reduction, want) = match step.kind() {
        "augmented_assignment" => {
            let left = step.child_by_field_name("left")?;
            let right = step.child_by_field_name("right")?;
            if text(source, left).trim() != acc {
                return None;
            }
            let operator = step
                .child_by_field_name("operator")
                .map(|node| text(source, node).trim().to_string())
                .unwrap_or_default();
            let value = text(source, right).trim().to_string();
            match operator.as_str() {
                "+=" if value == "1" => (value, Reduction::Count, "0"),
                "+=" => (value, Reduction::Sum, "0"),
                "*=" => (value, Reduction::Product, "1"),
                _ => return None,
            }
        }
        "assignment" => {
            let left = step.child_by_field_name("left")?;
            let right = step.child_by_field_name("right")?;
            if text(source, left).trim() != acc || right.kind() != "binary_operator" {
                return None;
            }
            let inner_left = right.child_by_field_name("left")?;
            let inner_right = right.child_by_field_name("right")?;
            if text(source, inner_left).trim() != acc {
                return None;
            }
            let operator = right
                .child_by_field_name("operator")
                .map(|node| text(source, node).trim().to_string())
                .unwrap_or_default();
            let value = text(source, inner_right).trim().to_string();
            match operator.as_str() {
                "+" if value == "1" => (value, Reduction::Count, "0"),
                "+" => (value, Reduction::Sum, "0"),
                "*" => (value, Reduction::Product, "1"),
                _ => return None,
            }
        }
        _ => return None,
    };
    if !identity(&init, want) {
        return None;
    }
    if returned(source, statements[2])? != acc {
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
    let (out, init) = binding(source, statements[0])?;
    if init != "[]" {
        return None;
    }
    let (pattern, iter, inner) = loop_parts(source, statements[1])?;
    if inner.len() != 1 {
        return None;
    }
    let call = expression(inner[0]);
    if call.kind() != "call" {
        return None;
    }
    let callee = call.child_by_field_name("function")?;
    if callee.kind() != "attribute" {
        return None;
    }
    let object = callee.child_by_field_name("object")?;
    let method = callee.child_by_field_name("attribute")?;
    if text(source, object).trim() != out || text(source, method).trim() != "append" {
        return None;
    }
    let arguments = call.child_by_field_name("arguments")?;
    let values = named_children(arguments);
    if values.len() != 1 {
        return None;
    }
    if returned(source, statements[2])? != out {
        return None;
    }
    Some(Body::Transform(Transform {
        collection: iter,
        filter: None,
        map: Some((pattern, text(source, values[0]).trim().to_string())),
        map_ref: false,
        fallible: false,
        copied: false,
        cloned: false,
        prefix: Vec::new(),
        binders: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_s_exp() {
        let source = "def total(values):\n    total = 0\n    for value in values:\n        total += value\n    return total\n";
        let tree = tree(source).expect("tree");
        eprintln!("SEXP {}", tree.root_node().to_sexp());
    }

    #[test]
    fn a_leading_docstring_does_not_hide_the_loop_shape() {
        let total = "def total(values):\n    \"\"\"Return the sum of values.\"\"\"\n    result = 0\n    for value in values:\n        result += value\n    return result\n";
        assert_eq!(
            body_from_ast(total, "total").expect("documented sum").operation(),
            Ok("reduce")
        );
        let doubled = "def doubled(values):\n    \"\"\"Double each value.\"\"\"\n    out = []\n    for value in values:\n        out.append(value * 2)\n    return out\n";
        assert_eq!(
            body_from_ast(doubled, "doubled")
                .expect("documented build map")
                .operation(),
            Ok("transform")
        );
    }
}
