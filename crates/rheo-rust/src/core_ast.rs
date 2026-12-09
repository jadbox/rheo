//! The Rust AST lens: the two loop shapes the sentence reader can lose.
//!
//! - an accumulator (`let mut sum = 0; for value in values { sum += value; } sum`)
//!   is the engine's `Reduce`;
//! - a build map (`let mut out = Vec::new(); for value in values { out.push(e); } out`)
//!   is the engine's `Transform`.
//!
//! The adapter owns the syntax (tree-sitter-rust); the engine owns the
//! mechanism. A body of any other shape refuses by name.

use rheo_reason::adapter::{
    ArgTarget, Atom, Body, CegisCertificate, CoreIR, CoreLoop, CoreNode, Guard, GuardJoin, GuardOp,
    JoinBody, JoinGuards, JoinShape, KeyOrder, MathShape, NoWinner, Reduction, Shape, Theory, Tie,
    Transform, synthesize,
};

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
    if let Some(body) = build_argmin(&statements, source) {
        return Ok(body);
    }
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

/// One bare expression, read the way a function's tail is read. The writer
/// emits an expression, not a function; this is its inverse.
pub fn expression_body(source: &str) -> Result<Body, String> {
    let wrapped = format!("fn __expression() {{ {source} }}");
    body_from_ast(&wrapped, "__expression")
}

/// The precise guard/statement span around a byte offset: the
/// condition of the enclosing `if`/`while`, the scrutinee of the
/// enclosing `match`, or else the smallest enclosing statement
/// (`let`, expression, `return`). The adapter owns this syntax; what
/// the span *states* is judged by the consumer. `None` when the file
/// does not parse or no such ancestor exists.
pub fn guard_span(source: &str, at: usize) -> Option<String> {
    let tree = tree(source)?;
    let mut node = tree
        .root_node()
        .named_descendant_for_byte_range(at, at)?;
    loop {
        let parent = node.parent()?;
        match parent.kind() {
            "if_expression" | "while_expression" => {
                if let Some(condition) = parent.child_by_field_name("condition") {
                    if condition.byte_range().contains(&at) {
                        return Some(text(source, condition).trim().to_string());
                    }
                }
            }
            "match_expression" => {
                if let Some(scrutinee) = parent.child_by_field_name("scrutinee") {
                    if scrutinee.byte_range().contains(&at) {
                        return Some(text(source, scrutinee).trim().to_string());
                    }
                }
            }
            "let_declaration" | "expression_statement" | "return_statement" => {
                return Some(text(source, parent).trim().to_string());
            }
            _ => {}
        }
        node = parent;
    }
}

/// The condition that guards the statement containing `at`: the nearest
/// enclosing `if`/`while` condition, or the nearest `match` scrutinee. A call
/// inside the branch is guarded by the condition above it — that is the
/// caller's condition, not the branch's text.
pub fn enclosing_condition(source: &str, at: usize) -> Option<String> {
    let tree = tree(source)?;
    let mut node = tree.root_node().named_descendant_for_byte_range(at, at)?;
    loop {
        let parent = node.parent()?;
        match parent.kind() {
            "if_expression" | "while_expression" => {
                if let Some(condition) = parent.child_by_field_name("condition") {
                    return Some(text(source, condition).trim().to_string());
                }
            }
            "match_expression" => {
                if let Some(scrutinee) = parent.child_by_field_name("scrutinee") {
                    return Some(text(source, scrutinee).trim().to_string());
                }
            }
            _ => {}
        }
        node = parent;
    }
}

/// The same body lowered to the one algebra.
pub fn core_ir(source: &str, name: &str) -> Result<CoreIR, String> {
    body_from_ast(source, name).map(|body| body.lower())
}

/// Lower a top-level `for`, `while`, or `match` function body directly from
/// tree-sitter-rust into structured `CoreIR::{Loop, Branch}` without string
/// slicing. Refuses any other shape by name.
pub fn lower_control_ast(source: &str, name: &str) -> Result<CoreIR, String> {
    let tree = tree(source).ok_or_else(|| "the file does not parse".to_string())?;
    let function = function_node(tree.root_node(), source, name)
        .ok_or_else(|| format!("no function `{name}`"))?;
    let body = function
        .child_by_field_name("body")
        .ok_or_else(|| "the function has no body".to_string())?;
    let statements = named_children(body);
    let [only] = statements.as_slice() else {
        return Err("not a single control expression".to_string());
    };
    lower_control_node(*only, source)
}

/// Lower a multi-statement function block from tree-sitter-rust into
/// structured `CoreIR::{Let, Loop, Branch, Seq}`. Succeeds only when the block
/// contains at least one structured control node (`for`, `while`, or `match`),
/// so trivial one-liners stay on the existing reader path.
pub fn lower_block_ast(source: &str, name: &str) -> Result<CoreIR, String> {
    let tree = tree(source).ok_or_else(|| "the file does not parse".to_string())?;
    let function = function_node(tree.root_node(), source, name)
        .ok_or_else(|| format!("no function `{name}`"))?;
    let body = function
        .child_by_field_name("body")
        .ok_or_else(|| "the function has no body".to_string())?;
    let statements = named_children(body);
    if statements.is_empty() {
        return Err("empty block".to_string());
    }
    let mut has_control = false;
    let mut lowered = Vec::with_capacity(statements.len());
    let mut index = 0usize;
    while index < statements.len() {
        let stmt = statements[index];
        // A fold head mid-block (let + loop) binds its accumulator as one
        // structured subterm; the surrounding statements keep their own
        // lowering. This is what makes proper-subterm folds visible to
        // the census instead of quoted text.
        if index + 1 < statements.len()
            && let Some((body, acc)) = accumulator_parts(stmt, statements[index + 1], source)
                .or_else(|| build_filter_map_parts(stmt, statements[index + 1], source))
                .or_else(|| build_map_parts(stmt, statements[index + 1], source))
        {
            has_control = true;
            lowered.push(CoreIR {
                node: CoreNode::Let {
                    name: acc,
                    value: Box::new(body.lower()),
                    body: Box::new(CoreIR::lit("()")),
                },
                span: None,
            });
            index += 2;
            continue;
        }
        index += 1;
        if let Ok(ir) = lower_control_node(stmt, source) {
            has_control = true;
            lowered.push(ir);
        } else if stmt.kind() == "let_declaration" {
            let pat = stmt
                .child_by_field_name("pattern")
                .map(|n| source[n.byte_range()].trim().to_string())
                .unwrap_or_else(|| "_".to_string());
            let val = stmt
                .child_by_field_name("value")
                .map(|n| {
                    lower_control_node(n, source)
                        .unwrap_or_else(|_| CoreIR::lit(source[n.byte_range()].trim().to_string()))
                })
                .unwrap_or_else(|| CoreIR::lit("()"));
            if matches!(
                val.node,
                CoreNode::Loop(_) | CoreNode::Branch { .. } | CoreNode::Fold(_)
            ) {
                has_control = true;
            }
            lowered.push(CoreIR {
                node: CoreNode::Let {
                    name: pat,
                    value: Box::new(val),
                    body: Box::new(CoreIR::lit("()")),
                },
                span: None,
            });
        } else {
            lowered.push(CoreIR::lit(source[stmt.byte_range()].trim().to_string()));
        }
    }
    if !has_control {
        return Err("block has no structured control node".to_string());
    }
    if lowered.len() == 1 {
        Ok(lowered.remove(0))
    } else {
        Ok(CoreIR {
            node: CoreNode::Seq(lowered),
            span: None,
        })
    }
}

