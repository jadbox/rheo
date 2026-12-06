//! The TypeScript first-match lookup applier.
//!
//! One outer `for … of` loop scans the same collection once per key with
//! `coll.find((row) => row.field === key)`. The engine's `cegis::JoinBody::First`
//! owns the plan and the six obligations; this module reads the TypeScript
//! spelling, mints the guards, and emits one `Map` build plus a `get`.
//!
//! The applier is certificate-gated: a synthesis that is not `Live`, or one
//! whose certificate is not the join theory, refuses and the source is
//! untouched.

use crate::code_ts::{function_node, has_token, named_children, text, ts_tree};
use rheo_reason::adapter::identifier as simple;
use rheo_reason::adapter::{
    JoinBody, JoinGuards, JoinShape, Shape, Theory, apply_synthesis, synthesize,
};
use tree_sitter::Node;

/// A first-match lookup site: the outer loop, the scans to replace, and the
/// engine's shape and guards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupSite {
    pub shape: JoinShape,
    pub guards: JoinGuards,
    /// The outer `for … of` statement, from its line's indentation to its `}`.
    pub span: (usize, usize),
    /// Absolute byte ranges of each `coll.find(..)` call to substitute.
    pub finds: Vec<(usize, usize)>,
    /// The key the outer loop binds, e.g. `relation`.
    pub outer_key: String,
    /// The indexed field on the inner row, e.g. `row.relation`.
    pub index_key: String,
    /// The inner collection, e.g. `accepted`.
    pub inner: String,
    /// The closure's binder, e.g. `row`.
    pub binder: String,
}

/// The rewrite and its receipt. `source` is the whole file with the lookup
/// region replaced; `digest` is the red-before commitment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupApply {
    pub name: String,
    pub before: String,
    pub after: String,
    pub source: String,
    pub digest: u64,
    pub lines_before: usize,
    pub lines_after: usize,
    /// The engine theory's receipt: the cost and the obligations.
    pub plan: String,
    pub reread: Result<(), String>,
}

impl LookupApply {
    pub fn receipt(&self) -> String {
        format!(
            "{}; lines {} -> {}; red-before {:016x}; re-read {}",
            self.plan,
            self.lines_before,
            self.lines_after,
            self.digest,
            match &self.reread {
                Ok(()) => "ok".to_string(),
                Err(reason) => format!("refused: {reason}"),
            }
        )
    }
}

/// Read a first-match lookup from the free function `name`.
pub fn lookup_site(source: &str, name: &str) -> Result<LookupSite, String> {
    let tree = ts_tree(source).ok_or_else(|| "the file does not parse".to_string())?;
    let function = function_node(&tree, source, name)
        .ok_or_else(|| format!("no function `{name}` in the file"))?;
    let body = function
        .child_by_field_name("body")
        .ok_or_else(|| "the function has no body".to_string())?;
    let statements = if body.kind() == "statement_block" {
        named_children(body)
    } else {
        vec![body]
    };
    let mut why = String::from("no first-match lookup loop");
    for statement in statements {
        let node = expression(statement);
        if !is_for_of(source, node) {
            continue;
        }
        match read_lookup_loop(source, node) {
            Ok(site) => return Ok(site),
            Err(reason) => why = reason,
        }
    }
    Err(why)
}

/// The applier: the engine's `synthesize` + `apply_synthesis` gate, then the
/// Map build and probe. No certificate, no edit.
pub fn apply_lookup(source: &str, name: &str) -> Result<LookupApply, String> {
    apply_lookup_with(source, name, default_lookup_prover)
}

