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
    if let Some(body) = build_filter_map(&statements, source) {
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

/// A value-returning `if c { "A" } else if d { "B" } else { "C" }` is one
/// engine `Branch` chain. The condition is a bare boolean identifier and each
/// arm is one literal or a bare const/path; any other shape refuses by name.
/// The adapter owns the syntax; `synthesis::synthesize_cascade` owns the
/// minimum decision. A `let`-bound cascade is the dominant real shape, so the
/// value is read from a tail expression or the first `let name = if ...`.
pub fn branch_cascade(source: &str, name: &str) -> Result<CoreIR, String> {
    let tree = tree(source).ok_or_else(|| "the file does not parse".to_string())?;
    let function = function_node(tree.root_node(), source, name)
        .ok_or_else(|| format!("no function `{name}`"))?;
    let body = function
        .child_by_field_name("body")
        .ok_or_else(|| "the function has no body".to_string())?;
    let (_, mut node) = cascade_value(source, body)?;
    let mut arms: Vec<(String, String)> = Vec::new();
    loop {
        if node.kind() != "if_expression" {
            return Err("an else arm is not an if-cascade".to_string());
        }
        let condition = node
            .child_by_field_name("condition")
            .ok_or_else(|| "an if has no condition".to_string())?;
        if condition.kind() != "identifier" {
            return Err(format!(
                "a cascade guard is not a boolean name: `{}`",
                text(source, condition).trim()
            ));
        }
        let consequence = node
            .child_by_field_name("consequence")
            .ok_or_else(|| "an if has no consequence".to_string())?;
        arms.push((
            text(source, condition).trim().to_string(),
            block_value(source, consequence)?,
        ));
        let alternative = node
            .child_by_field_name("alternative")
            .ok_or_else(|| "a cascade needs a final else".to_string())?;
        if alternative.kind() != "else_clause" {
            return Err("an else-clause is not a block".to_string());
        }
        let child = named_children(alternative)
            .into_iter()
            .next()
            .ok_or_else(|| "an else-clause has no body".to_string())?;
        if child.kind() == "if_expression" {
            node = child;
            continue;
        }
        let mut core = CoreIR::lit(block_value(source, child)?);
        for (condition, value) in arms.iter().rev() {
            core = CoreIR::branch(
                CoreIR::var(condition.clone()),
                CoreIR::lit(value.clone()),
                core,
            );
        }
        return Ok(core);
    }
}


/// The cascade value: a tail `if`, or the first `let name = if ...`. A
/// `let`-bound cascade is the dominant real shape; the name is returned for a
/// future applier that must replace the value's own span.
fn cascade_value<'a>(
    source: &str,
    body: tree_sitter::Node<'a>,
) -> Result<(Option<String>, tree_sitter::Node<'a>), String> {
    let statements = named_children(body);
    if let [only] = statements.as_slice() {
        let expression = expression(*only);
        if expression.kind() == "if_expression" {
            return Ok((None, expression));
        }
    }
    for statement in &statements {
        if statement.kind() != "let_declaration" {
            continue;
        }
        let Some(value) = statement.child_by_field_name("value") else {
            continue;
        };
        if value.kind() != "if_expression" {
            continue;
        }
        let name = statement
            .child_by_field_name("pattern")
            .map(|pattern| text(source, pattern).trim().to_string());
        return Ok((name, value));
    }
    Err("not an if-cascade".to_string())
}