fn lower_control_node(node: tree_sitter::Node<'_>, source: &str) -> Result<CoreIR, String> {
    let expr = if node.kind() == "expression_statement" {
        node.named_child(0).unwrap_or(node)
    } else {
        node
    };
    match expr.kind() {
        "for_expression" => {
            let pattern = expr
                .child_by_field_name("pattern")
                .map(|n| source[n.byte_range()].trim().to_string())
                .ok_or_else(|| "for_expression has no pattern".to_string())?;
            let value = expr
                .child_by_field_name("value")
                .map(|n| source[n.byte_range()].trim().to_string())
                .ok_or_else(|| "for_expression has no iterable".to_string())?;
            let loop_body = expr
                .child_by_field_name("body")
                .map(|n| source[n.byte_range()].trim().to_string())
                .ok_or_else(|| "for_expression has no body".to_string())?;
            Ok(CoreIR {
                node: CoreNode::Loop(CoreLoop {
                    header: Box::new(CoreIR::app(
                        "for_in",
                        vec![CoreIR::var(pattern), CoreIR::place(value)],
                    )),
                    body: Box::new(CoreIR::lit(loop_body)),
                    completion: None,
                }),
                span: None,
            })
        }
        "while_expression" => {
            let cond = expr
                .child_by_field_name("condition")
                .map(|n| source[n.byte_range()].trim().to_string())
                .ok_or_else(|| "while_expression has no condition".to_string())?;
            let loop_body = expr
                .child_by_field_name("body")
                .map(|n| source[n.byte_range()].trim().to_string())
                .ok_or_else(|| "while_expression has no body".to_string())?;
            Ok(CoreIR {
                node: CoreNode::Loop(CoreLoop {
                    header: Box::new(CoreIR::app("while", vec![CoreIR::lit(cond)])),
                    body: Box::new(CoreIR::lit(loop_body)),
                    completion: None,
                }),
                span: None,
            })
        }
        "match_expression" => {
            let scrutinee = expr
                .child_by_field_name("value")
                .map(|n| source[n.byte_range()].trim().to_string())
                .ok_or_else(|| "match_expression has no scrutinee".to_string())?;
            let block = expr
                .child_by_field_name("body")
                .ok_or_else(|| "match_expression has no arms".to_string())?;
            let arms: Vec<(String, String)> = named_children(block)
                .into_iter()
                .filter(|n| n.kind() == "match_arm")
                .filter_map(|arm| {
                    let pat = arm.child_by_field_name("pattern")?;
                    let val = arm.child_by_field_name("value")?;
                    Some((
                        source[pat.byte_range()].trim().to_string(),
                        source[val.byte_range()].trim().to_string(),
                    ))
                })
                .collect();
            if arms.is_empty() {
                return Err("match_expression has no arms".to_string());
            }
            let mut acc = CoreIR::lit("unreachable");
            for (pat, val) in arms.into_iter().rev() {
                if pat == "_" {
                    acc = CoreIR::lit(val);
                } else {
                    let guard = CoreIR::app(
                        "matches",
                        vec![CoreIR::place(scrutinee.clone()), CoreIR::lit(pat)],
                    );
                    acc = CoreIR {
                        node: CoreNode::Branch {
                            guard: Box::new(guard),
                            then: Box::new(CoreIR::lit(val)),
                            other: Box::new(acc),
                        },
                        span: None,
                    };
                }
            }
            Ok(acc)
        }
        other => Err(format!("unsupported control expression `{other}`")),
    }
}

/// A join site: the engine shape and guards, plus the source span and the
/// bindings the Rust emitter needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinSite {
    pub shape: JoinShape,
    pub guards: JoinGuards,
    /// The `let mut acc = 0;` through the outer loop's closing brace.
    pub span: (usize, usize),
    pub outer_pattern: Vec<String>,
    pub inner_pattern: Vec<String>,
    pub accumulator: String,
}

/// The shape and guards, without the source span.
/// The function's own source slice, for a re-read.
pub fn function_slice<'a>(source: &'a str, name: &str) -> Option<&'a str> {
    let tree = tree(source)?;
    let node = function_node(tree.root_node(), source, name)?;
    Some(&source[node.byte_range()])
}

pub fn join_shape(source: &str, name: &str) -> Result<(JoinShape, JoinGuards), String> {
    let site = join_site(source, name)?;
    Ok((site.shape, site.guards))
}

/// Read a nested equi-join from Rust source: `let mut acc = 0; for (...) in
/// left { for (...) in right { if <key equality> [&& <pure residual>] {
/// acc += 1; } } } acc`. The adapter owns the syntax; the engine's
/// `join_site` owns the build-probe plan and the obligations.
pub fn join_site(source: &str, name: &str) -> Result<JoinSite, String> {
    let tree = tree(source).ok_or_else(|| "the file does not parse".to_string())?;
    let function = function_node(tree.root_node(), source, name)
        .ok_or_else(|| format!("no function `{name}`"))?;
    let body = function
        .child_by_field_name("body")
        .ok_or_else(|| "the function has no body".to_string())?;
    let statements = named_children(body);
    let mut accumulator: Option<(String, usize, JoinBody)> = None;
    let mut outer: Option<tree_sitter::Node> = None;
    for statement in &statements {
        if statement.kind() == "let_declaration"
            && let (Some(pattern), Some(value)) = (
                statement.child_by_field_name("pattern"),
                statement.child_by_field_name("value"),
            )
        {
            let value_text = text(source, value).trim();
            let body = if value_text == "0" {
                Some(JoinBody::Count)
            } else if is_vec_new(value_text) {
                Some(JoinBody::Push)
            } else {
                None
            };
            if let Some(body) = body {
                let mut names = Vec::new();
                pattern_vars(source, pattern, &mut names);
                accumulator = names
                    .into_iter()
                    .next()
                    .map(|name| (name, statement.start_byte(), body));
            }
        }
        if expression(*statement).kind() == "for_expression" {
            outer = Some(expression(*statement));
        }
    }
    let (accumulator, let_start, body) = accumulator
        .ok_or_else(|| "no `let mut acc = 0` or `let mut out = Vec::new()`".to_string())?;
    let outer = outer.ok_or_else(|| "no outer loop".to_string())?;
    let outer_pattern = outer
        .child_by_field_name("pattern")
        .ok_or_else(|| "the outer loop has no pattern".to_string())?;
    let mut outer_vars = Vec::new();
    pattern_vars(source, outer_pattern, &mut outer_vars);
    let outer_collection = iterable(
        source,
        outer
            .child_by_field_name("value")
            .ok_or_else(|| "the outer loop has no collection".to_string())?,
    );
    let outer_body = outer
        .child_by_field_name("body")
        .ok_or_else(|| "the outer loop has no body".to_string())?;
    let inner = named_children(outer_body)
        .into_iter()
        .map(expression)
        .find(|node| node.kind() == "for_expression")
        .ok_or_else(|| "no inner loop".to_string())?;
    let inner_pattern = inner
        .child_by_field_name("pattern")
        .ok_or_else(|| "the inner loop has no pattern".to_string())?;
    let mut inner_vars = Vec::new();
    pattern_vars(source, inner_pattern, &mut inner_vars);
    let inner_collection = iterable(
        source,
        inner
            .child_by_field_name("value")
            .ok_or_else(|| "the inner loop has no collection".to_string())?,
    );
    let inner_body = inner
        .child_by_field_name("body")
        .ok_or_else(|| "the inner loop has no body".to_string())?;
    let inner_statements = named_children(inner_body);
    let if_expression = inner_statements
        .iter()
        .copied()
        .map(expression)
        .find(|node| node.kind() == "if_expression")
        .ok_or_else(|| "no conditional in the inner loop".to_string())?;
    let condition = if_expression
        .child_by_field_name("condition")
        .ok_or_else(|| "the conditional has no condition".to_string())?;
    let (equality, residual) = split_join_condition(source, condition)?;
    let (left_key, right_key) = key_pair(source, equality, &outer_vars, &inner_vars)?;
    let (body, projection) = check_body(source, if_expression, &accumulator, body)?;
    let tail = statements
        .last()
        .map(|node| text(source, *node).trim())
        .unwrap_or("");
    if tail != accumulator {
        return Err(format!("the tail is `{tail}`, not `{accumulator}`"));
    }
    let inner_text = text(source, inner_body);
    let guards = JoinGuards {
        independent_inner: !outer_vars
            .iter()
            .any(|variable| inner_collection.contains(variable.as_str())),
        pure_keys: residual.as_deref().is_none_or(pure_residual),
        total_key_eq: true,
        no_aliasing_mutation: inner_statements.len() == 1,
        no_control_escape: !inner_text.contains("break")
            && !inner_text.contains("return")
            && !inner_text.contains('?'),
        order_preserving_probe: true,
    };
    // The span starts at the line's indentation, so the emitted plan keeps the
    // source's own layout and the diff shows the real before/after.
    let line_start = source[..let_start].rfind('\n').map_or(0, |at| at + 1);
    Ok(JoinSite {
        span: (line_start, outer.end_byte()),
        shape: JoinShape {
            left: outer_collection,
            right: inner_collection,
            left_key,
            right_key,
            residual,
            body,
            projection,
        },
        guards,
        outer_pattern: outer_vars,
        inner_pattern: inner_vars,
        accumulator,
    })
}