/// The no-bypass injection point: `|_, _| None` refuses every rewrite and the
/// source is untouched.
pub fn apply_lookup_with<F>(source: &str, name: &str, certify: F) -> Result<LookupApply, String>
where
    F: Fn(&JoinShape, JoinGuards) -> Option<String>,
{
    let site = lookup_site(source, name)?;
    if source_has_ident(source, "byRelation") {
        return Err("the source already binds `byRelation`".to_string());
    }
    let plan = certify(&site.shape, site.guards)
        .ok_or_else(|| "the first-match lookup is not certified".to_string())?;
    let (start, end) = site.span;
    let before = source[start..end].to_string();
    let indent: String = before
        .chars()
        .take_while(|ch| *ch == ' ' || *ch == '\t')
        .collect();
    let after = emit_lookup(source, &site, &indent)?;
    let lines_before = before.lines().count();
    let lines_after = after.lines().count();
    let digest = fnv(&before);
    let mut updated = String::with_capacity(source.len() + after.len());
    updated.push_str(&source[..start]);
    updated.push_str(&after);
    updated.push_str(&source[end..]);
    // Re-read the emitted function with the adapter's own reader.
    let reread = crate::code_ts::explain_function(&updated, name).map(|_| ());
    if let Err(reason) = &reread {
        return Err(format!("the emitted plan does not read back: {reason}"));
    }
    Ok(LookupApply {
        name: name.to_string(),
        before,
        after,
        source: updated,
        digest,
        lines_before,
        lines_after,
        plan,
        reread,
    })
}

fn default_lookup_prover(shape: &JoinShape, guards: JoinGuards) -> Option<String> {
    let synthesis = synthesize(&Shape::Join(shape.clone(), guards));
    let certificate = apply_synthesis(&synthesis, Theory::Join).ok()?;
    Some(format!(
        "{}; {}",
        synthesis.receipt(),
        certificate.receipt()
    ))
}

fn read_lookup_loop(source: &str, outer: Node) -> Result<LookupSite, String> {
    let left = outer
        .child_by_field_name("left")
        .ok_or_else(|| "the loop has no pattern".to_string())?;
    let outer_key =
        first_binding(source, left).ok_or_else(|| "the outer pattern binds no key".to_string())?;
    let outer_collection = text(
        source,
        outer
            .child_by_field_name("right")
            .ok_or_else(|| "the loop has no collection".to_string())?,
    )
    .trim()
    .to_string();
    let loop_body = outer
        .child_by_field_name("body")
        .ok_or_else(|| "the loop has no body".to_string())?;
    let mut calls = Vec::new();
    find_calls(source, loop_body, &mut calls);
    if calls.is_empty() {
        return Err("the loop body has no `.find(..)` scan".to_string());
    }
    let mut reads = Vec::new();
    for call in &calls {
        reads.push(read_find(source, *call, &outer_key)?);
    }
    let (_, _, inner, index_key, binder, predicate) = reads[0].clone();
    for (_, _, other_inner, other_key, other_binder, other_predicate) in &reads {
        if other_inner != &inner || other_key != &index_key || other_binder != &binder {
            return Err("the find scans disagree on the collection, key, or binder".to_string());
        }
        if other_predicate != &predicate {
            return Err("the find scans disagree on the predicate".to_string());
        }
    }
    let loop_text = text(source, loop_body);
    let independent_inner = !identity_tokens(&inner).contains(&outer_key.as_str());
    let guards = JoinGuards {
        independent_inner,
        pure_keys: true,
        total_key_eq: true,
        no_aliasing_mutation: !mutates(loop_text, &inner),
        no_control_escape: !escapes(loop_text),
        order_preserving_probe: true,
    };
    let line_start = source[..outer.start_byte()]
        .rfind('\n')
        .map_or(0, |at| at + 1);
    Ok(LookupSite {
        span: (line_start, outer.end_byte()),
        finds: reads
            .iter()
            .map(|(start, end, ..)| (*start, *end))
            .collect(),
        outer_key: outer_key.clone(),
        index_key: index_key.clone(),
        inner: inner.clone(),
        binder: binder.clone(),
        guards,
        shape: JoinShape {
            left: outer_collection,
            right: inner,
            left_key: outer_key,
            right_key: index_key,
            residual: None,
            body: JoinBody::First,
            projection: None,
        },
    })
}

