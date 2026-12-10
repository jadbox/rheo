//! The Go AST lens: the accumulator loop the sentence reader cannot see.
//!
//! `width := 0; for _, r := range s { width += f(r) }; return width` is the
//! engine's `Reduce`; a plain `width += r` is a sum with no map, `n++` is a
//! count, and `*=` is a product. The adapter owns the syntax (tree-sitter-go);
//! the engine owns the mechanism. Any other body refuses by name.

use rheo_reason::adapter::{Body, CoreIR, Filter, Reduction, Transform};
use rheo_syntax::{expression, named_children, text};

/// The neutral `Body` the tree states.
pub fn body_from_ast(source: &str, name: &str) -> Result<Body, String> {
    let tree = tree(source).ok_or_else(|| "the file does not parse".to_string())?;
    let function = function_node(tree.root_node(), source, name)
        .ok_or_else(|| format!("no function `{name}`"))?;
    accumulator_for(function, source).ok_or_else(|| "not an accumulator loop".to_string())
}

/// The same body lowered to the one algebra.
pub fn core_ir(source: &str, name: &str) -> Result<CoreIR, String> {
    body_from_ast(source, name).map(|body| body.lower())
}

/// Every accumulator function in one parse. The census parses a file once,
/// not once per function name.
pub fn bodies(source: &str) -> Vec<(String, Body)> {
    let Some(tree) = tree(source) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_bodies(tree.root_node(), source, &mut out);
    out
}

fn collect_bodies(node: tree_sitter::Node, source: &str, out: &mut Vec<(String, Body)>) {
    if matches!(node.kind(), "function_declaration" | "method_declaration")
        && let Some(name) = node.child_by_field_name("name")
    {
        let name = text(source, name).trim().to_string();
        if let Some(body) = accumulator_for(node, source) {
            out.push((name, body));
        }
    }
    for child in named_children(node) {
        collect_bodies(child, source, out);
    }
}

fn accumulator_for(function: tree_sitter::Node, source: &str) -> Option<Body> {
    let body = function.child_by_field_name("body")?;
    let statements = named_children(body);
    accumulator(&statements, source).or_else(|| build_map(&statements, source))
}

fn tree(source: &str) -> Option<tree_sitter::Tree> {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&tree_sitter_go::LANGUAGE.into()).ok()?;
    parser.parse(source, None)
}

fn function_node<'t>(
    node: tree_sitter::Node<'t>,
    source: &str,
    name: &str,
) -> Option<tree_sitter::Node<'t>> {
    if matches!(node.kind(), "function_declaration" | "method_declaration")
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

fn first_named(node: tree_sitter::Node) -> Option<tree_sitter::Node> {
    named_children(node).into_iter().next()
}

fn binding(source: &str, node: tree_sitter::Node) -> Option<(String, String)> {
    let node = expression(node);
    if node.kind() == "var_declaration" {
        let spec = named_children(node)
            .into_iter()
            .find(|child| child.kind() == "var_spec")?;
        let name = spec.child_by_field_name("name")?;
        return Some((text(source, name).trim().to_string(), String::new()));
    }
    if !matches!(
        node.kind(),
        "short_var_declaration" | "assignment_statement"
    ) {
        return None;
    }
    let left = node.child_by_field_name("left")?;
    let right = node.child_by_field_name("right")?;
    let left = first_named(left)?;
    let right = first_named(right)?;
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
    let children = named_children(node);
    let range = children
        .iter()
        .copied()
        .find(|child| child.kind() == "range_clause")?;
    let left = range.child_by_field_name("left");
    let right = range.child_by_field_name("right")?;
    let body = node.child_by_field_name("body").or_else(|| {
        children
            .iter()
            .copied()
            .find(|child| child.kind() == "block")
    })?;
    let binders = left.map(named_children).unwrap_or_default();
    let pattern = binders
        .last()
        .map(|node| text(source, *node).trim().to_string())
        .unwrap_or_default();
    Some((
        pattern,
        text(source, right).trim().to_string(),
        named_children(body),
    ))
}