/// A first-match lookup site: an outer loop over keys and one or more
/// `coll.iter().find(|row| row.field == key)` scans whose predicate is the same
/// equality. The engine's `JoinBody::First` owns the plan; this struct is the
/// Rust spelling the applier needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupSite {
    pub shape: JoinShape,
    pub guards: JoinGuards,
    /// The outer `for` statement, from its line's indentation to its `}`.
    pub span: (usize, usize),
    /// Absolute byte ranges of each `coll.iter().find(..)` call to substitute.
    pub finds: Vec<(usize, usize)>,
    pub outer_key: String,
    pub index_key: String,
    pub inner: String,
    pub binder: String,
}

/// Read a first-match lookup: `for (key, ..) in &map { let a =
/// coll.iter().find(|row| &row.field == key).map(..).unwrap_or(..); .. }`.
/// The two or more `find` scans share one equality predicate; the engine's
/// `JoinBody::First` builds one index and probes it. The output keeps the first
/// element in source order, so the emitted probe must be first-wins.
pub fn lookup_site(source: &str, name: &str) -> Result<LookupSite, String> {
    let tree = tree(source).ok_or_else(|| "the file does not parse".to_string())?;
    let function = function_node(tree.root_node(), source, name)
        .ok_or_else(|| format!("no function `{name}`"))?;
    let body = function
        .child_by_field_name("body")
        .ok_or_else(|| "the function has no body".to_string())?;
    let mut why = String::from("no first-match lookup loop");
    for statement in named_children(body) {
        let node = expression(statement);
        if node.kind() != "for_expression" {
            continue;
        }
        match read_lookup_loop(source, node) {
            Ok(site) => return Ok(site),
            Err(reason) => why = reason,
        }
    }
    Err(why)
}

fn read_lookup_loop(source: &str, outer: tree_sitter::Node) -> Result<LookupSite, String> {
    let pattern = outer
        .child_by_field_name("pattern")
        .ok_or_else(|| "the outer loop has no pattern".to_string())?;
    let mut outer_vars = Vec::new();
    pattern_vars(source, pattern, &mut outer_vars);
    let outer_key = outer_vars
        .first()
        .cloned()
        .ok_or_else(|| "the outer pattern binds no key".to_string())?;
    let outer_collection = iterable(
        source,
        outer
            .child_by_field_name("value")
            .ok_or_else(|| "the outer loop has no collection".to_string())?,
    );
    let loop_body = outer
        .child_by_field_name("body")
        .ok_or_else(|| "the outer loop has no body".to_string())?;
    let mut calls = Vec::new();
    find_calls(source, loop_body, &mut calls);
    if calls.is_empty() {
        return Err("the loop body has no `.iter().find(..)` scan".to_string());
    }
    let mut reads: Vec<(usize, usize, String, String, String, String)> = Vec::new();
    for call in &calls {
        reads.push(read_find(source, *call, &outer_key)?);
    }
    let (_, _, inner, index_key, binder, predicate) = reads[0].clone();
    for (_, _, other_inner, other_key, other_binder, other_predicate) in &reads {
        if other_inner != &inner || other_key != &index_key || other_binder != &binder {
            return Err("the find scans disagree on the collection or the key".to_string());
        }
        if other_predicate != &predicate {
            return Err("the find scans disagree on the predicate".to_string());
        }
    }
    let loop_text = text(source, loop_body);
    let independent_inner = !identity_tokens(&inner).contains(&outer_key.as_str());
    let guards = JoinGuards {
        independent_inner,
        pure_keys: pure_residual(&predicate),
        total_key_eq: true,
        no_aliasing_mutation: !predicate.contains("&mut") && !loop_text.contains("&mut"),
        no_control_escape: !loop_text.contains("break")
            && !loop_text.contains("return")
            && !loop_text.contains('?'),
        order_preserving_probe: true,
    };
    let finds = reads
        .iter()
        .map(|(start, end, ..)| (*start, *end))
        .collect();
    let line_start = source[..outer.start_byte()]
        .rfind('\n')
        .map_or(0, |at| at + 1);
    Ok(LookupSite {
        span: (line_start, outer.end_byte()),
        finds,
        outer_key: outer_key.clone(),
        index_key,
        inner,
        binder,
        guards,
        shape: JoinShape {
            left: outer_collection,
            right: reads[0].2.clone(),
            left_key: outer_key,
            right_key: reads[0].3.clone(),
            residual: None,
            body: JoinBody::First,
            projection: None,
        },
    })
}