/// One arm: a literal or a bare const/path. A call or a compound expression is
/// not a value the table can treat as an opaque token.
fn block_value(source: &str, block: tree_sitter::Node) -> Result<String, String> {
    if block.kind() != "block" {
        return Err("a cascade arm is not a block".to_string());
    }
    let items = named_children(block);
    let [only] = items.as_slice() else {
        return Err("a cascade arm is not one value".to_string());
    };
    let expression = expression(*only);
    if !matches!(
        expression.kind(),
        "string_literal"
            | "integer_literal"
            | "float_literal"
            | "boolean_literal"
            | "char_literal"
            | "identifier"
            | "scoped_identifier"
    ) {
        return Err(format!(
            "a cascade arm is not a literal or const: `{}`",
            text(source, expression).trim()
        ));
    }
    Ok(text(source, expression).trim().to_string())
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

/// The Some(binder) pattern of an if let.
fn some_pattern(source: &str, pattern: tree_sitter::Node) -> Option<(String, String)> {
    if pattern.kind() != "tuple_struct_pattern" {
        return None;
    }
    let names = named_children(pattern);
    let variant = text(source, *names.first()?).trim().to_string();
    let binder = text(source, *names.get(1)?).trim().to_string();
    Some((variant, binder))
}

/// The real nested filter-map:
///
///   let mut out = Vec::new();
///   for page in pages {
///       for sentence in sentences(&page.text) {
///           if let Some(g) = f(&sentence) { out.push(g); }
///       }
///   }
///   out
///
/// is FilterMap { collection: pages.flat_map(|page| sentences(&page.text)),
/// param: sentence, value: f(&sentence) }: the outer loop is a flat_map, the
/// inner is one pass over the option.
fn build_filter_map(statements: &[tree_sitter::Node], source: &str) -> Option<Body> {
    if statements.len() != 3 {
        return None;
    }
    let (out, init) = let_binding(source, statements[0])?;
    if init != "Vec::new()" && !init.starts_with("Vec::with_capacity(") {
        return None;
    }
    let outer = expression(statements[1]);
    if outer.kind() != "for_expression" {
        return None;
    }
    let page = text(source, outer.child_by_field_name("pattern")?).trim();
    let pages = text(source, outer.child_by_field_name("value")?).trim();
    let outer_body = named_children(outer.child_by_field_name("body")?);
    if outer_body.len() != 1 {
        return None;
    }
    let inner = expression(outer_body[0]);
    if inner.kind() != "for_expression" {
        return None;
    }
    let sentence = text(source, inner.child_by_field_name("pattern")?).trim();
    let sentences = text(source, inner.child_by_field_name("value")?).trim();
    let inner_body = named_children(inner.child_by_field_name("body")?);
    if inner_body.len() != 1 {
        return None;
    }
    let guard = expression(inner_body[0]);
    if guard.kind() != "if_expression" || guard.child_by_field_name("alternative").is_some() {
        return None;
    }
    let condition = guard.child_by_field_name("condition")?;
    if condition.kind() != "let_condition" {
        return None;
    }
    let (variant, binder) = some_pattern(source, condition.child_by_field_name("pattern")?)?;
    if variant != "Some" {
        return None;
    }
    let value = text(source, condition.child_by_field_name("value")?)
        .trim()
        .to_string();
    let consequence = named_children(guard.child_by_field_name("consequence")?);
    if consequence.len() != 1 {
        return None;
    }
    let push = expression(consequence[0]);
    if push.kind() != "call_expression" {
        return None;
    }
    let function = push.child_by_field_name("function")?;
    if function.kind() != "field_expression" {
        return None;
    }
    let receiver = text(source, function.child_by_field_name("value")?).trim();
    let field = text(source, function.child_by_field_name("field")?).trim();
    if receiver != out || field != "push" {
        return None;
    }
    let arguments = named_children(push.child_by_field_name("arguments")?);
    if arguments.len() != 1 || text(source, arguments[0]).trim() != binder {
        return None;
    }
    if text(source, statements[2]).trim() != out {
        return None;
    }
    Some(Body::FilterMap {
        collection: format!("{pages}.flat_map(|{page}| {sentences})"),
        param: sentence.to_string(),
        value,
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

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_reason::adapter::{CascadeOptions, synthesize_cascade};

    #[test]
    fn a_boolean_value_cascade_is_one_branch_chain() {
        let source = r#"fn label(c: bool, a: bool, b: bool) -> &'static str {
    if c { "Y" } else if a { "X" } else if b { "X" } else { "X" }
}"#;
        let core = branch_cascade(source, "label").expect("cascade");
        let certificate =
            synthesize_cascade(&core, CascadeOptions::default()).expect("synthesized");
        assert_eq!(certificate.classes.len(), 8);
        assert_eq!(certificate.original_checks, 14);
        assert_eq!(certificate.optimized_checks, 8);
        certificate.verify(&certificate.core).expect("exact");
        assert_eq!(
            certificate.core.key(),
            CoreIR::branch(
                CoreIR::var("c"),
                CoreIR::lit("\"Y\""),
                CoreIR::lit("\"X\"")
            )
            .key()
        );
    }


    #[test]
    fn a_let_bound_cascade_with_const_arms_is_read() {
        let source = r#"
const IRON: &str = "iron";
const SKIN: &str = "skin";
fn glove(heavy_armor: bool, clothed: bool) -> &'static str {
    let glove_mat = if heavy_armor { IRON } else if clothed { SKIN } else { SKIN };
    glove_mat
}
"#;
        let core = branch_cascade(source, "glove").expect("let cascade");
        let certificate =
            synthesize_cascade(&core, CascadeOptions::default()).expect("synthesized");
        assert_eq!(certificate.conditions.len(), 2);
        assert_eq!(certificate.original_checks, 6);
        assert_eq!(certificate.optimized_checks, 4);
        certificate.verify(&certificate.core).expect("exact");
        assert_eq!(
            certificate.core.key(),
            CoreIR::branch(
                CoreIR::var("heavy_armor"),
                CoreIR::lit("IRON"),
                CoreIR::lit("SKIN")
            )
            .key()
        );
    }

    #[test]
    fn a_non_literal_arm_refuses() {
        let source = r#"fn label(a: bool) -> u32 { if a { compute() } else { 0 } }"#;
        assert!(branch_cascade(source, "label").is_err());
    }

    #[test]
    fn a_compound_guard_refuses() {
        let source = r#"fn label(a: bool, b: bool) -> &'static str { if a && b { "A" } else { "B" } }"#;
        assert!(branch_cascade(source, "label").is_err());
    }
}