fn returned(source: &str, node: tree_sitter::Node) -> Option<String> {
    if node.kind() != "return_statement" {
        return None;
    }
    first_named(node).map(|value| text(source, value).trim().to_string())
}

fn identity(value: &str, want: &str) -> bool {
    value.trim() == want
}

fn accumulator(statements: &[tree_sitter::Node], source: &str) -> Option<Body> {
    if statements.len() != 3 {
        return None;
    }
    let (acc, init) = binding(source, statements[0])?;
    let (pattern, iter, inner) = loop_parts(source, statements[1])?;
    let (filter, inner) = guarded(source, &inner, &pattern);
    if inner.len() != 1 {
        return None;
    }
    let step = expression(inner[0]);
    let (value, reduction, want, count) = match step.kind() {
        "inc_statement" => {
            let target = first_named(step)?;
            if text(source, target).trim() != acc {
                return None;
            }
            ("1".to_string(), Reduction::Count, "0", true)
        }
        "assignment_statement" => {
            let left = step.child_by_field_name("left")?;
            let right = step.child_by_field_name("right")?;
            let left = first_named(left)?;
            let right = first_named(right)?;
            if text(source, left).trim() != acc {
                return None;
            }
            let operator = step
                .child(1)
                .map(|node| text(source, node).trim().to_string())
                .unwrap_or_default();
            let value = text(source, right).trim().to_string();
            match operator.as_str() {
                "+=" if value == "1" => (value, Reduction::Count, "0", true),
                "+=" => (value, Reduction::Sum, "0", false),
                "*=" => (value, Reduction::Product, "1", false),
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
    let map = (!count && value != pattern).then(|| (pattern.clone(), value.clone()));
    Some(Body::Reduce {
        collection: iter.clone(),
        reduction,
        transform: Transform {
            collection: iter,
            filter,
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

fn guarded<'t>(
    source: &str,
    inner: &[tree_sitter::Node<'t>],
    pattern: &str,
) -> (Option<Filter>, Vec<tree_sitter::Node<'t>>) {
    if inner.len() == 1 {
        let node = expression(inner[0]);
        if node.kind() == "if_statement" {
            let condition = node.child_by_field_name("condition");
            let consequence = node.child_by_field_name("consequence");
            if let (Some(condition), Some(consequence)) = (condition, consequence) {
                let filter = Filter::Expr(
                    text(source, condition).trim().to_string(),
                    Some(pattern.to_string()),
                );
                return (Some(filter), named_children(consequence));
            }
        }
    }
    (None, inner.to_vec())
}

/// `out = append(out, value)` is the build-map step.
fn append_pair(source: &str, node: tree_sitter::Node) -> Option<String> {
    let node = expression(node);
    if node.kind() != "assignment_statement" {
        return None;
    }
    let left = node.child_by_field_name("left")?;
    let left = first_named(left)?;
    let right = node.child_by_field_name("right")?;
    let right = first_named(right)?;
    if right.kind() != "call_expression" {
        return None;
    }
    let function = right.child_by_field_name("function")?;
    if text(source, function).trim() != "append" {
        return None;
    }
    let arguments = right.child_by_field_name("arguments")?;
    let values = named_children(arguments);
    if values.len() != 2 || text(source, values[0]).trim() != text(source, left).trim() {
        return None;
    }
    Some(text(source, values[1]).trim().to_string())
}

fn build_map(statements: &[tree_sitter::Node], source: &str) -> Option<Body> {
    if statements.len() != 3 {
        return None;
    }
    let (out, init) = binding(source, statements[0])?;
    let empty =
        init.is_empty() || init.starts_with("[]") || init.starts_with("make(") || init == "nil";
    if !empty {
        return None;
    }
    let (pattern, iter, inner) = loop_parts(source, statements[1])?;
    let (filter, inner) = guarded(source, &inner, &pattern);
    if inner.len() != 1 {
        return None;
    }
    let value = append_pair(source, inner[0])?;
    if text(source, statements[2]).trim() != format!("return {out}") {
        return None;
    }
    Some(Body::Transform(Transform {
        collection: iter,
        filter,
        map: Some((pattern, value)),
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
    fn a_go_sum_loop_is_a_reduce() {
        let source = "package ui\n\nfunc DisplayWidth(s string) int {\n\twidth := 0\n\tfor _, r := range s {\n\t\twidth += displayRuneWidth(r)\n\t}\n\treturn width\n}\n";
        let body = body_from_ast(source, "DisplayWidth").expect("body");
        assert!(matches!(body, Body::Reduce { .. }), "{body:?}");
        assert_eq!(body.operation().expect("operation"), "reduce");
    }

    #[test]
    fn bodies_reads_every_accumulator_in_one_parse() {
        let source = "package main\n\nfunc total(xs []int) int {\n\tsum := 0\n\tfor _, x := range xs {\n\t\tsum += x\n\t}\n\treturn sum\n}\n\nfunc other() {}\n";
        let bodies = bodies(source);
        assert_eq!(bodies.len(), 1);
        assert_eq!(bodies[0].0, "total");
    }

    #[test]
    fn a_go_build_map_is_a_transform() {
        let source = "package main\n\nfunc names(nodes []Node) []string {\n\tout := []string{}\n\tfor _, n := range nodes {\n\t\tout = append(out, n.Name)\n\t}\n\treturn out\n}\n";
        let body = body_from_ast(source, "names").expect("body");
        match body {
            Body::Transform(transform) => {
                assert_eq!(
                    transform.map.as_ref().map(|(_, value)| value.as_str()),
                    Some("n.Name")
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_guarded_go_build_map_is_a_filter() {
        let source = "package main\n\nfunc names(nodes []Node) []string {\n\tout := []string{}\n\tfor _, n := range nodes {\n\t\tif n.Ok {\n\t\t\tout = append(out, n.Name)\n\t\t}\n\t}\n\treturn out\n}\n";
        let body = body_from_ast(source, "names").expect("body");
        match body {
            Body::Transform(transform) => {
                assert!(
                    matches!(transform.filter, Some(Filter::Expr(ref predicate, Some(ref binder))) if predicate == "n.Ok" && binder == "n")
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_guarded_go_sum_is_a_filtered_reduce() {
        let source = "package main\n\nfunc total(xs []int) int {\n\tsum := 0\n\tfor _, x := range xs {\n\t\tif x > 0 {\n\t\t\tsum += x\n\t\t}\n\t}\n\treturn sum\n}\n";
        let body = body_from_ast(source, "total").expect("body");
        match body {
            Body::Reduce { transform, .. } => {
                assert!(
                    matches!(transform.filter, Some(Filter::Expr(ref predicate, Some(ref binder))) if predicate == "x > 0" && binder == "x")
                );
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_plain_go_sum_has_no_map() {
        let source = "package main\n\nfunc total(xs []int) int {\n\tsum := 0\n\tfor _, x := range xs {\n\t\tsum += x\n\t}\n\treturn sum\n}\n";
        let body = body_from_ast(source, "total").expect("body");
        match body {
            Body::Reduce { transform, .. } => assert!(transform.map.is_none()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_go_inc_is_a_count() {
        let source = "package main\n\nfunc count(xs []int) int {\n\tn := 0\n\tfor range xs {\n\t\tn++\n\t}\n\treturn n\n}\n";
        let body = body_from_ast(source, "count").expect("body");
        match body {
            Body::Reduce { reduction, .. } => assert_eq!(reduction, Reduction::Count),
            other => panic!("{other:?}"),
        }
    }
}