/// One `.iter().find(|binder| <binder>.<field> == <outer key>)` call: its span,
/// the receiver, the inner field path, the binder, and the predicate text.
fn read_find(
    source: &str,
    call: tree_sitter::Node,
    outer_key: &str,
) -> Result<(usize, usize, String, String, String, String), String> {
    let function = call
        .child_by_field_name("function")
        .ok_or_else(|| "the find call has no function".to_string())?;
    if function.kind() != "field_expression" || field_name(source, function) != "find" {
        return Err("the call is not `.find(..)`".to_string());
    }
    let iter_call = function
        .child_by_field_name("value")
        .ok_or_else(|| "the find has no receiver".to_string())?;
    if iter_call.kind() != "call_expression" {
        return Err("the find receiver is not `.iter()`".to_string());
    }
    let iter_function = iter_call
        .child_by_field_name("function")
        .ok_or_else(|| "the iter call has no function".to_string())?;
    if iter_function.kind() != "field_expression" || field_name(source, iter_function) != "iter" {
        return Err("the receiver is not `.iter()`".to_string());
    }
    let inner = iterable(
        source,
        iter_function
            .child_by_field_name("value")
            .ok_or_else(|| "the iter has no collection".to_string())?,
    );
    let arguments = call
        .child_by_field_name("arguments")
        .ok_or_else(|| "the find has no arguments".to_string())?;
    let arguments = named_children(arguments);
    let [closure] = arguments.as_slice() else {
        return Err("the find does not take one closure".to_string());
    };
    let closure = *closure;
    if closure.kind() != "closure_expression" {
        return Err("the find argument is not a closure".to_string());
    }
    let parameters = closure
        .child_by_field_name("parameters")
        .ok_or_else(|| "the closure has no parameters".to_string())?;
    let mut binders = Vec::new();
    pattern_vars(source, parameters, &mut binders);
    let binder = binders
        .first()
        .cloned()
        .ok_or_else(|| "the closure binds no element".to_string())?;
    let predicate_node = closure
        .child_by_field_name("body")
        .ok_or_else(|| "the closure has no body".to_string())?;
    let predicate = text(source, predicate_node).trim().to_string();
    if predicate_node.kind() != "binary_expression" {
        return Err("the find predicate is not an equality".to_string());
    }
    let operator = predicate_node
        .child_by_field_name("operator")
        .map(|node| text(source, node).trim())
        .unwrap_or("");
    if operator != "==" {
        return Err(format!("the find predicate is `{operator}`, not `==`"));
    }
    let left = predicate_node
        .child_by_field_name("left")
        .ok_or_else(|| "the equality has no left".to_string())?;
    let right = predicate_node
        .child_by_field_name("right")
        .ok_or_else(|| "the equality has no right".to_string())?;
    let left = strip_ref(text(source, left).trim());
    let right = strip_ref(text(source, right).trim());
    let index_key = if left.starts_with(&format!("{binder}.")) && right == outer_key {
        left
    } else if right.starts_with(&format!("{binder}.")) && left == outer_key {
        right
    } else {
        return Err("the find predicate does not join the binder field to the key".to_string());
    };
    Ok((
        call.start_byte(),
        call.end_byte(),
        inner,
        index_key,
        binder,
        predicate,
    ))
}

fn field_name(source: &str, field: tree_sitter::Node) -> String {
    field
        .child_by_field_name("field")
        .map(|node| text(source, node).trim().to_string())
        .unwrap_or_default()
}

fn strip_ref(text: &str) -> String {
    text.strip_prefix('&').unwrap_or(text).trim().to_string()
}

fn identity_tokens(text: &str) -> Vec<&str> {
    text.split(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .filter(|token| !token.is_empty())
        .collect()
}

/// Collect every `..iter().find(..)` call under `node`, in source order.
fn find_calls<'t>(source: &str, node: tree_sitter::Node<'t>, out: &mut Vec<tree_sitter::Node<'t>>) {
    if node.kind() == "call_expression"
        && let Some(function) = node.child_by_field_name("function")
        && function.kind() == "field_expression"
        && field_name(source, function) == "find"
        && let Some(receiver) = function.child_by_field_name("value")
        && receiver.kind() == "call_expression"
        && let Some(iter_function) = receiver.child_by_field_name("function")
        && iter_function.kind() == "field_expression"
        && field_name(source, iter_function) == "iter"
    {
        out.push(node);
        return;
    }
    for child in named_children(node) {
        find_calls(source, child, out);
    }
}

fn pattern_vars(source: &str, node: tree_sitter::Node, out: &mut Vec<String>) {
    if node.kind() == "identifier" {
        let name = text(source, node).trim().to_string();
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
        return;
    }
    for child in named_children(node) {
        pattern_vars(source, child, out);
    }
}

fn iterable(source: &str, node: tree_sitter::Node) -> String {
    let raw = text(source, node).trim();
    raw.strip_prefix('&').unwrap_or(raw).trim().to_string()
}

fn split_join_condition<'a>(
    source: &str,
    condition: tree_sitter::Node<'a>,
) -> Result<(tree_sitter::Node<'a>, Option<String>), String> {
    if condition.kind() != "binary_expression" {
        return Err("the condition is not an equality".to_string());
    }
    let operator = condition
        .child_by_field_name("operator")
        .map(|node| text(source, node).trim())
        .unwrap_or("");
    if operator == "&&" {
        let left = condition
            .child_by_field_name("left")
            .ok_or_else(|| "a conjunction has no left".to_string())?;
        let right = condition
            .child_by_field_name("right")
            .ok_or_else(|| "a conjunction has no right".to_string())?;
        Ok((left, Some(text(source, right).trim().to_string())))
    } else if operator == "==" {
        Ok((condition, None))
    } else {
        Err(format!("the join predicate is `{operator}`, not `==`"))
    }
}

fn key_pair(
    source: &str,
    equality: tree_sitter::Node,
    outer_vars: &[String],
    inner_vars: &[String],
) -> Result<(String, String), String> {
    if equality.kind() != "binary_expression" {
        return Err("the join predicate is not an equality".to_string());
    }
    let operator = equality
        .child_by_field_name("operator")
        .map(|node| text(source, node).trim())
        .unwrap_or("");
    if operator != "==" {
        return Err(format!("the join predicate is `{operator}`, not `==`"));
    }
    let left = equality
        .child_by_field_name("left")
        .ok_or_else(|| "the equality has no left".to_string())?;
    let right = equality
        .child_by_field_name("right")
        .ok_or_else(|| "the equality has no right".to_string())?;
    let a = text(source, left).trim().to_string();
    let b = text(source, right).trim().to_string();
    if outer_vars.contains(&a) && inner_vars.contains(&b) {
        Ok((a, b))
    } else if outer_vars.contains(&b) && inner_vars.contains(&a) {
        Ok((b, a))
    } else {
        Err("the equality does not join an outer and an inner binder".to_string())
    }
}