/// One `receiver.find((binder) => binder.field === key)` call: its span, the
/// receiver, the indexed field, the binder, and the predicate text.
fn read_find(
    source: &str,
    call: Node,
    outer_key: &str,
) -> Result<(usize, usize, String, String, String, String), String> {
    let function = call
        .child_by_field_name("function")
        .ok_or_else(|| "the find call has no function".to_string())?;
    if function.kind() != "member_expression" {
        return Err("the call is not `.find(..)`".to_string());
    }
    let property = function
        .child_by_field_name("property")
        .map(|node| text(source, node).trim())
        .unwrap_or("");
    if property != "find" {
        return Err("the call is not `.find(..)`".to_string());
    }
    let inner = text(
        source,
        function
            .child_by_field_name("object")
            .ok_or_else(|| "the find has no receiver".to_string())?,
    )
    .trim()
    .to_string();
    let arguments = call
        .child_by_field_name("arguments")
        .ok_or_else(|| "the find has no arguments".to_string())?;
    let arguments = named_children(arguments);
    let [closure] = arguments.as_slice() else {
        return Err("the find does not take one callback".to_string());
    };
    if closure.kind() != "arrow_function" {
        return Err("the find argument is not an arrow".to_string());
    }
    let binder = arrow_binder(source, *closure)
        .ok_or_else(|| "the arrow's parameter is not a plain binder".to_string())?;
    let predicate_node = closure
        .child_by_field_name("body")
        .ok_or_else(|| "the arrow has no body".to_string())?;
    if predicate_node.kind() != "binary_expression" {
        return Err("the find predicate is not an equality".to_string());
    }
    let operator = predicate_node
        .child_by_field_name("operator")
        .map(|node| text(source, node).trim())
        .unwrap_or("");
    if operator != "===" {
        return Err(format!("the find predicate is `{operator}`, not `===`"));
    }
    let left = predicate_node
        .child_by_field_name("left")
        .ok_or_else(|| "the equality has no left".to_string())?;
    let right = predicate_node
        .child_by_field_name("right")
        .ok_or_else(|| "the equality has no right".to_string())?;
    let left_text = normalize(text(source, left));
    let right_text = normalize(text(source, right));
    let index_key = if left_text.starts_with(&format!("{binder}.")) && right_text == outer_key {
        left_text.clone()
    } else if right_text.starts_with(&format!("{binder}.")) && left_text == outer_key {
        right_text.clone()
    } else {
        return Err("the find predicate does not join the binder field to the key".to_string());
    };
    let predicate = normalize(&format!("{left_text} === {right_text}"));
    Ok((
        call.start_byte(),
        call.end_byte(),
        inner,
        index_key,
        binder,
        predicate,
    ))
}

/// Emit the index build and probe-preserving loop. First-match is a `has`
/// guard before `set`; a last-wins `set` changes the answer when a relation
/// repeats.
fn emit_lookup(source: &str, site: &LookupSite, indent: &str) -> Result<String, String> {
    let (start, end) = site.span;
    let loop_text = &source[start..end];
    let brace = loop_text
        .find('{')
        .ok_or_else(|| "the outer loop has no opening brace".to_string())?;
    let unit = indent_unit(loop_text, brace, indent);
    let mut out = String::new();
    out.push_str(&format!("{indent}const byRelation = new Map();\n"));
    out.push_str(&format!(
        "{indent}for (const {binder} of {inner}) {{\n",
        binder = site.binder,
        inner = site.inner
    ));
    out.push_str(&format!(
        "{indent}{unit}if (!byRelation.has({key})) byRelation.set({key}, {binder});\n",
        key = site.index_key,
        binder = site.binder
    ));
    out.push_str(&format!("{indent}}}\n"));
    let probe = format!("byRelation.get({})", site.outer_key);
    let mut spans: Vec<(usize, usize)> = site
        .finds
        .iter()
        .map(|(a, b)| (a - start, b - start))
        .collect();
    spans.sort_by_key(|(a, _)| *a);
    let mut body = loop_text.to_string();
    for (a, b) in spans.into_iter().rev() {
        body.replace_range(a..b, &probe);
    }
    out.push_str(&body);
    Ok(out)
}