/// The body is `acc += 1` (count) or `acc.push(expr)` (push). The declared
/// initializer decides which; a body that disagrees with it refuses.
fn check_body(
    source: &str,
    if_expression: tree_sitter::Node,
    accumulator: &str,
    declared: JoinBody,
) -> Result<(JoinBody, Option<String>), String> {
    let consequence = if_expression
        .child_by_field_name("consequence")
        .ok_or_else(|| "the conditional has no body".to_string())?;
    let statements = named_children(consequence);
    let [only] = statements.as_slice() else {
        return Err("the if body is not one statement".to_string());
    };
    let expression = expression(*only);
    match declared {
        JoinBody::Count => {
            if expression.kind() != "compound_assignment_expr" {
                return Err("the count body is not a compound assignment".to_string());
            }
            let left = expression
                .child_by_field_name("left")
                .map(|node| text(source, node).trim())
                .unwrap_or("");
            let operator = expression
                .child_by_field_name("operator")
                .map(|node| text(source, node).trim())
                .unwrap_or("");
            let right = expression
                .child_by_field_name("right")
                .map(|node| text(source, node).trim())
                .unwrap_or("");
            if left == accumulator && operator == "+=" && right == "1" {
                Ok((JoinBody::Count, None))
            } else {
                Err(format!("the if body is not `{accumulator} += 1`"))
            }
        }
        JoinBody::Push => {
            if expression.kind() != "call_expression" {
                return Err("the push body is not a call".to_string());
            }
            let function = expression
                .child_by_field_name("function")
                .map(|node| text(source, node).trim())
                .unwrap_or("");
            if function != format!("{accumulator}.push") {
                return Err(format!("the push function is not `{accumulator}.push`"));
            }
            let arguments = expression
                .child_by_field_name("arguments")
                .ok_or_else(|| "the push call has no arguments".to_string())?;
            let arguments = named_children(arguments);
            let [argument] = arguments.as_slice() else {
                return Err("the push call needs one argument".to_string());
            };
            Ok((
                JoinBody::Push,
                Some(text(source, *argument).trim().to_string()),
            ))
        }
        JoinBody::First => Err("the nested equi-join has no first body".to_string()),
    }
}

fn is_vec_new(text: &str) -> bool {
    text == "Vec::new()"
        || text == "std::vec::Vec::new()"
        || (text.starts_with("Vec::<") && text.ends_with(">::new()"))
        || (text.starts_with("std::vec::Vec::<") && text.ends_with(">::new()"))
}

fn pure_residual(text: &str) -> bool {
    let assigns = text.contains(" = ") || text.contains("+=") || text.contains("-=");
    let mutates = [
        "push(", "insert(", "remove(", "pop(", "clear(", "extend(", "append(",
    ]
    .iter()
    .any(|method| text.contains(method));
    !assigns && !mutates
}

/// A value-returning `if c { "A" } else if d { "B" } else { "C" }` is one
/// engine `Branch` chain. The condition is a bare boolean identifier and each
/// arm is one literal or a bare const/path; any other shape refuses by name.
/// The adapter owns the syntax; `synthesis::synthesize_cascade` owns the
/// minimum decision. A `let`-bound cascade is the dominant real shape, so the
/// value is read from a tail expression or the first `let name = if ...`.
pub fn branch_cascade(source: &str, name: &str) -> Result<CoreIR, String> {
    Ok(cascade_candidates(source, name)?
        .into_iter()
        .next()
        .expect("candidates are non-empty")
        .core)
}

/// One cascade value in a function: the engine `CoreIR` and the `if`
/// expression's source range.
struct CascadeCandidate {
    core: CoreIR,
    span: std::ops::Range<usize>,
}

/// Every `if` cascade value in `name`'s body: a tail expression, a `let`
/// binding, or a struct field initializer. A function may hold several (a
/// one-condition material binding before a shrinkable one); the applier tries
/// each in source order.
fn cascade_candidates(source: &str, name: &str) -> Result<Vec<CascadeCandidate>, String> {
    let tree = tree(source).ok_or_else(|| "the file does not parse".to_string())?;
    let function = function_node(tree.root_node(), source, name)
        .ok_or_else(|| format!("no function `{name}`"))?;
    let body = function
        .child_by_field_name("body")
        .ok_or_else(|| "the function has no body".to_string())?;
    let mut values = Vec::new();
    collect_cascade_values(source, body, &mut values);
    let mut candidates = Vec::new();
    let mut reasons = Vec::new();
    for (_label, node) in values {
        match cascade_core(source, node) {
            Ok(core) => candidates.push(CascadeCandidate {
                core,
                span: node.byte_range(),
            }),
            Err(reason) => reasons.push(reason),
        }
    }
    if candidates.is_empty() {
        return Err(reasons
            .into_iter()
            .next()
            .unwrap_or_else(|| "not an if-cascade".to_string()));
    }
    Ok(candidates)
}

/// A tail `if`, a `let name = if`, or a `field: if` value. The recursion stops
/// inside a collected `if`, so an arm is not offered as a second candidate.
fn collect_cascade_values<'a>(
    source: &str,
    node: tree_sitter::Node<'a>,
    out: &mut Vec<(Option<String>, tree_sitter::Node<'a>)>,
) {
    if node.kind() == "block"
        && let Some(last) = named_children(node).last()
    {
        let expression = expression(*last);
        if expression.kind() == "if_expression" {
            out.push((None, expression));
        }
    }
    for child in named_children(node) {
        match child.kind() {
            "let_declaration" | "field_initializer" => {
                let Some(value) = child.child_by_field_name("value") else {
                    continue;
                };
                if value.kind() != "if_expression" {
                    continue;
                }
                let label = child
                    .child_by_field_name("pattern")
                    .or_else(|| child.child_by_field_name("field"))
                    .map(|node| text(source, node).trim().to_string());
                out.push((label, value));
            }
            _ => collect_cascade_values(source, child, out),
        }
    }
}

/// The `CoreIR` decision chain of one `if` expression.
fn cascade_core(source: &str, mut node: tree_sitter::Node) -> Result<CoreIR, String> {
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

/// The source range of `name`'s first cascade value.
pub fn cascade_span(source: &str, name: &str) -> Result<std::ops::Range<usize>, String> {
    Ok(cascade_candidates(source, name)?
        .into_iter()
        .next()
        .expect("candidates are non-empty")
        .span)
}

/// The optimized decision `CoreIR` as Rust source: one `if`/`else if` chain.
pub fn render_cascade(core: &CoreIR) -> Result<String, String> {
    fn leaf(term: &CoreIR) -> Result<String, String> {
        match &term.node {
            CoreNode::Atom(Atom::Lit(text)) | CoreNode::Atom(Atom::Var(text)) => Ok(text.clone()),
            _ => Err(format!("a cascade leaf is not a literal: `{}`", term.key())),
        }
    }
    fn guard(term: &CoreIR) -> Result<String, String> {
        match &term.node {
            CoreNode::Atom(Atom::Var(name)) => Ok(name.clone()),
            _ => Err(format!("a cascade guard is not a name: `{}`", term.key())),
        }
    }
    if !matches!(&core.node, CoreNode::Branch { .. }) {
        return leaf(core);
    }
    let mut text = String::new();
    let mut current = core;
    let mut first = true;
    loop {
        match &current.node {
            CoreNode::Branch {
                guard: g,
                then,
                other,
            } => {
                let name = guard(g)?;
                if first {
                    text.push_str(&format!("if {name} {{ {} }}", leaf(then)?));
                    first = false;
                } else {
                    text.push_str(&format!(" else if {name} {{ {} }}", leaf(then)?));
                }
                current = other.as_ref();
            }
            _ => {
                text.push_str(&format!(" else {{ {} }}", leaf(current)?));
                return Ok(text);
            }
        }
    }
}

/// A certified rewrite: the source after the applier's splice and the engine's
/// synthesis that gated it. The host validates the synthesis again before it
/// writes; an applier never returns an uncertified edit.
#[derive(Debug, Clone)]
pub struct CertifiedEdit {
    pub source: String,
    pub synthesis: rheo_reason::adapter::Synthesis,
}

/// Rewrite `name`'s cascade to its minimum decision. A cascade with no saving
/// refuses by name; the caller re-reads the result (the read-back gate). The
/// rewrite is driven by the CEGIS table theory: no `Synthesis`, no edit.
pub fn apply_cascade(source: &str, name: &str) -> Result<CertifiedEdit, String> {
    let candidates = cascade_candidates(source, name)?;
    let mut minimal = false;
    let mut reason = String::new();
    for candidate in candidates {
        let synthesis = synthesize(&Shape::Table(candidate.core));
        let certificate = match rheo_reason::adapter::apply_synthesis(&synthesis, Theory::Table) {
            Ok(certificate) => certificate,
            Err(why) => {
                reason = format!("the cascade is not certified: {why}");
                continue;
            }
        };
        let CegisCertificate::Table(witness) = certificate else {
            reason = "the cascade certificate is not the table theory".to_string();
            continue;
        };
        if witness.checks_after >= witness.checks_before {
            minimal = true;
            continue;
        }
        let rendered = render_cascade(&synthesis.proposal.candidate)?;
        let span = candidate.span;
        let mut out = String::with_capacity(source.len() + rendered.len());
        out.push_str(&source[..span.start]);
        out.push_str(&rendered);
        out.push_str(&source[span.end..]);
        return Ok(CertifiedEdit {
            source: out,
            synthesis,
        });
    }
    Err(if minimal {
        "the cascade is already minimal".to_string()
    } else if reason.is_empty() {
        "the cascade is not certified".to_string()
    } else {
        reason
    })
}
/// Rewrite `name`'s redundant guard: `A op n && A op m` where one bound
/// implies the other becomes the single stronger guard. Returns the source and
/// the removed text. The exact rationals are the proof (`cegis::math_site`).
pub fn apply_math_guard(source: &str, name: &str) -> Result<(CertifiedEdit, String), String> {
    fn side(text: &str) -> Option<(String, GuardOp, String)> {
        let text = text.trim();
        for (token, op) in [
            (">=", GuardOp::Ge),
            ("<=", GuardOp::Le),
            (">", GuardOp::Gt),
            ("<", GuardOp::Lt),
        ] {
            let Some(at) = text.find(token) else {
                continue;
            };
            let subject = text[..at].trim();
            let bound = text[at + token.len()..].trim();
            if subject.is_empty() || bound.is_empty() {
                continue;
            }
            if !subject
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
            {
                continue;
            }
            return Some((subject.to_string(), op, bound.to_string()));
        }
        None
    }
    let slice = rheo_reason::adapter::function_slice(source, name)
        .ok_or_else(|| format!("no function `{name}`"))?;
    let at = source
        .find(slice)
        .ok_or_else(|| format!("`{name}` is not located"))?;
    let mut cursor = at;
    for raw in slice.split_inclusive('\n') {
        let line = raw.trim_end_matches('\n');
        let line_start = cursor;
        cursor += raw.len();
        let trimmed = line.trim();
        let mut body = trimmed;
        if let Some(rest) = body.strip_prefix("if ") {
            body = rest;
        }
        if let Some(rest) = body.strip_suffix('{') {
            body = rest.trim_end();
        }
        let (join, at) = if let Some(at) = body.find(" && ") {
            (GuardJoin::And, at)
        } else if let Some(at) = body.find(" || ") {
            (GuardJoin::Or, at)
        } else {
            continue;
        };
        let Some((subject, first_op, first_bound)) = side(&body[..at]) else {
            continue;
        };
        let Some((other, second_op, second_bound)) = side(&body[at + 4..]) else {
            continue;
        };
        if subject != other {
            continue;
        }
        let shape = MathShape {
            subject: subject.clone(),
            first: Guard {
                op: first_op,
                bound: first_bound,
            },
            second: Guard {
                op: second_op,
                bound: second_bound,
            },
            join,
        };
        let synthesis = synthesize(&Shape::Math(shape));
        let Ok(certificate) = rheo_reason::adapter::apply_synthesis(&synthesis, Theory::Math)
        else {
            continue;
        };
        let CegisCertificate::Math(witness) = certificate else {
            continue;
        };
        let Some(guard_at) = line.find(body) else {
            continue;
        };
        let guard_start = line_start + guard_at;
        let guard_end = guard_start + body.len();
        let mut out = String::with_capacity(source.len());
        out.push_str(&source[..guard_start]);
        out.push_str(&format!("{subject} {}", witness.kept_source));
        out.push_str(&source[guard_end..]);
        let removed = witness.removed.clone();
        return Ok((
            CertifiedEdit {
                source: out,
                synthesis,
            },
            removed,
        ));
    }
    Err("no redundant guard site".to_string())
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
    let (body, acc) = accumulator_parts(statements[0], statements[1], source)?;
    if tail(source, statements, 2)? != acc {
        return None;
    }
    Some(body)
}

/// The accumulator head: `let mut acc = init; for x in xs { acc op= e }`
/// with no tail check, so a larger block can bind the fold mid-sequence
/// (the subterm projection). The caller owns where the value flows next.
fn accumulator_parts(
    first: tree_sitter::Node,
    second: tree_sitter::Node,
    source: &str,
) -> Option<(Body, String)> {
    let (acc, init) = let_binding(source, first)?;
    let (pattern, iter, inner) = loop_parts(source, expression(second))?;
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
    let map = (value != pattern).then(|| (pattern.clone(), value.clone()));
    Some((
        Body::Reduce {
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
        },
        acc,
    ))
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
    let (body, out) = build_filter_map_parts(statements[0], statements[1], source)?;
    if text(source, statements[2]).trim() != out {
        return None;
    }
    Some(body)
}

/// The nested filter-map head: the `let mut out` + outer `for` with no
/// tail check, so a larger block can bind it mid-sequence.
fn build_filter_map_parts(
    first: tree_sitter::Node,
    second: tree_sitter::Node,
    source: &str,
) -> Option<(Body, String)> {
    let (out, init) = let_binding(source, first)?;
    if init != "Vec::new()" && !init.starts_with("Vec::with_capacity(") {
        return None;
    }
    let outer = expression(second);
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
    Some((
        Body::FilterMap {
            collection: format!("{pages}.flat_map(|{page}| {sentences})"),
            param: sentence.to_string(),
            value,
        },
        out,
    ))
}

/// One tail `.into_iter()/.iter().min_by_key(|x| key)` expression is the
/// engine's `ArgMin` (element, first tie, total key, partial empty). The
/// contract defaults are the ones `min_by_key` states; a chain outside this
/// shape refuses, not guessed.
fn build_argmin(statements: &[tree_sitter::Node], source: &str) -> Option<Body> {
    let [tail] = statements else {
        return None;
    };
    let mut call = expression(*tail);
    // A return adaptation: `.iter().min_by_key(..).copied()` returns the owned
    // element. The suffix is the writer's return spelling, not the contract.
    if call.kind() == "call_expression"
        && let Some(function) = call.child_by_field_name("function")
        && function.kind() == "field_expression"
        && matches!(field_name(source, function).as_str(), "copied" | "cloned")
        && let Some(inner) = function.child_by_field_name("value")
        && inner.kind() == "call_expression"
    {
        call = inner;
    }
    if call.kind() != "call_expression" {
        return None;
    }
    let function = call.child_by_field_name("function")?;
    if function.kind() != "field_expression" || field_name(source, function) != "min_by_key" {
        return None;
    }
    let receiver = function.child_by_field_name("value")?;
    if receiver.kind() != "call_expression" {
        return None;
    }
    let receiver_function = receiver.child_by_field_name("function")?;
    if receiver_function.kind() != "field_expression" {
        return None;
    }
    let method = field_name(source, receiver_function);
    if method != "iter" && method != "into_iter" {
        return None;
    }
    let collection = iterable(source, receiver_function.child_by_field_name("value")?);
    let arguments = call.child_by_field_name("arguments")?;
    let arguments = named_children(arguments);
    let [closure] = arguments.as_slice() else {
        return None;
    };
    let closure = *closure;
    if closure.kind() != "closure_expression" {
        return None;
    }
    // `Body::ArgMin` carries one binder. A tuple/struct pattern
    // (`|(_, length)| *length`) cannot be spelled back without inventing a
    // destructure, so the lens refuses it instead of flattening it.
    let parameters = closure.child_by_field_name("parameters")?;
    let names = if parameters.kind() == "identifier" {
        vec![parameters]
    } else {
        named_children(parameters)
    };
    let [only] = names.as_slice() else {
        return None;
    };
    if only.kind() != "identifier" {
        return None;
    }
    let binder = text(source, *only).trim().to_string();
    if binder.is_empty() {
        return None;
    }
    let key = text(source, closure.child_by_field_name("body")?)
        .trim()
        .to_string();
    if key.is_empty() {
        return None;
    }
    Some(Body::ArgMin {
        transform: Transform {
            collection,
            filter: None,
            map: None,
            map_ref: false,
            fallible: false,
            copied: false,
            cloned: false,
            prefix: Vec::new(),
            binders: None,
        },
        key: (binder, key),
        target: ArgTarget::Element,
        tie: Tie::First,
        order: KeyOrder::Total,
        no_winner: NoWinner::Partial,
    })
}

fn build_map(statements: &[tree_sitter::Node], source: &str) -> Option<Body> {
    if statements.len() != 3 {
        return None;
    }
    let (body, out) = build_map_parts(statements[0], statements[1], source)?;
    if tail(source, statements, 2)? != out {
        return None;
    }
    Some(body)
}

/// The build head: `let mut out = Vec::new(); for x in xs { out.push(e) }`
/// with no tail check, so a larger block can bind the transform mid-block.
fn build_map_parts(
    first: tree_sitter::Node,
    second: tree_sitter::Node,
    source: &str,
) -> Option<(Body, String)> {
    let (out, init) = let_binding(source, first)?;
    if init != "Vec::new()" && !init.starts_with("Vec::with_capacity(") {
        return None;
    }
    let (pattern, iter, inner) = loop_parts(source, expression(second))?;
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
    let map = (value != pattern).then(|| (pattern.clone(), value.clone()));
    Some((
        Body::Transform(Transform {
            collection: iter,
            filter: None,
            map,
            map_ref: false,
            fallible: false,
            copied: false,
            cloned: false,
            prefix: Vec::new(),
            binders: None,
        }),
        out,
    ))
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
            CoreIR::branch(CoreIR::var("c"), CoreIR::lit("\"Y\""), CoreIR::lit("\"X\"")).key()
        );
    }

    #[test]
    fn the_orphan_join_reads_from_source() {
        let source = r#"
use std::collections::BTreeSet;
fn count_orphaned_holds(
    holds: &[(String, String)],
    asserts: &[(String, String)],
    scopes: &BTreeSet<(String, String)>,
) -> usize {
    let mut orphaned = 0;
    for (scope, claim) in holds {
        for (argument, asserted_claim) in asserts {
            if asserted_claim == claim && !scopes.contains(&(argument.clone(), scope.clone())) {
                orphaned += 1;
            }
        }
    }
    orphaned
}
"#;
        let (shape, guards) = join_shape(source, "count_orphaned_holds").expect("join shape");
        assert_eq!(shape.left, "holds");
        assert_eq!(shape.right, "asserts");
        assert_eq!(shape.left_key, "claim");
        assert_eq!(shape.right_key, "asserted_claim");
        assert!(
            shape
                .residual
                .as_deref()
                .is_some_and(|residual| residual.contains("scopes.contains")),
            "{shape:?}"
        );
        assert!(guards.all(), "{guards:?}");
        let synthesis = rheo_reason::adapter::join_site(&shape, guards);
        assert!(synthesis.live(), "{}", synthesis.receipt());
        let certificate = synthesis.certificate.expect("certificate");
        assert!(
            certificate.receipt().contains("scopes.contains"),
            "{}",
            certificate.receipt()
        );
    }

    #[test]
    fn a_push_join_reads_from_source() {
        let source = r#"
fn matching(xs: &[(u32, u32)], ys: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    for (xk, xv) in xs {
        for (yk, yv) in ys {
            if xk == yk {
                out.push((*xk, *yv));
            }
        }
    }
    out
}
"#;
        let (shape, guards) = join_shape(source, "matching").expect("push shape");
        assert_eq!(shape.body, JoinBody::Push);
        assert_eq!(shape.projection.as_deref(), Some("(*xk, *yv)"));
        assert_eq!(shape.left_key, "xk");
        assert_eq!(shape.right_key, "yk");
        assert!(guards.all(), "{guards:?}");
    }

    #[test]
    fn a_nested_loop_without_an_equality_refuses() {
        let source = r#"
fn count_pairs(xs: &[(u32, u32)], ys: &[(u32, u32)]) -> usize {
    let mut count = 0;
    for (xk, _) in xs {
        for (yk, _) in ys {
            if xk != yk {
                count += 1;
            }
        }
    }
    count
}
"#;
        assert!(join_shape(source, "count_pairs").is_err());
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
    fn a_cascade_applies_and_re_reads_to_the_same_table() {
        let source = r#"
const IRON: &str = "iron";
const SKIN: &str = "skin";
fn glove(heavy_armor: bool, clothed: bool) -> &'static str {
    let glove_mat = if heavy_armor { IRON } else if clothed { SKIN } else { SKIN };
    glove_mat
}
"#;
        let read = |text: &str| {
            synthesize_cascade(
                &branch_cascade(text, "glove").expect("cascade"),
                CascadeOptions::default(),
            )
            .expect("synthesize")
        };
        let original = read(source);
        let applied = apply_cascade(source, "glove").expect("apply").source;
        assert!(applied.contains("if heavy_armor"), "{applied}");
        // The optimized decision may drop an irrelevant condition; compare its
        // output on every original assignment, projected onto its own names.
        let reduced = read(&applied);
        for class in &original.classes {
            let key: std::collections::BTreeMap<String, bool> = reduced
                .conditions
                .iter()
                .map(|condition| (condition.clone(), class.values[condition]))
                .collect();
            let expected = reduced
                .classes
                .iter()
                .find(|candidate| candidate.values == key)
                .map(|candidate| candidate.output.clone());
            assert_eq!(Some(class.output.clone()), expected, "{:?}", class.values);
        }
    }

    #[test]
    fn a_redundant_guard_is_removed() {
        let source = "pub fn accepts(energy: f64) -> bool {\n    if energy >= 1.75 && energy >= 1.8 {\n        true\n    } else {\n        false\n    }\n}\n";
        let (edit, removed) = apply_math_guard(source, "accepts").expect("applied");
        let applied = edit.source;
        assert_eq!(removed, ">= 1.75");
        assert!(applied.contains("energy >= 1.8"), "{applied}");
        assert!(!applied.contains("1.75"), "{applied}");
    }

    #[test]
    fn a_dead_disjunct_is_removed() {
        // `distance <= 1.0 || distance < 1.0e-6`: the second disjunct implies
        // the first, so the disjunction is `distance <= 1`. The dual of the
        // `&&` law; the exponent is parsed exactly.
        let source = "pub fn near(distance: f64) -> bool {\n    if distance <= 1.0 || distance < 1.0e-6 {\n        true\n    } else {\n        false\n    }\n}\n";
        let (edit, removed) = apply_math_guard(source, "near").expect("applied");
        let applied = edit.source;
        assert_eq!(removed, "< 0.000001");
        // The canonical proof is `<= 1`; the writer keeps the source `1.0`.
        assert!(applied.contains("distance <= 1.0"), "{applied}");
        assert!(!applied.contains("1.0e-6"), "{applied}");
    }

    #[test]
    fn a_non_literal_arm_refuses() {
        let source = r#"fn label(a: bool) -> u32 { if a { compute() } else { 0 } }"#;
        assert!(branch_cascade(source, "label").is_err());
    }

    #[test]
    fn a_compound_guard_refuses() {
        let source =
            r#"fn label(a: bool, b: bool) -> &'static str { if a && b { "A" } else { "B" } }"#;
        assert!(branch_cascade(source, "label").is_err());
    }
}