fn indent_unit(loop_text: &str, brace: usize, indent: &str) -> String {
    let after = &loop_text[brace + 1..];
    for line in after.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let lead: String = line
            .chars()
            .take_while(|ch| *ch == ' ' || *ch == '\t')
            .collect();
        if let Some(extra) = lead.strip_prefix(indent)
            && !extra.is_empty()
        {
            return extra.to_string();
        }
        break;
    }
    "  ".to_string()
}

fn is_for_of(source: &str, node: Node) -> bool {
    node.kind() == "for_in_statement" && has_token(source, node, "of")
}

fn expression(statement: Node) -> Node {
    if statement.kind() == "expression_statement" {
        named_children(statement)
            .into_iter()
            .next()
            .unwrap_or(statement)
    } else {
        statement
    }
}

/// Collect every `receiver.find(..)` call under `node`, in source order. A
/// nested callback is not the outer scan, so its body is not traversed.
fn find_calls<'t>(source: &str, node: Node<'t>, out: &mut Vec<Node<'t>>) {
    if node.kind() == "call_expression"
        && let Some(function) = node.child_by_field_name("function")
        && function.kind() == "member_expression"
        && function
            .child_by_field_name("property")
            .map(|property| text(source, property).trim() == "find")
            .unwrap_or(false)
    {
        out.push(node);
        return;
    }
    if matches!(
        node.kind(),
        "arrow_function" | "function" | "function_expression" | "generator_function"
    ) {
        return;
    }
    for child in named_children(node) {
        find_calls(source, child, out);
    }
}

fn first_binding(source: &str, pattern: Node) -> Option<String> {
    match pattern.kind() {
        "identifier" => Some(text(source, pattern).trim().to_string()),
        "array_pattern" | "object_pattern" => {
            for child in named_children(pattern) {
                if let Some(name) = first_binding(source, child) {
                    return Some(name);
                }
            }
            None
        }
        _ => None,
    }
}

fn mutates(loop_text: &str, inner: &str) -> bool {
    const MUTATORS: [&str; 9] = [
        "push",
        "pop",
        "shift",
        "unshift",
        "splice",
        "sort",
        "reverse",
        "fill",
        "copyWithin",
    ];
    for mutator in MUTATORS {
        if loop_text.contains(&format!("{inner}.{mutator}(")) {
            return true;
        }
    }
    loop_text.contains(&format!("{inner} =")) || loop_text.contains(&format!("{inner}["))
}

fn escapes(loop_text: &str) -> bool {
    ["return", "break", "throw", "continue"]
        .iter()
        .any(|word| identity_tokens(loop_text).contains(word))
}

fn source_has_ident(source: &str, name: &str) -> bool {
    identity_tokens(source).contains(&name)
}

fn arrow_binder(source: &str, closure: Node) -> Option<String> {
    if let Some(parameter) = closure.child_by_field_name("parameter") {
        let name = text(source, parameter).trim();
        return simple(name).then(|| name.to_string());
    }
    let parameters = closure.child_by_field_name("parameters")?;
    let first = named_children(parameters).into_iter().next()?;
    let pattern = if first.kind() == "required_parameter" || first.kind() == "optional_parameter" {
        first.child_by_field_name("pattern")?
    } else {
        first
    };
    let name = text(source, pattern).trim();
    simple(name).then(|| name.to_string())
}

fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn identity_tokens(text: &str) -> Vec<&str> {
    text.split(|ch: char| !ch.is_alphanumeric() && ch != '_' && ch != '$')
        .filter(|token| !token.is_empty())
        .collect()
}

fn fnv(text: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}