#[cfg(test)]
mod cascade_certificate_tests {
    use super::apply_cascade;

    #[test]
    fn a_cascade_rewrite_is_certified_by_the_table_theory() {
        let source = r#"
const IRON: &str = "iron";
const SKIN: &str = "skin";
fn glove(heavy_armor: bool, clothed: bool) -> &'static str {
    let glove_mat = if heavy_armor { IRON } else if clothed { SKIN } else { SKIN };
    glove_mat
}
"#;
        let applied = apply_cascade(source, "glove").expect("certified").source;
        assert!(applied.contains("if heavy_armor"), "{applied}");
    }

    #[test]
    fn a_second_cascade_is_read_when_the_first_is_minimal() {
        // The real `sculpt.rs` shape: a one-condition material binding before
        // the shrinkable glove cascade. The reader must not stop at the first.
        let source = r#"
const IRON: &str = "iron";
const SKIN: &str = "skin";
fn pick(heavy_armor: bool, clothed: bool) -> &'static str {
    let sleeve = if heavy_armor { IRON } else { SKIN };
    let glove = if heavy_armor { IRON } else if clothed { SKIN } else { SKIN };
    let _ = sleeve;
    glove
}
"#;
        let applied = apply_cascade(source, "pick")
            .expect("the second cascade")
            .source;
        assert!(
            applied.contains("let glove = if heavy_armor { IRON } else { SKIN };"),
            "{applied}"
        );
        assert!(
            !applied
                .lines()
                .any(|line| line.contains("clothed") && line.contains("glove")),
            "{applied}"
        );
    }

    #[test]
    fn a_cascade_with_no_certificate_does_not_rewrite() {
        // One condition is the minimum: the table has no saving, so the
        // driver is not `Live` and the applier refuses.
        let source = "fn raw(x: bool) -> &'static str { if x { \"a\" } else { \"b\" } }";
        let error = apply_cascade(source, "raw").expect_err("no saving");
        assert!(
            error.contains("not certified") || error.contains("already minimal"),
            "{error}"
        );
    }
}

#[cfg(test)]
mod control_ast_tests {
    use super::*;

    #[test]
    fn for_while_and_match_lower_to_structured_core_ir() {
        let for_src = "fn walk(xs: &[i32]) { for x in xs { println!(\"{x}\"); } }";
        let for_ir = lower_control_ast(for_src, "walk").expect("for");
        assert!(matches!(for_ir.node, CoreNode::Loop(_)), "{for_ir:?}");
        assert!(for_ir.key().contains("for_in"), "{}", for_ir.key());

        let while_src = "fn spin(mut n: usize) { while n > 0 { n -= 1; } }";
        let while_ir = lower_control_ast(while_src, "spin").expect("while");
        assert!(matches!(while_ir.node, CoreNode::Loop(_)), "{while_ir:?}");
        assert!(while_ir.key().contains("while"), "{}", while_ir.key());

        let match_src =
            "fn label(x: i32) -> &'static str { match x { 0 => \"zero\", _ => \"other\" } }";
        let match_ir = lower_control_ast(match_src, "label").expect("match");
        assert!(
            matches!(match_ir.node, CoreNode::Branch { .. }),
            "{match_ir:?}"
        );
        assert!(match_ir.key().contains("matches"), "{}", match_ir.key());

        let block_src = "fn count_pos(xs: &[i32]) -> usize { let mut n = 0; for x in xs { if *x > 0 { n += 1; } } n }";
        let block_ir = lower_block_ast(block_src, "count_pos").expect("block");
        assert!(matches!(block_ir.node, CoreNode::Seq(_)), "{block_ir:?}");
        assert!(block_ir.key().contains("for_in"), "{}", block_ir.key());
    }

    fn contains_fold(term: &CoreIR) -> bool {
        match &term.node {
            CoreNode::Fold(_) => true,
            CoreNode::App { args, .. } => args.iter().any(contains_fold),
            CoreNode::Let { value, body, .. } => contains_fold(value) || contains_fold(body),
            CoreNode::Branch { guard, then, other } => {
                contains_fold(guard) || contains_fold(then) || contains_fold(other)
            }
            CoreNode::Loop(loop_) => {
                contains_fold(&loop_.header)
                    || contains_fold(&loop_.body)
                    || loop_.completion.as_deref().is_some_and(contains_fold)
            }
            CoreNode::Seq(terms) => terms.iter().any(contains_fold),
            CoreNode::Law(law) => {
                contains_fold(&law.body) || law.guard.as_deref().is_some_and(contains_fold)
            }
            CoreNode::Atom(_) => false,
        }
    }

    #[test]
    fn a_fold_head_mid_block_lowers_to_a_fold_subterm() {
        // Prelude and tail statements surround the accumulator: the fold
        // is a proper subterm of the block, not the whole body.
        let src = "fn total(values: &[i64]) -> i64 { let scale = 2; let mut sum = 0; for v in values { sum += *v; } sum * scale }";
        let ir = lower_block_ast(src, "total").expect("block");
        assert!(matches!(ir.node, CoreNode::Seq(_)), "{ir:?}");
        assert!(contains_fold(&ir), "{}", ir.key());
        assert!(
            ir.key().contains("\"sum\"") || ir.key().contains("fold("),
            "{}",
            ir.key()
        );
        let built = "fn doubled(values: &[i64]) -> Vec<i64> { let n = values.len(); let mut out = Vec::new(); for v in values { out.push(*v * 2); } out }";
        let ir = lower_block_ast(built, "doubled").expect("build block");
        assert!(ir.key().contains("\"map\""), "{}", ir.key());
        // A non-identity accumulator refuses the fold head and stays a loop.
        let wrong = "fn total(values: &[i64]) -> i64 { let scale = 2; let mut sum = 5; for v in values { sum += *v; } sum * scale }";
        let ir = lower_block_ast(wrong, "total").expect("loop block");
        assert!(!contains_fold(&ir), "{}", ir.key());
        assert!(ir.key().contains("for_in"), "{}", ir.key());
    }
}
