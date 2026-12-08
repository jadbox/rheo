//! TypeScript code → prose for the same declared shapes as `code_prose`.
//!
//! The sentences are shared; only the syntax is TypeScript. A body outside
//! the shapes refuses with a name. This is an adapter, not a second law: the
//! reduction, filter, map, early return, and accumulator loop mean the same
//! thing in `sumOf` and `sum_of`.

use rheo_reason::adapter::{fence, identifier as simple, opens_regex, skip_regex};

/// A guard's operator: the source's own spelling when it wrote one (a
/// comparison surface), the relation's otherwise. `form` also carries a
/// guard's brace shape (`flat`), which is not a spelling.
fn guard_operator(guard: &rheo_reason::adapter::Effect) -> Option<&str> {
    let fallback = match guard.relation.as_str() {
        "lt" => "<",
        "gt" => ">",
        "eq" => "==",
        "ne" => "!=",
        "ge" => ">=",
        "le" => "<=",
        _ => return None,
    };
    Some(
        if guard.form.is_empty() || guard.form.chars().any(char::is_alphanumeric) {
            fallback
        } else {
            guard.form.as_str()
        },
    )
}

thread_local! {
    /// Whether a plain `.join(` is read as a collection join. It is a render
    /// capability: a body the writer emitted may be read back with it, while
    /// arbitrary source keeps a `path.join(...)` uninterpreted (the sentence
    /// carries no type to tell the two apart).
    static RENDER_READ: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn render_read() -> bool {
    RENDER_READ.with(std::cell::Cell::get)
}

/// Explain the free function `name` in `source` (a `.ts`/`.js` file).
pub fn explain_function(source: &str, name: &str) -> Result<String, String> {
    explain_source(source, name)
}

/// The read-back capability for a render body the writer emitted.
pub fn explain_function_with_render(source: &str, name: &str) -> Result<String, String> {
    RENDER_READ.with(|on| on.set(true));
    let made = explain_source(source, name);
    RENDER_READ.with(|on| on.set(false));
    made
}

fn explain_source(source: &str, name: &str) -> Result<String, String> {
    let body = function_body(source, name)?;
    // A block comment is documentation; strip it before any law. The scanner
    // must know every JavaScript literal because a regex may carry a quote
    // (`/(^[*!]|[/()[\]{}"])/`), and the shared stripper does not see regex.
    let body = strip_comments(&body);
    explain_body(name, &body)
}

/// The comparison form of a body: the adapter's comment lexer, collapsed
/// whitespace, and terminators removed only where they are punctuation. A
/// `;` inside `';'` is data; the shared normalizer would delete it.
pub fn normalize_body(body: &str) -> String {
    let body = strip_comments(body);
    let body = rheo_reason::adapter::normalize_code(&body);
    strip_terminators(&body)
}

/// `normalize_body` with the source's optional spelling folded: a `var` and a
/// `let` declare the same thing, so a body that differs only there is one body
/// in two spellings. `check` calls it canonical, not not-exact.
pub fn canonical_body(body: &str) -> String {
    let body = normalize_body(body);
    let mask = rheo_reason::adapter::code_mask(&body);
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::with_capacity(body.len());
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        // `var` as a declaration word: a masked token boundary on both sides.
        if (ch == 'v' || ch == 'V')
            && chars.get(at + 1) == Some(&'a')
            && chars.get(at + 2) == Some(&'r')
            && mask.get(at).copied().unwrap_or(false)
            && (at == 0 || !is_word(chars[at - 1]))
            && chars.get(at + 3).is_none_or(|next| !is_word(*next))
        {
            out.push_str("let");
            at += 3;
            continue;
        }
        out.push(ch);
        at += 1;
    }
    out
}

fn is_word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_' || ch == '$'
}

/// `normalize_body` with whitespace gone: the token stream's text.
pub fn squeeze(body: &str) -> String {
    normalize_body(body)
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect()
}

/// Drop statement terminators, keeping a `;` that is data inside a string,
/// template, or char literal. The shared code mask stops at a regex literal
/// (`/\./`), which then looks like an unterminated string and leaves every
/// later `;` in place; the adapter's own scanner knows the difference.
fn strip_terminators(body: &str) -> String {
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::with_capacity(body.len());
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        if matches!(ch, '"' | '\'' | '`') {
            let quote = ch;
            out.push(ch);
            at += 1;
            while at < chars.len() {
                out.push(chars[at]);
                if chars[at] == '\\' {
                    at += 1;
                    if at < chars.len() {
                        out.push(chars[at]);
                    }
                } else if chars[at] == quote {
                    at += 1;
                    break;
                }
                at += 1;
            }
            continue;
        }
        if ch != ';' {
            out.push(ch);
        }
        at += 1;
    }
    out
}

/// Remove `// …` and `/* … */` outside strings, templates, and regex
/// literals. One pass, because a line comment is not code: an apostrophe in
/// `// … don't …` must not open a string for the block comment that follows.
fn strip_comments(body: &str) -> String {
    let bytes = body.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut at = 0usize;
    while at < bytes.len() {
        let ch = bytes[at];
        if ch == b'"' || ch == b'\'' || ch == b'`' {
            let quote = ch;
            out.push(ch);
            at += 1;
            while at < bytes.len() {
                out.push(bytes[at]);
                if bytes[at] == b'\\' {
                    at += 1;
                    if at < bytes.len() {
                        out.push(bytes[at]);
                    }
                } else if bytes[at] == quote {
                    at += 1;
                    break;
                }
                at += 1;
            }
            continue;
        }
        if ch == b'/' && bytes.get(at + 1) == Some(&b'/') {
            while at < bytes.len() && bytes[at] != b'\n' {
                at += 1;
            }
            continue;
        }
        if ch == b'/' && bytes.get(at + 1) == Some(&b'*') {
            at += 2;
            while at < bytes.len() {
                if bytes[at] == b'*' && bytes.get(at + 1) == Some(&b'/') {
                    at += 2;
                    break;
                }
                if bytes[at] == b'\n' {
                    out.push(b'\n');
                }
                at += 1;
            }
            continue;
        }
        if ch == b'/' && opens_regex(body, at) {
            let close = skip_regex(bytes, at);
            let end = (close + 1).min(bytes.len());
            out.extend_from_slice(&bytes[at..end]);
            at = end;
            continue;
        }
        out.push(ch);
        at += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| body.to_string())
}

/// Every `function <name>` item, once, in source order.
/// Whether the function is an entry point in TypeScript/JavaScript: `export`
/// makes it the module's API, called from outside the file, so it is never a
/// dead candidate.
pub fn entry_point(source: &str, name: &str) -> bool {
    // A callable bound at a call is invoked by that call — the test or bench
    // framework owns it — so it is never a dead candidate.
    if is_callable(source, name) {
        return true;
    }
    let bare = name.rsplit('.').next().unwrap_or(name);
    source.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("export ")
            && (trimmed.contains(&format!("function {bare}"))
                || trimmed.contains(&format!("{bare} ="))
                || trimmed.contains(&format!("class {bare}")))
    })
}

/// Whether the text spells a function at all: the floor a reader must meet
/// before an empty list may count as a clean pass (law 19). A file that spells
/// `function` or an arrow but yields no name is a refused read, not a quiet
/// zero.
/// A declaration source: every `function` it spells is a signature (no body),
/// so there is nothing to read. A TypeScript declaration file (`.d.ts`) is
/// this shape. The extension is provenance; the syntax decides.
pub fn declarations_only(source: &str) -> bool {
    let mask = rheo_reason::adapter::code_mask(source);
    let bytes = source.as_bytes();
    let mut saw = false;
    let mut from = 0usize;
    while let Some(offset) = source[from..].find("function ") {
        let at = from + offset;
        from = at + "function ".len();
        if !mask.get(at).copied().unwrap_or(true) {
            continue;
        }
        let Some(open) = source[from..].find('(').map(|index| from + index) else {
            return false;
        };
        if !mask.get(open).copied().unwrap_or(true) {
            continue;
        }
        let Some(close) = matching(source, open, '(', ')') else {
            return false;
        };
        // The next brace or semicolon at depth zero decides: a body opens a
        // block, a signature ends. A return type may hold brackets/generics.
        let mut depth = 0i32;
        let mut at = close + 1;
        let mut body = false;
        while at < bytes.len() {
            if !mask.get(at).copied().unwrap_or(true) {
                at += 1;
                continue;
            }
            match bytes[at] {
                b'{' if depth == 0 => {
                    body = true;
                    break;
                }
                b';' if depth == 0 => break,
                b'(' | b'[' => depth += 1,
                b')' | b']' => depth -= 1,
                _ => {}
            }
            at += 1;
        }
        if body {
            return false;
        }
        saw = true;
    }
    saw
}

pub fn declares_a_function(source: &str) -> bool {
    // The tree sees a function literal in argument position, which the line scan
    // below cannot (`test("…", () => { … })`). A file that holds bodies the
    // reader does not name must refuse by name, not report a silent zero.
    if let Some(tree) = ts_tree(source)
        && has_function_literal(tree.root_node())
    {
        return true;
    }
    source.lines().any(|line| {
        let mut line = line.trim_start();
        for keyword in ["export ", "default ", "async "] {
            line = line.strip_prefix(keyword).unwrap_or(line);
        }
        if let Some(rest) = line.strip_prefix("function ") {
            return rest
                .trim_start()
                .starts_with(|ch: char| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$');
        }
        // A function held in a binding: `const f = (… ) =>`.
        ["const ", "let ", "var "].iter().any(|word| {
            line.strip_prefix(word).is_some_and(|rest| {
                rest.contains("=>")
                    && rest
                        .split(['=', ':'])
                        .next()
                        .is_some_and(|name| !name.trim().is_empty())
            })
        })
    })
}

/// Whether the tree has a function literal whose body is a block: a declaration,
/// an expression, or an arrow in argument position. A type-position arrow
/// (`(a: T) => U`) has a type body, not a block, so it does not count.
fn has_function_literal(node: tree_sitter::Node<'_>) -> bool {
    if matches!(
        node.kind(),
        "function_declaration"
            | "function_expression"
            | "generator_function"
            | "generator_function_declaration"
            | "arrow_function"
            | "method_definition"
    ) && node
        .child_by_field_name("body")
        .is_some_and(|body| body.kind() == "statement_block")
    {
        return true;
    }
    let mut cursor = node.walk();
    node.children(&mut cursor).any(has_function_literal)
}

pub fn function_names(source: &str) -> Vec<String> {
    // The parse tree is authoritative, and the string scan is a floor: a
    // grammar that cannot read a dialect must not hide a function the older
    // reader could still name.
    let Some(tree) = ts_tree(source) else {
        return Vec::new();
    };
    let bindings = module_bindings(&tree, source);
    let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for binding in &bindings {
        *counts.entry(binding.name.as_str()).or_default() += 1;
    }
    let mut out: Vec<String> = Vec::new();
    for binding in &bindings {
        if out.contains(&binding.name) {
            continue;
        }
        // A body that holds the file's syntax error is refused by name and
        // does not stop its clean siblings from being read.
        if syntax_error_at(binding.node, source).is_some() {
            continue;
        }
        // A name printed twice is a name the tool would not resolve as one
        // body; it belongs in `unread_names`, not here. A repeated declaration
        // keeps the older first-body rule; a repeated callable does not.
        if counts.get(binding.name.as_str()).copied() == Some(1) || binding.call.is_none() {
            out.push(binding.name.clone());
        }
    }
    out
}

/// The functions this adapter knows exist but does not read. A method is read
/// as a function with a receiver, so what remains unread is a class field that
/// holds a function — its value is a property, not a declaration — and a name
/// two callables share even after the line qualifier. Naming them is the
/// difference between a refusal and a silent omission.
pub fn unread_names(source: &str) -> Vec<(String, String)> {
    let Some(tree) = ts_tree(source) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut cursor = tree.walk();
    for node in tree.root_node().children(&mut cursor) {
        let declaration = if node.kind() == "export_statement" {
            node.child_by_field_name("declaration").unwrap_or(node)
        } else {
            node
        };
        if declaration.kind() != "class_declaration" {
            continue;
        }
        let Some(class_name) = declaration.child_by_field_name("name") else {
            continue;
        };
        let class = &source[class_name.byte_range()];
        let Some(body) = declaration.child_by_field_name("body") else {
            continue;
        };
        let mut inner = body.walk();
        for member in body.children(&mut inner) {
            if !matches!(
                member.kind(),
                "property_definition" | "public_field_definition"
            ) {
                continue;
            }
            let Some(value) = member.child_by_field_name("value") else {
                continue;
            };
            if !matches!(
                value.kind(),
                "arrow_function" | "function" | "function_expression"
            ) {
                continue;
            }
            let Some(name) = member.child_by_field_name("name") else {
                continue;
            };
            out.push((
                format!("{class}.{}", &source[name.byte_range()]),
                "a field that holds a function is a property, not a declaration".to_string(),
            ));
        }
    }
    // A body holding the file's syntax error is named with its site, so the
    // gap is a refusal with a line, not a silent omission.
    for binding in module_bindings(&tree, source) {
        if let Some((line, column, text)) = syntax_error_at(binding.node, source) {
            out.push((
                binding.name.clone(),
                format!("the body contains a syntax error at {line}:{column}: `{text}`"),
            ));
        }
    }
    // Two callables that still share a name after the line qualifier (one line,
    // two calls): neither is silently bound, so both are named here.
    out.extend(name_collisions(source));
    out
}

/// A name two callables share even after the line qualifier. Neither is bound,
/// so a caller reports it by name rather than keeping one body silently.
pub fn name_collisions(source: &str) -> Vec<(String, String)> {
    let Some(tree) = ts_tree(source) else {
        return Vec::new();
    };
    let bindings = module_bindings(&tree, source);
    let mut counts: std::collections::BTreeMap<&str, (usize, bool)> =
        std::collections::BTreeMap::new();
    for binding in &bindings {
        let entry = counts.entry(binding.name.as_str()).or_default();
        entry.0 += 1;
        entry.1 |= binding.call.is_none();
    }
    let mut out = Vec::new();
    for binding in &bindings {
        let collision = counts
            .get(binding.name.as_str())
            .is_some_and(|(count, has_declaration)| *count > 1 && !*has_declaration);
        if collision
            && !out
                .iter()
                .any(|(name, _): &(String, String)| name == &binding.name)
        {
            out.push((
                binding.name.clone(),
                "two callables share this name even after the line qualifier".to_string(),
            ));
        }
    }
    out
}

/// The body between the outer braces of `function name(…) { … }`, or the
/// callback's block for a callable bound at a call. The declaration's own
/// parentheses are not call sites, so a contract about the body reads this,
/// not the function's whole span.
/// The direct `CoreIR` of an accumulator loop, read from the AST:
///
/// ```text
/// let acc = 0;
/// for (const x of xs) { acc = acc + e; }   // or `acc += e`, `acc *= e`
/// return acc;
/// ```
///
/// is the engine's `Reduce` (`Sum`/`Count`/`Product`) over `xs`, with a map
/// when `e` is not the element itself. The string reader loses this shape
/// (`total = total + entry.score` is not `+=`); the adapter's tree keeps it.
/// Every other body refuses by name; this is one thin syntax table, not a
/// second reader.
pub fn core_ir(source: &str, name: &str) -> Result<rheo_reason::adapter::CoreIR, String> {
    body_from_ast(source, name).map(|body| body.lower())
}

/// The neutral `Body` the tree states, before lowering. The census classifies
/// it with the engine's `operation()`; `core_ir` is the same body lowered.
pub fn body_from_ast(source: &str, name: &str) -> Result<rheo_reason::adapter::Body, String> {
    let tree = ts_tree(source).ok_or_else(|| "the file does not parse".to_string())?;
    let binding = binding_for(&tree, source, name)?;
    let body = binding
        .node
        .child_by_field_name("body")
        .ok_or_else(|| "the function has no body".to_string())?;
    if body.kind() != "statement_block" {
        return Err("an accumulator loop is a block body".to_string());
    }
    let statements = named_children(body);
    if let Some(body) = accumulator_reduce(source, &statements) {
        return Ok(body);
    }
    if let Some(body) = build_transform(source, &statements) {
        return Ok(body);
    }
    if let Some(body) = group_by(source, &statements) {
        return Ok(body);
    }
    Err("not an accumulator, build loop, or group-by".to_string())
}

pub(crate) fn named_children(node: tree_sitter::Node) -> Vec<tree_sitter::Node> {
    let mut cursor = node.walk();
    node.children(&mut cursor)
        .filter(|child| child.is_named())
        .collect()
}

pub(crate) fn text<'a>(source: &'a str, node: tree_sitter::Node) -> &'a str {
    &source[node.byte_range()]
}

/// The engine's condition is the expression, not the `if` syntax's parentheses.
fn strip_outer_parens(text: &str) -> &str {
    let text = text.trim();
    let Some(inner) = text
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return text;
    };
    let mut depth = 0i32;
    for (at, ch) in text.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 && at + ch.len_utf8() < text.len() {
                    return text;
                }
            }
            _ => {}
        }
    }
    inner.trim()
}

pub(crate) fn has_token(source: &str, node: tree_sitter::Node, token: &str) -> bool {
    (0..node.child_count())
        .filter_map(|index| node.child(index))
        .any(|child| !child.is_named() && text(source, child).trim() == token)
}

fn operator_text(source: &str, node: tree_sitter::Node) -> String {
    node.child_by_field_name("operator")
        .map(|node| text(source, node).trim().to_string())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| {
            (0..node.child_count())
                .filter_map(|index| node.child(index))
                .map(|child| text(source, child).trim().to_string())
                .find(|text| {
                    matches!(
                        text.as_str(),
                        "=" | "+=" | "-=" | "*=" | "/=" | "+" | "-" | "*" | "/"
                    )
                })
                .unwrap_or_default()
        })
}

/// `let acc = init;` -> the name and the initial value.
fn let_binding(source: &str, node: tree_sitter::Node) -> Option<(String, String)> {
    if !matches!(node.kind(), "lexical_declaration" | "variable_declaration") {
        return None;
    }
    let declarator = named_children(node).into_iter().next()?;
    if declarator.kind() != "variable_declarator" {
        return None;
    }
    let name = declarator.child_by_field_name("name")?;
    let value = declarator.child_by_field_name("value")?;
    Some((
        text(source, name).trim().to_string(),
        text(source, value).trim().to_string(),
    ))
}

struct AccMutation {
    acc: String,
    reduction: rheo_reason::adapter::Reduction,
    value: String,
}

/// The loop's one statement: `acc = acc + e`, `acc += e`, `acc = acc * e`,
/// `acc *= e`. A constant increment is a count.
fn accumulator_mutation(source: &str, node: tree_sitter::Node) -> Option<AccMutation> {
    let expression = if node.kind() == "expression_statement" {
        named_children(node).into_iter().next()?
    } else {
        node
    };
    if !matches!(
        expression.kind(),
        "assignment_expression" | "augmented_assignment_expression"
    ) {
        return None;
    }
    let left = expression.child_by_field_name("left")?;
    let right = expression.child_by_field_name("right")?;
    let acc = text(source, left).trim().to_string();
    let operator = expression
        .child_by_field_name("operator")
        .map(|node| text(source, node).trim().to_string())
        .unwrap_or_else(|| {
            // The operator is the unnamed child between the operands.
            (0..expression.child_count())
                .filter_map(|index| expression.child(index))
                .map(|child| text(source, child).trim().to_string())
                .find(|text| matches!(text.as_str(), "=" | "+=" | "-=" | "*=" | "/="))
                .unwrap_or_default()
        });
    let value = text(source, right).trim();
    let reduction = match operator.as_str() {
        "+=" => {
            if value == "1" {
                rheo_reason::adapter::Reduction::Count
            } else {
                rheo_reason::adapter::Reduction::Sum
            }
        }
        "*=" => rheo_reason::adapter::Reduction::Product,
        "=" => {
            // `acc = acc + e` / `acc = acc * e`.
            if right.kind() != "binary_expression" {
                return None;
            }
            let inner_left = right.child_by_field_name("left")?;
            let inner_right = right.child_by_field_name("right")?;
            if text(source, inner_left).trim() != acc {
                return None;
            }
            let inner = text(source, inner_right).trim().to_string();
            let op = operator_text(source, right);
            let reduction = match op.as_str() {
                "+" if inner == "1" => rheo_reason::adapter::Reduction::Count,
                "+" => rheo_reason::adapter::Reduction::Sum,
                "*" => rheo_reason::adapter::Reduction::Product,
                _ => return None,
            };
            return Some(AccMutation {
                acc,
                reduction,
                value: inner,
            });
        }
        _ => return None,
    };
    Some(AccMutation {
        acc,
        reduction,
        value: value.to_string(),
    })
}

/// `const out = []; for (const x of xs) { [if (c)] out.push(e) } return out`
/// is the engine's `Transform`: a map when `e` is not the element, a filter
/// when `c` is present, both when both. A `for … in` is iteration only when it
/// says `of`.
fn build_transform(
    source: &str,
    statements: &[tree_sitter::Node],
) -> Option<rheo_reason::adapter::Body> {
    if statements.len() != 3 {
        return None;
    }
    let (out, init) = let_binding(source, statements[0])?;
    if init != "[]" {
        return None;
    }
    let loop_node = statements[1];
    if !matches!(loop_node.kind(), "for_of_statement" | "for_in_statement") {
        return None;
    }
    if loop_node.kind() == "for_in_statement" && !has_token(source, loop_node, "of") {
        return None;
    }
    let left = loop_node.child_by_field_name("left")?;
    let iter = loop_node.child_by_field_name("right")?;
    let pattern = if left.kind() == "identifier" {
        text(source, left).trim().to_string()
    } else {
        let_binding(source, left)?.0
    };
    let body = loop_node.child_by_field_name("body")?;
    let inner = named_children(body);
    if inner.len() != 1 {
        return None;
    }
    let (condition, statement) = if inner[0].kind() == "if_statement" {
        let condition = inner[0].child_by_field_name("condition")?;
        let consequence = inner[0].child_by_field_name("consequence")?;
        let body = named_children(consequence);
        if body.len() != 1 {
            return None;
        }
        (
            Some(strip_outer_parens(text(source, condition)).to_string()),
            body[0],
        )
    } else {
        (None, inner[0])
    };
    let expression = if statement.kind() == "expression_statement" {
        named_children(statement).into_iter().next()?
    } else {
        statement
    };
    if expression.kind() != "call_expression" {
        return None;
    }
    let function = expression.child_by_field_name("function")?;
    if function.kind() != "member_expression" {
        return None;
    }
    let receiver = function.child_by_field_name("object")?;
    let property = function.child_by_field_name("property")?;
    if text(source, receiver).trim() != out || text(source, property).trim() != "push" {
        return None;
    }
    let arguments = expression.child_by_field_name("arguments")?;
    let values = named_children(arguments);
    if values.len() != 1 {
        return None;
    }
    let value = text(source, values[0]).trim().to_string();
    let returned = statements[2];
    if returned.kind() != "return_statement" {
        return None;
    }
    let returned = returned
        .child_by_field_name("argument")
        .or_else(|| named_children(returned).into_iter().next())?;
    if text(source, returned).trim() != out {
        return None;
    }
    let iter = text(source, iter).trim().to_string();
    let map = (value != pattern).then(|| (pattern.clone(), value));
    let filter = condition
        .map(|condition| rheo_reason::adapter::Filter::Expr(condition, Some(pattern.clone())));
    Some(rheo_reason::adapter::Body::Transform(
        rheo_reason::adapter::Transform {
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
    ))
}

/// A partition: `const groups = {}; for (const item of items) { const key =
/// keyOf(item); const bucket = groups[key]; if (bucket) bucket.push(item);
/// else groups[key] = [item]; } return groups`. The seed, the key, and the
/// append are the mechanism; the bucket name is syntax.
fn group_by(source: &str, statements: &[tree_sitter::Node]) -> Option<rheo_reason::adapter::Body> {
    if statements.len() != 3 {
        return None;
    }
    let (groups, seed) = let_binding(source, statements[0])?;
    if !seed.trim_start().starts_with('{') {
        return None;
    }
    let loop_node = statements[1];
    if !matches!(loop_node.kind(), "for_of_statement" | "for_in_statement") {
        return None;
    }
    if loop_node.kind() == "for_in_statement" && !has_token(source, loop_node, "of") {
        return None;
    }
    let left = loop_node.child_by_field_name("left")?;
    let item = text(source, left).trim().to_string();
    let iter = loop_node.child_by_field_name("right")?;
    let collection = text(source, iter).trim().to_string();
    let body = loop_node.child_by_field_name("body")?;
    let inner = named_children(body);
    if inner.len() != 3 {
        return None;
    }
    let (key_name, key_value) = let_binding(source, inner[0])?;
    if !key_value.contains('(') {
        return None;
    }
    let (bucket, subscript) = let_binding(source, inner[1])?;
    if subscript.trim() != format!("{groups}[{key_name}]") {
        return None;
    }
    let if_node = inner[2];
    if if_node.kind() != "if_statement" {
        return None;
    }
    let condition = if_node.child_by_field_name("condition")?;
    if strip_outer_parens(text(source, condition)).trim() != bucket {
        return None;
    }
    let consequence = if_node.child_by_field_name("consequence")?;
    if !pushes(source, consequence, &bucket, &item) {
        return None;
    }
    let alternative = if_node.child_by_field_name("alternative")?;
    if !assigns(source, alternative, &groups, &key_name, &item) {
        return None;
    }
    let returned = statements[2];
    if returned.kind() != "return_statement" {
        return None;
    }
    let value = returned
        .child_by_field_name("argument")
        .or_else(|| named_children(returned).into_iter().next())?;
    if text(source, value).trim() != groups {
        return None;
    }
    Some(rheo_reason::adapter::Body::GroupBy {
        collection,
        item,
        key: key_value,
    })
}

/// The one expression of a block or arm.
fn one_expression(node: tree_sitter::Node) -> Option<tree_sitter::Node> {
    let block = if node.kind() == "else_clause" {
        named_children(node).into_iter().next()?
    } else {
        node
    };
    if block.kind() != "statement_block" {
        return None;
    }
    let statements = named_children(block);
    if statements.len() != 1 || statements[0].kind() != "expression_statement" {
        return None;
    }
    named_children(statements[0]).into_iter().next()
}

fn pushes(source: &str, node: tree_sitter::Node, receiver: &str, value: &str) -> bool {
    let Some(call) = one_expression(node) else {
        return false;
    };
    if call.kind() != "call_expression" {
        return false;
    }
    let Some(callee) = call.child_by_field_name("function") else {
        return false;
    };
    if callee.kind() != "member_expression" {
        return false;
    }
    let (Some(object), Some(property)) = (
        callee.child_by_field_name("object"),
        callee.child_by_field_name("property"),
    ) else {
        return false;
    };
    if text(source, object).trim() != receiver || text(source, property).trim() != "push" {
        return false;
    }
    let Some(arguments) = call.child_by_field_name("arguments") else {
        return false;
    };
    let values = named_children(arguments);
    values.len() == 1 && text(source, values[0]).trim() == value
}

fn assigns(source: &str, node: tree_sitter::Node, groups: &str, key: &str, item: &str) -> bool {
    let Some(assignment) = one_expression(node) else {
        return false;
    };
    if assignment.kind() != "assignment_expression" {
        return false;
    }
    let (Some(left), Some(right)) = (
        assignment.child_by_field_name("left"),
        assignment.child_by_field_name("right"),
    ) else {
        return false;
    };
    if text(source, left).trim() != format!("{groups}[{key}]") {
        return false;
    }
    if right.kind() != "array" {
        return false;
    }
    let values = named_children(right);
    values.len() == 1 && text(source, values[0]).trim() == item
}

fn accumulator_reduce(
    source: &str,
    statements: &[tree_sitter::Node],
) -> Option<rheo_reason::adapter::Body> {
    if statements.len() != 3 {
        return None;
    }
    let (acc, init) = let_binding(source, statements[0])?;
    let loop_node = statements[1];
    if !matches!(loop_node.kind(), "for_of_statement" | "for_in_statement") {
        return None;
    }
    // `for_in_statement` covers both `of` and `in`; only `of` is iteration.
    if loop_node.kind() == "for_in_statement" && !has_token(source, loop_node, "of") {
        return None;
    }
    let left = loop_node.child_by_field_name("left")?;
    let iter = loop_node.child_by_field_name("right")?;
    let pattern = if left.kind() == "identifier" {
        text(source, left).trim().to_string()
    } else {
        let_binding(source, left)?.0
    };
    let loop_body = loop_node.child_by_field_name("body")?;
    let inner = named_children(loop_body);
    if inner.len() != 1 {
        return None;
    }
    let mutation = accumulator_mutation(source, inner[0])?;
    if mutation.acc != acc {
        return None;
    }
    let returned = statements[2];
    if returned.kind() != "return_statement" {
        return None;
    }
    let value = returned
        .child_by_field_name("argument")
        .or_else(|| named_children(returned).into_iter().next())?;
    if text(source, value).trim() != acc {
        return None;
    }
    // The accumulator's identity is typed: `0`/`1` is a number; `""` is text
    // and is not this reduction. A string `+=` is a render, not a sum.
    let want = match mutation.reduction {
        rheo_reason::adapter::Reduction::Product => "1",
        _ => "0",
    };
    if init.trim() != want {
        return None;
    }
    let iter = text(source, iter).trim().to_string();
    let map = (mutation.value.trim() != pattern.trim())
        .then(|| (pattern.clone(), mutation.value.clone()));
    Some(rheo_reason::adapter::Body::Reduce {
        collection: iter.clone(),
        reduction: mutation.reduction,
        transform: rheo_reason::adapter::Transform {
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

pub fn function_body(source: &str, name: &str) -> Result<String, String> {
    let tree = ts_tree(source).ok_or_else(|| "the file does not parse".to_string())?;
    let binding = binding_for(&tree, source, name)?;
    binding_body(source, &binding, name)
}

/// The throw counts of `name`'s body: `(owned, nested)`. A throw is owned when
/// its nearest enclosing function is this body; a throw inside a callback or a
/// nested `function` cannot escape the outer call, so it is counted separately.
/// The contract law needs this distinction, and only the adapter has the tree.
pub fn body_throws(source: &str, name: &str) -> Option<(usize, usize)> {
    let tree = ts_tree(source)?;
    let binding = binding_for(&tree, source, name).ok()?;
    let body = binding.node.child_by_field_name("body")?;
    let mut owned = 0usize;
    let mut nested = 0usize;
    walk_throws(body, true, &mut owned, &mut nested);
    Some((owned, nested))
}

fn is_function_like(kind: &str) -> bool {
    matches!(
        kind,
        "function_declaration"
            | "function_expression"
            | "arrow_function"
            | "generator_function"
            | "generator_function_declaration"
            | "method_definition"
    )
}

fn walk_throws(node: tree_sitter::Node, inside: bool, owned: &mut usize, nested: &mut usize) {
    if node.kind() == "throw_statement" {
        if inside {
            *owned += 1;
        } else {
            *nested += 1;
        }
        return;
    }
    // A nested function opens a new throw scope.
    let next = inside && !is_function_like(node.kind());
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk_throws(child, next, owned, nested);
    }
}

/// The body of a slice that already bounds one function. A caller that holds
/// the range — a `check`, a refactor, an optimize — needs no second lookup, and
/// a class member's slice carries no class, so its qualified name
/// (`PriceCache.put`) cannot be rebuilt from it. The slice is the function.
pub fn explain_slice(slice: &str, name: &str) -> Result<String, String> {
    // A slice that is a whole declaration is parsed: the AST names its body, so
    // a return type with braces (`): { a: number } {`) is not mistaken for it.
    if let Some(tree) = ts_tree(slice)
        && let Ok(binding) = binding_for_slice(&tree, slice, name)
    {
        return explain_body(name, &strip_comments(&binding_body(slice, &binding, name)?));
    }
    explain_body(name, &strip_comments(&slice_body(slice)?))
}

/// The body between the slice's outer braces, or an arrow's expression.
fn slice_body(slice: &str) -> Result<String, String> {
    if let Some(open) = body_open(slice) {
        let close = matching(slice, open, '{', '}').ok_or("unbalanced body")?;
        return Ok(slice[open + 1..close].trim().to_string());
    }
    // An expression-bodied arrow (`bytes => crypto.getRandomValues(…)`) has no
    // block; its body is the returned expression. The declaration's arrow is
    // the first at bracket depth zero: a callback in the body has its own.
    let arrow = top_level_arrow(slice).ok_or("no body")?;
    let expr = slice[arrow + 2..].trim().trim_end_matches(';').trim();
    Ok(format!("return {expr};"))
}

/// The body's opening brace, after the parameter list. A return annotation
/// may itself contain braces (`): { total: number }`), so the first `{` in the
/// declaration is not the body. The body brace ends its line in the ordinary
/// style; when the body is written on one line, the first brace after the
/// parameters is the body.
fn body_open(text: &str) -> Option<usize> {
    // A single-parameter arrow has no parentheses: `x => { … }`. Looking for
    // the first `(` would find a call inside the body and slice from there.
    let first_brace = text.find('{');
    if let Some(arrow) = text.find("=>")
        && first_brace.is_none_or(|brace| arrow < brace)
        && !text[..arrow].contains('(')
    {
        let after = text[arrow + 2..].trim_start();
        // An expression body has no brace; the parenthesis of a call inside it
        // is not a parameter list, so the search ends here.
        return after.starts_with('{').then(|| text.len() - after.len());
    }
    let params = text.find('(')?;
    let close = matching(text, params, '(', ')')?;
    let mut first = None;
    let mut depth = 0i32;
    // A generic return type may carry a brace inside its angle brackets
    // (`Array<{ a: string }>`); that brace is type data, not the body.
    let mut angle = 0i32;
    let mut index = close + 1;
    let bytes = text.as_bytes();
    // A brace inside a string, template literal, or regex is data: the first
    // `${` of a template is not a body. The template's interpolations are
    // skipped with the span.
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(open) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == open {
                quote = None;
            }
            index += 1;
            continue;
        }
        match byte {
            b'"' | b'\'' | b'`' => quote = Some(byte),
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth -= 1,
            b'<' => angle += 1,
            b'>' if index == 0 || bytes[index - 1] != b'=' => angle = (angle - 1).max(0),
            b'{' if depth == 0 && angle == 0 => {
                // A brace followed by its `}` and then another `{` opens a
                // return type, not the body: `): { a: number } {`. The body is
                // the brace after the type.
                if let Some(type_close) = matching(text, index, '{', '}')
                    && text[type_close + 1..].trim_start().starts_with('{')
                {
                    index = type_close;
                    continue;
                }
                first.get_or_insert(index);
                let line_end = text[index..]
                    .find('\n')
                    .map(|offset| index + offset)
                    .unwrap_or(text.len());
                if text[index + 1..line_end].trim().is_empty() {
                    return Some(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    first
}

/// The canonical JSON key-value recovery: parse, shape-check, map; an invalid
/// JSON is an empty array. A bounded inverse of the writer.
fn json_pairs_body(name: &str, body: &str) -> Option<String> {
    let flat: String = body.split_whitespace().collect();
    let rest = flat.strip_prefix("try{constparsed=JSON.parse(")?;
    let suffix = ");if(typeofparsed!==\"object\"||parsed===null||Array.isArray(parsed)){return[];}returnObject.entries(parsed).map(([key,value])=>({key,value:String(value)}));}catch{return[];}";
    let (source, rest) = rest.split_once(suffix)?;
    if !rest.is_empty() || source.is_empty() {
        return None;
    }
    Some(format!(
        "`{name}` returns the key-value pairs of the parsed `{source}`, or an empty array when the JSON is invalid."
    ))
}

/// The canonical `normalizeModelName` body: trim, split on the path
/// separators, keep the two-segment form, else the last segment. A bounded
/// inverse of the writer; a different body stays the generic sequence.
fn path_tail_body(name: &str, body: &str) -> Option<String> {
    let flat: String = body.split_whitespace().collect();
    let rest = flat.strip_prefix("consttrimmed=")?;
    let (source, rest) = rest.split_once(".trim();if(!trimmed){return\"\";}")?;
    let expected = "constsegments=trimmed.split(/[\\\\/]/);if(segments.length===2&&segments[0]&&segments[1]){return`${segments[0]}/${segments[1]}`;}constlast=segments[segments.length-1];returnlast||trimmed;";
    if rest != expected || source.is_empty() {
        return None;
    }
    Some(format!(
        "`{name}` returns the trimmed `{source}`, keeping the two-segment form and otherwise the last path segment."
    ))
}

fn explain_body(name: &str, body: &str) -> Result<String, String> {
    // A function declaration after a value tail is hoisted: it is legal to
    // declare it last, and it is not an execution step after the return. The
    // clause sequence cannot hold a statement after its tail, so the body is
    // restated whole: the sentence carries the block verbatim and claims no
    // mechanism.
    if declaration_follows_tail(body) {
        return Ok(format!(
            "{} then {}.",
            rheo_reason::adapter::fence(name),
            rheo_reason::adapter::fence(body.trim())
        ));
    }
    if let Some(sentence) = path_tail_body(name, body) {
        return Ok(sentence);
    }
    if let Some(sentence) = json_pairs_body(name, body) {
        return Ok(sentence);
    }
    let mut rest = body.trim();
    let mut bindings = Vec::new();
    while let Some((keyword, after)) = rest
        .strip_prefix("let ")
        .map(|after| ("let", after))
        .or_else(|| rest.strip_prefix("const ").map(|after| ("const", after)))
    {
        // A destructuring declaration is not a name to bind: leave it for the
        // sequence composer, which restates the declaration.
        let Ok((binding, tail)) = leading_binding(after, keyword) else {
            break;
        };
        let terminated = terminated_at(after, tail);
        let (declared, value, annotation) = binding;
        bindings.push((declared, value, annotation, terminated));
        rest = tail.trim_start();
    }
    if !bindings.is_empty() {
        return explain_bound(name, &bindings, rest);
    }
    explain_after(name, rest)
}

/// Whether a function declaration follows a value tail at the body's own
/// level. JavaScript hoists it, so its position is not an execution step, but
/// a clause sequence has no statement after its tail. The scan is textual and
/// masked: a keyword inside a string, template, or comment is data. A
/// `function` directly after `return` is a returned expression, not a
/// declaration: the keyword must start a statement (after `;`, `}`, `{`, or at
/// the body's start).
fn declaration_follows_tail(body: &str) -> bool {
    let mask = rheo_reason::adapter::code_mask(body);
    let offsets: Vec<usize> = body.char_indices().map(|(at, _)| at).collect();
    let mut depth = 0i32;
    let mut returned = false;
    let mut word = String::new();
    let mut previous: Option<char> = None;
    for (at, ch) in body.chars().enumerate() {
        if !mask.get(offsets[at]).copied().unwrap_or(true) {
            word.clear();
            continue;
        }
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '$' {
            word.push(ch);
            continue;
        }
        if !word.is_empty() {
            if depth == 0 {
                match word.as_str() {
                    "return" => returned = true,
                    "function" | "class"
                        if returned && matches!(previous, None | Some(';' | '}' | '{')) =>
                    {
                        return true;
                    }
                    _ => {}
                }
            }
            previous = word.chars().last();
            word.clear();
        }
        if !ch.is_whitespace() {
            match ch {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
            previous = Some(ch);
        }
    }
    false
}

/// Split a block's statements at the language's own terminators: `;` or, in
/// semicolon-free code, a top-level newline.
fn split_statements(block: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = block.trim();
    while !rest.is_empty() {
        let Some((end, next)) = statement_end(rest) else {
            out.push(rest.trim().to_string());
            break;
        };
        let part = rest[..end].trim();
        if !part.is_empty() {
            out.push(part.to_string());
        }
        if next == 0 || next >= rest.len() {
            break;
        }
        rest = rest[next..].trim_start();
    }
    out
}

/// One fixed-spelling clause: `tag` names the row, `template` its words.
///
/// The table is data, not law: every row is a spelling the adapter already
/// emitted. Its holes are filled by `instantiate`, which refuses a hole with no
/// text and a hole the template does not name.
struct Production {
    tag: &'static str,
    template: &'static str,
}

const PRODUCTIONS: &[Production] = &[
    Production {
        tag: "append",
        template: "appends {value} to {target}",
    },
    Production {
        tag: "sets",
        template: "sets {target} to {value}",
    },
    Production {
        tag: "adds",
        template: "adds {value} to {target}",
    },
    Production {
        tag: "subtracts",
        template: "subtracts {value} from {target}",
    },
    Production {
        tag: "multiplies",
        template: "multiplies {target} by {value}",
    },
    Production {
        tag: "divides",
        template: "divides {target} by {value}",
    },
    Production {
        tag: "guarded_sets",
        template: "when {condition}, then sets {target} to {value}",
    },
    Production {
        // The append half stays the shared loop clause; the row spells only
        // the guard.
        tag: "guarded_append",
        template: "when {condition}, then {clause}",
    },
    Production {
        tag: "statement",
        template: "then {statement}",
    },
];

/// The clause for `tag`, with its holes filled.
fn render(tag: &str, holes: &[(&str, String)]) -> Result<String, String> {
    let row = PRODUCTIONS
        .iter()
        .find(|row| row.tag == tag)
        .ok_or_else(|| format!("no production is tagged `{tag}`"))?;
    instantiate(row.template, holes)
}

/// One compound place update: `adds v to t`, `subtracts v from t`,
/// `multiplies t by v`, `divides t by v`.
fn compound_clause(kind: Assign, target: &str, value: &str) -> Result<String, String> {
    match kind {
        Assign::Add => render(
            "adds",
            &[("value", fence(value)), ("target", fence(target))],
        ),
        Assign::Subtract => render(
            "subtracts",
            &[("value", fence(value)), ("target", fence(target))],
        ),
        Assign::Multiply => render(
            "multiplies",
            &[("target", fence(target)), ("value", fence(value))],
        ),
        Assign::Divide => render(
            "divides",
            &[("target", fence(target)), ("value", fence(value))],
        ),
        Assign::Set => Err("a compound clause needs an arithmetic operator".to_string()),
    }
}

/// Fill each `{name}` hole in `template`. A hole with no text, an unknown
/// hole, and a hole the template does not use each refuse by name.
fn instantiate(template: &str, holes: &[(&str, String)]) -> Result<String, String> {
    let mut out = String::with_capacity(template.len());
    let mut used = vec![false; holes.len()];
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let close = after
            .find('}')
            .ok_or_else(|| format!("an unterminated hole in `{template}`"))?;
        let name = &after[..close];
        let at = holes
            .iter()
            .position(|(hole, _)| *hole == name)
            .ok_or_else(|| format!("a template names an unfilled hole: `{name}`"))?;
        used[at] = true;
        out.push_str(&holes[at].1);
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    if let Some((hole, _)) = holes.iter().zip(&used).find(|(_, used)| !**used) {
        return Err(format!("a hole is not named by the template: `{}`", hole.0));
    }
    Ok(out)
}

/// One statement, one clause. The whole statement grammar projects through
/// this function: a top-level sequence and a loop body differ in their
/// delimiters, not in their statements.
fn statement_clause(statement: &TsStatement<'_>, terminated: bool) -> Result<Vec<String>, String> {
    let mut clauses = statement_clause_inner(statement)?;
    // Only the decomposed statement shapes carry the fact. A guarded arm's
    // `;` belongs to the branch (flat) or to no one (block), and a restated
    // control block is emitted verbatim; marking those would re-spell them.
    let stated = matches!(
        statement,
        TsStatement::Binding(..)
            | TsStatement::Append(..)
            | TsStatement::Sets(..)
            | TsStatement::Compound(..)
    );
    if stated && !terminated {
        for clause in &mut clauses {
            clause.push_str(rheo_reason::adapter::UNTERMINATED);
        }
    }
    Ok(clauses)
}

fn statement_clause_inner(statement: &TsStatement<'_>) -> Result<Vec<String>, String> {
    // A declaration with a type is one clause: the annotation is part of the
    // declaration, exactly as the Rust adapter spells `let mut total: i64`.
    // Splitting it into `declares …; binds …` added a clause the fold law and
    // the writer do not carry.
    if let TsStatement::Binding(binding, value, Some(annotation)) = statement {
        return Ok(vec![format!(
            "binds {} to {}",
            fence(&format!("{binding}: {annotation}")),
            fence(value)
        )]);
    }
    let clause = match statement {
        TsStatement::Binding(binding, value, _) => {
            format!("binds {} to {}", fence(binding), fence(value))
        }
        TsStatement::GuardedAppend(condition, target, value) => {
            // The guarded clause has one spelling across adapters:
            // `when c, then <clause>`.
            render(
                "guarded_append",
                &[
                    ("condition", fence(condition)),
                    (
                        "clause",
                        rheo_reason::adapter::loop_clause("appends", target, value),
                    ),
                ],
            )?
        }
        TsStatement::GuardedStatement(condition, statement) => {
            format!("when {}, then {}", fence(condition), fence(statement))
        }
        TsStatement::GuardedReturn(condition, value) => {
            // The guarded-return clause has one spelling across adapters:
            // `when c, then `return v``. The clause law already reads it, and
            // the value is fenced by the one fence law: a value that carries
            // its own backticks must not break the span.
            format!(
                "when {}, then {}",
                fence(condition),
                fence(&format!("return {}", rheo_reason::adapter::flatten(value)))
            )
        }
        TsStatement::Append(target, value) => render(
            "append",
            &[("value", fence(value)), ("target", fence(target))],
        )?,
        TsStatement::Sets(target, value) => render(
            "sets",
            &[("target", fence(target)), ("value", fence(value))],
        )?,
        TsStatement::Compound(target, value, kind) => compound_clause(*kind, target, value)?,
        TsStatement::GuardedCompound(condition, target, value, kind) => {
            // The guard is the shared spelling; the clause names its verb.
            render(
                "guarded_append",
                &[
                    ("condition", fence(condition)),
                    ("clause", compound_clause(*kind, target, value)?),
                ],
            )?
        }
        TsStatement::GuardedSets(condition, target, value) => render(
            "guarded_sets",
            &[
                ("condition", fence(condition)),
                ("target", fence(target)),
                ("value", fence(value)),
            ],
        )?,
        TsStatement::Loop(pattern, iter, clauses, awaited) => format!(
            "{} each {} in {} [{}]",
            if *awaited { "async for" } else { "for" },
            fence(pattern),
            fence(iter),
            clauses.join("; ")
        ),
        TsStatement::Statement(statement) => {
            render("statement", &[("statement", fence(statement))])?
        }
        TsStatement::Branch(condition, then_arm, else_arm, then_braced, else_braced) => {
            let then_flat =
                !then_braced && then_arm.len() == 1 && !then_arm[0].starts_with("returns ");
            let else_flat =
                !else_braced && else_arm.len() == 1 && !else_arm[0].starts_with("returns ");
            if then_flat && else_flat {
                // A clause already carries its connective: `then `a()``.
                // The branch supplies the `then`/`otherwise` slot, so strip
                // the clause's own `then ` rather than doubling it.
                let then_clause = then_arm[0].strip_prefix("then ").unwrap_or(&then_arm[0]);
                let else_clause = else_arm[0].strip_prefix("then ").unwrap_or(&else_arm[0]);
                format!(
                    "when {}, then {}; otherwise {}",
                    fence(condition),
                    then_clause,
                    else_clause
                )
            } else if then_flat {
                // The source braces only the `else`: each arm states its own
                // form, so the writer keeps the braceless then.
                let then_clause = then_arm[0].strip_prefix("then ").unwrap_or(&then_arm[0]);
                format!(
                    "when {}, then {}; otherwise [{}]",
                    fence(condition),
                    then_clause,
                    else_arm.join("; ")
                )
            } else if else_flat {
                // The source braces only the `then`; the else is one
                // statement, stated without its own bracket.
                let else_clause = else_arm[0].strip_prefix("then ").unwrap_or(&else_arm[0]);
                format!(
                    "when {} [{}]; otherwise {}",
                    fence(condition),
                    then_arm.join("; "),
                    else_clause
                )
            } else {
                format!(
                    "when {} [{}]; otherwise [{}]",
                    fence(condition),
                    then_arm.join("; "),
                    else_arm.join("; ")
                )
            }
        }
        TsStatement::GuardedBlock(condition, clauses) => {
            format!("when {} [{}]", fence(condition), clauses.join("; "))
        }
        TsStatement::Tail(_) => return Err("a returned tail is not a clause".to_string()),
    };
    Ok(vec![clause])
}

fn null_empty_extremum(body: &str) -> Option<(&'static str, String)> {
    let text = body.trim().trim_end_matches(';').trim();
    let text = text.strip_prefix("return ").unwrap_or(text).trim();
    let text = text.strip_prefix('(')?.strip_suffix(')')?;
    for (op, method) in [("max", "max"), ("min", "min")] {
        let marker = format!(".length === 0 ? null : Math.{method}(...");
        if let Some((coll, after)) = text.split_once(&marker)
            && after == format!("{coll})")
            && js_identifier(coll.trim())
        {
            return Some((op, coll.trim().to_string()));
        }
    }
    None
}

fn explain_after(name: &str, body: &str) -> Result<String, String> {
    // An empty body is a no-op, in either declaration form: a declaration's
    // `{}` and an arrow's `{}` mean the same thing.
    if body.trim().is_empty() {
        return Ok(format!("`{name}` does nothing."));
    }
    // A state body and a guard chain are shared laws; check them before the
    // single-conditional shape, which would otherwise claim the first arm.
    if let Some(text) = state_body(name, body) {
        return Ok(text);
    }
    // A partial extremum: `(xs.length === 0 ? null : Math.max(...xs))` is
    // the largest of `xs`, with `null` on empty. The reader's own inverse.
    if let Some((op, coll)) = null_empty_extremum(body) {
        return Ok(rheo_reason::adapter::reduce_sentence(name, op, &coll));
    }
    if body.starts_with("if ") {
        if let Some(text) = guard_chain(name, body) {
            return Ok(text);
        }
        match guard(name, body) {
            Ok(text) => return Ok(text),
            Err(reason) => {
                // A branch that is a statement, or an early return followed by
                // more statements, is a sequence rather than a lone
                // conditional. The guard laws decline; the composer reads it.
                if let Ok((first, _)) = next_statement(body)
                    && !matches!(first, TsStatement::Tail(_))
                {
                    return explain_bound(name, &[], body);
                }
                return Err(reason);
            }
        }
    }
    // A switch whose cases run statements is a statement, not a value
    // dispatch: the sequence law restates it whole, keeping its span.
    if body.starts_with("switch ")
        && let Some(text) = switch_body(name, body)
    {
        return Ok(text);
    }
    if body.starts_with("for ") {
        // The fold or accumulator law when the loop ends the body; otherwise
        // the loop is one statement in a sequence, read below.
        if let Ok(text) = loop_tail(name, "", body) {
            return Ok(text);
        }
    }
    // The while law when the loop ends the body or is followed by a return;
    // otherwise the loop is one statement in a sequence, read below.
    if body.starts_with("while ")
        && let Ok(text) = while_body(name, "", body)
    {
        return Ok(text);
    }
    // A do-while is a statement shape the adapter does not decompose: restate
    // it whole.
    if body.starts_with("do ") {
        return Ok(format!(
            "`{name}` then {}.",
            rheo_reason::adapter::fence(body)
        ));
    }
    if let Some(expr) = body.strip_prefix("return ") {
        return expression(name, expr.trim().trim_end_matches(';').trim());
    }
    // A statement sequence without bindings: a call (or assignment) followed
    // by a tail. A lone tail is the return law's, not a sequence.
    if let Ok((first, _)) = next_statement(body)
        && !matches!(first, TsStatement::Tail(_))
    {
        return explain_bound(name, &[], body);
    }
    Err("a TypeScript body is outside the declared shapes".to_string())
}

fn explain_bound(
    name: &str,
    bindings: &[(String, String, Option<String>, bool)],
    rest: &str,
) -> Result<String, String> {
    let mut clauses = Vec::new();
    let mut marked = Vec::new();
    for (binding, value, annotation, terminated) in bindings {
        let binding = match annotation {
            Some(annotation) => format!("{binding}: {annotation}"),
            None => binding.clone(),
        };
        let clause = format!("binds {} to {}", fence(&binding), fence(value));
        let mut spelled = clause.clone();
        if !*terminated {
            spelled.push_str(rheo_reason::adapter::UNTERMINATED);
        }
        clauses.push(clause);
        marked.push(spelled);
    }
    // The fold law states its own canonical spelling; the binding terminator
    // is a sequence fact and would break its parse.
    let prefix = clauses.join("; ");
    let marked_prefix = marked.join("; ");
    // A loop sentence the fold/reduce law owns is re-spelled as one
    // mechanism, so its source terminators are not carried.
    let is_reduction = |text: &str| {
        rheo_reason::adapter::project_prose("probe", text)
            .ok()
            .and_then(|spec| rheo_reason::adapter::body_from_spec(&spec).ok())
            .is_some_and(|body| {
                matches!(
                    body,
                    rheo_reason::adapter::Body::Fold { .. }
                        | rheo_reason::adapter::Body::Reduce { .. }
                        | rheo_reason::adapter::Body::FilterMap { .. }
                )
            })
    };
    let open_tail = !rest.trim_end().ends_with(';');
    let finish = |sentence: String| {
        if open_tail {
            format!(
                "{}{}.",
                sentence.trim_end_matches('.'),
                rheo_reason::adapter::UNTERMINATED
            )
        } else {
            sentence
        }
    };
    if rest.starts_with("for ")
        && let Ok(text) = loop_tail(name, &prefix, rest)
    {
        let plain = text.replace(rheo_reason::adapter::UNTERMINATED, "");
        if is_reduction(&plain) {
            return Ok(plain);
        }
        let chosen = if marked_prefix != prefix {
            loop_tail(name, &marked_prefix, rest).unwrap_or(text)
        } else {
            text
        };
        return Ok(finish(chosen));
    }
    if rest.starts_with("while ")
        && let Ok(text) = while_body(name, &prefix, rest)
    {
        let plain = text.replace(rheo_reason::adapter::UNTERMINATED, "");
        if is_reduction(&plain) {
            return Ok(plain);
        }
        let chosen = if marked_prefix != prefix {
            while_body(name, &marked_prefix, rest).unwrap_or(text)
        } else {
            text
        };
        return Ok(finish(chosen));
    }
    // A statement sequence: guarded pushes, inner bindings, a returned tail.
    let mut clauses = vec![if marked_prefix.is_empty() {
        fence(name)
    } else {
        format!("{} {marked_prefix}", fence(name))
    }];
    let mut cursor = rest.trim_start();
    loop {
        let Ok((statement, next)) = next_statement(cursor) else {
            let (restated, after) = restated_block(cursor)
                .ok_or("a TypeScript statement is outside the declared shapes")?;
            clauses.push(format!("then {}", fence(restated)));
            cursor = after.trim_start();
            continue;
        };
        match statement {
            TsStatement::Tail(expr) => {
                // A tail that denotes a value the laws do not name (a spread,
                // an object literal) is still read: it is quoted, and its
                // provenance stays the code span. Projection decides whether
                // that value can be synthesized.
                let text = match expression(name, expr) {
                    Ok(text) => text,
                    Err(reason) => {
                        if rheo_reason::adapter::is_expression(expr) {
                            format!("{} returns {}", fence(name), fence(expr))
                        } else {
                            return Err(reason);
                        }
                    }
                };
                let mut clause = strip_lead(name, &text)?.trim_end_matches('.').to_string();
                if !terminated_at(cursor, next) {
                    clause.push_str(rheo_reason::adapter::UNTERMINATED);
                }
                clauses.push(clause);
                break;
            }
            other => {
                let terminated = terminated_at(cursor, next);
                clauses.extend(statement_clause(&other, terminated)?);
            }
        }
        cursor = next.trim_start();
        if cursor.is_empty() {
            // A unit sequence ends with a statement, not a value: the writer
            // emits the statements and no return.
            break;
        }
    }
    // The bare name glues to the first clause with a space (`f when c, …`):
    // the name is not a clause, and a semicolon there would be an empty one.
    // Once a binding follows the name, the next clause is a sibling, not a
    // continuation of the subject.
    // The bare name is the subject of the first clause: `f sets x to y`,
    // `f when c […] `. A `returns` clause is a predicate of its own.
    if prefix.is_empty() && clauses.len() >= 2 && !clauses[1].starts_with("returns ") {
        let head = format!("{} {}", clauses[0], clauses[1]);
        let rest = clauses[2..].join("; ");
        return Ok(if rest.is_empty() {
            format!("{head}.")
        } else {
            format!("{head}; {rest}.")
        });
    }
    Ok(format!("{}.", clauses.join("; ")))
}

/// `while (cond) { … }` followed by a returned tail — the conditional loop,
/// stated. Each body clause is one line: a sentence flattens whitespace the
/// emitter cannot recover, so a multi-line statement keeps the quote.
fn while_body(name: &str, prefix: &str, body: &str) -> Result<String, String> {
    let rest = body.strip_prefix("while ").ok_or("not a while loop")?;
    let (condition, after) = parens(rest)?;
    let after = after.trim_start();
    let open = after.find('{').ok_or("no loop body")?;
    let close = matching(after, open, '{', '}').ok_or("unbalanced loop body")?;
    let block = after[open + 1..close].trim();
    let tail = after[close + 1..].trim();
    let mut clauses: Vec<String> = Vec::new();
    let mut cursor = block;
    while !cursor.is_empty() {
        let (statement, next) = next_statement(cursor)?;
        // A clause's text is written verbatim into the sentence, so a line
        // break inside it cannot be recovered. Blocks are re-rendered from
        // their clauses; their inner text must still be one line.
        let one_line = |piece: &str| piece.trim().lines().count() <= 1;
        if matches!(statement, TsStatement::Tail(_)) {
            return Err("a loop body has no returned tail".to_string());
        }
        let made = statement_clause(&statement, terminated_at(cursor, next))?;
        if made.iter().any(|clause| !one_line(clause)) {
            return Err("a loop statement spans lines; the loop stays quoted".to_string());
        }
        clauses.extend(made);
        cursor = next.trim();
    }
    if clauses.is_empty() {
        return Err("a loop body is empty".to_string());
    }
    let tail = tail
        .strip_prefix("return ")
        .ok_or("a statement after a loop is outside the declared shapes")?;
    let tail = tail.trim().trim_end_matches(';').trim();
    let head = if prefix.is_empty() {
        format!("{} ", fence(name))
    } else {
        format!("{} {prefix}; ", fence(name))
    };
    Ok(format!(
        "{head}while {} [{}]; returns {}.",
        fence(&condition),
        clauses.join("; "),
        fence(tail)
    ))
}

#[derive(Debug)]
enum TsStatement<'a> {
    Binding(String, String, Option<String>),
    GuardedAppend(String, String, String),
    GuardedReturn(String, String),
    /// A guarded single statement: `if (c) { break; }`.
    GuardedStatement(String, String),
    /// An append: `xs.push(v)`.
    Append(String, String),
    /// An assignment: `index = 1`.
    Sets(String, String),
    /// A compound place update: `this.count += v`. The kind is the operator's
    /// verb, so the sentence carries the spelling.
    Compound(String, String, Assign),
    /// A guarded assignment: `if (c) { index = 1; }`.
    GuardedSets(String, String, String),
    /// A guarded compound place update: `if (c) { this.x += 1; }`.
    GuardedCompound(String, String, String, Assign),
    /// A guarded block of clauses: `if (c) { a(); b(); }`.
    GuardedBlock(String, Vec<String>),
    /// A branch with two arms: `if (c) { a(); } else { b(); }`. The two
    /// flags are the source's brace form for each arm.
    Branch(String, Vec<String>, Vec<String>, bool, bool),
    /// A loop as a statement: it may sit in the middle of a sequence. The
    /// flag is the source's `for await`.
    Loop(String, String, Vec<String>, bool),
    /// A bare statement the adapter does not name: a call done for effect.
    Statement(String),
    Tail(&'a str),
}

/// The operator a compound place update spells. It is the relation's verb, so
/// `this.x += v` and `this.x = this.x + v` are different sentences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Assign {
    Set,
    Add,
    Subtract,
    Multiply,
    Divide,
}

/// One statement of a TypeScript sequence: a guarded push, a guarded return,
/// an inner binding, or the returned tail.
fn next_statement(text: &str) -> Result<(TsStatement<'_>, &str), String> {
    let text = text.trim_start();
    if let Some(after) = text.strip_prefix("if ") {
        let (condition, rest) = parens(after)?;
        let rest = rest.trim_start();
        // A brace-less branch is one statement: `if (c) foo();`.
        // The source's form is a fact: a braced branch is a block, a brace-less
        // one is a single flat statement.
        let braced = rest.starts_with('{');
        let (block, mut next) = if braced {
            let close = matching(rest, 0, '{', '}').ok_or("unbalanced branch")?;
            (rest[1..close].trim(), rest[close + 1..].trim_start())
        } else {
            let (end, next) = statement_end(rest).ok_or("no branch")?;
            (rest[..end].trim(), rest[next..].trim_start())
        };
        if let Some(after) = next.strip_prefix(';') {
            next = after.trim_start();
        }
        // `if (c) { A } else { B }` is one branch with two arms.
        if let Some(after_else) = next.strip_prefix("else") {
            let after_else = after_else.trim_start();
            // An else-if chain of returned values is the chain law's sentence
            // (`explain_after` tries it first). Any other chain has no two-arm
            // clause, so it is restated whole, which keeps its span.
            if after_else.starts_with("if ") {
                return restate_block(text);
            }
            let (else_block, tail) = if after_else.starts_with('{') {
                let close = matching(after_else, 0, '{', '}').ok_or("unbalanced else block")?;
                (
                    after_else[1..close].trim(),
                    after_else[close + 1..].trim_start(),
                )
            } else {
                let semi = top_level(after_else, ';').ok_or("an else branch has no `;`")?;
                (
                    after_else[..semi].trim(),
                    after_else[semi + 1..].trim_start(),
                )
            };
            if let Some(after) = tail.strip_prefix(';') {
                return Ok((
                    TsStatement::Branch(
                        condition,
                        block_clauses(block, !braced)?,
                        block_clauses(else_block, !after_else.starts_with('{'))?,
                        braced,
                        after_else.starts_with('{'),
                    ),
                    after.trim_start(),
                ));
            }
            return Ok((
                TsStatement::Branch(
                    condition,
                    block_clauses(block, !braced)?,
                    block_clauses(else_block, !after_else.starts_with('{'))?,
                    braced,
                    after_else.starts_with('{'),
                ),
                tail,
            ));
        }
        // One statement is named when the grammar has a name for it; any other
        // block is a bracketed run of the same clauses. Reading the whole
        // block as one statement would silently drop the statements after the
        // first that happened to match.
        // A braced block keeps its form whatever the one statement is: the
        // source said `{ … }`, and a named flat clause would lose it.
        if braced {
            return Ok((
                TsStatement::GuardedBlock(condition, block_clauses(block, false)?),
                next,
            ));
        }
        let parts = split_statements(block);
        if let [only] = parts.as_slice() {
            if only.trim_end_matches(';').trim() == "return" {
                return Ok((
                    TsStatement::GuardedStatement(condition, "return".to_string()),
                    next,
                ));
            }
            if let Some(expr) = only.strip_prefix("return ") {
                return Ok((
                    TsStatement::GuardedReturn(
                        condition,
                        expr.trim().trim_end_matches(';').trim().to_string(),
                    ),
                    next,
                ));
            }
            if let Some((target, value)) = push_of(only) {
                return Ok((TsStatement::GuardedAppend(condition, target, value), next));
            }
            if matches!(only.trim_end_matches(';'), "break" | "continue") {
                return Ok((
                    TsStatement::GuardedStatement(
                        condition,
                        only.trim_end_matches(';').trim().to_string(),
                    ),
                    next,
                ));
            }
            if let Some((target, value, rest, kind)) = assignment(only)
                && rest.trim().is_empty()
            {
                return Ok((
                    match kind {
                        Assign::Set => TsStatement::GuardedSets(condition, target, value),
                        compound => {
                            TsStatement::GuardedCompound(condition, target, value, compound)
                        }
                    },
                    next,
                ));
            }
            // A statement keyword the adapter does not decompose is restated.
            if ["throw ", "delete ", "void ", "debugger"]
                .iter()
                .any(|cue| only.trim_start().starts_with(cue))
            {
                return Ok((
                    TsStatement::GuardedStatement(
                        condition,
                        only.trim_end_matches(';').trim().to_string(),
                    ),
                    next,
                ));
            }
            // A call done for effect is named as a guarded statement.
            if rheo_reason::adapter::is_expression(only.trim_end_matches(';').trim()) {
                return Ok((
                    TsStatement::GuardedStatement(
                        condition,
                        only.trim_end_matches(';').trim().to_string(),
                    ),
                    next,
                ));
            }
        }
        let clauses = block_clauses(block, false)?;
        if clauses.is_empty() {
            return Err("an empty branch is not the shape".to_string());
        }
        return Ok((TsStatement::GuardedBlock(condition, clauses), next));
    }
    // A loop is a statement like any other: `for (…) { … } rest` continues
    // with `rest`, so the loop is a bracketed clause, not the whole body.
    let awaited = text.strip_prefix("for await ");
    if let Some(after) = awaited.or_else(|| text.strip_prefix("for ")) {
        let (header, rest) = parens(after.trim_start())?;
        // A for-of header without `const`/`let`/`var` assigns an existing
        // binding. Spelling it `const` would shadow that binding, so the
        // adapter restates the whole loop rather than claiming a law it cannot
        // spell.
        if loop_declaration(&header).is_none() {
            return restate_block(text);
        }
        let Some((pattern, iter)) = loop_header(&header) else {
            return restate_block(text);
        };
        let rest = rest.trim_start();
        // A loop body is a block only when it starts with `{`. A brace-less
        // body (`for (…) try { … }`) has no loop clause; restate the loop.
        if !rest.starts_with('{') {
            return restate_block(text);
        }
        let close = matching(rest, 0, '{', '}').ok_or("unbalanced loop body")?;
        let body = rest[1..close].trim();
        let mut clauses = Vec::new();
        let mut cursor = body;
        while !cursor.is_empty() {
            let (statement, next) = next_statement(cursor)?;
            if matches!(statement, TsStatement::Tail(_)) {
                return Err("a loop body returns; the loop's tail is outside it".to_string());
            }
            clauses.extend(statement_clause(&statement, terminated_at(cursor, next))?);
            cursor = next.trim_start();
        }
        return Ok((
            TsStatement::Loop(pattern, iter, clauses, awaited.is_some()),
            rest[close + 1..].trim_start(),
        ));
    }
    // A declaration that is not a simple name binding is restated: a
    // destructuring pattern (`const { a, b } = x`) or no initializer
    // (`let resolve`). Neither has a name and value to bind.
    if let Some(after) = text
        .strip_prefix("let ")
        .or_else(|| text.strip_prefix("const "))
        .or_else(|| text.strip_prefix("var "))
        && let Some((end, next)) = statement_end(text)
    {
        let head = &text[..end];
        let pattern = after.trim_start().starts_with(['{', '[']);
        if pattern || !head.contains(" = ") {
            return Ok((
                TsStatement::Statement(head.trim().to_string()),
                &text[next..],
            ));
        }
    }
    if let Some((keyword, after)) = text
        .strip_prefix("let ")
        .map(|after| ("let", after))
        .or_else(|| text.strip_prefix("const ").map(|after| ("const", after)))
    {
        let eq = after.find(" = ").ok_or("a binding has no `=`")?;
        let head = after[..eq].trim();
        let name = head.split(':').next().unwrap_or(head).trim();
        let annotation = head
            .split_once(':')
            .map(|(_, ty)| ty.trim().to_string())
            .filter(|ty| !ty.is_empty());
        let tail = &after[eq + 3..];
        let (end, next) = statement_end(tail).ok_or("a binding has no terminator")?;
        let declared = if keyword == "let" {
            format!("let {name}")
        } else {
            name.to_string()
        };
        return Ok((
            TsStatement::Binding(declared, soft_flat(tail[..end].trim()), annotation),
            &tail[next..],
        ));
    }
    // A bare `return` carries no value: it is a restated statement.
    if text.trim_end_matches(';').trim() == "return" {
        let semi = top_level(text, ';').ok_or("a return has no `;`")?;
        return Ok((
            TsStatement::Statement("return".to_string()),
            &text[semi + 1..],
        ));
    }
    if let Some(expr) = text.strip_prefix("return ") {
        return Ok((
            TsStatement::Tail(expr.trim().trim_end_matches(';').trim()),
            "",
        ));
    }
    if let Some((target, value, next, kind)) = assignment(text) {
        return Ok((
            match kind {
                Assign::Set => TsStatement::Sets(target, value),
                compound => TsStatement::Compound(target, value, compound),
            },
            next,
        ));
    }
    // `xs.push(v);` is the append law, not an anonymous statement.
    if let Some(semi) = top_level(text, ';')
        && let Some((target, value)) = push_of(text[..semi].trim())
    {
        return Ok((TsStatement::Append(target, value), &text[semi + 1..]));
    }
    // Any other block statement is restated whole rather than refused.
    if text
        .trim_start()
        .starts_with(['i', 'f', 'w', 's', 't', 'd'])
        && let Ok(restated) = restate_block(text)
    {
        return Ok(restated);
    }
    // A statement keyword is a statement even without a terminator we can see.
    if ["throw ", "delete ", "void ", "debugger"]
        .iter()
        .any(|cue| text.trim_start().starts_with(cue))
        && let Some(semi) = top_level(text, ';')
    {
        return Ok((
            TsStatement::Statement(text[..semi].trim().to_string()),
            &text[semi + 1..],
        ));
    }
    // Anything terminated by a top-level `;` is a statement this adapter does
    // not name: restate it. A call for effect, an arrow-argument expression, a
    // compact ternary assignment — the span is well defined either way.
    if let Some((end, next)) = statement_end(text) {
        let statement = text[..end].trim();
        if !statement.is_empty() {
            return Ok((TsStatement::Statement(statement.to_string()), &text[next..]));
        }
    }
    Err("a TypeScript statement is outside the declared shapes".to_string())
}

/// Whether the consumed statement ended with the source's `;`. `next` is the
/// remainder `next_statement` returned; a newline boundary leaves it out.
fn terminated_at(text: &str, next: &str) -> bool {
    let consumed = text.len().saturating_sub(next.len());
    text[..consumed].trim_end().ends_with(';')
}

/// The end of one statement: a top-level `;`, or — in semicolon-free code —
/// a newline at depth zero. Returns (end index, next index).
fn statement_end(text: &str) -> Option<(usize, usize)> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut skip = 0usize;
    for (index, ch) in text.char_indices() {
        if index < skip {
            continue;
        }
        if let Some(open) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == open {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' | '`' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            // A regex literal is one opaque value: a bracket inside its body
            // or a character class is not nesting.
            '/' if opens_regex(text, index) => {
                // skip_regex returns the closing slash; a scan that stops
                // before it re-opens the regex at its own terminator.
                skip = skip_regex(text.as_bytes(), index) + 1;
            }
            ';' if depth == 0 => return Some((index, index + 1)),
            '\n' if depth == 0 => {
                let line = text[..index].trim_end();
                // A line that ends in an operator continues on the next one,
                // and so does a line whose next line starts with one: a ternary
                // or a chained call is written that way.
                let continues = line.ends_with([
                    ',', '+', '-', '*', '/', '&', '|', '=', '?', ':', '(', '[', '{', '<',
                ]) || line.ends_with("=>")
                    || text[index + 1..].trim_start().starts_with([
                        '?', ':', '.', ')', ']', ',', '+', '-', '*', '/', '&', '|', '=', '>',
                    ]);
                if !continues {
                    return Some((index, index));
                }
            }
            _ => {}
        }
    }
    // The last statement of a trimmed body has no terminator.
    let text = text.trim_end();
    (!text.is_empty()).then_some((text.len(), text.len()))
}

/// `target.push(value)` → `(target, value)` when the target is a place.
fn push_of(statement: &str) -> Option<(String, String)> {
    let statement = statement.trim().trim_end_matches(';').trim();
    let (target, after) = statement.rsplit_once(".push(")?;
    let target = target.trim();
    // The receiver is a place: a field path, an index, a deref. A call or an
    // optional chain (`a?.b`) is not.
    if !rheo_reason::adapter::place(target) {
        return None;
    }
    // The argument list closes with the statement's own last `)`. Counting
    // from a synthetic open paren would stop at the first inner close, so a
    // call with its own parentheses (`push(parse(row))`) would be missed.
    let value = after.strip_suffix(')')?;
    let mut depth = 0i32;
    for ch in value.chars() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return None;
        }
    }
    if depth != 0 {
        return None;
    }
    Some((target.to_string(), flat(value.trim())))
}

/// A control statement the adapter cannot name is restated whole, not
/// refused: it keeps its span and the writer emits it verbatim.
fn restate_block(text: &str) -> Result<(TsStatement<'_>, &str), String> {
    let (statement, rest) =
        restated_block(text).ok_or("a TypeScript statement is outside the shapes")?;
    Ok((
        TsStatement::Statement(statement.to_string()),
        rest.trim_start(),
    ))
}

/// A control statement the adapter has no clause for, as (statement, rest).
/// A `try` owns its `catch` and `finally` blocks: they are one statement.
fn restated_block(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start();
    let head = ["for ", "if ", "while ", "switch ", "try ", "do "]
        .iter()
        .any(|cue| text.starts_with(cue));
    if !head {
        return None;
    }
    // A brace-less control statement ends at its ';': for (…) await f(x);
    let mut end = own_end(text)?;
    let do_while = text.trim_start().starts_with("do ");
    while let Some(rest) = text.get(end..) {
        let rest = rest.trim_start();
        // `while` continues a `do` block; after any other statement it starts
        // a new loop.
        let continues = continues_statement(rest) || (do_while && rest.starts_with("while"));
        if !continues {
            break;
        }
        end = text.len() - rest.len() + own_end(rest)?;
    }
    // A multi-line statement keeps its own indentation: the sentence carries
    // the span verbatim, and the writer emits it as it was read.
    Some((text[..end].trim(), &text[end..]))
}

/// Whether `rest` continues the statement just read rather than starting a
/// new one. `else` belongs to its branch, and `catch`/`finally` to its `try`:
/// `if (c) a(); else b();` is one statement, not two.
fn continues_statement(rest: &str) -> bool {
    ["else", "catch", "finally"].iter().any(|cue| {
        rest.strip_prefix(cue).is_some_and(|after| {
            !after.starts_with(|ch: char| ch.is_alphanumeric() || ch == '_' || ch == '$')
        })
    })
}

/// The first `{` that opens a block: outside strings, templates and regex
/// literals. A brace inside `${…}` is an interpolation, not a block, and a raw
/// `find('{')` will find it.
fn block_open(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut at = 0usize;
    while at < bytes.len() {
        match bytes[at] {
            quote @ (b'"' | b'\'' | b'`') => {
                at += 1;
                while at < bytes.len() {
                    if bytes[at] == b'\\' {
                        at += 2;
                        continue;
                    }
                    if bytes[at] == quote {
                        at += 1;
                        break;
                    }
                    at += 1;
                }
            }
            b'/' if opens_regex(text, at) => at = skip_regex(bytes, at) + 1,
            b'{' => return Some(at),
            _ => at += 1,
        }
    }
    None
}

/// A control statement's body: the byte after its header `)`, and whether the
/// body starts with `{`. `None` when the text is not an `if`/`for`/`while`.
fn control_body(text: &str) -> Option<(usize, bool)> {
    let lead = text.len() - text.trim_start().len();
    let text = text.trim_start();
    let head = ["for ", "while ", "if "]
        .iter()
        .find(|head| text.starts_with(*head))?;
    let after = &text[head.len()..];
    let open = after.find('(')?;
    let close = matching(after, open, '(', ')')?;
    let after_close = &after[close + 1..];
    let skip = after_close.len() - after_close.trim_start().len();
    Some((
        lead + head.len() + close + 1 + skip,
        after_close.trim_start().starts_with('{'),
    ))
}

/// The end of one statement's own syntax: a braced run to its `}`, or a
/// brace-less body to its `;`.
fn own_end(text: &str) -> Option<usize> {
    // A brace-less body is not the first `{` in the statement: in
    // `for (…) pipeline(…, { end: false }).then(…);` the object literal is
    // an argument, not the loop body. A brace-less body is one statement, so
    // its end is that statement's own end: a top-level `;`, a newline that
    // does not continue, or the end of the text. The header's `;` separators
    // sit inside the parentheses, so they are not the body's terminator.
    if let Some((body, false)) = control_body(text) {
        let (_, next) = statement_end(&text[body..])?;
        return Some(body + next);
    }
    let open = block_open(text);
    let semi = top_level(text, ';');
    match (open, semi) {
        (Some(open), Some(semi)) if open > semi => Some(semi + 1),
        (Some(open), _) => Some(matching(text, open, '{', '}')? + 1),
        (None, Some(semi)) => Some(semi + 1),
        _ => None,
    }
}

/// A block of statements as clauses. A branch arm and a loop body are the
/// same grammar; neither has a returned tail.
fn block_clauses(block: &str, assume_terminated: bool) -> Result<Vec<String>, String> {
    let mut clauses = Vec::new();
    let mut cursor = block.trim();
    while !cursor.is_empty() {
        // A statement the adapter cannot name is restated, not refused: a
        // nested loop or a shape without a clause still keeps its span.
        let Ok((statement, next)) = next_statement(cursor) else {
            // The last statement of an arm may be a bare expression.
            if rheo_reason::adapter::is_expression(cursor.trim()) {
                clauses.push(format!("then {}", fence(cursor.trim())));
                break;
            }
            let (restated, rest) =
                restated_block(cursor).ok_or("a TypeScript statement is outside the shapes")?;
            clauses.push(format!("then {}", fence(restated)));
            cursor = rest.trim_start();
            continue;
        };
        // A returned tail closes the block: it is the last clause, as in any
        // other block.
        if let TsStatement::Tail(expr) = statement {
            clauses.push(format!("returns {}", fence(expr)));
            break;
        }
        let terminated = assume_terminated || terminated_at(cursor, next);
        clauses.extend(statement_clause(&statement, terminated)?);
        cursor = next.trim_start();
    }
    Ok(clauses)
}

/// The parse tree for a TypeScript source, or nothing when no grammar reads it.
///
/// TypeScript and TSX are one language with two spellings of the same syntax:
/// the plain grammar rejects JSX, and the TSX grammar rejects the `<T>expr`
/// type assertion that a `.ts` file may use. Trying TSX first would refuse a
/// legal assertion; trying it second refuses nothing, because a file only the
/// TSX grammar reads is JSX. JavaScript is the third spelling, for a file with
/// no annotations at all.
pub(crate) fn ts_tree(source: &str) -> Option<tree_sitter::Tree> {
    let mut parser = tree_sitter::Parser::new();
    let grammars = [
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        tree_sitter_typescript::LANGUAGE_TSX,
        tree_sitter_javascript::LANGUAGE,
    ];
    // One syntax gap must not erase the whole file: a clean tree is preferred,
    // and a parsed tree with a localized error is the fallback. A body that
    // holds the error refuses by name; its clean siblings still read.
    let mut fallback = None;
    for grammar in grammars {
        parser.set_language(&grammar.into()).ok()?;
        let Some(tree) = parser.parse(source, None) else {
            continue;
        };
        if !tree.root_node().has_error() {
            return Some(tree);
        }
        fallback.get_or_insert(tree);
    }
    fallback
}

/// The first syntax error or missing token under `node`, as a 1-based line and
/// column and a short excerpt. `None` means the node is clean.
fn syntax_error_at(node: tree_sitter::Node<'_>, source: &str) -> Option<(usize, usize, String)> {
    if !node.has_error() {
        return None;
    }
    let mut cursor = node.walk();
    let mut stack = vec![node];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            let start = node.start_position();
            let end = node.end_byte().min(source.len());
            let text = source[node.start_byte()..end]
                .chars()
                .take(48)
                .collect::<String>()
                .replace('\n', " ");
            return Some((start.row + 1, start.column + 1, text));
        }
        let children: Vec<_> = node.children(&mut cursor).collect();
        stack.extend(children.into_iter().rev());
    }
    None
}

/// A registered function: the printable name, the node that holds its body,
/// and — when the name is a callable bound at a call — the call that owns it.
/// The writer re-emits the call, so the span and the body are both kept.
#[derive(Clone)]
struct Binding<'t> {
    name: String,
    base: String,
    node: tree_sitter::Node<'t>,
    call: Option<tree_sitter::Node<'t>>,
}

fn plain_binding<'t>(name: String, node: tree_sitter::Node<'t>) -> Binding<'t> {
    Binding {
        base: name.clone(),
        name,
        node,
        call: None,
    }
}

/// Every function binding at module level: a declaration, or a variable whose
/// value is an arrow or a function expression.
fn collect_bindings<'t>(
    node: tree_sitter::Node<'t>,
    src: &str,
    top: bool,
    out: &mut Vec<Binding<'t>>,
) {
    match node.kind() {
        // A function declaration is a function at any depth: a nested helper
        // is still a body the reader can explain.
        "function_declaration" | "generator_function_declaration" => {
            if let Some(name) = node.child_by_field_name("name") {
                out.push(plain_binding(src[name.byte_range()].to_string(), node));
            }
        }
        // A method is a function with a receiver. The class name is part of its
        // identity, so two classes that both define `get` do not collide, and
        // the receiver is the one fact the body laws do not carry — it stays in
        // the header, which is the method's own text.
        "class_declaration" | "class" => {
            if let Some(class) = node.child_by_field_name("name")
                && let Some(body) = node.child_by_field_name("body")
            {
                let class = &src[class.byte_range()];
                let mut cursor = body.walk();
                for member in body.children(&mut cursor) {
                    if member.kind() != "method_definition" {
                        continue;
                    }
                    let Some(name) = member.child_by_field_name("name") else {
                        continue;
                    };
                    out.push(plain_binding(
                        format!("{class}.{}", &src[name.byte_range()]),
                        member,
                    ));
                }
            }
        }
        // An arrow binding is a function only at module level; inside a body
        // every callback would look like one.
        "lexical_declaration" | "variable_declaration" if top => {
            let mut cursor = node.walk();
            for declarator in node.children(&mut cursor) {
                if declarator.kind() != "variable_declarator" {
                    continue;
                }
                let Some(value) = declarator.child_by_field_name("value") else {
                    continue;
                };
                let Some(name) = declarator.child_by_field_name("name") else {
                    continue;
                };
                let owner = &src[name.byte_range()];
                match value.kind() {
                    "arrow_function" | "function" | "function_expression" => {
                        out.push(plain_binding(owner.to_string(), node));
                    }
                    // A namespace object: `export const Utils = { show() {} }`
                    // is a set of callables, named by their owner. A method and
                    // a function-valued property are the same body; a data
                    // property is not a binding.
                    // A factory-assigned callback: `const X = createComponent(
                    // (…) => …, path)`. The binding is the module-level name
                    // the author wrote, and the callback is its body. A
                    // collection operation (`xs.map(cb)`) carries no label and
                    // is not a callable binding: its value is the collection.
                    "call_expression" => {
                        if let Some(callback) = factory_callback(value) {
                            out.push(Binding {
                                base: owner.to_string(),
                                name: owner.to_string(),
                                node: callback,
                                call: Some(value),
                            });
                        }
                    }
                    "object" => {
                        let mut members = value.walk();
                        for member in value.children(&mut members) {
                            let callee = match member.kind() {
                                "method_definition" => member.child_by_field_name("name"),
                                "pair" => member
                                    .child_by_field_name("value")
                                    .filter(|value| {
                                        matches!(
                                            value.kind(),
                                            "arrow_function" | "function" | "function_expression"
                                        )
                                    })
                                    .and_then(|_| member.child_by_field_name("key")),
                                _ => None,
                            };
                            let Some(callee) = callee else {
                                continue;
                            };
                            // A computed key is not a name the reader can type.
                            if callee.kind() != "property_identifier" {
                                continue;
                            }
                            out.push(plain_binding(
                                format!("{owner}.{}", &src[callee.byte_range()]),
                                member,
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        let child_top = top && node.kind() == "export_statement";
        collect_bindings(child, src, child_top, out);
    }
}

/// The owner word of a call: the leftmost receiver and the property the call is
/// made through, both the source's spelling. A fluent chain
/// (`bench.add(…).add(…)`) names both calls `bench.add`, because the chain is
/// one receiver; the intermediate call does not enter the name.
fn callee_word(node: tree_sitter::Node<'_>, src: &str) -> Option<String> {
    match node.kind() {
        "identifier" | "this" | "super" => Some(src[node.byte_range()].to_string()),
        "member_expression" => {
            let object = node.child_by_field_name("object")?;
            let property = node.child_by_field_name("property")?;
            // A computed member (`obj[key]`) has no stable spelling.
            if property.kind() != "property_identifier" {
                return None;
            }
            let root = receiver_root(object, src)?;
            Some(format!("{root}.{}", &src[property.byte_range()]))
        }
        "call_expression" => node
            .child_by_field_name("function")
            .and_then(|function| callee_word(function, src)),
        "parenthesized_expression" => node
            .named_child(0)
            .and_then(|inner| callee_word(inner, src)),
        _ => None,
    }
}

fn receiver_root(node: tree_sitter::Node<'_>, src: &str) -> Option<String> {
    match node.kind() {
        "identifier" | "this" | "super" => Some(src[node.byte_range()].to_string()),
        "member_expression" => node
            .child_by_field_name("object")
            .and_then(|object| receiver_root(object, src)),
        "call_expression" => node
            .child_by_field_name("function")
            .and_then(|function| receiver_root(function, src)),
        "parenthesized_expression" => node
            .named_child(0)
            .and_then(|inner| receiver_root(inner, src)),
        _ => None,
    }
}

/// A call that binds a callable: a string-literal first argument and a later
/// function or arrow argument. TypeScript and JavaScript have no named
/// arguments, so the adapter states the label as argument one.
fn labelled_call<'t>(
    call: tree_sitter::Node<'t>,
    src: &str,
) -> Option<(String, tree_sitter::Node<'t>)> {
    let function = call.child_by_field_name("function")?;
    let callee = callee_word(function, src)?;
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let args: Vec<tree_sitter::Node<'t>> = arguments.named_children(&mut cursor).collect();
    let label = args.first()?;
    if label.kind() != "string" {
        return None;
    }
    let callback = args
        .iter()
        .skip(1)
        .copied()
        .find(|arg| is_function_literal(*arg))?;
    Some((format!("{callee}({})", &src[label.byte_range()]), callback))
}

/// A call at a statement boundary, and the named callables its callback nests.
/// A statement-level block (the module, a control body, a group callback) is a
/// scope: the callables it holds are binding sites. A function body that is not
/// a group is runtime code and is not scanned.
fn collect_statement_calls<'t>(node: tree_sitter::Node<'t>, src: &str, out: &mut Vec<Binding<'t>>) {
    match node.kind() {
        "statement_block" => {
            let mut cursor = node.walk();
            for statement in node.named_children(&mut cursor) {
                collect_statement_calls(statement, src, out);
            }
        }
        // A module-level control block runs at load time; its body is still a
        // statement scope (`for (const os of …) { test(…) }`).
        "for_statement" | "for_in_statement" | "while_statement" | "do_statement"
        | "if_statement" | "else_clause" | "try_statement" | "catch_clause" | "finally_clause"
        | "switch_statement" | "switch_body" | "labeled_statement" | "with_statement" => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                collect_statement_calls(child, src, out);
            }
        }
        "expression_statement" | "await_expression" | "parenthesized_expression" => {
            if let Some(inner) = node.named_child(0) {
                collect_statement_calls(inner, src, out);
            }
        }
        // A chain's receiver: only the object is the earlier call; the
        // property is the method the current call is made through.
        "member_expression" => {
            if let Some(object) = node.child_by_field_name("object") {
                collect_statement_calls(object, src, out);
            }
        }
        "call_expression" => {
            // A fluent chain: the receiver is the inner call.
            if let Some(function) = node.child_by_field_name("function") {
                collect_statement_calls(function, src, out);
            }
            if let Some((name, callback)) = labelled_call(node, src) {
                out.push(Binding {
                    base: name.clone(),
                    name,
                    node: callback,
                    call: Some(node),
                });
            }
            // A group's callback holds the next rank of named callables. The
            // group's own label may be computed (a template), so its callback is
            // scanned even when the group is not itself a registered body.
            if let Some(arguments) = node.child_by_field_name("arguments") {
                let mut cursor = arguments.walk();
                for argument in arguments.named_children(&mut cursor) {
                    if is_function_literal(argument)
                        && let Some(body) = argument.child_by_field_name("body")
                    {
                        collect_statement_calls(body, src, out);
                    }
                }
            }
        }
        _ => {}
    }
}

/// The callback a registration call holds as its value: a function literal
/// with a string label among the arguments (`createComponent(cb, path)`). A
/// collection operation (`xs.map(cb)`) has no label and is not a callable
/// binding: its value is the collection, not the callback.
fn factory_callback(call: tree_sitter::Node<'_>) -> Option<tree_sitter::Node<'_>> {
    let arguments = call.child_by_field_name("arguments")?;
    let mut cursor = arguments.walk();
    let args: Vec<tree_sitter::Node<'_>> = arguments.named_children(&mut cursor).collect();
    let callback = args
        .iter()
        .copied()
        .find(|argument| is_function_literal(*argument))?;
    let labelled = args.iter().any(|argument| argument.kind() == "string");
    labelled.then_some(callback)
}

fn is_function_literal(node: tree_sitter::Node<'_>) -> bool {
    matches!(
        node.kind(),
        "arrow_function"
            | "function_expression"
            | "function"
            | "generator_function"
            | "generator_function_expression"
    )
}

fn line_of(source: &str, at: usize) -> usize {
    source[..at].bytes().filter(|byte| *byte == b'\n').count() + 1
}

/// A repeated `(callee, label)` is line-qualified, so a name the tool prints is
/// one body it accepts (law 15).
fn qualify<'t>(mut out: Vec<Binding<'t>>, src: &str) -> Vec<Binding<'t>> {
    // Only a callable is qualified: a repeated declaration keeps its bare name
    // and the older first-body rule, so a name is never printed `f@3`.
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for binding in out.iter().filter(|binding| binding.call.is_some()) {
        *counts.entry(binding.base.clone()).or_default() += 1;
    }
    for binding in &mut out {
        if counts.get(binding.base.as_str()).copied().unwrap_or(0) > 1 {
            let at = binding
                .call
                .map_or(binding.node.start_byte(), |call| call.start_byte());
            binding.name = format!("{}@{}", binding.base, line_of(src, at));
        }
    }
    out
}

fn module_bindings<'t>(tree: &'t tree_sitter::Tree, src: &str) -> Vec<Binding<'t>> {
    let mut out = Vec::new();
    let mut cursor = tree.walk();
    for node in tree.root_node().children(&mut cursor) {
        collect_statement_calls(node, src, &mut out);
        collect_bindings(node, src, true, &mut out);
    }
    out.sort_by_key(|binding| {
        let at = binding
            .call
            .map_or(binding.node.start_byte(), |call| call.start_byte());
        (at, binding.node.end_byte())
    });
    qualify(out, src)
}

/// The binding for `name`, or the refusal a name deserves. A bare name whose
/// call is repeated is ambiguous: the second body is never silently bound.
pub(crate) fn function_node<'t>(
    tree: &'t tree_sitter::Tree,
    src: &str,
    name: &str,
) -> Option<tree_sitter::Node<'t>> {
    binding_for(tree, src, name)
        .ok()
        .map(|binding| binding.node)
}

fn binding_for<'t>(
    tree: &'t tree_sitter::Tree,
    src: &str,
    name: &str,
) -> Result<Binding<'t>, String> {
    let bindings = module_bindings(tree, src);
    let found: Vec<&Binding<'t>> = bindings
        .iter()
        .filter(|binding| binding.name == name)
        .collect();
    match found.as_slice() {
        [only] => Ok((*only).clone()),
        [] => {
            let repeated: Vec<&Binding<'t>> = bindings
                .iter()
                .filter(|binding| binding.base == name)
                .collect();
            if repeated.len() > 1 {
                let lines = repeated
                    .iter()
                    .map(|binding| {
                        let at = binding
                            .call
                            .map_or(binding.node.start_byte(), |call| call.start_byte());
                        format!("{}@{}", binding.base, line_of(src, at))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                return Err(format!(
                    "`{name}` is ambiguous in the file; qualify it by line: {lines}"
                ));
            }
            Err(format!("no function `{name}` in the file"))
        }
        _ => {
            // A repeated declaration keeps the first body (the older rule).
            // A repeated callable has no first body: both binding sites are
            // named, so a bare name is not silently bound to either.
            if found.iter().all(|binding| binding.call.is_some()) {
                Err(format!("`{name}` names more than one body in the file"))
            } else {
                Ok((*found[0]).clone())
            }
        }
    }
}

/// A slice is already bounded to one function, so a line qualifier from the
/// whole file need not resolve again inside it.
fn binding_for_slice<'t>(
    tree: &'t tree_sitter::Tree,
    src: &str,
    name: &str,
) -> Result<Binding<'t>, String> {
    match binding_for(tree, src, name) {
        Ok(binding) => Ok(binding),
        Err(reason) => match name.rsplit_once('@') {
            Some((base, at)) if !at.is_empty() && at.bytes().all(|byte| byte.is_ascii_digit()) => {
                binding_for(tree, src, base).map_err(|_| reason)
            }
            _ => Err(reason),
        },
    }
}

/// The body a binding holds: a declaration's block, an arrow's expression, or
/// a callback's block/expression. A generator callback is not this law's shape.
fn binding_body(source: &str, binding: &Binding<'_>, name: &str) -> Result<String, String> {
    if let Some((line, column, text)) = syntax_error_at(binding.node, source) {
        return Err(format!(
            "`{name}` contains a syntax error at {line}:{column}: `{text}`"
        ));
    }
    if binding.call.is_some()
        && matches!(
            binding.node.kind(),
            "generator_function" | "generator_function_expression"
        )
    {
        return Err(format!(
            "`{name}` is a generator callback, not a block or expression body"
        ));
    }
    if let Some(body) = binding.node.child_by_field_name("body") {
        return Ok(match body.kind() {
            "statement_block" => source[body.start_byte() + 1..body.end_byte() - 1]
                .trim()
                .to_string(),
            _ => format!("return {};", source[body.byte_range()].trim()),
        });
    }
    if binding.call.is_some() {
        return Err(format!("`{name}` has no body argument"));
    }
    let (start, end) = (binding.node.start_byte(), binding.node.end_byte());
    slice_body(&source[start..end])
}

fn strip_lead<'a>(name: &str, text: &'a str) -> Result<&'a str, String> {
    text.strip_prefix(&format!("{} ", fence(name)))
        .ok_or_else(|| "an explanation did not lead with the name".to_string())
}

/// The declared name, its value, an optional annotation, and the text after.
type LeadingBinding<'a> = ((String, String, Option<String>), &'a str);

/// `let name[: Type] = value;` at the body's start.
fn leading_binding<'a>(after: &'a str, keyword: &str) -> Result<LeadingBinding<'a>, String> {
    let eq = after
        .find(" = ")
        .ok_or_else(|| "a binding has no `=`".to_string())?;
    // A `;` before the `=` ends the declaration: `let a; let b = 0` is two
    // statements, not a binding of `a; let b`.
    if top_level(after, ';').is_some_and(|semi| semi < eq) {
        return Err("a declaration has no `=`".to_string());
    }
    let head = after[..eq].trim();
    let name = head.split(':').next().unwrap_or(head).trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err("a destructuring binding is not the shape".to_string());
    }
    let tail = &after[eq + 3..];
    let (end, next) =
        statement_end(tail).ok_or_else(|| "a binding has no terminator".to_string())?;
    // A value that spans lines keeps them: an object literal or an arrow
    // written across lines is not one line, and flattening loses its shape.
    let value = soft_flat(tail[..end].trim());
    let annotation = head
        .split_once(':')
        .map(|(_, ty)| ty.trim().to_string())
        .filter(|ty| !ty.is_empty());
    let declared = if keyword == "let" {
        format!("let {name}")
    } else {
        name.to_string()
    };
    Ok(((declared, value, annotation), &tail[next..]))
}

/// Assignment operators whose value is an ordinary expression. The neutral
/// `sets` relation can carry these, and the writer may spell the compound form.
const ASSIGNMENT_OPERATORS: &[&str] = &[
    "+=", "-=", "*=", "/=", "%=", "**=", "|=", "&=", "^=", "<<=", ">>=",
];

/// Short-circuit assignments. `x &&= v` may not write at all and evaluates the
/// place once; `x = x && v` has neither property, so the adapter restates the
/// statement instead of claiming a `sets`.
const SHORT_CIRCUIT_ASSIGNMENTS: &[&str] = &["??=", "&&=", "||="];

/// `x += v;` on a bare name is a text accumulation; `x = v;` is a set; a
/// compound update on a place is its own sentence. Any other compound
/// assignment (`|=`, `??=`, …) is restated whole: its operator is form the
/// shared relation does not carry.
fn assignment(text: &str) -> Option<(String, String, &str, Assign)> {
    let (end, next) = statement_end(text)?;
    let statement = text[..end].trim();
    let next = &text[next..];
    for &op in &["+=", "-=", "*=", "/="] {
        if let Some((target, value)) = statement.split_once(&format!(" {op} ")) {
            let target = target.trim();
            let value = value.trim();
            if target.is_empty() || value.is_empty() || !rheo_reason::adapter::place(target) {
                return None;
            }
            // One relation for `+=` whatever the target's shape: it is a
            // read-modify-write, true of a number and of a string. The
            // adapter must not guess a type from a bare name.
            let kind = match op {
                "+=" => Assign::Add,
                "-=" => Assign::Subtract,
                "*=" => Assign::Multiply,
                "/=" => Assign::Divide,
                _ => return None,
            };
            return Some((target.to_string(), value.to_string(), next, kind));
        }
    }
    let (target, value) = statement.split_once(" = ")?;
    let target = target.trim();
    if target.is_empty() || !rheo_reason::adapter::place(target) {
        return None;
    }
    Some((target.to_string(), flat(value.trim()), next, Assign::Set))
}

/// The declaration word of a for-of header, when it has one.
fn loop_declaration(header: &str) -> Option<&'static str> {
    let header = header.trim_start();
    if header.starts_with("const ") {
        Some("const")
    } else if header.starts_with("let ") {
        Some("let")
    } else if header.starts_with("var ") {
        Some("var")
    } else {
        None
    }
}

/// `for (const x of xs) { acc += v; } return acc;`
/// Two spellings of the same law: `for (const x of xs)` and the index form
/// `for (let i = 0; i < xs.length; i++)`, which is the index range.
fn loop_header(header: &str) -> Option<(String, String)> {
    match header.split_once(" of ") {
        Some((pattern, iter)) => {
            let raw = pattern.trim();
            let declaration = loop_declaration(raw);
            let name = match declaration {
                Some(declaration) => raw[declaration.len()..].trim_start(),
                None => raw,
            };
            // `const` is the writer's default and carries no information; a
            // `let`/`var` binding is the source's choice and must survive.
            let pattern = match declaration {
                Some("let") => format!("let {name}"),
                Some("var") => format!("var {name}"),
                _ => name.to_string(),
            };
            Some((pattern, flat(iter.trim())))
        }
        None => index_header(header),
    }
}

/// A loop pattern's declaration word, when it carries one: (`let`, `item`).
fn declared_pattern(pattern: &str) -> (&str, &str) {
    let pattern = pattern.trim();
    for declaration in ["let", "const", "var"] {
        if let Some(rest) = pattern
            .strip_prefix(declaration)
            .and_then(|rest| rest.strip_prefix(' '))
        {
            return (declaration, rest.trim());
        }
    }
    ("", pattern)
}

fn loop_tail(name: &str, prefix: &str, body: &str) -> Result<String, String> {
    let after = body
        .strip_prefix("for ")
        .ok_or("not a for loop")?
        .trim_start();
    let (header, rest) = parens(after)?;
    let (pattern, iter) =
        loop_header(&header).ok_or("a for loop needs ` of ` or an index header")?;
    let rest = rest.trim_start();
    let open = rest.find('{').ok_or("no loop body")?;
    let close = matching(rest, open, '{', '}').ok_or("unbalanced loop body")?;
    let block = rest[open + 1..close].trim();
    let tail = rest[close + 1..].trim();
    // One accumulator statement keeps the plain loop sentence; anything
    // structured (a nested guard, a local binding, several pushes) is the
    // delimited body form.
    let statement = block.trim().trim_end_matches(';').trim();
    // The flat sentence is for a body that is exactly one statement; a body
    // with a second statement is a bracketed block.
    let single = top_level(statement, ';').is_none();
    if single
        && !block.contains(['{', '}'])
        && let Ok((verb, target, value)) = loop_statement(statement)
    {
        // The loop may hand its value to a continuation: bindings, then a
        // returned tail. The loop clause keeps the accumulator; the tail is
        // what the function returns.
        let mut steps = Vec::new();
        let mut rest = tail;
        while let Some(after) = rest
            .strip_prefix("const ")
            .or_else(|| rest.strip_prefix("let "))
        {
            let semi = top_level(after, ';').ok_or("a binding has no `;`")?;
            let (decl, value) = after[..semi]
                .split_once(" = ")
                .ok_or("a binding has no `=`")?;
            let name = decl.split(':').next().unwrap_or(decl).trim();
            steps.push((name.to_string(), flat(value.trim())));
            rest = after[semi + 1..].trim_start();
        }
        let ret = rest
            .strip_prefix("return ")
            .ok_or("a loop needs a returned accumulator")?
            .trim()
            .trim_end_matches(';')
            .trim();
        // A flat loop body is one plain accumulator. A place target
        // (`counts[k] += 1`, `this.total += v`) is not a name the fold law
        // reads; the bracketed body states its scope and projects.
        let place = !target
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
        if steps.is_empty() {
            let (lead, glue) = rheo_reason::adapter::clause_lead(name, prefix);
            let clause = rheo_reason::adapter::loop_clause(verb, &target, &value);
            let body_form = if place {
                format!(
                    "for each {} in {} [{}]",
                    rheo_reason::adapter::fence(&pattern),
                    rheo_reason::adapter::fence(&iter),
                    clause
                )
            } else {
                format!(
                    "for each {} in {}, {}",
                    rheo_reason::adapter::fence(&pattern),
                    rheo_reason::adapter::fence(&iter),
                    clause
                )
            };
            // The name is not a clause: `clause_lead` supplies the glue.
            return Ok(format!(
                "{lead}{glue}{body_form}; returns {}.",
                rheo_reason::adapter::fence(&flat(ret))
            ));
        }
        let (lead, glue) = rheo_reason::adapter::clause_lead(name, prefix);
        let clause = rheo_reason::adapter::loop_clause(verb, &target, &value);
        let body_form = if place {
            format!(
                "for each {} in {} [{}]",
                rheo_reason::adapter::fence(&pattern),
                rheo_reason::adapter::fence(&iter),
                clause
            )
        } else {
            format!(
                "for each {} in {}, {}",
                rheo_reason::adapter::fence(&pattern),
                rheo_reason::adapter::fence(&iter),
                clause
            )
        };
        let mut clauses = vec![lead, body_form];
        for (step, value) in &steps {
            clauses.push(format!(
                "binds {} to {}",
                rheo_reason::adapter::fence(step),
                rheo_reason::adapter::fence(value)
            ));
        }
        clauses.push(format!(
            "returns {}",
            rheo_reason::adapter::fence(&flat(ret))
        ));
        // The name is not a clause: `clause_lead` supplies the glue.
        let head = format!("{}{glue}{}", clauses[0], clauses[1]);
        let rest = clauses[2..].join("; ");
        return Ok(format!("{head}; {rest}."));
    }
    loop_block(name, prefix, &pattern, &iter, block, tail)
}

/// A loop body that is a block: `[` clause; clause `]` delimits it, so the
/// prose stays injective. Its statements are the sequence's statements.
fn loop_block(
    name: &str,
    prefix: &str,
    pattern: &str,
    iter: &str,
    block: &str,
    tail: &str,
) -> Result<String, String> {
    let ret = tail
        .strip_prefix("return ")
        .ok_or("a loop needs a returned tail")?
        .trim()
        .trim_end_matches(';')
        .trim();
    // The body is the same statement grammar as any other sequence; only the
    // delimiters differ. A loop body has no returned tail.
    let mut clauses = Vec::new();
    let mut rest = block.trim();
    while !rest.is_empty() {
        let (statement, next) = next_statement(rest)?;
        if matches!(statement, TsStatement::Tail(_)) {
            return Err("a loop body returns; the loop's tail is outside it".to_string());
        }
        clauses.extend(statement_clause(&statement, terminated_at(rest, next))?);
        rest = next.trim_start();
    }
    if clauses.is_empty() {
        return Err("an empty loop body".to_string());
    }
    let (lead, glue) = rheo_reason::adapter::clause_lead(name, prefix);
    Ok(format!(
        "{lead}{glue}for each {} in {} [{}]; returns {}.",
        rheo_reason::adapter::fence(pattern),
        rheo_reason::adapter::fence(iter),
        clauses.join("; "),
        rheo_reason::adapter::fence(&flat(ret))
    ))
}

/// `let i = 0; i < xs.length; i++` → `("i", "0..xs.length")`; `<=` keeps its
/// inclusive end. An index loop is the same accumulator law over a range.
fn index_header(header: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = header.split(';').map(str::trim).collect();
    let [init, test, step] = parts.as_slice() else {
        return None;
    };
    let (init, test, step) = (*init, *test, *step);
    let init = init
        .strip_prefix("let ")
        .or_else(|| init.strip_prefix("var "))?;
    // `let i = 0, len = …` is not one index range: the second binding is a
    // local the range cannot carry. Restate the loop instead.
    if init.contains(',') {
        return None;
    }
    let (var, start) = init.split_once(" = ")?;
    let var = var.trim();
    // A descending count is the same range reversed: `i = hi - 1; i >= lo;
    // i--` is `(lo..hi).rev()`. The iterator keeps the law; no new effect.
    if let Some((left, lo)) = test.split_once(" >= ")
        && left.trim() == var
        && let Some(hi) = flat(start.trim()).strip_suffix(" - 1")
    {
        let decrements = step == format!("{var}--")
            || step == format!("--{var}")
            || step == format!("{var} -= 1");
        if decrements {
            return Some((
                var.to_string(),
                format!("({}..{}).rev()", flat(lo.trim()), hi.trim()),
            ));
        }
    }
    // A range is written from a literal start. `let j = i + 1; j < n; j++`
    // is a loop over a shifted range; the range sentence would put `i + 1..n`
    // in the header, which is not the same statement, so restate the loop.
    if !start.trim().bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let (test_var, bound) = test
        .split_once(" < ")
        .map(|(left, right)| (left.trim(), (right.trim(), false)))
        .or_else(|| {
            test.split_once(" <= ")
                .map(|(left, right)| (left.trim(), (right.trim(), true)))
        })?;
    if test_var != var {
        return None;
    }
    // The writer spells the step `var++`; a prefix or an additive update is a
    // different source form, so the loop is not the range sentence.
    let increments = step == format!("{var}++");
    if !increments {
        return None;
    }
    let range = if bound.1 {
        format!("{}..={}", start.trim(), bound.0)
    } else {
        format!("{}..{}", start.trim(), bound.0)
    };
    Some((var.to_string(), range))
}

fn loop_statement(statement: &str) -> Result<(&'static str, String, String), String> {
    for (op, verb) in [
        (" += ", "adds"),
        (" *= ", "multiplies"),
        (" -= ", "subtracts"),
    ] {
        if let Some((target, value)) = statement.split_once(op) {
            return Ok((verb, target.trim().to_string(), flat(value.trim())));
        }
    }
    if let Some((target, value)) = push_of(statement) {
        return Ok(("appends", target, value));
    }
    // A set is not an accumulator: it has no fold sentence, and the flat
    // loop clause would print its arguments in the append order.
    Err("a loop statement is not an accumulator update".to_string())
}

/// `if (cond) { return a; } return b;`
/// A state body: element mutations, optionally guarded, in sequence.
fn state_body(name: &str, body: &str) -> Option<String> {
    let mut clauses = Vec::new();
    let mut rest = body.trim();
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("if ") {
            let (condition, after) = parens(after.trim_start()).ok()?;
            let block = after.trim_start();
            let close = matching(block, 0, '{', '}')?;
            let (relation, target, value) = mutation(block[1..close].trim())?;
            let condition = flat(&condition);
            let phrase = match condition.strip_prefix('!') {
                Some(inner) => format!("{} is false", fence(inner.trim())),
                None => fence(&condition),
            };
            clauses.push(format!(
                "{} when {}",
                rheo_reason::adapter::state_clause(relation, &target, &value),
                phrase
            ));
            rest = block[close + 1..].trim_start();
        } else {
            let semi = top_level(rest, ';')?;
            let (relation, target, value) = mutation(rest[..semi].trim())?;
            clauses.push(rheo_reason::adapter::state_clause(
                relation, &target, &value,
            ));
            rest = rest[semi + 1..].trim_start();
        }
        if let Some(after) = rest.strip_prefix(';') {
            rest = after.trim_start();
        }
    }
    (!clauses.is_empty()).then(|| format!("`{name}` {}.", clauses.join("; ")))
}

/// One element mutation in TypeScript spelling.
fn mutation(statement: &str) -> Option<(&'static str, String, String)> {
    let statement = statement.trim().trim_end_matches(';').trim();
    // The method call opens at the statement's first `(`; its receiver is the
    // last `.` before it, so a field path (`this.items`) is one place.
    let (head, args) = statement.split_once('(')?;
    let args = args.trim().strip_suffix(')')?.trim();
    let (target, method) = head.rsplit_once('.')?;
    let target = target.trim();
    if !rheo_reason::adapter::place(target) {
        return None;
    }
    match (method.trim(), args) {
        ("unshift", value) => Some(("insert_front", target.to_string(), value.to_string())),
        ("push", value) => Some(("append", target.to_string(), value.to_string())),
        ("pop", "") => Some(("drop_last", target.to_string(), String::new())),
        ("shift", "") => Some(("drop_first", target.to_string(), String::new())),
        _ => None,
    }
}

/// Sequential guarded returns and a final return: the chain law.
fn guard_chain(name: &str, body: &str) -> Option<String> {
    // (continued by `else if`, condition, value)
    let mut arms = Vec::new();
    let mut rest = body.trim();
    loop {
        // An `else if` continues the same chain: `else` is the connective, and
        // the arm after it is one more returned value. The connective is the
        // source's form, so the sentence must carry it: a separate `if` is a
        // different shape with the same values.
        let continued = rest.starts_with("else if ");
        let branch = rest
            .strip_prefix("else ")
            .map(str::trim_start)
            .unwrap_or(rest);
        let after = branch.strip_prefix("if ")?;
        let (condition, after) = parens(after.trim_start()).ok()?;
        let block = after.trim_start();
        let close = matching(block, 0, '{', '}')?;
        let returned = block[1..close]
            .trim()
            .strip_prefix("return ")?
            .trim()
            .trim_end_matches(';')
            .trim();
        arms.push((continued, flat(&condition), soft_flat(returned)));
        rest = block[close + 1..].trim_start();
        if !rest.starts_with("if ") && !rest.starts_with("else if ") {
            break;
        }
    }
    let otherwise = rest
        .strip_prefix("return ")?
        .trim()
        .trim_end_matches(';')
        .trim();
    if arms.len() == 1 {
        return Some(rheo_reason::adapter::guard_sentence(
            name,
            &arms[0].1,
            &arms[0].2,
            &soft_flat(otherwise),
        ));
    }
    // A flat arm is `returns V when C`; an arm the source chained is
    // `otherwise when C, returns V`. The cue is outside the code spans, so a
    // value or condition quoting `, returns ` cannot be mistaken for one.
    let clauses = arms
        .iter()
        .map(|(continued, condition, outcome)| {
            if *continued {
                format!(
                    "otherwise when {}, returns {}",
                    fence(condition),
                    fence(outcome)
                )
            } else {
                format!("returns {} when {}", fence(outcome), fence(condition))
            }
        })
        .collect::<Vec<_>>()
        .join("; ");
    Some(format!(
        "`{name}` {clauses}; otherwise {}.",
        fence(&soft_flat(otherwise))
    ))
}

/// A `switch` whose every case is one returned expression. The sentence is the
/// pattern chain, so the projection can emit a match (`switch` again in TS).
fn switch_body(name: &str, body: &str) -> Option<String> {
    let after = body.strip_prefix("switch ")?.trim_start();
    let (slot, rest) = parens(after).ok()?;
    let rest = rest.trim_start();
    if !rest.starts_with('{') {
        return None;
    }
    let close = matching(rest, 0, '{', '}')?;
    let mut arms: Vec<(String, String)> = Vec::new();
    let mut default: Option<String> = None;
    let mut cursor = rest[1..close].trim();
    while !cursor.is_empty() {
        if let Some(after) = cursor.strip_prefix("case ") {
            let colon = after.find(':')?;
            let key = flat(after[..colon].trim());
            let (value, next) = arm_return(&after[colon + 1..])?;
            arms.push((key, value));
            cursor = next;
        } else {
            let after = cursor.strip_prefix("default:")?;
            let (value, next) = arm_return(after)?;
            default = Some(value);
            cursor = next;
        }
    }
    if arms.is_empty() {
        return None;
    }
    let clauses = arms
        .iter()
        .map(|(key, value)| {
            format!(
                "returns {} when {} is {}",
                fence(value),
                fence(&slot),
                fence(key)
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    Some(format!(
        "`{name}` {clauses}; otherwise {}.",
        fence(&default?)
    ))
}

/// The one `return <value>;` of a case, and the rest of the block.
fn arm_return(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    let after = text.strip_prefix("return ")?;
    let end = after.find(';')?;
    let value = flat(after[..end].trim());
    Some((value, after[end + 1..].trim_start()))
}

fn guard(name: &str, body: &str) -> Result<String, String> {
    let after = body
        .strip_prefix("if ")
        .ok_or("not a conditional")?
        .trim_start();
    let (condition, rest) = parens(after)?;
    let rest = rest.trim_start();
    let (returned, tail) = if rest.starts_with('{') {
        let close = matching(rest, 0, '{', '}').ok_or("unbalanced then block")?;
        (
            rest[1..close].trim().to_string(),
            rest[close + 1..].trim().to_string(),
        )
    } else {
        let semi = top_level(rest, ';').ok_or("a branch has no `;`")?;
        (
            rest[..semi].trim().to_string(),
            rest[semi + 1..].trim().to_string(),
        )
    };
    let otherwise = tail
        .strip_prefix("return ")
        .ok_or("a conditional needs a returned tail")?
        .trim()
        .trim_end_matches(';')
        .trim();
    // A branch that runs statements before its return is a bracketed body:
    // `when `c` [then `S`; returns `X`]; returns `Y`.
    let branch = returned.trim().trim_end_matches(';').trim();
    let (statements, returned) = match branch.rsplit_once(';') {
        Some((head, last)) if last.trim_start().starts_with("return ") => {
            let mut statements = Vec::new();
            for statement in head.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                // A control statement is a nested block; an expression (an
                // arrow body, an object literal) is one value.
                if ["if ", "for ", "while ", "switch ", "try ", "do "]
                    .iter()
                    .any(|cue| statement.starts_with(cue))
                {
                    return Err("a nested block in a branch is not the shape".to_string());
                }
                statements.push(statement.to_string());
            }
            (statements, last.trim())
        }
        _ => (Vec::new(), branch),
    };
    let returned = returned
        .strip_prefix("return ")
        .ok_or("a branch does not return")?
        .trim()
        .trim_end_matches(';')
        .trim();
    if statements.is_empty() {
        // The arm's form is the source's: a brace-less arm is flat.
        return Ok(rheo_reason::adapter::guard_sentence_in(
            name,
            &flat(&condition),
            &soft_flat(returned),
            &soft_flat(otherwise),
            !rest.starts_with('{'),
        ));
    }
    let inner: Vec<String> = statements
        .iter()
        .map(|statement| format!("then {}", rheo_reason::adapter::fence(statement)))
        .chain(std::iter::once(format!(
            "returns {}",
            rheo_reason::adapter::fence(&soft_flat(returned))
        )))
        .collect();
    Ok(format!(
        "{} when {} [{}]; returns {}.",
        rheo_reason::adapter::fence(name),
        rheo_reason::adapter::fence(&flat(&condition)),
        inner.join("; "),
        rheo_reason::adapter::fence(&soft_flat(otherwise))
    ))
}

/// A returned expression: a conditional, reduction, filter, map, composition,
/// or arithmetic.
/// `X.split(/[\\/]/).slice(-1)[0]`: the last path segment. The separator set
/// is the path's own; a different split spelling stays a quote.
/// `[v !== X && v, …].filter(Boolean).join(SEP)`: a guarded list join. The
/// separator is the join's own argument.
fn guarded_join(expr: &str) -> Option<(Vec<(String, String)>, String)> {
    let expr = expr.trim();
    let rest = expr.strip_suffix(')')?;
    let (array, separator) = rest.rsplit_once(".filter(Boolean).join(")?;
    let inner = array.trim().strip_prefix('[')?.strip_suffix(']')?.trim();
    let mut terms = Vec::new();
    let mut cursor = inner;
    loop {
        let (item, next) = match split_top_comma(cursor) {
            Some((item, next)) => (item, next),
            None => (cursor, ""),
        };
        let item = item.trim();
        let (value, rest) = item.split_once(" !== ")?;
        let (excluded, right) = rest.split_once(" && ")?;
        if value.trim() != right.trim() || value.trim().is_empty() || excluded.trim().is_empty() {
            return None;
        }
        terms.push((value.trim().to_string(), excluded.trim().to_string()));
        if next.trim().is_empty() {
            break;
        }
        cursor = next;
    }
    if terms.is_empty() || separator.trim().is_empty() {
        return None;
    }
    Some((terms, separator.trim().to_string()))
}

fn last_path_segment(expr: &str) -> Option<&str> {
    let expr = expr.trim();
    let suffix = ".split(/[\\\\/]/).slice(-1)[0]";
    expr.strip_suffix(suffix)
        .map(str::trim)
        .filter(|source| !source.is_empty())
}

/// `X.some((p) => C)` / `X.every((p) => C)`: a collection quantifier. The
/// callback is the canonical parenthesized arrow the emitter writes, so the
/// reader keeps the source's parameter text (a type annotation included) and
/// the reprint is byte-exact.
fn quantifier_call(expr: &str) -> Option<(bool, String, String, String)> {
    let expr = expr.trim();
    let end = expr.len().checked_sub(1)?;
    if !expr.ends_with(')') {
        return None;
    }
    let bytes = expr.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut at = 0usize;
    while at < bytes.len() {
        let ch = bytes[at] as char;
        if let Some(open) = quote {
            if ch == '\\' {
                at += 2;
                continue;
            }
            if ch == open {
                quote = None;
            }
            at += 1;
            continue;
        }
        match ch {
            '"' | '\'' | '`' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '.' if depth == 0 => {
                let rest = &expr[at..];
                let (any, head) = if let Some(head) = rest.strip_prefix(".some") {
                    (true, head)
                } else if let Some(head) = rest.strip_prefix(".every") {
                    (false, head)
                } else {
                    at += 1;
                    continue;
                };
                let head = head.strip_prefix('(')?;
                let open = expr.len() - head.len() - 1;
                if matching(expr, open, '(', ')') != Some(end) {
                    at += 1;
                    continue;
                }
                let iter = expr[..at].trim();
                let callback = &expr[open + 1..end];
                let (pattern, condition) = arrow_parts(callback)?;
                if iter.is_empty() || !rheo_reason::adapter::is_expression(iter) {
                    return None;
                }
                return Some((any, pattern, iter.to_string(), condition));
            }
            _ => {}
        }
        at += 1;
    }
    None
}

/// `(p) => C`: the parameter text (without its parentheses) and the condition.
/// A bare `p => C` is a different spelling the emitter does not write, so it
/// stays a quote; a statement-bodied callback has no value law.
fn arrow_parts(callback: &str) -> Option<(String, String)> {
    let callback = callback.trim();
    let inner = callback.strip_prefix('(')?;
    let close = close_after(inner)?;
    let pattern = inner[..close].trim();
    if pattern.is_empty() {
        return None;
    }
    let after = inner[close + 1..].trim_start();
    let condition = after.strip_prefix("=>")?.trim();
    if condition.is_empty()
        || condition.starts_with('{')
        || condition.contains('\n')
        || !rheo_reason::adapter::is_expression(condition)
    {
        return None;
    }
    Some((pattern.to_string(), condition.to_string()))
}

fn expression(name: &str, expr: &str) -> Result<String, String> {
    // A conditional expression is a value, and it is stated as one: `c ? a : b`
    // as a quoted span. Reading it as a guard chain loses its form, and the
    // writer cannot tell the two apart from the sentence — so the clause that
    // keeps the form wins. The guard sentence belongs to the statement form.
    // A multi-line value is a span, not a line: flattening it would join two
    // statements of a closure body into invalid source. Only single-line values
    // are normalized.
    let multiline = expr.contains('\n');
    let normalized;
    let expr = if multiline {
        normalized = expr.trim().to_string();
        normalized.as_str()
    } else {
        normalized = flat(expr);
        normalized.as_str()
    };
    if let Some((any, pattern, iter, condition)) = quantifier_call(expr) {
        return Ok(rheo_reason::adapter::quantify_sentence(
            name, any, &pattern, &iter, &condition,
        ));
    }
    if let Some(source) = last_path_segment(expr) {
        return Ok(rheo_reason::adapter::last_segment_sentence(name, source));
    }
    if let Some((terms, separator)) = guarded_join(expr) {
        return Ok(rheo_reason::adapter::guarded_join_sentence(
            name, &terms, &separator,
        ));
    }
    if let Some((base, item, condition)) = find_index_call(expr) {
        return Ok(rheo_reason::adapter::first_index_sentence(
            name, &item, &base, &condition, "-1",
        ));
    }
    if let Some((base, item, condition)) = find_call(expr) {
        return Ok(rheo_reason::adapter::first_sentence(
            name, &item, &base, &condition, "None",
        ));
    }
    if let Some((base, op, init, binders)) = reduction_parts(expr) {
        let state = |sentence: String| {
            rheo_reason::adapter::with_binders(sentence, Some((&binders.0, &binders.1)))
        };
        let noun = match op {
            "+" if init == "0" => "sum",
            "*" if init == "1" => "product",
            // The operator and identity are the source's own: a general fold,
            // not an unnamed reduction.
            _ => {
                return fold_parts(expr)
                    .map(|fold| rheo_reason::adapter::fold_sentence(name, &fold))
                    .ok_or_else(|| "a reduction is not a declared mechanism".to_string());
            }
        };
        // The base may itself be a chain: `xs.filter(c).map(f).reduce(…)` is a
        // filter, a map and a reduction of the same set, not a reduce over a
        // literal name.
        if let Some(transform) = transforms(&base) {
            let set = flat(&transform.base);
            return Ok(state(match transform.map {
                Some((param, value)) => rheo_reason::adapter::filter_map_reduce_sentence(
                    name,
                    &set,
                    &param,
                    &transform.predicate,
                    &value,
                    noun,
                ),
                None => rheo_reason::adapter::filter_reduce_sentence(
                    name,
                    &set,
                    &transform.param,
                    &transform.predicate,
                    noun,
                ),
            }));
        }
        if let Some((set, param, value)) = map_only(&base) {
            return Ok(state(rheo_reason::adapter::map_reduce_sentence(
                name,
                &flat(&set),
                &param,
                &value,
                noun,
            )));
        }
        if simple(&base) {
            return Ok(state(rheo_reason::adapter::reduce_sentence(
                name, noun, &base,
            )));
        }
    }
    // A fold whose operator and identity are the source's own: any reduce with
    // a single-expression callback and a stated identity.
    if let Some(fold) = fold_parts(expr) {
        return Ok(rheo_reason::adapter::fold_sentence(name, &fold));
    }
    if let Some(transform) = transforms(expr) {
        let base = flat(&transform.base);
        return Ok(match transform.map {
            Some((param, value)) => rheo_reason::adapter::composition_sentence(
                name,
                &base,
                &transform.predicate,
                &param,
                &value,
            ),
            None => rheo_reason::adapter::filter_sentence(
                name,
                &base,
                &transform.param,
                &transform.predicate,
            ),
        });
    }
    if let Some((base, params, value, separator)) = map_join(expr) {
        return Ok(rheo_reason::adapter::render_sentence(
            name, &params, &base, &value, &separator,
        ));
    }
    if let Some((base, param, condition, map, separator)) = plain_filter_join(expr) {
        return Ok(match map {
            Some((binder, value)) => rheo_reason::adapter::filter_map_join_sentence(
                name, &base, &binder, &condition, &value, &separator,
            ),
            None => rheo_reason::adapter::filter_join_sentence(
                name, &base, &param, &condition, &separator,
            ),
        });
    }
    if let Some((base, separator)) = plain_join(expr) {
        return Ok(rheo_reason::adapter::join_sentence(name, &base, &separator));
    }
    if let Some((values, default)) = nullish_chain(expr) {
        return Ok(rheo_reason::adapter::fallback_sentence(
            name, &values, &default,
        ));
    }
    if let Some((values, separator)) = literal_list_join(expr) {
        return Ok(rheo_reason::adapter::list_join_sentence(
            name, &values, &separator,
        ));
    }
    if let Some((base, param, value)) = map_only(expr) {
        return Ok(rheo_reason::adapter::map_sentence(
            name,
            &flat(&base),
            &param,
            &value,
        ));
    }
    // `.length` is a count of whatever it measures: a name (`xs.length`), a
    // field path (`this.items.length`), or a converted collection
    // (`text.split(/\s+/).length`). The base must be the whole expression, so
    // `a.reduce(..) / xs.length` is not a count of `a.reduce(..) / xs`.
    if let Some(base) = expr
        .strip_suffix(".length")
        .filter(|base| counted_base(base))
    {
        return Ok(rheo_reason::adapter::reduce_sentence(name, "count", base));
    }
    let literal = |text: &str| !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit());
    if let [left, op, right] = expr.split(' ').collect::<Vec<_>>().as_slice()
        && matches!(*op, "+" | "-" | "*" | "/")
        && (simple(left) || literal(left))
        && (simple(right) || literal(right))
        && (simple(left) || simple(right))
        && left != right
    {
        return Ok(rheo_reason::adapter::arithmetic_sentence(
            name, left, op, right,
        ));
    }
    // A value the laws do not name (a parameter, a literal, a spread) is still
    // read: it is quoted, so the provenance is the code span. Whether it can
    // be synthesized is the projection's decision.
    if rheo_reason::adapter::is_expression(expr) {
        return Ok(format!(
            "{} returns {}.",
            rheo_reason::adapter::fence(name),
            rheo_reason::adapter::fence(expr)
        ));
    }
    // A returned closure is one value, even when its own body is a ternary:
    // quoting it keeps the arrow and its form. A closure is not a statement.
    if expr.contains("=>") {
        return Ok(format!(
            "{} returns {}.",
            rheo_reason::adapter::fence(name),
            rheo_reason::adapter::fence(expr)
        ));
    }
    Err("a TypeScript expression is outside the declared mechanisms".to_string())
}

/// The `.reduce((a, b) => a + b, 0)` tail and whatever precedes it.
fn reduction_parts(expr: &str) -> Option<(String, &'static str, String, (String, String))> {
    let at = expr.find(".reduce(")?;
    let base = expr[..at].trim().to_string();
    let inside = group_at(expr, at + ".reduce".len())?;
    // The reduction must be the whole expression: `reduce(...) / n` is an
    // average, not a sum, and reading it as a sum would drop the division.
    let close = matching(expr, at + ".reduce".len(), '(', ')')?;
    if !expr[close + 1..].trim().is_empty() {
        return None;
    }
    let (closure, init) = split_top_comma(&inside)?;
    let init = init.trim();
    let closure = closure.trim();
    let body = closure
        .strip_prefix("(")
        .and_then(|c| c.split_once(") => "))?;
    let (params, body) = body;
    let mut parts = params.split(',').map(str::trim);
    let left = parts.next()?;
    let right = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let (a, rest) = body.split_once(' ')?;
    let (op, b) = rest.split_once(' ')?;
    if a != left || b != right || !matches!(op, "+" | "*") {
        return None;
    }
    let op = if op == "+" { "+" } else { "*" };
    // The closure's own names are a source fact: the sentence states them so
    // the writer does not rename `sum`/`x` to `a`/`b`.
    Some((
        base,
        op,
        init.to_string(),
        (left.to_string(), right.to_string()),
    ))
}

/// `base.reduce((a, b) => value, identity)`: a fold whose operator and
/// identity are the source's own. A block-bodied callback is a statement the
/// fold does not carry, so it refuses; the parts are the source's spans.
fn fold_parts(expr: &str) -> Option<rheo_reason::adapter::FoldBy> {
    let expr = expr.trim();
    let at = expr.find(".reduce(")?;
    let collection = expr[..at].trim();
    if collection.is_empty() || !rheo_reason::adapter::is_expression(collection) {
        return None;
    }
    // The fold must be the whole expression: `reduce(...) / n` is an average,
    // not a fold, and splitting it would drop the division.
    let close = matching(expr, at + ".reduce".len(), '(', ')')?;
    if !expr[close + 1..].trim().is_empty() {
        return None;
    }
    let inside = group_at(expr, at + ".reduce".len())?;
    let (closure, identity) = split_top_comma(&inside)?;
    let identity = identity.trim();
    if identity.is_empty() || !rheo_reason::adapter::is_expression(identity) {
        return None;
    }
    let closure = closure.trim();
    let (params, value) = if closure.starts_with('(') {
        let close = matching(closure, 0, '(', ')')?;
        let params = closure[1..close].trim();
        let after = closure[close + 1..].trim_start().strip_prefix("=>")?;
        (params, after.trim())
    } else {
        let (params, value) = closure.split_once("=>")?;
        (params.trim(), value.trim())
    };
    if value.is_empty() || value.starts_with('{') || !rheo_reason::adapter::is_expression(value) {
        return None;
    }
    let mut binders = params.split(',').map(str::trim);
    let binder_a = binders.next()?;
    let binder_b = binders.next()?;
    if binders.next().is_some() {
        return None;
    }
    let name = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$')
    };
    if !name(binder_a) || !name(binder_b) {
        return None;
    }
    Some(rheo_reason::adapter::FoldBy {
        collection: collection.to_string(),
        binder_a: binder_a.to_string(),
        binder_b: binder_b.to_string(),
        value: value.to_string(),
        identity: identity.to_string(),
    })
}

/// A filter, with an optional map, over one collection.
struct Transform {
    base: String,
    /// The element the filter binds; the sentence introduces it.
    param: String,
    predicate: String,
    map: Option<(String, String)>,
}

/// `base.filter((x) => pred)` with an optional `.map((x) => value)`.
fn transforms(expr: &str) -> Option<Transform> {
    let at = expr.find(".filter(")?;
    let base = expr[..at].trim();
    if !simple(base) {
        return None;
    }
    let inside = group_at(expr, at + ".filter".len())?;
    let (params, pred) = closure(&inside)?;
    let after = expr[at + ".filter".len() + inside.len() + 2..].trim_start();
    let map = if let Some(after) = after.strip_prefix(".map(") {
        let close = close_after(after)?;
        let (map_params, value) = closure(&after[..close])?;
        let tail = after[close + 1..].trim();
        if !tail.is_empty() {
            return None;
        }
        if map_params != params {
            return None;
        }
        Some((map_params, value))
    } else if after.is_empty() {
        None
    } else {
        return None;
    };
    Some(Transform {
        base: base.to_string(),
        param: params,
        predicate: pred,
        map,
    })
}

/// `base.filter((x) => cond).join(separator)`: a filter and a join.
/// `(base, binder, condition, map, separator)`: a filter, an optional
/// projection, and a join.
type FilterJoinClause = (String, String, String, Option<(String, String)>, String);

fn plain_filter_join(expr: &str) -> Option<FilterJoinClause> {
    let at = expr.find(".filter(")?;
    let base = expr[..at].trim();
    if !simple(base) {
        return None;
    }
    let open = at + ".filter".len();
    let close = matching(expr, open, '(', ')')?;
    let (params, condition) = closure_multi(&expr[open + 1..close])?;
    let param = params.first()?.clone();
    if params.len() != 1 {
        return None;
    }
    let mut after = expr[close + 1..].trim();
    // A projection between the filter and the join is the same element law;
    // the join consumes the projected value.
    let mut map = None;
    if after.starts_with(".map(") {
        let mopen = close + 1 + ".map".len();
        let mclose = matching(expr, mopen, '(', ')')?;
        let (mparams, value) = closure_multi(&expr[mopen + 1..mclose])?;
        let binder = mparams.first()?.clone();
        if mparams.len() != 1 {
            return None;
        }
        map = Some((binder, value));
        after = expr[mclose + 1..].trim();
    }
    let separator = after.strip_prefix(".join(")?.strip_suffix(')')?.trim();
    Some((
        base.to_string(),
        param,
        condition,
        map,
        separator.to_string(),
    ))
}

/// `a ?? b ?? default`: a nullish fallback. Split at top-level ` ?? ` only.
fn nullish_chain(expr: &str) -> Option<(Vec<String>, String)> {
    let bytes = expr.as_bytes();
    let mut parts: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let mut at = 0usize;
    while at < bytes.len() {
        match bytes[at] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'?' if depth == 0 && bytes.get(at + 1) == Some(&b'?') => {
                parts.push(expr[start..at].trim().to_string());
                at += 2;
                start = at;
                continue;
            }
            _ => {}
        }
        at += 1;
    }
    parts.push(expr[start..].trim().to_string());
    if parts.len() < 2 {
        return None;
    }
    let default = parts.pop()?;
    if default.is_empty() || parts.iter().any(|value| value.is_empty()) {
        return None;
    }
    Some((parts, default))
}

/// `[a, b, c].join(separator)`: a literal list joined. A comma inside a
/// call or a nested literal is not a separator.
fn literal_list_join(expr: &str) -> Option<(Vec<String>, String)> {
    let close = matching(expr, 0, '[', ']')?;
    let inner = &expr[1..close];
    let after = expr[close + 1..].trim();
    let separator = after.strip_prefix(".join(")?.strip_suffix(')')?.trim();
    if separator.is_empty() {
        return None;
    }
    let mut values = Vec::new();
    let bytes = inner.as_bytes();
    let mut depth = 0i32;
    let mut start = 0usize;
    for (at, byte) in bytes.iter().enumerate() {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                values.push(inner[start..at].trim().to_string());
                start = at + 1;
            }
            _ => {}
        }
    }
    values.push(inner[start..].trim().to_string());
    if values.len() < 2 || values.iter().any(|value| value.is_empty()) {
        return None;
    }
    Some((values, separator.to_string()))
}

/// `base.join(separator)`: a join with no element law.
fn plain_join(expr: &str) -> Option<(String, String)> {
    if !render_read() {
        return None;
    }
    let (base, rest) = expr.rsplit_once(".join(")?;
    let base = base.trim();
    let separator = rest.strip_suffix(')')?.trim();
    (simple(base) && !separator.is_empty()).then(|| (base.to_string(), separator.to_string()))
}

/// `base.map((a, b) => value).join(separator)`: a rendered collection.
fn map_join(expr: &str) -> Option<(String, Vec<String>, String, String)> {
    let at = expr.find(".map(")?;
    let base = expr[..at].trim();
    if !simple(base) {
        return None;
    }
    let open = at + ".map".len();
    let close = matching(expr, open, '(', ')')?;
    let (params, value) = closure_multi(&expr[open + 1..close])?;
    let after = expr[close + 1..].trim();
    let separator = after.strip_prefix(".join(")?.strip_suffix(')')?.trim();
    Some((base.to_string(), params, value, separator.to_string()))
}

/// A closure body the map laws can carry: an expression, not a block. A
/// block-bodied callback is a statement body the shared map does not carry, so
/// the caller restates the call rather than claiming a map the writer cannot
/// spell. An object literal is an expression and stays.
fn value_body(body: &str) -> Option<()> {
    if body.trim_start().starts_with('{') && !rheo_reason::adapter::is_expression(body) {
        return None;
    }
    Some(())
}

/// `(a, b) => expr`, `(a) => expr`, or `a => expr`.
fn closure_multi(text: &str) -> Option<(Vec<String>, String)> {
    let text = text.trim();
    let (params, body) = if let Some(rest) = text.strip_prefix('(') {
        let close = close_after(rest)?;
        let params: Vec<String> = rest[..close]
            .split(',')
            .map(|param| param.trim().to_string())
            .collect();
        let after = rest[close + 1..].trim_start();
        (params, after.strip_prefix("=>")?.trim())
    } else {
        let (param, body) = text.split_once("=>")?;
        (vec![param.trim().to_string()], body.trim())
    };
    if params.is_empty() || !params.iter().all(|param| simple(param)) {
        return None;
    }
    value_body(body)?;
    Some((params, flat(body)))
}

fn map_only(expr: &str) -> Option<(String, String, String)> {
    let at = expr.find(".map(")?;
    let base = expr[..at].trim();
    if !simple(base) {
        return None;
    }
    let inside = group_at(expr, at + ".map".len())?;
    let (param, value) = closure(&inside)?;
    let after = expr[at + ".map".len() + inside.len() + 2..].trim();
    after.is_empty().then(|| (base.to_string(), param, value))
}

/// `(x) => expr` or `x => expr`, with `*x` normalised to `x`.
fn closure(text: &str) -> Option<(String, String)> {
    let text = text.trim();
    let (param, body) = if let Some(rest) = text.strip_prefix('(') {
        let close = close_after(rest)?;
        let params = rest[..close].trim();
        if params.contains(',') {
            return None;
        }
        let after = rest[close + 1..].trim_start();
        (params, after.strip_prefix("=>")?.trim())
    } else {
        let (param, body) = text.split_once("=>")?;
        (param.trim(), body.trim())
    };
    let param = param.trim_matches(|ch| ch == '(' || ch == ')').trim();
    if !simple(param) {
        return None;
    }
    let body = body
        .strip_prefix(&format!("*{param}"))
        .map(|rest| format!("{param}{rest}"))
        .unwrap_or_else(|| body.to_string());
    value_body(&body)?;
    Some((param.to_string(), flat(&body)))
}

/// `values.findIndex((value) => value < 0)`: the index row.
fn find_index_call(expr: &str) -> Option<(String, String, String)> {
    let at = expr.find(".findIndex((")?;
    let base = expr[..at].trim();
    let rest = &expr[at + ".findIndex((".len()..];
    let (item, rest) = rest.split_once(") => ")?;
    let condition = rest.strip_suffix(')')?;
    (simple(base) && simple(item) && !condition.contains('{'))
        .then(|| (base.to_string(), item.to_string(), condition.to_string()))
}

/// `values.find((value) => value < 0)`: the construct row.
fn find_call(expr: &str) -> Option<(String, String, String)> {
    let at = expr.find(".find((")?;
    let base = expr[..at].trim();
    let rest = &expr[at + ".find((".len()..];
    let (item, rest) = rest.split_once(") => ")?;
    let condition = rest.strip_suffix(')')?;
    (simple(base) && simple(item) && !condition.contains('{'))
        .then(|| (base.to_string(), item.to_string(), condition.to_string()))
}

/// The base of a `.length` measure: a name, a dotted field path, or a balanced
/// call chain. A quotient or a sum is not a counted expression.
fn counted_base(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() {
        return false;
    }
    if simple(text) {
        return true;
    }
    if text
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.')
        && !text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
    {
        return true;
    }
    let mut depth = 0i32;
    for ch in text.chars() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0 && text.ends_with(')')
}

/// Collapse whitespace, but keep a multi-line span's lines: flattening a
/// closure body joins its statements into invalid source.
fn soft_flat(text: &str) -> String {
    if text.contains('\n') {
        text.trim().to_string()
    } else {
        flat(text)
    }
}

fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The parenthesised header of `for (…)`/`if (…)`, and the text after it.
fn parens(text: &str) -> Result<(String, &str), String> {
    let text = text.trim_start();
    let text = text.strip_prefix('(').ok_or("expected `(`")?;
    let close = close_after(text).ok_or("unbalanced parentheses")?;
    Ok((text[..close].to_string(), &text[close + 1..]))
}

/// The inside of the group that opens at `open`.
fn group_at(text: &str, open: usize) -> Option<String> {
    let close = matching(text, open, '(', ')')?;
    Some(text[open + 1..close].to_string())
}

/// The index of the `)` closing a group whose `(` was already consumed.
fn close_after(text: &str) -> Option<usize> {
    let wrapped = format!("({text}");
    Some(matching(&wrapped, 0, '(', ')')? - 1)
}

fn split_top_comma(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0usize;
    for (index, ch) in text.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => return Some((&text[..index], &text[index + 1..])),
            _ => {}
        }
    }
    None
}

fn top_level(text: &str, wanted: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut skip = 0usize;
    for (index, ch) in text.char_indices() {
        if index < skip {
            continue;
        }
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            '/' if opens_regex(text, index) => {
                // skip_regex returns the closing slash; a scan that stops
                // before it re-opens the regex at its own terminator.
                skip = skip_regex(text.as_bytes(), index) + 1;
            }
            found if found == wanted && depth == 0 => return Some(index),
            _ => {}
        }
    }
    None
}

/// The index of the `close` matching the `open` at `open`, skipping strings
/// and comments.
fn matching(text: &str, open: usize, open_ch: char, close_ch: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = open;
    let bytes = text.as_bytes();
    while index < bytes.len() {
        let ch = bytes[index] as char;
        match ch {
            '"' | '\'' | '`' => {
                index += 1;
                while index < bytes.len() {
                    if bytes[index] == b'\\' {
                        index += 2;
                        continue;
                    }
                    if bytes[index] as char == ch {
                        break;
                    }
                    index += 1;
                }
            }
            '/' if bytes.get(index + 1) == Some(&b'/') => {
                while index < bytes.len() && bytes[index] != b'\n' {
                    index += 1;
                }
            }
            '/' if bytes.get(index + 1) == Some(&b'*') => {
                // A block comment is not code. It may contain a backtick or a
                // brace; a matcher that reads it as a template or a block
                // closes the body early.
                index += 2;
                while index + 1 < bytes.len() && !(bytes[index] == b'*' && bytes[index + 1] == b'/')
                {
                    index += 1;
                }
                index += 1;
            }
            '/' if opens_regex(text, index) => {
                index = skip_regex(bytes, index);
            }
            _ if ch == open_ch => depth += 1,
            _ if ch == close_ch => {
                if depth == 0 {
                    return None;
                }
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

/// A TypeScript function synthesized from the same `Spec` as Rust.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedTs {
    pub source: String,
    pub name: String,
    pub body: String,
}

impl GeneratedTs {
    /// The same text in the file's indentation unit. The emitter writes two
    /// spaces by default; a file indented with tabs is the file's own law, and
    /// a rewrite that reformatted it would change lines it never read.
    pub fn in_unit(mut self, unit: &str) -> GeneratedTs {
        if unit != "  " {
            self.source = reindent_unit(&self.source, unit);
            self.body = reindent_unit(&self.body, unit);
        }
        self
    }
}

/// The indentation unit a file uses: a tab when its indented lines begin with
/// one, two spaces otherwise.
pub fn indent_unit(source: &str) -> &'static str {
    for line in source.lines() {
        if line.starts_with('\t') {
            return "\t";
        }
        if line.starts_with("  ") {
            return "  ";
        }
    }
    "  "
}

/// Replace leading runs of two spaces with `unit`. Only indentation is
/// touched: a quoted span keeps whatever it carried.
fn reindent_unit(text: &str, unit: &str) -> String {
    // A line that starts inside a string or template literal carries data, not
    // layout: its leading spaces are part of the value and stay verbatim.
    let mask = rheo_reason::adapter::code_mask(text);
    let mut out = String::with_capacity(text.len());
    let mut offset = 0usize;
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        let spaces = line.len() - line.trim_start_matches(' ').len();
        let blank = line.trim().is_empty();
        let literal = !blank && !mask.get(offset + spaces).copied().unwrap_or(true);
        if blank || literal {
            out.push_str(line);
        } else {
            out.push_str(&unit.repeat(spaces / 2));
            out.push_str(&line[spaces..]);
        }
        offset += line.len() + 1;
    }
    out
}

/// Synthesize a TypeScript function from a prose request. The mechanism parse
/// is `spec::project_request`; only the emission is TypeScript. A mechanism
/// the adapter does not emit refuses by name.
/// Synthesize a TypeScript function from a prose request. The mechanism is
/// selected once by `synth_body::from_spec`; this module only sketches it.
pub fn synthesize(request: &str) -> Result<GeneratedTs, String> {
    request_loop(request).map(|(made, _, _)| made)
}

/// A request -> a certified function and its prose claim. The emitted body
/// must read back to the requested mechanism, or the request refuses by name.
/// A quoted tail's header: the signature of the mechanism the quote reads as.
/// The quote is restated; its parameter types are the ones its own body infers.
/// An opaque quote (a chain no mechanism names) infers nothing and still needs
/// the declared signature.
fn inferred_quote_header(name: &str, spec: &rheo_reason::adapter::Spec) -> Option<String> {
    let quote = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "quote")?
        .object
        .clone();
    let wrapper = format!("export function {name}(): number {{\n  return {quote};\n}}");
    let sentence = explain_function_with_render(&wrapper, name).ok()?;
    let re_read = rheo_reason::adapter::project_prose("quote", &sentence).ok()?;
    inferred_header(name, &re_read).ok()
}
/// A web header fallback: `returns the <a> when the request has that header;
/// otherwise the <b> when the request has that header; otherwise <z>` becomes
/// `request.headers.get("<a>") ?? request.headers.get("<b>") ?? "<z>"`. This
/// is a **web idiom**, not the shared fallback law: a sentence whose values
/// are not header names refuses. The header key is the noun with spaces as
/// hyphens; the request is the declared `Request`.
fn header_fallback(clause: &str) -> Option<String> {
    let clause = clause.trim().trim_end_matches('.');
    // A prioritized list: `returns the first <noun> from the A, B, C, or D
    // headers, or <default> when none is present`. The first present header
    // wins; a comma list takes its first element, the original client.
    if let Some(rest) = clause.strip_prefix("returns the first ") {
        let rest = rest.split_once(" from the ").map(|(_, rest)| rest)?;
        // The list itself has an `or` before its last header; the default is
        // the last `, or`.
        let (list, default) = rest.rsplit_once(", or ")?;
        let default = default.trim().strip_suffix(" when none is present")?.trim();
        let list = list.strip_suffix(" headers")?.trim();
        let mut names: Vec<&str> = Vec::new();
        for part in list.split(',') {
            let part = part.trim().trim_start_matches("or ").trim();
            if part.is_empty() {
                return None;
            }
            names.push(part);
        }
        if names.is_empty() || default.is_empty() {
            return None;
        }
        let mut values: Vec<String> = names
            .iter()
            .map(|name| {
                let key = name.split_whitespace().collect::<Vec<_>>().join("-");
                format!("request.headers.get(\"{key}\")?.split(\",\")[0].trim()")
            })
            .collect();
        values.push(format!("\"{}\"", default.trim_matches(['"', '\'', '`'])));
        return Some(values.join(" ?? "));
    }
    let rest = clause.strip_prefix("returns ")?;
    let parts: Vec<&str> = rest.split("; otherwise ").collect();
    if parts.len() < 2 {
        return None;
    }
    let mut values = Vec::new();
    let mut default = None;
    for (index, part) in parts.iter().enumerate() {
        let part = part.trim();
        let part = part.strip_prefix("otherwise ").unwrap_or(part).trim();
        let part = part.strip_prefix("returns ").unwrap_or(part).trim();
        if let Some(name) = part.strip_suffix(" when the request has that header") {
            let name = name.trim().trim_start_matches("the ").trim();
            if name.is_empty() || name.split_whitespace().count() > 4 {
                return None;
            }
            let key = name.split_whitespace().collect::<Vec<_>>().join("-");
            values.push(format!("request.headers.get(\"{key}\")"));
        } else if index + 1 == parts.len() {
            let value = part.trim_matches(['"', '\'', '`']).trim();
            if value.is_empty() {
                return None;
            }
            default = Some(value.to_string());
        } else {
            return None;
        }
    }
    let default = default?;
    if values.is_empty() {
        return None;
    }
    let mut expression = values.join(" ?? ");
    expression.push_str(&format!(" ?? \"{default}\""));
    Some(expression)
}
/// A filter condition stated as emptiness or presence of the element's noun:
/// `the key is not empty` becomes `pair.key.length > 0` for the binder
/// `pair`. The law is shared; this is its TypeScript spelling.
fn rewrite_predicate_clause(clause: &str) -> String {
    let Some(at) = clause.find(" when ") else {
        return clause.to_string();
    };
    let head = &clause[..at];
    let binder = head
        .rsplit("each ")
        .next()
        .and_then(|rest| rest.split_once(" in ").map(|(binder, _)| binder.trim()))
        .unwrap_or("");
    if binder.is_empty() {
        return clause.to_string();
    }
    let after = &clause[at + " when ".len()..];
    let end = [
        " and maps each ",
        ", then joins",
        " then joins",
        " and joins",
    ]
    .iter()
    .filter_map(|cue| after.find(cue))
    .min()
    .unwrap_or(after.len());
    let (condition, rest) = after.split_at(end);
    match rheo_reason::adapter::element_predicate(
        rheo_reason::adapter::Language::TypeScript,
        condition,
        binder,
    ) {
        Some(predicate) => format!("{head} when {predicate}{rest}"),
        None => clause.to_string(),
    }
}

pub fn request_loop(
    request: &str,
) -> Result<(GeneratedTs, rheo_reason::adapter::Spec, String), String> {
    use rheo_reason::adapter::{Language, certify_body, translate};
    let (name, _, clause) = rheo_reason::adapter::request_clause(request)?;
    let clause = rewrite_predicate_clause(&clause);
    // The web's "code fences" is the adapter's vocabulary; the shared scan law
    // takes the delimiter as a quoted literal.
    let clause = clause.replace("counts the code fences in ", "counts the \"```\" in ");
    // A declared signature is the source's own types. A digit count over a
    // declared number is the length of its absolute value's text form; the
    // string class is for text and must not be emitted for a number.
    let declared = ts_signature(request);
    let numeric_digit = declared
        .as_deref()
        .and_then(|signature| ts_integer_digit_count(&clause, signature));
    let path_tail = declared
        .as_deref()
        .and_then(|signature| path_tail_sentence(&clause, signature));
    let guarded_join_request = declared
        .as_deref()
        .and_then(|signature| guarded_join_request(&clause, signature));
    let json_pairs_request = declared
        .as_deref()
        .and_then(|signature| json_pairs_request(&clause, signature));
    let web_header = header_fallback(&clause);
    // A projection is the sentence's only when it is a synthesizable body. A
    // prose phrase can project to a predicate effect the writer does not own;
    // the translator is then the stage that names the body.
    // A count phrase names a class, not a collection: the translator's
    // sentence (collection as a converted value) wins over the raw
    // projection, which would read `lines in text` as the collection.
    let counted = if clause.starts_with("returns the number of ")
        || clause.starts_with("counts the ")
    {
        rheo_reason::adapter::translate(Language::TypeScript, &clause)
            .ok()
            .and_then(|sentence| rheo_reason::adapter::project_prose("request", &sentence).ok())
            .filter(|spec| rheo_reason::adapter::from_spec(spec).is_ok())
    } else {
        None
    };
    let projected = if web_header.is_none() {
        rheo_reason::adapter::project_prose("request", &clause)
            .ok()
            .filter(|spec| rheo_reason::adapter::from_spec(spec).is_ok())
    } else {
        None
    };
    let spec = if let Some(sentence) = &json_pairs_request {
        rheo_reason::adapter::project_prose("request", sentence)?
    } else if let Some(sentence) = &guarded_join_request {
        rheo_reason::adapter::project_prose("request", sentence)?
    } else if let Some(sentence) = &path_tail {
        rheo_reason::adapter::project_prose("request", sentence)?
    } else if let Some(sentence) = &numeric_digit {
        rheo_reason::adapter::project_prose("request", sentence)?
    } else if let Some(expression) = &web_header {
        let mut parts: Vec<String> = expression
            .split(" ?? ")
            .map(|part| part.trim().to_string())
            .collect();
        let default = parts.pop().unwrap_or_default();
        let sentence = rheo_reason::adapter::fallback_sentence(&name, &parts, &default);
        rheo_reason::adapter::project_prose("request", &sentence)?
    } else if let Some(spec) = counted {
        spec
    } else if let Some(spec) = projected {
        spec
    } else {
        let sentence = match translate(Language::TypeScript, &clause) {
            Ok(sentence) => sentence,
            Err(_) if rheo_reason::adapter::request_clause_declared(&clause) => clause.clone(),
            Err(reason) => {
                return Err(format!("the request is outside the lexicon: {reason}"));
            }
        };
        rheo_reason::adapter::project_prose("request", &sentence)?
    };
    // A web header fallback is a declared idiom: the request is the declared
    // `Request`.
    let header = match ts_signature(request) {
        Some(tail) => format!("export function {name}{tail}"),
        None if web_header.is_some() => {
            format!("export function {name}(request: Request): string")
        }
        None => match inferred_quote_header(&name, &spec) {
            Some(header) => header,
            None => inferred_header(&name, &spec)?,
        },
    };
    let made = synthesize_spec_in(&spec, &header, false)?;
    let back_sentence = explain_function_with_render(&made.source, &made.name)
        .map_err(|reason| format!("the generated body does not read back: {reason}"))?;
    let back = rheo_reason::adapter::project_prose("generated", &back_sentence)
        .map_err(|reason| format!("the generated sentence does not project: {reason}"))?;
    certify_body(&spec, &back, &made.source)?;
    let explanation = rheo_reason::adapter::render_prose(&spec)?;
    Ok((made, spec, explanation))
}

/// `named f(x: number): boolean that …` -> `(x: number): boolean`.
/// A TS return is `:` or `=>`; the shared signature parser only knows `->`.
/// `returns the key-value pairs of the parsed header object, or an empty array
/// when the JSON is invalid`: the source is the single string parameter, since
/// the sentence names the parsed form, not the raw argument.
fn json_pairs_request(clause: &str, signature: &str) -> Option<String> {
    let lower = clause.trim().trim_end_matches('.').to_lowercase();
    lower.strip_prefix("returns the key-value pairs of the parsed ")?;
    if !lower.contains(", or an empty array when the json is invalid") {
        return None;
    }
    let source = only_string_param(signature)?;
    Some(format!(
        "returns the key-value pairs of the parsed `{source}`, or an empty array when the JSON is invalid."
    ))
}

/// The signature's single `string` parameter, if exactly one is declared.
fn only_string_param(signature: &str) -> Option<String> {
    let inner = signature.strip_prefix('(')?;
    let close = inner.find(')')?;
    let mut found = None;
    for param in inner[..close].split(',') {
        let (name, ty) = param.split_once(':')?;
        if ty.trim() == "string" {
            if found.is_some() {
                return None;
            }
            found = Some(name.trim().to_string());
        }
    }
    found
}

/// `keeps the selected type and sort by values that are not All or relevance
/// and joins the results with a comma`: a guarded list over the object
/// parameter's fields. The field nouns resolve to the declared object's
/// properties by their words; each exclusion becomes a quoted literal.
fn guarded_join_request(clause: &str, signature: &str) -> Option<String> {
    // Keep the exclusions' case (`All` is a literal); the field nouns are
    // matched case-insensitively.
    let original = clause.trim().trim_end_matches('.');
    let rest = original.strip_prefix("keeps the ")?;
    let (fields_text, rest) = rest.split_once(" values that are not ")?;
    let (exclusions_text, rest) = rest.split_once(" and joins the results with a ")?;
    let fields: Vec<&str> = fields_text.split(" and ").map(str::trim).collect();
    let exclusions: Vec<&str> = exclusions_text.split(" or ").map(str::trim).collect();
    if fields.is_empty() || fields.len() != exclusions.len() {
        return None;
    }
    // The sentence states the separator by its name; the shared parser turns
    // the name into the code literal.
    let separator = match rest.trim() {
        "comma" | "a comma" => "a comma",
        "semicolon" | "a semicolon" => "a semicolon",
        _ => return None,
    };
    // The object parameter and its properties.
    let inner = signature.strip_prefix('(')?;
    let close = inner.find(')')?;
    let mut source = None;
    let mut properties: Vec<String> = Vec::new();
    for param in inner[..close].split(',') {
        let (name, ty) = param.split_once(':')?;
        let ty = ty.trim();
        if let Some(body) = ty.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) {
            properties = body
                .split(';')
                .filter_map(|prop| {
                    prop.split_once(':')
                        .map(|(name, _)| name.trim().to_string())
                })
                .collect();
            source = Some(name.trim().to_string());
        }
    }
    let source = source?;
    let mut terms = Vec::new();
    for (field, excluded) in fields.iter().zip(exclusions.iter()) {
        let field = properties.iter().find(|prop| camel_words(prop) == *field)?;
        terms.push(format!(
            "`{source}.{field}` when it is not `\"{excluded}\"` and present"
        ));
    }
    Some(format!(
        "returns {}, joined with {separator}.",
        terms.join(", ")
    ))
}

/// A model-name normalizer stated as a contract: `returns the trimmed model
/// name, keeping an organization/model pair and otherwise the last path
/// segment`. The noun names the declared parameter (`modelName` -> `model
/// name`); the pair is the two-segment form. A noun that matches no parameter
/// refuses.
fn path_tail_sentence(clause: &str, signature: &str) -> Option<String> {
    let lower = clause.trim().trim_end_matches('.').to_lowercase();
    let rest = lower.strip_prefix("returns the trimmed ")?;
    let (noun, rest) = rest.split_once(", keeping an ")?;
    let pairs = rest.strip_suffix(" pair and otherwise the last path segment")?;
    if noun.trim().is_empty() || pairs.trim().is_empty() {
        return None;
    }
    let inner = signature.strip_prefix('(')?;
    let close = inner.find(')')?;
    let mut source = None;
    for param in inner[..close].split(',') {
        let (name, _) = param.split_once(':')?;
        let name = name.trim();
        if camel_words(name) == noun.trim() {
            if source.is_some() {
                return None;
            }
            source = Some(name.to_string());
        }
    }
    let source = source?;
    Some(format!(
        "returns the trimmed `{source}`, keeping the two-segment form and otherwise the last path segment."
    ))
}

/// `modelName` -> `model name`; a declared parameter is matched to the
/// sentence's noun by its words, not by a per-name table.
fn camel_words(name: &str) -> String {
    let mut out = String::new();
    for (at, ch) in name.chars().enumerate() {
        if ch.is_uppercase() && at > 0 {
            out.push(' ');
        }
        out.extend(ch.to_lowercase());
    }
    out
}

/// `returns how many digits `n` has` over a declared `number`: the length of
/// the absolute value's text form. A non-number subject returns None and the
/// clause goes to the string class (or refuses).
fn ts_integer_digit_count(clause: &str, signature: &str) -> Option<String> {
    let rest = clause.trim().strip_prefix("returns how many digits ")?;
    let owner = rest
        .trim()
        .strip_suffix(" has")?
        .trim()
        .trim_matches('`')
        .trim();
    let inner = signature.strip_prefix('(')?;
    let close = inner.find(')')?;
    let mut declared = None;
    for param in inner[..close].split(',') {
        let (name, ty) = param.split_once(':')?;
        if name.trim() == owner {
            declared = Some(ty.trim().to_string());
            break;
        }
    }
    if declared.as_deref() != Some("number") {
        return None;
    }
    Some(format!("returns the count of `String(Math.abs({owner}))`."))
}

fn ts_signature(request: &str) -> Option<String> {
    let lower = request.to_lowercase();
    let at = lower.find("named ")? + "named ".len();
    let rest = &request[at..];
    // The signature is in the name's head, before ` that `. A `(` inside the
    // mechanism clause belongs to a call (`filter((x) => …)`), not to the
    // declaration.
    let head = &rest[..rest.find(" that ")?];
    let open = head.find('(')?;
    let close = paren_close_ts(head, open)?;
    let params = &head[open..=close];
    let after = head[close + 1..].trim_start();
    // A declared parameter list is the source's whether or not it states the
    // return type: `f(...xs: number[])` keeps its rest marker, and the body's
    // inferred return does not replace the request's own parameters.
    let Some(after) = after.strip_prefix(':').or_else(|| after.strip_prefix("=>")) else {
        return (!params.trim().is_empty() && params.trim() != "()").then(|| params.to_string());
    };
    let ret = after.trim();
    let ret = ret.split(" that ").next()?.trim();
    (!ret.is_empty()).then(|| format!("{params}: {ret}"))
}

fn paren_close_ts(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (at, ch) in text.char_indices().skip_while(|(at, _)| *at < open) {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => {}
        }
    }
    None
}

/// The header from the shared signature row, when the request declares none.
/// A collection whose element is read through fields: `pair.key` and
/// `pair.value` in a filter/render body name an element type with those
/// fields. The field type is the join/filter's text default; the compiler
/// checks the body against it.
fn structural_header(name: &str, body: &rheo_reason::adapter::Body) -> Option<String> {
    let rheo_reason::adapter::Body::FilterJoin {
        collection,
        param,
        condition,
        map,
        ..
    } = body
    else {
        return None;
    };
    let mut fields: Vec<String> = Vec::new();
    let mut texts = vec![condition.as_str()];
    if let Some((binder, value)) = map {
        texts.push(binder.as_str());
        texts.push(value.as_str());
    }
    for text in texts {
        for part in text.split(|ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '.')) {
            if let Some(field) = part.strip_prefix(&format!("{param}."))
                && let Some(field) = field.split('.').next()
                && !field.is_empty()
                && !fields.iter().any(|seen| seen == field)
            {
                fields.push(field.to_string());
            }
        }
    }
    if fields.is_empty() {
        return None;
    }
    let fields = fields
        .iter()
        .map(|field| format!("{field}: string"))
        .collect::<Vec<_>>()
        .join("; ");
    Some(format!(
        "export function {name}({collection}: {{ {fields} }}[]): string"
    ))
}

fn inferred_header(name: &str, spec: &rheo_reason::adapter::Spec) -> Result<String, String> {
    let body = rheo_reason::adapter::from_spec(spec)?;
    if let Some(header) = structural_header(name, &body) {
        return Ok(header);
    }
    if let rheo_reason::adapter::Body::Leaf(leaf) = &body
        && leaf.op == rheo_reason::adapter::LeafOp::Scan
    {
        let source = leaf.value(0)?;
        return Ok(format!(
            "export function {name}({source}: string): number | null"
        ));
    }
    let signature = rheo_reason::adapter::signature(name, &body);
    let params = signature
        .params
        .iter()
        .map(|(param, ty)| format!("{param}: {}", ts_type(*ty)))
        .collect::<Vec<_>>()
        .join(", ");
    let ret = ts_type(signature.ret);
    if matches!(body, rheo_reason::adapter::Body::Restate { .. }) && signature.params.is_empty() {
        return Err("a binding body needs the declared signature of the function".to_string());
    }
    Ok(format!("export function {name}({params}): {ret}"))
}

/// The two statement laws: a guard chain returns per arm; a state body mutates
/// its collection. `None` means the body is an expression.
/// A dispatch, spelled as a statement switch. The row carries the scrutinee,
/// the arms and the default; the adapter owns the label check, because a case
/// label is a JavaScript value and a Rust pattern is not.
fn ts_switch(body: &rheo_reason::adapter::Body) -> Result<String, String> {
    let rheo_reason::adapter::Body::ValueDispatch {
        scrutinee,
        arms,
        default,
    } = body
    else {
        return Err("a switch spelling needs a value dispatch".to_string());
    };
    for (key, _) in arms {
        if !ts_case(key.trim()) {
            return Err(format!("TypeScript has no pattern `{key}`"));
        }
    }
    let mut out = format!("  switch ({scrutinee}) {{\n");
    for (key, value) in arms {
        out.push_str(&format!("    case {key}:\n      return {value};\n"));
    }
    if let Some(default) = default {
        out.push_str(&format!("    default:\n      return {default};\n"));
    }
    out.push_str("  }\n");
    Ok(out)
}

fn ts_statements(body: &rheo_reason::adapter::Body) -> Result<Option<String>, String> {
    use rheo_reason::adapter::Body;
    match body {
        Body::Guards { arms, otherwise } => {
            let mut out = String::new();
            for (condition, outcome) in arms {
                out.push_str(&format!(
                    "  if ({condition}) {{\n    return {outcome};\n  }}\n"
                ));
            }
            out.push_str(&format!("  return {otherwise};\n"));
            Ok(Some(out))
        }
        // A transform with a statement prefix: the clauses before the
        // mechanism are the body, then the mechanism is its value.
        Body::Transform(transform) if !transform.prefix.is_empty() => {
            let mut out = ts_sequence_with_tail(&transform.prefix, 1, None)?;
            out.push_str(&format!("  return {};\n", ts_chain(transform)?));
            Ok(Some(out))
        }
        Body::Leaf(leaf) => ts_leaf_statements(leaf),
        Body::GroupBy { .. } => Err("a group-by is an expression, not a statement".to_string()),
        Body::Sequence {
            stmts,
            tail,
            tail_terminator,
        } => {
            let end = if tail_terminator.is_open() { "" } else { ";" };
            // One early return and a tail is a conditional expression:
            // if (c) return a; return b;  ==  return c ? a : b;
            if let ([rheo_reason::adapter::Stmt::ReturnIf { cond, value, .. }], Some(tail)) =
                (stmts.as_slice(), tail)
            {
                return Ok(Some(format!(
                    "  return {cond} ? {value} : {tail}{end}
"
                )));
            }
            // The function body sits one level in, as the block variants
            // already assume (their lines start at two spaces).
            // A quoted tail can mutate a captured binding: scan it before the
            // statements are spelled, or `pool` becomes `const pool`.
            let mut out = ts_sequence_with_tail(stmts, 1, tail.as_deref())?;
            if let Some(tail) = tail {
                out.push_str(&format!("  return {tail}{end}\n"));
            }
            Ok(Some(out))
        }
        Body::SequenceBody { stmts, tail } => {
            let mut out = ts_sequence_with_tail(stmts, 1, None)?;
            match tail.as_ref() {
                // A statement tail (a scan binds its own locals) already ends
                // in its return; a value tail is spelled by the expression
                // emitter.
                Body::Leaf(leaf) if leaf.op == rheo_reason::adapter::LeafOp::Scan => {
                    if let Some(tail) = ts_statements(tail)? {
                        out.push_str(&tail);
                    }
                }
                _ => out.push_str(&format!("  return {};\n", ts_expression(tail)?)),
            }
            Ok(Some(out))
        }
        Body::LoopThen {
            seed,
            init,
            pattern,
            iter,
            sum,
            value,
            steps,
            tail,
        } => {
            let op = if *sum { "+=" } else { "*=" };
            let mut out = String::new();
            out.push_str(&format!("  let {seed} = {init};\n"));
            out.push_str(&format!(
                "  {} {{\n    {seed} {op} {value};\n  }}\n",
                count_header(pattern, iter)
                    .unwrap_or_else(|| format!("for (const {pattern} of {iter})"))
            ));
            for (decl, value) in steps {
                let (word, name) = declaration_word(decl, false);
                out.push_str(&format!("  {word} {name} = {value};\n"));
            }
            out.push_str(&format!("  return {tail};\n"));
            Ok(Some(out))
        }
        Body::Restate { steps, tail } => {
            let mut out = String::new();
            for (name, value) in steps {
                let (word, name) = declaration_word(name, false);
                // A bare comma list is Python's pattern; TypeScript spells a
                // destructuring declaration `[a, b]` or `{ a, b }`.
                // TypeScript destructures names and nested patterns
                // (`const [a, { b }] = v`). A bare comma list has no declaration
                // spelling here, and a place (`self.a`) is Python's.
                let bare = rheo_reason::adapter::is_binder_pattern(name) && name.contains(',');
                if bare || rheo_reason::adapter::has_place_element(name) {
                    return Err(
                        "a destructuring binding is not declared for TypeScript".to_string()
                    );
                }
                out.push_str(&format!("  {word} {name} = {value};\n"));
            }
            out.push_str(&format!("  return {tail};\n"));
            Ok(Some(out))
        }
        Body::State(steps) => {
            let mut out = String::new();
            for step in steps {
                let call = format!(
                    "{};",
                    state_call(&step.relation, &step.collection, &step.value)
                );
                match &step.guard {
                    Some(guard) => {
                        let condition = if guard.negated {
                            format!("!{}", guard.subject)
                        } else {
                            guard.subject.clone()
                        };
                        if guard.braced {
                            out.push_str(&format!("  if ({condition}) {{\n    {call}\n  }}\n"));
                        } else {
                            out.push_str(&format!("  if ({condition}) {call}\n"));
                        }
                    }
                    None => out.push_str(&format!("  {call}\n")),
                }
            }
            Ok(Some(out))
        }
        // A reduction whose collection is established by statements: the
        // clauses are the block before the value, and the value is the
        // reduction spelled by `ts_expression`. Without a prefix the body is
        // one expression and stays on the expression path.
        Body::Reduce { transform, .. } if !transform.prefix.is_empty() => {
            let mut out = ts_sequence(&transform.prefix, 1)?;
            let expression = ts_expression(body)?;
            out.push_str(&format!("  return {expression};\n"));
            Ok(Some(out))
        }
        _ => Ok(None),
    }
}

/// A leaf operation as a statement body. The expression leaves return `None`
/// so the expression path states them; the statement leaves are spelled here,
/// and the three that TypeScript cannot state refuse by name.
fn ts_leaf_statements(leaf: &rheo_reason::adapter::Leaf) -> Result<Option<String>, String> {
    use rheo_reason::adapter::LeafOp;
    match leaf.op {
        LeafOp::JsonPairs => {
            let source = leaf.value(0)?;
            Ok(Some(format!(
                "  try {{\n    const parsed = JSON.parse({source});\n    if (typeof parsed !== \"object\" || parsed === null || Array.isArray(parsed)) {{\n      return [];\n    }}\n    return Object.entries(parsed).map(([key, value]) => ({{ key, value: String(value) }}));\n  }} catch {{\n    return [];\n  }}\n"
            )))
        }
        LeafOp::EmptyDefault => Err("an empty value is not declared for TypeScript".to_string()),
        LeafOp::Utf8Slice => Err("a UTF-8 slice is not declared for TypeScript".to_string()),
        LeafOp::WriteBackwards => {
            Err("a backwards decimal write is not declared for TypeScript".to_string())
        }
        LeafOp::PathTail => {
            let source = leaf.value(0)?;
            Ok(Some(format!(
                "  const trimmed = {source}.trim();\n  if (!trimmed) {{\n    return \"\";\n  }}\n  const segments = trimmed.split(/[\\\\/]/);\n  if (segments.length === 2 && segments[0] && segments[1]) {{\n    return `${{segments[0]}}/${{segments[1]}}`;\n  }}\n  const last = segments[segments.length - 1];\n  return last || trimmed;\n"
            )))
        }
        LeafOp::Scan => {
            let source = leaf.value(0)?;
            let delimiter = leaf.value(1)?.replace('\\', "\\\\").replace('/', "\\/");
            let default = leaf.value(2)?;
            Ok(Some(format!(
                "  const fences = [...{source}.matchAll(/{delimiter}/g)].map((match) => match.index);\n  return fences.length % 2 === 1 ? fences[fences.length - 1] : {default};\n"
            )))
        }
        LeafOp::QuotientRemainder
        | LeafOp::DigitCount
        | LeafOp::GuardedJoin
        | LeafOp::LastSegment => Ok(None),
    }
}

/// A leaf operation as one expression. The statement leaves keep the statement
/// emitter's refusal; Scan and the request rows are neither, and refuse by
/// their own name.
fn ts_leaf_expression(leaf: &rheo_reason::adapter::Leaf) -> Result<String, String> {
    use rheo_reason::adapter::LeafOp;
    match leaf.op {
        LeafOp::QuotientRemainder | LeafOp::DigitCount => {
            Err("this row is emitted by its request writer, not the body emitter".to_string())
        }
        LeafOp::Scan => Err("a scan is a statement body".to_string()),
        LeafOp::GuardedJoin => {
            let terms = leaf.terms(0)?;
            let separator = leaf.value(1)?;
            let items = terms
                .iter()
                .map(|(value, excluded)| format!("{value} !== {excluded} && {value}"))
                .collect::<Vec<_>>()
                .join(", ");
            Ok(format!("[{items}].filter(Boolean).join({separator})"))
        }
        LeafOp::LastSegment => {
            let source = leaf.value(0)?;
            Ok(format!("{source}.split(/[\\\\/]/).slice(-1)[0]"))
        }
        LeafOp::PathTail
        | LeafOp::JsonPairs
        | LeafOp::EmptyDefault
        | LeafOp::Utf8Slice
        | LeafOp::WriteBackwards => Err(
            "a statement body (state or guard chain) needs a statement emitter; \
             the TypeScript adapter emits expressions only"
                .to_string(),
        ),
    }
}

/// One state relation as its TypeScript call. The sentence carries one form;
/// the writer spells it the way a person does (`x += v`, not `x = x + v`).
fn state_call(
    relation: &rheo_reason::adapter::StateRelation,
    collection: &str,
    value: &str,
) -> String {
    use rheo_reason::adapter::StateRelation;
    match relation {
        StateRelation::InsertFront => format!("{collection}.unshift({value})"),
        StateRelation::Append => format!("{collection}.push({value})"),
        StateRelation::DropLast => format!("{collection}.pop()"),
        StateRelation::DropFirst => format!("{collection}.shift()"),
        StateRelation::Set => format!("{collection} = {value}"),
        StateRelation::Add => format!("{collection} += {value}"),
        StateRelation::Subtract => format!("{collection} -= {value}"),
        StateRelation::Multiply => format!("{collection} *= {value}"),
        StateRelation::Divide => format!("{collection} /= {value}"),
        StateRelation::AppendText => format!("{collection} += {value}"),
    }
}

/// The closing text of a function body: an arrow binding ends with `};`.
fn close_for(header: &str) -> &'static str {
    let header = header.trim_end();
    // A function that is a value closes with `};`: an arrow body, or a binding
    // whose value is a function expression (`const f = function (…) {`). The
    // `=` that matters is the binding's, before the parameter list; a default
    // parameter's is inside the parens. A declaration closes with `}`.
    let head = header
        .split_once('(')
        .map(|(head, _)| head)
        .unwrap_or(header);
    let bound = header.ends_with("=>") || head.contains('=');
    if bound { "};" } else { "}" }
}

/// Whether the function in `slice` is an arrow whose body is an expression
/// (`(x) => expr`) rather than a block (`(x) => { … }`). The header alone
/// cannot say: both end at the arrow.
pub fn arrow_expression(slice: &str) -> bool {
    slice.contains("=>") && body_open(slice).is_none()
}

/// Emit a TypeScript function from a spec and its declared header. The header
/// is reused verbatim, so a refactor keeps the signature it found.
pub fn synthesize_spec(
    spec: &rheo_reason::adapter::Spec,
    header: &str,
) -> Result<GeneratedTs, String> {
    synthesize_spec_in(spec, header, arrow_expression(header))
}

/// The emitter with the source's arrow form stated by the caller, which is the
/// only place that can see it.
pub fn synthesize_spec_in(
    spec: &rheo_reason::adapter::Spec,
    header: &str,
    expression_arrow: bool,
) -> Result<GeneratedTs, String> {
    let made = synthesize_braced(spec, header)?;
    if !expression_arrow || !header.trim_end().ends_with("=>") {
        return Ok(made);
    }
    let body = made.body.trim();
    // It may be one return of X, or the bare expression X: both are the
    // arrow's expression form.
    let expression = body
        .strip_prefix("return ")
        .map(|rest| rest.strip_suffix(';').unwrap_or(rest))
        .unwrap_or(body);
    // A multiline expression is an arrow expression when it is parenthesized:
    // `=> (a, b)` is not a block, and the parentheses are the signal.
    let parenthesized = expression.starts_with('(') && expression.ends_with(')');
    if !expression.is_empty()
        && !expression.ends_with('}')
        && (!expression.contains('\n') || parenthesized)
    {
        return Ok(GeneratedTs {
            source: format!("{header} {expression};\n"),
            name: made.name,
            body: expression.to_string(),
        });
    }
    // An expression arrow whose body is multi-line and not parenthesized has
    // no stated spelling; emitting a braced body would silently re-spell it.
    Err("an expression-bodied arrow's multi-line body is not declared".to_string())
}

/// PascalCase the subject for its class spelling: `compiler` -> `Compiler`.
fn composed_struct_name(subject: &str) -> String {
    subject
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

fn composed_guard_operator(
    guard: &rheo_reason::adapter::Effect,
) -> Option<&'static str> {
    if ["<=", ">=", "==", "!=", "<", ">"].contains(&guard.form.as_str()) {
        return Some(match guard.form.as_str() {
            "<=" => "<=",
            ">=" => ">=",
            "==" => "==",
            "!=" => "!=",
            "<" => "<",
            _ => ">",
        });
    }
    match guard.relation.as_str() {
        "lt" => Some("<"),
        "gt" => Some(">"),
        "eq" => Some("=="),
        "ne" => Some("!="),
        "le" => Some("<="),
        "ge" => Some(">="),
        _ => None,
    }
}

/// Compose clause specs about one subject into one TypeScript program
/// (P6.2): the same `ComposedSpec` the Rust and Python adapters seat,
/// here as static methods of one exported class, with one carried
/// node-test driver per clause. Clause shapes are the device shapes the
/// composition gate admits; naming mirrors the shared law.
pub fn synth_composed(
    composed: &rheo_reason::adapter::ComposedSpec,
) -> Result<GeneratedTs, String> {
    use rheo_reason::adapter::{bridge_relation, ident, state_name};
    let subject = ident(&composed.subject);
    let ty = composed_struct_name(&subject);
    let mut methods: Vec<String> = Vec::new();
    let mut bodies: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (index, spec) in composed.clauses.iter().enumerate() {
        let clause = index + 1;
        let action = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "action");
        let guard = spec.effects.iter().find(|effect| effect.kind == "guard");
        let mut params: Vec<String> = Vec::new();
        let mut ret = "boolean";
        let body_lines: Vec<String>;
        let mut name: String;
        if let Some(action) = action {
            let target = ident(&action.subject);
            let positive = action.object == "true";
            name = format!("{target}_{}", state_name(&action.relation, positive));
        if let Some(guard) = guard
            && matches!(guard.relation.as_str(), "absent" | "present")
        {
            let thing = ident(&guard.subject);
            let present = guard.relation == "present";
            params.push(format!("{thing}: boolean"));
            if let Some(error) = action.relation.strip_prefix("report ") {
                let error = error.replace('"', "").trim().to_string();
                name = format!("{target}__{}", ident(&action.relation));
                ret = "string";
                let cond = if present { thing.clone() } else { format!("!{thing}") };
                body_lines = vec![
                    format!("if ({cond}) return \"{error}\";"),
                    "return \"\";".to_string(),
                ];
            } else {
                name = format!("{target}_{}", ident(&action.relation));
                body_lines = vec![format!(
                    "return {};",
                    if present { thing.clone() } else { format!("!{thing}") }
                )];
                if present {
                } else {
                }
            }
        } else if let Some(guard) = guard {
            let operator = composed_guard_operator(guard).ok_or_else(|| {
                format!("clause {clause}: unsupported guard relation `{}`", guard.relation)
            })?;
            let gsubject = ident(&guard.subject);
            if bridge_relation(&action.relation) {
                name = format!("{target}__{}", ident(&action.relation));
            }
            if let Ok(threshold) = guard.object.parse::<i64>() {
                params.push(format!("{gsubject}: number"));
                body_lines = vec![format!("return {gsubject} {operator} {threshold};")];
            } else {
                let object = ident(&guard.object);
                params.push(format!("{gsubject}: number"));
                params.push(format!("{object}: number"));
                body_lines = vec![format!("return {gsubject} {operator} {object};")];
            }
        } else {
            match action.relation.as_str() {
                "on" | "open" | "run" => {
                    body_lines = vec!["return true;".to_string()];
                }
                relation => {
                    let text = relation.replace('"', "");
                    ret = "string";
                    body_lines = vec![format!("return \"{text}\";")];
                }
            }
        }
        } else {
            // Boolean-state naming (shared law): a guard-only clause states
            // a predicate; name it from subject + guard, spell it here.
            let guard = guard.ok_or_else(|| {
                format!("clause {clause}: no action to synthesize")
            })?;
            if spec.effects.iter().filter(|effect| effect.kind == "guard").count() > 1 {
                return Err(format!(
                    "clause {clause}: multiple guards carry no single predicate"
                ));
            }
            name = rheo_reason::adapter::guard_clause_name(&subject, guard);
            if matches!(guard.relation.as_str(), "absent" | "present") {
                let thing = ident(&guard.subject);
                let present = guard.relation == "present";
                params.push(format!("{thing}: boolean"));
                body_lines = vec![format!(
                    "return {};",
                    if present { thing.clone() } else { format!("!{thing}") }
                )];
            } else {
                let operator = composed_guard_operator(guard).ok_or_else(|| {
                    format!("clause {clause}: unsupported guard relation `{}`", guard.relation)
                })?;
                let gsubject = ident(&guard.subject);
                if let Ok(threshold) = guard.object.parse::<i64>() {
                    params.push(format!("{gsubject}: number"));
                    body_lines = vec![format!("return {gsubject} {operator} {threshold};")];
                } else {
                    let object = ident(&guard.object);
                    params.push(format!("{gsubject}: number"));
                    params.push(format!("{object}: number"));
                    body_lines = vec![format!("return {gsubject} {operator} {object};")];
                }
            }
        }
        if seen.contains(&name) {
            return Err(format!("clause {clause} repeats method `{name}`"));
        }
        seen.push(name.clone());
        methods.push(format!(
            "  static {name}({}): {ret} {{\n{}\n  }}",
            params.join(", "),
            body_lines
                .iter()
                .map(|line| format!("    {line}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
        bodies.push(body_lines.join("\n"));
        if let Some(period) = spec.effects.iter().find(|effect| effect.kind == "period") {
            let seconds: u32 = period
                .object
                .trim_end_matches('s')
                .parse()
                .map_err(|_| format!("clause {clause}: bad period"))?;
            let period_name = format!("{name}_period");
            if seen.contains(&period_name) {
                return Err(format!("clause {clause} repeats method `{period_name}`"));
            }
            seen.push(period_name.clone());
            methods.push(format!(
                "  static {period_name}(): number {{\n    return {seconds};\n  }}"
            ));
        }
    }
    let source = format!(
        "export class {ty} {{\n{}\n}}\n",
        methods.join("\n")
    );
    Ok(GeneratedTs {
        source,
        name: subject,
        body: bodies.join("\n"),
    })
}

fn synthesize_braced(
    spec: &rheo_reason::adapter::Spec,
    header: &str,
) -> Result<GeneratedTs, String> {
    let name = header
        .split("function ")
        .nth(1)
        .and_then(|rest| rest.split('(').next())
        .map(str::trim)
        .unwrap_or("computed")
        .to_string();
    // An arm block runs statements before its value: the Rust emitter has
    // it, the TypeScript adapter does not.
    if spec
        .effects
        .iter()
        .any(|effect| matches!(effect.kind, "if_value_block" | "if_default_block"))
    {
        return Err("an arm block is not declared for TypeScript".to_string());
    }
    // A rendered collection: `iter.map((vars) => expr).join(separator)`.
    // The shape is the shared IR's; this adapter only spells the separator.
    if spec.effects.iter().any(|effect| effect.kind == "join") {
        let body = rheo_reason::adapter::from_spec(spec)?;
        let expression = ts_expression(&body)?;
        return Ok(GeneratedTs {
            source: format!(
                "{header} {{\n  return {expression};\n{}\n",
                close_for(header)
            ),
            name,
            body: expression,
        });
    }
    // The accumulation law emits TypeScript's own reduction spelling.
    if spec.effects.iter().any(|effect| effect.kind == "fold") {
        // The row, not a second law: the shared IR builds the fold and this
        // adapter spells it, so the TypeScript arm is the one under test.
        let body = rheo_reason::adapter::from_spec(spec)?;
        // A fold with a tail is two statements: the reduction binds the
        // accumulator, the tail is the value.
        if let Some(statements) = ts_fold_statements(&body)? {
            return Ok(GeneratedTs {
                source: format!("{header} {{\n{statements}{}\n", close_for(header)),
                name,
                body: statements.trim_end().to_string(),
            });
        }
        let expression = ts_expression(&body)?;
        return Ok(GeneratedTs {
            source: format!(
                "{header} {{\n  return {expression};\n{}\n",
                close_for(header)
            ),
            name,
            body: expression,
        });
    }
    // A literal dispatch is a `switch` in TypeScript, an early-return chain in
    // Rust: one spec, two renderings. The shape is the shared row.
    if spec.effects.iter().any(|effect| effect.kind == "case") {
        let body = ts_switch(&rheo_reason::adapter::from_spec(spec)?)?;
        return Ok(GeneratedTs {
            source: format!(
                "{header} {{
{body}}}
"
            ),
            name,
            body: body.trim_end().to_string(),
        });
    }
    // A predicate chain is TypeScript's early-return chain, not a value
    // expression: the same effects, the language's own shape.
    if let Some(default) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "if_default")
    {
        let flat_chain = default.form == "flat";
        let mut body = String::new();
        // A chained arm names its connective (`else if`), so the brace it
        // closes is the source's own. A flat arm stays a separate `if`.
        let mut open = false;
        for effect in spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "if_value")
        {
            if flat_chain {
                body.push_str(&format!(
                    "  if ({}) return {};
",
                    effect.subject, effect.object
                ));
                continue;
            }
            if effect.form == "else_if" && open {
                body.push_str(&format!(
                    " else if ({}) {{
    return {};
  }}",
                    effect.subject, effect.object
                ));
                continue;
            }
            if open {
                body.push('\n');
            }
            body.push_str(&format!(
                "  if ({}) {{
    return {};
  }}",
                effect.subject, effect.object
            ));
            open = true;
        }
        if open {
            body.push('\n');
        }
        body.push_str(&format!(
            "  return {};
",
            default.object
        ));
        return Ok(GeneratedTs {
            source: format!(
                "{header} {{
{body}}}
"
            ),
            name,
            body: body.trim_end().to_string(),
        });
    }
    // A pattern chain is a `switch` too: a case label must be a JavaScript
    // value, and a Rust pattern refuses by name. The same row, the same
    // spelling; only the vocabulary differs.
    if spec
        .effects
        .iter()
        .any(|effect| effect.kind == "match_value")
    {
        let body = ts_switch(&rheo_reason::adapter::from_spec(spec)?)?;
        return Ok(GeneratedTs {
            source: format!(
                "{header} {{
{body}}}
"
            ),
            name,
            body: body.trim_end().to_string(),
        });
    }
    // A guarded value the projector states as one guard and two returns
    // (`returns -1 when x < 0; otherwise 1`) is an early-return chain in
    // TypeScript. The guard is a comparison; the two returns are the then and
    // otherwise values.
    if let Some(guard) = spec.effects.iter().find(|effect| effect.kind == "guard")
        && let Some(operator) = guard_operator(guard)
    {
        let returns: Vec<&rheo_reason::adapter::Effect> = spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "return")
            .collect();
        if let [then, otherwise] = returns.as_slice() {
            let condition = format!("{} {operator} {}", guard.subject, guard.object);
            let body = format!(
                "  if ({condition}) {{\n    return {};\n  }}\n  return {};\n",
                then.relation, otherwise.relation
            );
            return Ok(GeneratedTs {
                source: format!("{header} {{\n{body}{}\n", close_for(header)),
                name,
                body: body.trim_end().to_string(),
            });
        }
    }
    let body = rheo_reason::adapter::from_spec(spec)?;
    if let rheo_reason::adapter::Body::Quote { value } = &body {
        return Ok(GeneratedTs {
            source: format!("{header} {{\n  return {value};\n{}\n", close_for(header)),
            name,
            body: value.clone(),
        });
    }
    // The same two projections as a request: a statement body or an
    // expression body. The header is the file's own, so a refactor keeps its
    // signature, annotations, and name.
    if let Some(statements) = ts_statements(&body)? {
        let source = format!("{header} {{\n{statements}{}\n", close_for(header));
        return Ok(GeneratedTs {
            source: source.clone(),
            name,
            body: statements.trim_end().to_string(),
        });
    }
    let expression = ts_expression(&body)?;
    Ok(GeneratedTs {
        source: format!(
            "{header} {{\n  return {expression};\n{}\n",
            close_for(header)
        ),
        name,
        body: expression,
    })
}

/// A quoted statement at `pad`. Continuation lines are shifted by the
/// difference between their own base indent and `pad`, so a span read at one
/// depth lands at another without carrying the source indentation with it.
fn reindent(value: &str, pad: &str) -> String {
    let mut lines = value.lines();
    let Some(first) = lines.next() else {
        return String::new();
    };
    let rest: Vec<&str> = lines.collect();
    let base = rest
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut out = String::from(first.trim_end());
    for line in rest {
        out.push('\n');
        if line.trim().is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let keep = indent.saturating_sub(base);
        out.push_str(pad);
        out.push_str(&" ".repeat(keep));
        out.push_str(line.trim_start());
    }
    out
}

/// Names a quoted span assigns. The statement scan cannot see inside a quoted
/// closure, so a captured binding it mutates would be declared `const` and the
/// body would throw at runtime. Over-marking yields `let` where `const` would
/// do; under-marking is a bug.
fn assigned_here(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut at = 0usize;
    let mut quote: Option<char> = None;
    while at < chars.len() {
        let ch = chars[at];
        if let Some(open) = quote {
            // A quoted span is data: `'a = b'` assigns nothing.
            if ch == '\\' {
                at += 2;
                continue;
            }
            if ch == open {
                quote = None;
            }
            at += 1;
            continue;
        }
        if matches!(ch, '"' | '\'' | '`') {
            quote = Some(ch);
            at += 1;
            continue;
        }
        if ch.is_alphabetic() || ch == '_' {
            let start = at;
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            let name: String = chars[start..at].iter().collect();
            // `state.globstar = true` writes the object's field; it does not
            // rebind a local named `globstar`.
            let property = chars[..start].iter().rev().find(|ch| !ch.is_whitespace()) == Some(&'.');
            let mut next = at;
            while next < chars.len() && chars[next].is_whitespace() {
                next += 1;
            }
            let rest: String = chars[next..].iter().take(3).collect();
            let assigns = ["++", "--"]
                .iter()
                .chain(ASSIGNMENT_OPERATORS)
                .chain(SHORT_CIRCUIT_ASSIGNMENTS)
                .any(|op| rest.starts_with(*op))
                || (rest.starts_with('=') && !rest.starts_with("==") && !rest.starts_with("=>"));
            if assigns && !property {
                out.push(name);
            }
            continue;
        }
        at += 1;
    }
    out
}

/// The TypeScript spelling of the shared block statements.
/// A JavaScript `case` label: a number, a quoted string, or a boolean.
fn ts_case(pattern: &str) -> bool {
    let text = pattern.trim();
    if text == "true" || text == "false" {
        return true;
    }
    if text.parse::<f64>().is_ok() {
        return true;
    }
    let quoted = (text.starts_with('"') && text.ends_with('"'))
        || (text.starts_with('\'') && text.ends_with('\''));
    if quoted && !text.contains(['(', '{']) {
        return true;
    }
    // A JavaScript case label is an expression, not a pattern: an enum member
    // (`MCPLogLevel.ERROR`) is admissible exactly as the source spells it.
    // The adapter judges the spelling; whether the name resolves is the
    // compiler's business, and a generated label is covered by the test gate.
    !text.is_empty() && text.split('.').all(js_identifier)
}

/// A JavaScript identifier: a letter, `_` or `$`, then the same or a digit.
fn js_identifier(part: &str) -> bool {
    let mut chars = part.chars();
    matches!(chars.next(), Some(c) if c.is_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// A range as a counted loop: 1..=15 becomes let i = 1; i <= 15; i++. A Rust
/// range is not a JavaScript iterable.
fn count_header(pattern: &str, iter: &str) -> Option<String> {
    // A reversed range counts down from one below its exclusive end.
    if let Some(bounds) = iter
        .trim()
        .strip_suffix(".rev()")
        .and_then(|inner| inner.strip_prefix('('))
        .and_then(|inner| inner.strip_suffix(')'))
        && let Some((from, to)) = bounds.split_once("..")
    {
        let (from, to) = (from.trim(), to.trim());
        if from.is_empty() || to.is_empty() || bounds.contains("..=") {
            return None;
        }
        return Some(format!(
            "for (let {pattern} = {to} - 1; {pattern} >= {from}; {pattern}--)"
        ));
    }
    let (from, to, inclusive) = match iter.split_once("..=") {
        Some((from, to)) => (from, to, true),
        None => {
            let (from, to) = iter.split_once("..")?;
            (from, to, false)
        }
    };
    let from = from.trim();
    let to = to.trim();
    if from.is_empty() || !from.chars().all(|ch| ch.is_ascii_digit()) || to.is_empty() {
        return None;
    }
    let cmp = if inclusive { "<=" } else { "<" };
    Some(format!(
        "for (let {pattern} = {from}; {pattern} {cmp} {to}; {pattern}++)"
    ))
}

/// A binding's keyword and its name. The sentence carries the keyword when it
/// has one; otherwise the mutation scan names it.
fn declaration_word(decl: &str, mutated: bool) -> (&str, &str) {
    for keyword in ["let", "const", "var"] {
        if let Some(rest) = decl.strip_prefix(keyword)
            && let Some(rest) = rest.strip_prefix(' ')
        {
            return (keyword, rest.trim());
        }
    }
    (if mutated { "let" } else { "const" }, decl.trim())
}

fn ts_sequence(stmts: &[rheo_reason::adapter::Stmt], indent: usize) -> Result<String, String> {
    ts_sequence_with_tail(stmts, indent, None)
}

fn ts_sequence_with_tail(
    stmts: &[rheo_reason::adapter::Stmt],
    indent: usize,
    tail: Option<&str>,
) -> Result<String, String> {
    use rheo_reason::adapter::{Expr, Stmt};
    let pad = "  ".repeat(indent);
    let inner = "  ".repeat(indent + 1);
    // A binding no statement mutates is const in TypeScript; the spelling is
    // recovered from the body, not guessed per language.
    let mut mutated: Vec<String> = Vec::new();
    let mut stack: Vec<&rheo_reason::adapter::Stmt> = stmts.iter().collect();
    while let Some(stmt) = stack.pop() {
        match stmt {
            // const forbids rebinding, not a method that grows the collection:
            // only a Set or a compound update is a rebinding.
            rheo_reason::adapter::Stmt::Mutate {
                collection,
                op:
                    rheo_reason::adapter::StateRelation::Set
                    | rheo_reason::adapter::StateRelation::Add
                    | rheo_reason::adapter::StateRelation::Subtract
                    | rheo_reason::adapter::StateRelation::Multiply
                    | rheo_reason::adapter::StateRelation::Divide
                    | rheo_reason::adapter::StateRelation::AppendText,
                ..
            } => mutated.push(collection.clone()),
            rheo_reason::adapter::Stmt::Loop {
                body, completion, ..
            } => {
                stack.extend(body.iter());
                stack.extend(completion.iter().flatten());
            }
            rheo_reason::adapter::Stmt::While {
                cond,
                body,
                completion,
            } => {
                stack.extend(completion.iter().flatten());
                // `while (i--)` mutates `i` in the condition: the binding needs
                // `let`, and the condition is not a statement the scan sees.
                if let Some(name) = stepped_name(cond) {
                    mutated.push(name);
                }
                stack.extend(body.iter());
            }
            // A restated assignment rebinds its place: the binding is `let`,
            // not `const`.
            // A quoted span may assign a captured binding (a closure mutating
            // its outer variable): the binding then needs `let`.
            rheo_reason::adapter::Stmt::Store { value, .. } => {
                for name in assigned_here(value) {
                    if !mutated.contains(&name) {
                        mutated.push(name);
                    }
                }
                if let Some((left, _)) = value.split_once(" = ") {
                    let left = left.trim();
                    if rheo_reason::adapter::place(left) && !mutated.iter().any(|name| name == left)
                    {
                        mutated.push(left.to_string());
                    }
                }
            }
            rheo_reason::adapter::Stmt::Return { value, .. } => {
                for name in assigned_here(value) {
                    if !mutated.contains(&name) {
                        mutated.push(name);
                    }
                }
            }
            rheo_reason::adapter::Stmt::When {
                then, otherwise, ..
            } => {
                stack.extend(then.iter());
                stack.extend(otherwise.iter());
            }
            rheo_reason::adapter::Stmt::Match { arms, .. } => {
                for (_, body, _, _) in arms {
                    stack.extend(body.iter());
                }
            }
            _ => {}
        }
    }
    if let Some(tail) = tail {
        for name in assigned_here(tail) {
            if !mutated.contains(&name) {
                mutated.push(name);
            }
        }
    }
    let mut out = String::new();
    let value = |value: &Option<Expr>| -> Result<String, String> {
        match value {
            Some(Expr::Text(text) | Expr::Code(text)) => Ok(text.clone()),
            _ => Err("a mutation needs one value".to_string()),
        }
    };
    for stmt in stmts {
        match stmt {
            Stmt::Let {
                decl,
                value: Expr::Text(text) | Expr::Code(text),
                terminator,
            } => {
                let decl = decl.trim_start_matches("mut ").trim();
                let binding = decl.split(':').next().unwrap_or(decl).trim();
                let (word, name) = declaration_word(decl, mutated.iter().any(|m| m == binding));
                let end = if terminator.is_open() { "" } else { ";" };
                out.push_str(&format!("{pad}{word} {name} = {text}{end}\n"));
            }
            Stmt::Let { .. } => return Err("a sequence binding is a quoted value".to_string()),
            Stmt::Store { value, terminator } => {
                // The source's own assignment spelling is the statement's
                // form; a compound place update has its own relation.
                let value = reindent(value, &pad);
                let end = if terminator.is_open() { "" } else { ";" };
                if rheo_reason::adapter::block_statement(&value) {
                    out.push_str(&format!("{pad}{value}\n"));
                } else {
                    out.push_str(&format!("{pad}{value}{end}\n"));
                }
            }
            Stmt::Return { value, terminator } => {
                if rheo_reason::adapter::is_value_product(value) {
                    return Err("a tuple return is not declared for TypeScript".to_string());
                }
                let end = if terminator.is_open() { "" } else { ";" };
                if value.trim().is_empty() {
                    out.push_str(&format!("{pad}return{end}\n"));
                } else {
                    out.push_str(&format!("{pad}return {}{end}\n", reindent(value, &pad)));
                }
            }
            Stmt::Match { scrutinee, arms } => {
                out.push_str(&format!("{pad}switch ({scrutinee}) {{\n"));
                for (pattern, body, tail, _) in arms {
                    let pattern = pattern.trim();
                    if pattern == "_" {
                        out.push_str(&format!("{pad}  default:\n"));
                    } else if ts_case(pattern) {
                        out.push_str(&format!("{pad}  case {pattern}:\n"));
                    } else {
                        // A Rust pattern is not a JavaScript value.
                        return Err(format!("TypeScript has no pattern `{pattern}`"));
                    }
                    out.push_str(&ts_sequence(body, indent + 2)?);
                    if let Some(tail) = tail {
                        out.push_str(&format!("{pad}    return {tail};\n"));
                    }
                    out.push_str(&format!("{pad}    break;\n"));
                }
                out.push_str(&format!("{pad}}}\n"));
            }
            Stmt::ReturnIf {
                cond,
                value,
                terminator,
            } => {
                // A single returned arm is the flat clause's form, and the
                // source that states it that way writes it without braces.
                let end = if terminator.is_open() { "" } else { ";" };
                let returned = if value.trim().is_empty() {
                    format!("return{end}")
                } else {
                    format!("return {value}{end}")
                };
                let _ = inner;
                out.push_str(&format!("{pad}if ({cond}) {returned}\n"));
            }
            Stmt::Mutate {
                collection,
                op,
                value: mutated,
                guard,
                terminator,
            } => {
                let end = if terminator.is_open() { "" } else { ";" };
                let call = format!("{}{end}", state_call(op, collection, &value(mutated)?));
                match guard {
                    Some(guard) => {
                        let cond = if guard.negated {
                            format!("!{}", guard.text)
                        } else {
                            guard.text.clone()
                        };
                        if guard.braced {
                            out.push_str(&format!("{pad}if ({cond}) {{\n{inner}{call}\n{pad}}}\n"));
                        } else {
                            out.push_str(&format!("{pad}if ({cond}) {call}\n"));
                        }
                    }
                    None => out.push_str(&format!("{pad}{call}\n")),
                }
            }
            Stmt::When {
                cond,
                then,
                otherwise,
                braced,
                else_braced,
                ..
            } => {
                // An `if let` condition is a Rust pattern, not a value.
                if cond.trim_start().starts_with("let ") {
                    return Err("TypeScript has no `if let`".to_string());
                }
                // Each arm states its own form: a flat arm is one statement
                // without braces, a bracketed arm is a block. The source wrote
                // `if (c) x; else { … }`; braces on the arm that had none were
                // never there.
                let then_flat = !braced && then.len() == 1;
                let else_flat = !else_braced && otherwise.len() == 1;
                if then_flat {
                    let one = ts_sequence(then, indent)?;
                    out.push_str(&format!("{pad}if ({cond}) {}", one.trim_start().trim_end()));
                } else {
                    out.push_str(&format!("{pad}if ({cond}) {{\n"));
                    out.push_str(&ts_sequence(then, indent + 1)?);
                    out.push_str(&format!("{pad}}}"));
                }
                if otherwise.is_empty() {
                    out.push('\n');
                } else {
                    // A braceless then ends its statement, so the `else` is on
                    // a new line; a braced then keeps `} else` on one line.
                    if then_flat {
                        out.push('\n');
                        out.push_str(&pad);
                    } else {
                        out.push(' ');
                    }
                    if else_flat {
                        let two = ts_sequence(otherwise, indent)?;
                        out.push_str(&format!("else {}\n", two.trim_start().trim_end()));
                    } else {
                        out.push_str("else {\n");
                        out.push_str(&ts_sequence(otherwise, indent + 1)?);
                        out.push_str(&format!("{pad}}}\n"));
                    }
                }
            }
            Stmt::While {
                cond,
                body,
                completion,
            } => {
                if completion.is_some() {
                    return Err("a TypeScript while has no completion arm".to_string());
                }
                out.push_str(&format!("{pad}while ({cond}) {{\n"));
                out.push_str(&ts_sequence(body, indent + 1)?);
                out.push_str(&format!("{pad}}}\n"));
            }
            Stmt::With { .. } => {
                return Err("a with scope is not declared for TypeScript".to_string());
            }
            Stmt::Try { .. } => {
                return Err("a try recovery is not declared for TypeScript".to_string());
            }
            Stmt::Loop {
                keyword,
                pattern,
                iter,
                body,
                completion,
            } => {
                let eternal = pattern.trim().is_empty() && iter.trim().is_empty();
                if !(keyword == "for" || keyword == "async for" || (keyword == "loop" && eternal)) {
                    return Err(format!("`{keyword}` is not declared for TypeScript"));
                }
                if completion.is_some() {
                    return Err(
                        "a loop's completion arm is not declared for TypeScript".to_string()
                    );
                }
                if pattern.trim().is_empty() && iter.trim().is_empty() {
                    out.push_str(&format!("{pad}for (;;) {{\n"));
                } else {
                    // A loop whose body rebinds the pattern needs `let`; a
                    // source that only reads it keeps its own declaration,
                    // or `const` when it had none.
                    let (source, name) = declared_pattern(pattern);
                    let declaration = if mutated.iter().any(|bound| bound == name) {
                        "let"
                    } else if source.is_empty() {
                        "const"
                    } else {
                        source
                    };
                    // An asynchronous iteration keeps its own keyword: the
                    // prose's `async for each` is the source's `for await`.
                    let header = if keyword == "async for" {
                        format!("for await ({declaration} {name} of {iter})")
                    } else {
                        count_header(name, iter)
                            .unwrap_or_else(|| format!("for ({declaration} {name} of {iter})"))
                    };
                    out.push_str(&format!("{pad}{header} {{\n"));
                }
                out.push_str(&ts_sequence(body, indent + 1)?);
                out.push_str(&format!("{pad}}}\n"));
            }
            Stmt::Fold {
                seed,
                init,
                pattern,
                iter,
                sum,
                value: step,
            } => {
                let op = if *sum { "+=" } else { "*=" };
                let (source, name) = declared_pattern(pattern);
                let declaration = if source.is_empty() { "const" } else { source };
                out.push_str(&format!(
                    "{pad}let {seed} = {init};\n{pad}for ({declaration} {name} of {iter}) {{\n{inner}{seed} {op} {step};\n{pad}}}\n"
                ));
            }
        }
    }
    Ok(out)
}

/// A key's arithmetic method in the adapter's own spelling. The shared
/// sentence is Rust-shaped (`(x).abs()`); a method outside this closed set
/// refuses rather than emitting one language's syntax into another.
fn unparen(text: &str) -> &str {
    let text = text.trim();
    if let Some(inner) = text
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
    {
        let mut depth = 0i32;
        for (at, ch) in text.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 && at + 1 < text.len() {
                        return text;
                    }
                }
                _ => {}
            }
        }
        return inner.trim();
    }
    text
}

fn spell_argmin_key(expression: &str, language: &str) -> Result<String, String> {
    if let Some(at) = expression.find(".abs()") {
        let rest = &expression[at + ".abs()".len()..];
        let receiver = unparen(expression[..at].trim());
        if !rest.trim().is_empty() || expression[..at].contains(".abs()") || receiver.is_empty() {
            return Err(format!("the key method is not declared for {language}"));
        }
        return Ok(match language {
            "TypeScript" => format!("Math.abs({receiver})"),
            "Python" => format!("abs({receiver})"),
            _ => expression.to_string(),
        });
    }
    if expression.contains(".(") {
        return Err(format!("the key method is not declared for {language}"));
    }
    Ok(expression.to_string())
}

fn ts_type(ty: rheo_reason::adapter::Type) -> &'static str {
    match ty {
        rheo_reason::adapter::Type::Int => "number",
        rheo_reason::adapter::Type::OptionInt => "number | null",
        rheo_reason::adapter::Type::Float => "number",
        rheo_reason::adapter::Type::IntSlice => "number[]",
        rheo_reason::adapter::Type::FloatSlice => "number[]",
        rheo_reason::adapter::Type::Bool => "boolean",
        rheo_reason::adapter::Type::String => "string",
        rheo_reason::adapter::Type::Unit => "void",
    }
}

/// A fold with a tail: `let acc = xs.reduce(…); tail`. `ts_expression` states
/// a value; a tailed fold states two statements, and dropping the tail is a
/// wrong body (`sum * 2` became `sum`).
fn ts_fold_statements(body: &rheo_reason::adapter::Body) -> Result<Option<String>, String> {
    let rheo_reason::adapter::Body::Fold {
        iter,
        method,
        init,
        acc,
        tail,
        prefix,
    } = body
    else {
        return Ok(None);
    };
    // A plain fold is one expression; a prefix or a tail is statements.
    if prefix.is_empty() && tail.is_none() {
        return Ok(None);
    }
    let op = match method.as_str() {
        "sum" => "+",
        "product" => "*",
        other => return Err(format!("no TypeScript fold for `{other}`")),
    };
    let mut out = String::new();
    for (keyword, name, value) in prefix {
        let keyword = if keyword == "const" { "const" } else { "let" };
        out.push_str(&format!("  {keyword} {name} = {value};\n"));
    }
    match (acc, tail) {
        (Some(acc), Some(tail)) => out.push_str(&format!(
            "  const {acc} = {iter}.reduce((a, b) => a {op} b, {init});\n  return {tail};\n"
        )),
        _ => out.push_str(&format!(
            "  return {iter}.reduce((a, b) => a {op} b, {init});\n"
        )),
    }
    Ok(Some(out))
}

fn ts_expression(body: &rheo_reason::adapter::Body) -> Result<String, String> {
    use rheo_reason::adapter::{ArgTarget, Body, KeyDomain, KeyOrder, NoWinner, Reduction, Tie};
    match body {
        Body::FilterMap {
            collection,
            param,
            value,
        } => Ok(format!(
            "{collection}.flatMap(({param}) => {{ const found = {value}; return found === null || found === undefined ? [] : [found]; }})"
        )),
        Body::Leaf(leaf) => ts_leaf_expression(leaf),
        Body::GroupBy { .. } => {
            Err("a group-by is emitted by its request writer, not the body emitter".to_string())
        }
        Body::ArgMin {
            transform,
            key,
            target,
            tie,
            order,
            no_winner,
        } => {
            if transform.filter.is_some() || transform.map.is_some() || !transform.prefix.is_empty()
            {
                return Err(
                    "an argmin with a filter, map, or prefix is not declared for TypeScript"
                        .to_string(),
                );
            }
            let collection = &transform.collection;
            let (param, expression) = key;
            let expression = &spell_argmin_key(expression, "TypeScript")?;
            match (target, tie, order, no_winner) {
                (
                    ArgTarget::Index,
                    Tie::First,
                    KeyOrder::Partial(KeyDomain::BelowPosInf),
                    NoWinner::FirstIndex | NoWinner::Partial,
                ) => {
                    let missing = match no_winner {
                        NoWinner::FirstIndex => "0",
                        NoWinner::Partial => "null",
                    };
                    Ok(format!(
                        "{collection}.reduce<{{ index: number; d: number }} | null>((best, {param}, index) => {{ const d = {expression}; return d < Infinity && (best === null || d < best.d) ? {{ index, d }} : best; }}, null)?.index ?? {missing}"
                    ))
                }
                _ => Err("an argmin policy is not declared for TypeScript".to_string()),
            }
        }
        Body::Fallback { values, default } => Ok(format!("{} ?? {default}", values.join(" ?? "))),
        // A map and a join, from the shared IR: the second emitter path the
        // seam needs, not a branch in the projector.
        Body::Render {
            collection,
            param,
            value,
            separator,
        } => {
            let separator = match separator.as_str() {
                "newline" => "'\\n'",
                "comma" => "','",
                "space" => "' '",
                "empty" => "''",
                other => other,
            };
            Ok(format!(
                "{collection}.map(({param}) => {value}).join({separator})"
            ))
        }
        Body::ListJoin { values, separator } => {
            let separator = match separator.as_str() {
                "newline" => "'\\n'",
                "comma" => "','",
                "colon" => "':'",
                "space" => "' '",
                "empty" => "''",
                other => other,
            };
            Ok(format!("[{}].join({separator})", values.join(", ")))
        }
        Body::Join {
            collection,
            separator,
        } => {
            let separator = match separator.as_str() {
                "newline" => "'\\n'",
                "comma" => "','",
                "space" => "' '",
                "empty" => "''",
                other => other,
            };
            Ok(format!("{collection}.join({separator})"))
        }
        Body::FilterJoin {
            collection,
            param,
            condition,
            map,
            separator,
        } => {
            let separator = match separator.as_str() {
                "newline" => "'\\n'",
                "comma" => "','",
                "space" => "' '",
                "empty" => "''",
                other => other,
            };
            let projected = map
                .as_ref()
                .map(|(binder, value)| format!(".map(({binder}) => {value})"))
                .unwrap_or_default();
            Ok(format!(
                "{collection}.filter(({param}) => {condition}){projected}.join({separator})"
            ))
        }
        Body::FirstIndex {
            item,
            collection,
            condition,
            default,
        } => {
            if default != "-1" {
                return Err(format!(
                    "a TypeScript findIndex empty value is -1, not `{default}`"
                ));
            }
            Ok(format!("{collection}.findIndex(({item}) => {condition})"))
        }
        Body::First {
            item,
            collection,
            condition,
            default,
        } => {
            let found = format!("{collection}.find(({item}) => {condition})");
            if default.eq_ignore_ascii_case("none")
                || default.eq_ignore_ascii_case("undefined")
                || default.is_empty()
            {
                Ok(found)
            } else {
                Ok(format!("{found} ?? {default}"))
            }
        }
        Body::Quantify {
            any,
            pattern,
            iter,
            condition,
        } => {
            // The same node, the other spelling: `.some` is `any`, `.every` all.
            let verb = if *any { "some" } else { "every" };
            Ok(format!("{iter}.{verb}(({pattern}) => {condition})"))
        }
        // A pattern dispatch is not a switch of one-expression cases: the
        // pattern arms belong to Rust's `match`, and TypeScript refuses.
        // A value return is TypeScript's early-return chain: the language
        // spells a conditional value as statements.
        Body::ValueReturn { arms, default } => {
            let mut out = String::new();
            for (condition, value) in arms {
                out.push_str(&format!("  if ({condition}) return {value};\n"));
            }
            out.push_str(&format!("  return {default};\n"));
            Ok(out)
        }
        Body::ValueDispatch { .. } => {
            Err("a value dispatch is not declared for TypeScript".to_string())
        }
        Body::Fold {
            iter, method, init, ..
        } => {
            let op = match method.as_str() {
                "sum" => "+",
                "product" => "*",
                other => return Err(format!("no TypeScript fold for `{other}`")),
            };
            Ok(format!("{iter}.reduce((a, b) => a {op} b, {init})"))
        }
        Body::Compute { left, op, right } => Ok(format!("{left} {op} {right}")),
        Body::FoldBy(fold) => Ok(format!(
            "{}.reduce(({}, {}) => {}, {})",
            fold.collection, fold.binder_a, fold.binder_b, fold.value, fold.identity
        )),
        Body::Quote { value } => Ok(value.clone()),
        Body::Transform(transform) => ts_chain(transform),
        Body::State(_)
        | Body::Guards { .. }
        | Body::Restate { .. }
        | Body::LoopThen { .. }
        | Body::Recover { .. }
        | Body::Sequence { .. }
        | Body::SequenceBody { .. } => Err(
            "a statement body (state or guard chain) needs a statement emitter; \
             the TypeScript adapter emits expressions only"
                .to_string(),
        ),
        Body::Reduce {
            reduction,
            transform,
            identity,
            ..
        } => {
            if transform.fallible {
                return Err("a fallible reduction is not declared for TypeScript".to_string());
            }
            let chain = ts_chain(transform)?;
            // The closure's names are the source's when the sentence states
            // them; `(a, b)` is only the fallback for a body read from a
            // language with no closure (a `sum` builtin).
            let identity_text = identity.as_deref().unwrap_or("0");
            let (a, b) = match &transform.binders {
                Some((accumulator, element)) => (accumulator.as_str(), element.as_str()),
                None => ("a", "b"),
            };
            match reduction {
                Reduction::Sum => Ok(format!(
                    "{chain}.reduce(({a}, {b}) => {a} + {b}, {identity_text})"
                )),
                Reduction::Product => Ok(format!(
                    "{chain}.reduce(({a}, {b}) => {a} * {b}, {identity_text})"
                )),
                Reduction::Count => Ok(format!("{chain}.length")),
                Reduction::Average => Ok(format!(
                    "{chain}.length === 0 ? {identity_text} : {chain}.reduce(({a}, {b}) => {a} + {b}, 0) / {chain}.length"
                )),
                Reduction::Max => Ok(format!(
                    "({chain}.length === 0 ? null : Math.max(...{chain}))"
                )),
                Reduction::Min => Ok(format!(
                    "({chain}.length === 0 ? null : Math.min(...{chain}))"
                )),
            }
        }
    }
}

fn ts_chain(transform: &rheo_reason::adapter::Transform) -> Result<String, String> {
    // A destructuring binder is the source's pattern; this emitter spells a
    // TypeScript pattern, not a bare Python tuple list.
    if let Some((param, _)) = &transform.map {
        let param = param.trim();
        // TypeScript spells a destructured parameter `[a, b]` or `{a, b}`;
        // the emitter's own parentheses wrap it. A bare comma list is
        // Python's spelling and refuses.
        let pattern = (param.starts_with('[') && param.ends_with(']'))
            || (param.starts_with('{') && param.ends_with('}'));
        if !rheo_reason::adapter::plain_ident(param) && !pattern {
            return Err("a destructuring map binder is not declared for TypeScript".to_string());
        }
    }
    let mut out = transform.collection.clone();
    if let Some(filter) = &transform.filter {
        if let Some(predicate) = filter.value_predicate() {
            // A predicate with no element is constant; bind a discarded name
            // rather than dropping the filter.
            let var = filter.variable().unwrap_or("_");
            out.push_str(&format!(".filter(({var}) => {predicate})"));
        } else {
            let binder = filter.binder().unwrap_or("x");
            out.push_str(&format!(
                ".filter(({binder}) => {binder} {} {})",
                filter.operator(),
                filter.threshold()
            ));
        }
    }
    if let Some((param, value)) = &transform.map {
        out.push_str(&format!(".map(({param}) => {value})"));
    }
    Ok(out)
}

pub fn function_range(source: &str, name: &str) -> Option<(usize, usize)> {
    let tree = ts_tree(source)?;
    let binding = binding_for(&tree, source, name).ok()?;
    let node = binding.call.unwrap_or(binding.node);
    // The declaration node starts at `function`; its modifiers are the
    // splice's to replace too (`export async function` re-emits whole, so
    // a range starting at `function` doubles the `export`).
    let mut start = node.start_byte();
    loop {
        let head = source[..start].trim_end();
        let extended = ["export", "default", "async"].iter().find_map(|keyword| {
            let before = head.strip_suffix(keyword)?;
            if before.is_empty()
                || before.ends_with(|ch: char| ch.is_whitespace())
            {
                Some(head.len() - keyword.len())
            } else {
                None
            }
        });
        match extended {
            Some(at) if at < start => start = at,
            _ => break,
        }
    }
    Some((start, node.end_byte()))
}

/// A callable bound at a call argument: `test("label", () => { … })`. Its span
/// is the whole call; the body is the callback's block, or its expression for
/// `(x) => expr`. The writer re-emits the call, so the text on both sides of
/// the callback is carried with the site.
#[derive(Clone, Debug)]
pub struct CallSite {
    pub start: usize,
    pub end: usize,
    pub callback_start: usize,
    pub callback_end: usize,
    pub body_start: usize,
    pub body_end: usize,
    pub expression: bool,
}

impl CallSite {
    /// The callback's own head: the arrow or `function (…)` text before its
    /// body. This is what the emitter writes verbatim.
    pub fn head<'a>(&self, source: &'a str) -> &'a str {
        source[self.callback_start..self.body_start].trim_end()
    }

    /// The call with its callback replaced by `emitted`. The arguments and the
    /// closing text are the source's own, so the call is never rewritten.
    pub fn place(&self, source: &str, emitted: &str) -> String {
        let pad = leading_pad(source, self.start);
        let mut text = emitted.trim_end();
        // The emitter terminates a statement; the call supplies its own.
        if let Some(stripped) = text.strip_suffix(';') {
            text = stripped;
        }
        let mut out = String::new();
        for (index, line) in text.lines().enumerate() {
            if index > 0 {
                out.push('\n');
                if !line.trim().is_empty() {
                    out.push_str(pad);
                }
            }
            out.push_str(line);
        }
        format!(
            "{}{}{}",
            &source[self.start..self.callback_start],
            out,
            &source[self.body_end..self.end]
        )
    }

    /// Emit the callback from `spec` and place it in the call.
    pub fn synthesize(
        &self,
        spec: &rheo_reason::adapter::Spec,
        source: &str,
    ) -> Result<GeneratedTs, String> {
        let made = synthesize_spec_in(spec, self.head(source), self.expression)?
            .in_unit(indent_unit(source));
        let placed = self.place(source, &made.source);
        Ok(GeneratedTs {
            source: placed,
            name: made.name,
            body: made.body,
        })
    }
}

/// The whitespace from the call's line start to the call, when it is only
/// indentation. A call after other code on the line keeps no pad.
fn leading_pad(source: &str, at: usize) -> &str {
    let line_start = source[..at].rfind('\n').map_or(0, |newline| newline + 1);
    let pad = &source[line_start..at];
    if pad.chars().all(|ch| ch == ' ' || ch == '\t') {
        pad
    } else {
        ""
    }
}

/// The call that binds `name`, when `name` is a named callable.
pub fn call_site(source: &str, name: &str) -> Option<CallSite> {
    let tree = ts_tree(source)?;
    let binding = binding_for(&tree, source, name).ok()?;
    let call = binding.call?;
    let body = binding.node.child_by_field_name("body")?;
    Some(CallSite {
        start: call.start_byte(),
        end: call.end_byte(),
        callback_start: binding.node.start_byte(),
        callback_end: binding.node.end_byte(),
        body_start: body.start_byte(),
        body_end: body.end_byte(),
        expression: body.kind() != "statement_block",
    })
}

/// Whether a name names a callable bound at a call rather than a declaration.
pub fn is_callable(source: &str, name: &str) -> bool {
    call_site(source, name).is_some()
}

/// The name a condition steps: `i--`, `--i`, `i++`, `++i`.
fn stepped_name(text: &str) -> Option<String> {
    for (marker, before) in [("--", false), ("++", false), ("--", true), ("++", true)] {
        if let Some(at) = text.find(marker) {
            let name: String = if before {
                text[..at]
                    .chars()
                    .rev()
                    .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect()
            } else {
                text[at + marker.len()..].to_string()
            };
            let name: String = name
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
                .collect();
            if !name.is_empty() {
                return Some(name);
            }
        }
    }
    None
}

/// The declaration exactly as written, before the body brace. A multi-line
/// parameter list stays multi-line; a write must not reflow the signature.
pub fn function_declaration(slice: &str) -> Option<&str> {
    if let Some(open) = body_open(slice) {
        return Some(slice[..open].trim());
    }
    let arrow = slice.rfind("=>")?;
    Some(slice[..arrow + 2].trim())
}

/// The JSDoc block immediately above a declaration, with its ` * ` margins
/// stripped. A block separated from the declaration by code is not its doc; a
/// decorator line between the block and the declaration is allowed.
pub fn documented_contract(source: &str, name: &str) -> Option<String> {
    let (start, _) = function_range(source, name)?;
    let before = &source[..start];
    let end = before.rfind("*/")?;
    let between = before[end + 2..].trim();
    // The block is the declaration's when only declaration modifiers (and
    // decorators) sit between it and the name.
    let modifier = |word: &str| {
        matches!(
            word,
            "export"
                | "default"
                | "async"
                | "abstract"
                | "declare"
                | "public"
                | "private"
                | "protected"
                | "static"
                | "readonly"
                | "override"
        ) || word.starts_with('@')
    };
    if !between.is_empty() && !between.split_whitespace().all(modifier) {
        return None;
    }
    let open = before[..end].rfind("/**")?;
    let doc = &before[open + 3..end];
    let doc = doc
        .lines()
        .map(|line| line.trim_start().trim_start_matches('*').trim())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();
    (!doc.is_empty()).then_some(doc)
}

/// The declaration of a function slice: everything before its body brace.
/// The first `=>` at bracket depth zero: the declaration's arrow, not a
/// callback's.
fn top_level_arrow(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut at = 0usize;
    while at + 1 < bytes.len() {
        match bytes[at] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'=' if depth == 0 && bytes[at + 1] == b'>' => return Some(at),
            _ => {}
        }
        at += 1;
    }
    None
}

pub fn function_header(slice: &str) -> Option<String> {
    // An expression-bodied arrow has no block; its header ends at the
    // declaration's arrow, the first at bracket depth zero. A callback in the
    // body has its own.
    let Some(open) = body_open(slice) else {
        let arrow = top_level_arrow(slice)?;
        return Some(
            slice[..arrow + 2]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" "),
        );
    };
    Some(
        slice[..open]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_nested_throw_belongs_to_the_nested_function() {
        let source = "/** @throws {Error} x */\nexport function outer(): void {\n  if (x) {\n    setTimeout(() => {\n      throw new Error(\"x\");\n    }, 0);\n  }\n}\n";
        assert_eq!(super::body_throws(source, "outer"), Some((0, 1)));
        let direct = "export function inner(): void {\n  throw new Error(\"x\");\n}\n";
        assert_eq!(super::body_throws(direct, "inner"), Some((1, 0)));
    }

    #[test]
    fn a_jsdoc_block_is_the_declarations_contract() {
        let source = "/**\n * Does a thing.\n * @throws {RangeError} when empty\n */\nexport function f(xs: number[]): number {\n  return xs[0];\n}\n";
        let doc = documented_contract(source, "f").expect("doc");
        assert!(doc.contains("@throws {RangeError}"), "{doc}");
        let contract = rheo_reason::contract_ts::contract_from_doc(&doc);
        assert_eq!(contract.throws, vec!["RangeError"]);
    }

    #[test]
    fn an_empty_arm_is_read_as_a_no_op_step() {
        let source = "function f(n: number): number {\n  if (n > 0) {\n    // dead note\n  }\n  return n;\n}\n";
        let (start, end) = function_range(source, "f").expect("range");
        let prose = explain_slice(&source[start..end], "f").expect("explain");
        assert!(prose.contains("when `n > 0` []"), "{prose}");
    }

    #[test]
    fn a_hoisted_declaration_after_a_tail_restates_the_body() {
        let source = "export function f(a: number): number {\n  if (a) return 1;\n  return 2;\n  function g(x: number): number {\n    return x;\n  }\n}\n";
        let (start, end) = function_range(source, "f").expect("range");
        let slice = &source[start..end];
        let prose = explain_slice(slice, "f").expect("explain");
        assert!(prose.starts_with("`f` then "), "{prose}");
        let spec = rheo_reason::spec::project_prose("rebuild", &prose).expect("project");
        let header = function_header(slice).expect("header");
        let made = synthesize_spec_in(&spec, &header, arrow_expression(slice)).expect("synth");
        assert_eq!(normalize_body(slice), normalize_body(&made.source));
    }

    #[test]
    fn a_join_closes_a_clause_run() {
        let source = "function f(from, to) {\n  const a = r(from).split(\"/\");\n  const b = r(to).split(\"/\");\n  if (cond) {\n    return b.join(\"/\");\n  }\n  const copy = [...a];\n  for (const s of copy) {\n    if (q) {\n      break;\n    }\n    a.shift();\n  }\n  return [...a.map(() => \"..\"), ...b].join(\"/\");\n}\n";
        let (start, end) = function_range(source, "f").expect("range");
        let slice = &source[start..end];
        let prose = explain_slice(slice, "f").expect("explain");
        assert!(prose.contains("joined by"), "{prose}");
        let spec = rheo_reason::spec::project_prose("rebuild", &prose).expect("project");
        let body = rheo_reason::adapter::from_spec(&spec).expect("body");
        assert!(
            matches!(body, rheo_reason::adapter::Body::SequenceBody { .. }),
            "{body:?}"
        );
        let header = function_header(slice).expect("header");
        let made = synthesize_spec_in(&spec, &header, arrow_expression(slice)).expect("synth");
        assert_eq!(normalize_body(slice), normalize_body(&made.source));
    }

    #[test]
    fn a_factory_callback_is_named_by_its_binding() {
        let source = "const $$Nav = createComponent(($$result) => {\n  return render();\n}, \"/src/Nav.astro\", void 0);\nconst xs = items.map((x) => x + 1);\n";
        let names = function_names(source);
        assert!(names.iter().any(|name| name == "$$Nav"), "{names:?}");
        // A collection operation has no label: its value is the collection.
        assert!(!names.iter().any(|name| name == "xs"), "{names:?}");
        let prose = explain_function(source, "$$Nav").expect("explain");
        assert!(prose.contains("returns `render()`"), "{prose}");
        let (start, end) = function_range(source, "$$Nav").expect("range");
        let slice = &source[start..end];
        let spec = rheo_reason::spec::project_prose("rebuild", &prose).expect("project");
        let site = call_site(source, "$$Nav").expect("site");
        let made = site.synthesize(&spec, source).expect("synth");
        assert_eq!(normalize_body(slice), normalize_body(&made.source));
    }

    #[test]
    fn a_string_loop_with_a_call_tail_round_trips() {
        let source = "function spread(values: Record<string, string>, escape = true, tagName = \"\"): string {\n  let output = \"\";\n  for (const [key, value] of Object.entries(values)) {\n    output += addAttribute(value, key, escape, tagName);\n  }\n  return markHTMLString(output);\n}\n";
        let (start, end) = function_range(source, "spread").expect("range");
        let slice = &source[start..end];
        let prose = explain_slice(slice, "spread").expect("explain");
        assert!(prose.contains("to `\"\"`"), "{prose}");
        let spec = rheo_reason::spec::project_prose("rebuild", &prose).expect("project");
        let header = function_header(slice).expect("header");
        let made = synthesize_spec_in(&spec, &header, arrow_expression(slice)).expect("synth");
        assert_eq!(normalize_body(slice), normalize_body(&made.source));
    }

    #[test]
    fn a_find_after_bindings_is_the_sequences_value() {
        let source = "const detector = (input) => {\n  const byte = input[0];\n  const type = firstBytes.get(byte);\n  if (type && typeHandlers.get(type).validate(input)) return type;\n  return types.find((imageType) => typeHandlers.get(imageType).validate(input)) ?? null;\n};\n";
        let (start, end) = function_range(source, "detector").expect("range");
        let slice = &source[start..end];
        let prose = explain_slice(slice, "detector").expect("explain");
        let spec = rheo_reason::spec::project_prose("rebuild", &prose).expect("project");
        let body = rheo_reason::adapter::from_spec(&spec).expect("body");
        assert!(
            matches!(body, rheo_reason::adapter::Body::SequenceBody { .. }),
            "{body:?}"
        );
        // A `first` tail after bindings is the same sequence: the mechanism is
        // the value, the bindings are its statements.
        let first = rheo_reason::spec::project_prose(
            "t",
            "`detector` binds `byte` to `input[0]`; binds `type` to `firstBytes.get(byte)`; when `type && typeHandlers.get(type).validate(input)` [returns `type`]; returns the first `imageType` in `types` when `typeHandlers.get(imageType).validate(input)`, or `None` when there is none.",
        )
        .expect("first tail");
        assert_eq!(
            first.effects.last().map(|effect| effect.kind),
            Some("first")
        );
        assert!(matches!(
            rheo_reason::adapter::from_spec(&first).expect("body"),
            rheo_reason::adapter::Body::SequenceBody { .. }
        ));
        let header = function_header(slice).expect("header");
        let made = synthesize_spec_in(&spec, &header, arrow_expression(slice)).expect("synth");
        assert_eq!(normalize_body(slice), normalize_body(&made.source));
    }

    #[test]
    fn a_fold_with_the_sources_step_round_trips() {
        let source = "export const hex = (input: Uint8Array): string => input.reduce((memo, i) => memo + `0${i.toString(16)}`.slice(-2), \"\");\n";
        let (start, end) = function_range(source, "hex").expect("range");
        let slice = &source[start..end];
        let prose = explain_slice(slice, "hex").expect("explain");
        assert!(prose.contains(" folds "), "{prose}");
        let spec = rheo_reason::spec::project_prose("rebuild", &prose).expect("project");
        let header = function_header(slice).expect("header");
        let made = synthesize_spec_in(&spec, &header, arrow_expression(slice)).expect("synth");
        assert_eq!(normalize_body(slice), normalize_body(&made.source));
    }

    #[test]
    fn a_class_member_slice_explains_under_its_qualified_name() {
        // `check` holds the member's range, so the slice carries no class; the
        // qualified name the audit prints must still resolve.
        let source = "export class PriceCache {\n  size(): number {\n    return this.entries.size;\n  }\n}\n";
        let (start, end) = function_range(source, "PriceCache.size").expect("range");
        let slice = &source[start..end];
        assert!(
            function_range(slice, "PriceCache.size").is_none(),
            "a member slice has no class to name"
        );
        assert_eq!(
            explain_slice(slice, "PriceCache.size").expect("slice"),
            "`PriceCache.size` returns `this.entries.size`."
        );
    }

    #[test]
    fn a_loop_tail_keeps_the_accumulator() {
        let source = "export function scaled(values: number[]): number {\n  let sum = 0;\n  for (let i = 0; i < values.length; i++) {\n    sum += values[i];\n  }\n  return sum * 2;\n}\n";
        assert_eq!(
            explain_function(source, "scaled").expect("loop tail"),
            "`scaled` binds `let sum` to `0`; for each `i` in `0..values.length`, adds `values[i]` to `sum`; returns `sum * 2`."
        );
    }

    #[test]
    fn a_block_loop_body_is_delimited() {
        let source = "function rules(): string {\n  const out: string[] = [];\n  for (let i = 1; i <= 3; i++) {\n    if (i & 1) { out.push('odd'); }\n    out.push('row');\n  }\n  return out.join('\\n');\n}\n";
        let text = explain_function(source, "rules").expect("block body");
        assert_eq!(
            text,
            "`rules` binds `out: string[]` to `[]`; for each `i` in `1..=3` [when `i & 1` [appends `'odd'` to `out`]; appends `'row'` to `out`]; returns `out.join('\\n')`."
        );
    }

    #[test]
    fn a_loop_continuation_emits_from_its_spec() {
        let prose = "`makeSnapshot` binds `let total` to `0`; for each `token` in `tokens`, adds `token.length` to `total`; binds `range` to `OffsetRange.ofLength(total)`; returns `{ getTokens: () => ({ range, tokens }) }`.";
        let spec = rheo_reason::adapter::project_prose("t", prose).expect("spec");
        let made = synthesize_spec(
            &spec,
            "export function makeSnapshot(tokens: readonly IRenderToken[]): ISnapshot",
        )
        .expect("emit");
        assert!(made.source.contains("let total = 0;"), "{}", made.source);
        assert!(
            made.source
                .contains("for (const token of tokens) {\n    total += token.length;\n  }"),
            "{}",
            made.source
        );
        assert!(
            made.source
                .contains("const range = OffsetRange.ofLength(total);"),
            "{}",
            made.source
        );
        assert!(
            made.source
                .contains("return { getTokens: () => ({ range, tokens }) };"),
            "{}",
            made.source
        );
    }

    #[test]
    fn an_index_loop_explains_as_its_range() {
        let source = "export function total(values: number[]): number {\n  let sum = 0;\n  for (let i = 0; i < values.length; i++) {\n    sum += values[i];\n  }\n  return sum;\n}\n";
        assert_eq!(
            explain_function(source, "total").expect("index loop"),
            "`total` binds `let sum` to `0`; for each `i` in `0..values.length`, adds `values[i]` to `sum`; returns `sum`."
        );
        let source = "export function product(values: number[]): number {\n  let acc = 1;\n  for (let i = 0; i < values.length; i++) {\n    acc *= values[i];\n  }\n  return acc;\n}\n";
        assert_eq!(
            explain_function(source, "product").expect("product loop"),
            "`product` binds `let acc` to `1`; for each `i` in `0..values.length`, multiplies `acc` by `values[i]`; returns `acc`."
        );
    }

    #[test]
    fn a_call_statement_precedes_the_tail() {
        let source = "export function reset(map: Map<string, number>, key: string): number {\n  map.delete(key);\n  return map.size;\n}\n";
        let sentence = explain_function(source, "reset").expect("call then tail");
        assert_eq!(
            sentence,
            "`reset` then `map.delete(key)`; returns `map.size`."
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made = synthesize_spec(
            &spec,
            "export function reset(map: Map<string, number>, key: string): number",
        )
        .expect("emit");
        assert!(made.body.contains("map.delete(key);"), "{}", made.body);
    }

    #[test]
    fn a_unit_sequence_ends_with_a_statement() {
        let source = "export function logAll(values: number[], sink: (n: number) => void): void {\n  values.forEach((v) => sink(v));\n  sink(values.length);\n}\n";
        let sentence = explain_function(source, "logAll").expect("unit sequence");
        assert_eq!(
            sentence,
            "`logAll` then `values.forEach((v) => sink(v))`; then `sink(values.length)`."
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made = synthesize_spec(
            &spec,
            "export function logAll(values: number[], sink: (n: number) => void): void",
        )
        .expect("emit");
        assert!(!made.body.contains("return"), "{}", made.body);
    }

    #[test]
    fn a_brace_less_branch_is_a_guarded_statement() {
        let source = "export function warn(err: unknown, log: (m: string) => void): void {\n  if (!(err instanceof Error)) log(\"bad\");\n  log(\"done\");\n}\n";
        let sentence = explain_function(source, "warn").expect("brace-less branch");
        assert_eq!(
            sentence,
            "`warn` when `!(err instanceof Error)`, then `log(\"bad\")`; then `log(\"done\")`."
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made = synthesize_spec(
            &spec,
            "export function warn(err: unknown, log: (m: string) => void): void",
        )
        .expect("emit");
        assert!(made.body.contains("log(\"bad\")"), "{}", made.body);
    }

    #[test]
    fn a_destructuring_declaration_is_restated() {
        let source = "export function pick(point: { x: number; y: number }): number {\n  const { x, y } = point;\n  return x + y;\n}\n";
        let sentence = explain_function(source, "pick").expect("destructuring");
        assert_eq!(
            sentence,
            "`pick` then `const { x, y } = point`; returns `x + y`."
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made = synthesize_spec(
            &spec,
            "export function pick(point: { x: number; y: number }): number",
        )
        .expect("emit");
        assert!(
            made.body.contains("const { x, y } = point;"),
            "{}",
            made.body
        );
    }

    #[test]
    fn a_destructuring_binding_refuses_by_name() {
        // A Python-shaped comma pattern has no TypeScript destructuring
        // declaration in this pass: `let items, errors = …` is not a program.
        let spec = rheo_reason::adapter::project_prose(
            "t",
            "`f` binds `items, errors` to `parse_lines(text)`; returns `items`.",
        )
        .expect("spec");
        assert_eq!(
            synthesize_spec(&spec, "export function f(text: string): string[]")
                .expect_err("a comma pattern has no TypeScript spelling"),
            "a destructuring binding is not declared for TypeScript"
        );
    }

    #[test]
    fn a_declaration_without_a_value_is_restated() {
        let source =
            "export function zero(): number {\n  let value;\n  value = 0;\n  return value;\n}\n";
        let sentence = explain_function(source, "zero").expect("declaration");
        assert_eq!(
            sentence,
            "`zero` then `let value`; sets `value` to `0`; returns `value`."
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made = synthesize_spec(&spec, "export function zero(): number").expect("emit");
        assert!(made.body.contains("let value;"), "{}", made.body);
    }

    #[test]
    fn a_branch_with_statements_before_its_return_is_bracketed() {
        let source = "export function f(cwd: string, root: string): (p: string) => string {\n  if (root.startsWith(cwd)) {\n    const prefix = root.slice(1);\n    return (p) => prefix + p;\n  }\n  return (p) => root + p;\n}\n";
        let sentence = explain_function(source, "f").expect("branch block");
        assert!(
            sentence.contains("[then `const prefix = root.slice(1)`; returns"),
            "{sentence}"
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made = synthesize_spec(
            &spec,
            "export function f(cwd: string, root: string): (p: string) => string",
        )
        .expect("emit");
        assert!(
            made.body.contains("const prefix = root.slice(1);"),
            "{}",
            made.body
        );
    }

    #[test]
    fn a_guarded_block_is_a_bracketed_branch() {
        let source = "export function remove(map: Map<string, number>, key: string): number {\n  if (map.has(key)) {\n    map.delete(key);\n    map.set(\"seen\", 1);\n  }\n  return map.size;\n}\n";
        let sentence = explain_function(source, "remove").expect("guarded block");
        assert_eq!(
            sentence,
            "`remove` when `map.has(key)` [then `map.delete(key)`; then `map.set(\"seen\", 1)`]; returns `map.size`."
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made = synthesize_spec(
            &spec,
            "export function remove(map: Map<string, number>, key: string): number",
        )
        .expect("emit");
        assert!(made.body.contains("map.delete(key);"), "{}", made.body);
        assert!(made.body.contains("map.set(\"seen\", 1);"), "{}", made.body);
    }

    #[test]
    fn a_do_while_is_restated_whole() {
        let source = "export function countdown(n: number, tick: (i: number) => void): void {\n  do {\n    tick(n);\n    n -= 1;\n  } while (n > 0);\n}\n";
        let sentence = explain_function(source, "countdown").expect("do-while");
        assert!(sentence.starts_with("`countdown` then `do {"), "{sentence}");
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made = synthesize_spec(
            &spec,
            "export function countdown(n: number, tick: (i: number) => void): void",
        )
        .expect("emit");
        assert!(made.body.contains("} while (n > 0);"), "{}", made.body);
    }

    #[test]
    fn a_render_body_comes_from_the_shared_ir() {
        let prose = "`render` maps each `x` in `parts` to `x.trim()` then joins the results with `newline`.";
        let spec = rheo_reason::adapter::project_prose("t", prose).expect("render sentence");
        let body = rheo_reason::adapter::from_spec(&spec).expect("shared body");
        assert!(
            matches!(body, rheo_reason::adapter::Body::Render { .. }),
            "{body:?}"
        );
        let made = synthesize_spec(&spec, "export function render(parts: string[])").expect("emit");
        assert!(made.body.contains(".join("), "{}", made.body);
    }

    #[test]
    fn a_generic_return_type_is_not_the_body() {
        let source =
            "getServerInstructions(): Array<{\n  serverName: string;\n}> {\n  return [];\n}\n";
        assert_eq!(slice_body(source).expect("body"), "return [];");
        // A signature-only print has no body at all: the writer's output must
        // not be read as if the return type were one.
        assert!(slice_body("getServerInstructions(): Array<{\n  serverName: string;\n}").is_err());
    }

    #[test]
    fn a_braced_then_with_a_flat_else_keeps_its_form() {
        let source = "export function f(x: number): number {\n  if (x > 0) {\n    y = 1;\n  } else y = 2;\n  return y;\n}\n";
        let explanation = explain_function(source, "f").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(&spec, "export function f(x: number): number").expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_flat_then_with_a_braced_else_keeps_its_form() {
        let source = "export function f(x: number): void {\n  if (x > 0) y = 1;\n  else {\n    z = 2;\n    w = 3;\n  }\n}\n";
        let explanation = explain_function(source, "f").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(&spec, "export function f(x: number): void").expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_header_list_fallback_round_trips() {
        let (made, _, _) = request_loop(
            "add a function named getClientIP(request: Request): string that returns the first client IP from the fly-client-ip, cf-connecting-ip, x-forwarded-for, or x-real-ip headers, or unknown when none is present",
        )
        .expect("header list");
        assert!(
            made.source.contains(
                "request.headers.get(\"x-real-ip\")?.split(\",\")[0].trim() ?? \"unknown\""
            ),
            "{}",
            made.source
        );
        let explanation = explain_function(&made.source, "getClientIP").expect("explain");
        assert!(
            explanation.contains("otherwise `\"unknown\"`"),
            "{explanation}"
        );
    }

    #[test]
    fn a_json_pairs_recovery_round_trips() {
        let source = "export function parseHeadersToArray(headersJson: string): { key: string; value: string }[] {\n  try {\n    const parsed = JSON.parse(headersJson);\n    if (typeof parsed !== \"object\" || parsed === null || Array.isArray(parsed)) {\n      return [];\n    }\n    return Object.entries(parsed).map(([key, value]) => ({ key, value: String(value) }));\n  } catch {\n    return [];\n  }\n}\n";
        let explanation = explain_function(source, "parseHeadersToArray").expect("explain");
        assert!(
            explanation.contains("the key-value pairs of the parsed `headersJson`"),
            "{explanation}"
        );
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(
            &spec,
            "export function parseHeadersToArray(headersJson: string): { key: string; value: string }[]",
        )
        .expect("emit");
        assert_eq!(made.source, source);
        let (constructed, _, _) = request_loop(
            "add a function named parseHeadersToArray(headersJson: string): { key: string; value: string }[] that returns the key-value pairs of the parsed header object, or an empty array when the JSON is invalid",
        )
        .expect("construct");
        assert_eq!(constructed.source, source);
    }

    #[test]
    fn a_guarded_list_join_round_trips() {
        let source = "export function buildFilterParams(params: { selectedType: string; sortBy: string }): string {\n  return [params.selectedType !== \"All\" && params.selectedType, params.sortBy !== \"relevance\" && params.sortBy].filter(Boolean).join(\",\");\n}\n";
        let explanation = explain_function(source, "buildFilterParams").expect("explain");
        assert!(
            explanation.contains("when it is not `\"All\"`"),
            "{explanation}"
        );
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(
            &spec,
            "export function buildFilterParams(params: { selectedType: string; sortBy: string }): string",
        )
        .expect("emit");
        assert_eq!(made.source, source);
        let (constructed, _, _) = request_loop(
            "add a function named buildFilterParams(params: { selectedType: string; sortBy: string }): string that keeps the selected type and sort by values that are not All or relevance and joins the results with a comma",
        )
        .expect("construct");
        assert_eq!(constructed.source, source);
    }

    #[test]
    fn a_path_tail_round_trips() {
        let source = "export function normalizeModelName(modelName: string): string {\n  const trimmed = modelName.trim();\n  if (!trimmed) {\n    return \"\";\n  }\n  const segments = trimmed.split(/[\\\\/]/);\n  if (segments.length === 2 && segments[0] && segments[1]) {\n    return `${segments[0]}/${segments[1]}`;\n  }\n  const last = segments[segments.length - 1];\n  return last || trimmed;\n}\n";
        let explanation = explain_function(source, "normalizeModelName").expect("explain");
        assert!(
            explanation
                .contains("keeping the two-segment form and otherwise the last path segment"),
            "{explanation}"
        );
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(
            &spec,
            "export function normalizeModelName(modelName: string): string",
        )
        .expect("emit");
        assert_eq!(made.source, source);
        // The breadth wording: the noun resolves to the declared parameter.
        let (constructed, _, _) = request_loop(
            "add a function named normalizeModelName(modelName: string): string that returns the trimmed model name, keeping an organization/model pair and otherwise the last path segment",
        )
        .expect("construct");
        assert_eq!(constructed.source, source);
    }

    #[test]
    fn a_last_path_segment_round_trips() {
        let source = "export function basename(path: string): string {\n  return path.split(/[\\\\/]/).slice(-1)[0];\n}\n";
        let explanation = explain_function(source, "basename").expect("explain");
        assert!(
            explanation.contains("returns the last path segment of `path`"),
            "{explanation}"
        );
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made =
            synthesize_spec(&spec, "export function basename(path: string): string").expect("emit");
        assert_eq!(made.source, source);
        let (constructed, _, _) = request_loop(
            "add a function named basename(path: string): string that returns the last path segment of `path`",
        )
        .expect("construct");
        assert!(
            constructed
                .source
                .contains("path.split(/[\\\\/]/).slice(-1)[0]"),
            "{}",
            constructed.source
        );
    }

    #[test]
    fn a_numeric_digit_count_writes_the_text_length() {
        // A declared number's digit count is the length of its absolute value's
        // text form, not the string class's `.split("")`.
        let (made, _, _) = request_loop(
            "add a function named digits(n: number): number that returns how many digits `n` has",
        )
        .expect("digit count");
        assert!(
            made.source.contains("return String(Math.abs(n)).length;"),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_prose_condition_refuses_before_synthesis() {
        // The condition names a collection the sentence never gives; it must
        // refuse, not emit the sentence as code.
        let err = request_loop(
            "add a function named isTextFileByName(filename: string): boolean that returns `true` when the lowercased `filename` ends with one of the text file extensions; otherwise `false`",
        )
        .unwrap_err();
        assert!(!err.contains("syntax error"), "{err}");
        assert!(!err.contains("does not read back"), "{err}");
    }

    #[test]
    fn a_quantifier_request_writes_the_callback() {
        let (made, _, _) = request_loop(
            "add a function named hasIssue(issues: string[]): boolean that returns whether any `issue` in `issues` satisfies `issue.startsWith(\"E\")`",
        )
        .expect("construct");
        assert!(
            made.source
                .contains("return issues.some((issue) => issue.startsWith(\"E\"));"),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_collection_quantifier_round_trips() {
        for (source, name, signature, named) in [
            (
                "export function hasIssue(issues: string[]): boolean {\n  return issues.some((issue) => issue.startsWith(\"E\"));\n}\n",
                "hasIssue",
                "export function hasIssue(issues: string[]): boolean",
                "returns whether any `issue` in `issues` satisfies",
            ),
            (
                "export function allReady(flags: boolean[]): boolean {\n  return flags.every((flag) => flag === true);\n}\n",
                "allReady",
                "export function allReady(flags: boolean[]): boolean",
                "returns whether all `flag` in `flags` satisfies",
            ),
            (
                "export function textFile(filename: string): boolean {\n  return extensions.some((ext: FileExtensionText) => filename.startsWith(ext));\n}\n",
                "textFile",
                "export function textFile(filename: string): boolean",
                "returns whether any `ext: FileExtensionText` in `extensions` satisfies",
            ),
        ] {
            let explanation = explain_function(source, name).expect("explain");
            assert!(explanation.contains(named), "{explanation}");
            let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
            let made = synthesize_spec(&spec, signature).expect("emit");
            assert_eq!(made.source, source);
        }
    }

    #[test]
    fn a_quantifier_after_statements_is_named() {
        let source = "export function isTextFileByName(filename: string): boolean {\n  const textExtensions = Object.values(FileExtensionText);\n  return textExtensions.some((ext: FileExtensionText) => filename.toLowerCase().endsWith(ext));\n}\n";
        let explanation = explain_function(source, "isTextFileByName").expect("explain");
        assert!(
            explanation.contains("binds `textExtensions`"),
            "{explanation}"
        );
        assert!(
            explanation.contains(
                "returns whether any `ext: FileExtensionText` in `textExtensions` satisfies"
            ),
            "{explanation}"
        );
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(
            &spec,
            "export function isTextFileByName(filename: string): boolean",
        )
        .expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_fallback_after_a_binding_is_the_value_tail() {
        // The fallback is one clause, not a guard chain: its `when present`
        // is the presence test, and the binding before it is a statement.
        let source = "export function status(model: { status: { value: string } } | undefined): string | null {\n  const found = model;\n  return found?.status.value ?? null;\n}\n";
        let explanation = explain_function(source, "status").expect("explain");
        assert!(
            explanation.contains("binds `found` to `model`")
                && explanation.contains("when present; otherwise `null`"),
            "{explanation}"
        );
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(
            &spec,
            "export function status(model: { status: { value: string } } | undefined): string | null",
        )
        .expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_general_nullish_fallback_round_trips() {
        let source = r#"export function pick(a: string, b: string): string {
  return a ?? b ?? "none";
}
"#;
        let explanation = explain_function(source, "pick").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(&spec, "export function pick(a: string, b: string): string")
            .expect("emit");
        assert_eq!(made.source, source);
        // The header sentence is an input normalisation to the same body.
        let (header, _, _) = request_loop(
            "add a function named get_client_ip that returns the fly client ip when the request has that header; otherwise the cf ip when the request has that header; otherwise unknown",
        )
        .expect("header");
        assert!(
            header.source.contains("request.headers.get(\"fly-client-ip\") ?? request.headers.get(\"cf-ip\") ?? \"unknown\""),
            "{}",
            header.source
        );
    }

    #[test]
    fn a_fence_scan_is_a_bounded_web_idiom() {
        let (made, _, _) = request_loop(
            "add a function named detect_incomplete_code_block that counts the code fences in markdown and returns the index of the last fence when the count is odd; otherwise returns null",
        )
        .expect("fence scan");
        assert!(
            made.source.contains(
                "const fences = [...markdown.matchAll(/```/g)].map((match) => match.index);"
            ),
            "{}",
            made.source
        );
        assert!(
            made.source
                .contains("fences.length % 2 === 1 ? fences[fences.length - 1] : null"),
            "{}",
            made.source
        );
        // A sentence without the scan shape is not this idiom.
        assert!(
            request_loop(
                "add a function named f that returns the last fence when the count is odd"
            )
            .is_err()
        );
    }

    #[test]
    fn a_prose_emptiness_condition_is_the_language_predicate() {
        let (made, _, _) = request_loop(
            "add a function named serializeHeaders that keeps each pair in pairs when the key is not empty and maps each pair to the value and joins the results with a comma",
        )
        .expect("predicate");
        assert!(
            made.source
                .contains("pairs: { key: string; value: string }[]"),
            "{}",
            made.source
        );
        assert!(
            made.source.contains("pair.key.length > 0"),
            "{}",
            made.source
        );
        // The shared law spells the other language too.
        assert_eq!(
            rheo_reason::adapter::element_predicate(
                rheo_reason::adapter::Language::Rust,
                "the key is not empty",
                "pair"
            )
            .as_deref(),
            Some("!pair.key.is_empty()")
        );
        assert_eq!(
            rheo_reason::adapter::element_predicate(
                rheo_reason::adapter::Language::TypeScript,
                "the value is empty",
                "pair"
            )
            .as_deref(),
            Some("pair.value.length === 0")
        );
    }

    #[test]
    fn a_header_fallback_chain_is_a_bounded_web_idiom() {
        let (made, _, _) = request_loop(
            "add a function named get_client_ip that returns the fly client ip when the request has that header; otherwise returns the cf ip when the request has that header; otherwise returns unknown",
        )
        .expect("header fallback");
        assert!(
            made.source.contains(
                "request.headers.get(\"fly-client-ip\") ?? request.headers.get(\"cf-ip\") ?? \"unknown\""
            ),
            "{}",
            made.source
        );
        assert!(
            made.source.contains("(request: Request): string"),
            "{}",
            made.source
        );
        // A sentence without the header form is not this idiom.
        assert!(
            request_loop(
                "add a function named f that returns the fly ip when the request arrives; otherwise unknown"
            )
            .is_err()
        );
    }

    #[test]
    fn a_literal_list_join_round_trips() {
        let source = r#"export function cacheKey(provider: string, query: string): string {
  return [provider, query].join(":");
}
"#;
        let explanation = explain_function(source, "cacheKey").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(
            &spec,
            "export function cacheKey(provider: string, query: string): string",
        )
        .expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_filter_map_join_round_trips() {
        let source = r#"export function serializeHeaders(pairs: { key: string; value: string }[]): string {
  return pairs.filter((pair) => pair.key.trim()).map((pair) => pair.value).join(",");
}
"#;
        let explanation = explain_function(source, "serializeHeaders").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(
            &spec,
            "export function serializeHeaders(pairs: { key: string; value: string }[]): string",
        )
        .expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_filter_join_body_comes_from_the_shared_ir() {
        let prose = "`join` keeps each `x` in `xs` when `x.length > 0`, then joins the results with `comma`.";
        let spec = rheo_reason::adapter::project_prose("t", prose).expect("filter+join sentence");
        let body = rheo_reason::adapter::from_spec(&spec).expect("shared body");
        assert!(
            matches!(body, rheo_reason::adapter::Body::FilterJoin { .. }),
            "{body:?}"
        );
        let made =
            synthesize_spec(&spec, "export function join(xs: string[]): string").expect("emit");
        assert!(
            made.body.contains(".filter((x) => x.length > 0).join(',')"),
            "{}",
            made.body
        );
    }

    #[test]
    fn a_join_body_comes_from_the_shared_ir() {
        let prose = "`join` returns the `parts` joined by `comma`.";
        let spec = rheo_reason::adapter::project_prose("t", prose).expect("join sentence");
        let body = rheo_reason::adapter::from_spec(&spec).expect("shared body");
        assert!(
            matches!(body, rheo_reason::adapter::Body::Join { .. }),
            "{body:?}"
        );
        let made =
            synthesize_spec(&spec, "export function join(parts: string[]): string").expect("emit");
        assert!(made.body.contains(".join(',')"), "{}", made.body);
    }

    #[test]
    fn a_string_fold_starts_from_the_empty_literal() {
        let sentence = "`initials` binds `out` to `\"\"`; for each `w` in `words(t)`, adds `w[0]` to `out`; returns `out`.";
        let spec = rheo_reason::adapter::project_prose("t", sentence).expect("spec");
        let made =
            synthesize_spec(&spec, "export function initials(t: string): string").expect("emit");
        assert!(made.body.contains("let out = \"\""), "{}", made.body);
        assert!(
            made.body.contains("for (const w of words(t))"),
            "{}",
            made.body
        );
        assert!(made.body.contains("out += w[0]"), "{}", made.body);
    }

    #[test]
    fn a_quoted_statement_is_reindented_at_its_pad() {
        let value = "if (x) {\n  a();\n  b();\n}";
        assert_eq!(reindent(value, ""), value);
        assert_eq!(reindent(value, "  "), "if (x) {\n    a();\n    b();\n  }");
        assert_eq!(reindent(value, "\t"), "if (x) {\n\t  a();\n\t  b();\n\t}");
    }

    #[test]
    fn a_loop_before_the_tail_is_a_clause() {
        let source = "export function first(words: string[]): string {\n  const out: string[] = [];\n  for (const word of words) {\n    out.push(word);\n  }\n  out.push(\"end\");\n  return out.join(\",\");\n}\n";
        let sentence = explain_function(source, "first").expect("mid-sequence loop");
        assert!(
            sentence.contains("for each `word` in `words` [appends `word` to `out`];"),
            "{sentence}"
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made =
            synthesize_spec(&spec, "export function first(words: string[]): string").expect("emit");
        assert!(
            made.body.contains("for (const word of words)"),
            "{}",
            made.body
        );
    }

    #[test]
    fn a_two_arm_branch_is_a_clause_pair() {
        let source = "export function version(): string {\n  if (typeof process === \"object\") return process.version;\n  else return \"\";\n}\n";
        let sentence = explain_function(source, "version").expect("two arms");
        assert!(
            sentence.contains("]; otherwise [returns `\"\"`]"),
            "{sentence}"
        );
    }

    #[test]
    fn a_multi_statement_branch_keeps_every_statement() {
        let source = "export function toggle(line: string): boolean {\n  let quoted = false;\n  for (const ch of line) {\n    if (ch === char) {\n      quoted = !quoted;\n      continue;\n    }\n  }\n  return quoted;\n}\n";
        let sentence = explain_function(source, "toggle").expect("branch block");
        assert!(
            sentence.contains("[when `ch === char` [sets `quoted` to `!quoted`; then `continue`]]"),
            "{sentence}"
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made =
            synthesize_spec(&spec, "export function toggle(line: string): boolean").expect("emit");
        assert!(made.body.contains("quoted = !quoted;"), "{}", made.body);
        assert!(made.body.contains("continue;"), "{}", made.body);
    }

    #[test]
    fn a_guard_after_a_binding_is_a_sibling_clause() {
        let source = "export function baseName(path: string): string {\n  const parts = split(path);\n  if (parts.length === 0) {\n    return \"\";\n  }\n  return parts[parts.length - 1];\n}\n";
        let sentence = explain_function(source, "baseName").expect("binding then guard");
        assert_eq!(
            sentence,
            "`baseName` binds `parts` to `split(path)`; when `parts.length === 0` [returns `\"\"`]; returns `parts[parts.length - 1]`."
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made =
            synthesize_spec(&spec, "export function baseName(path: string): string").expect("emit");
        assert!(
            made.body.contains("if (parts.length === 0)"),
            "{}",
            made.body
        );
    }

    #[test]
    fn a_descending_index_loop_is_a_reversed_range() {
        let source = "export function mirror(xs: number[]): number[] {\n  for (let i = xs.length - 1; i >= 0; i--) {\n    const p = xs[i];\n    xs[i] = p * 2;\n  }\n  return xs;\n}\n";
        let sentence = explain_function(source, "mirror").expect("descending loop");
        assert_eq!(
            sentence,
            "`mirror` for each `i` in `(0..xs.length).rev()` [binds `p` to `xs[i]`; sets `xs[i]` to `p * 2`]; returns `xs`."
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made =
            synthesize_spec(&spec, "export function mirror(xs: number[]): number[]").expect("emit");
        assert!(
            made.body
                .contains("for (let i = xs.length - 1; i >= 0; i--)"),
            "{}",
            made.body
        );
    }

    #[test]
    fn a_conditional_loop_is_stated_and_round_trips() {
        let source = "export function skipSpaces(text: string): number {\n  let index = 0;\n  while (index < text.length) {\n    if (!/\\s/.test(text[index])) {\n      break;\n    }\n    index += 1;\n  }\n  return index;\n}\n";
        let sentence = explain_function(source, "skipSpaces").expect("while loop");
        assert_eq!(
            sentence,
            "`skipSpaces` binds `let index` to `0`; while `index < text.length` [when `!/\\s/.test(text[index])` [then `break`]; adds `1` to `index`]; returns `index`."
        );
        let spec = rheo_reason::adapter::project_prose("t", &sentence).expect("spec");
        let made = synthesize_spec(&spec, "export function skipSpaces(text: string): number")
            .expect("emit");
        // The body is emitted at the function's own pad; `check` compares
        // bodies with indentation normalized, and so does this row.
        assert_eq!(
            made.body.split_whitespace().collect::<Vec<_>>().join(" "),
            "let index = 0; while (index < text.length) { if (!/\\s/.test(text[index])) { break; } index += 1; } return index;"
        );
    }

    #[test]
    fn an_else_if_chain_is_one_returned_value_chain() {
        let source = r#"export function elseIfChain(n: number): string { if (n === 1) { return "one"; } else if (n === 2) { return "two"; } return "many"; }"#;
        // The connective is the source's form: an `else if` arm says so.
        assert_eq!(
            explain_function(source, "elseIfChain").expect("chain"),
            "`elseIfChain` returns `\"one\"` when `n === 1`; otherwise when `n === 2`, returns `\"two\"`; otherwise `\"many\"`."
        );
    }

    #[test]
    fn a_flat_chain_has_no_else_if_cue() {
        let source = r#"export function wrap(value: number, limit: number): number { if (value < 0) { return limit - 1; } if (value >= limit) { return 0; } return value; }"#;
        // Separate `if` arms are a different form: no `otherwise when`.
        assert_eq!(
            explain_function(source, "wrap").expect("chain"),
            "`wrap` returns `limit - 1` when `value < 0`; returns `0` when `value >= limit`; otherwise `value`."
        );
    }

    #[test]
    fn a_field_receiver_is_a_mutation_place() {
        // `this.items` is a place, so the push is the append clause; an
        // optional chain is still not a place and stays restated.
        assert_eq!(
            push_of("this.items.push(item)"),
            Some(("this.items".to_string(), "item".to_string()))
        );
        assert_eq!(push_of("a?.b.push(v)"), None);
        let (statement, rest) = next_statement("this.items.push(item);").expect("append");
        assert!(rest.trim().is_empty());
        assert_eq!(
            statement_clause(&statement, true).expect("a clause"),
            vec!["appends `item` to `this.items`".to_string()]
        );
    }

    #[test]
    fn a_state_sentence_with_a_field_target_synthesizes() {
        let source = r#"interface Item { sku: string }

export class Cart {
  items: Item[] = [];

  add(item: Item): void {
    this.items.push(item);
  }
}
"#;
        assert_eq!(
            explain_function(source, "Cart.add").expect("state"),
            "`Cart.add` appends `item` to `this.items`."
        );
        let sentence = "`add` appends `item` to `this.items`.";
        let spec = rheo_reason::adapter::project_prose("t", sentence).expect("spec");
        assert_eq!(spec.effects.len(), 1, "{spec:?}");
        let effect = &spec.effects[0];
        assert_eq!(
            (
                effect.kind,
                effect.subject.as_str(),
                effect.relation.as_str(),
                effect.object.as_str()
            ),
            ("state", "this.items", "append", "item")
        );
        let body = rheo_reason::adapter::from_spec(&spec).expect("state body");
        assert!(
            matches!(body, rheo_reason::adapter::Body::State(_)),
            "{body:?}"
        );
        let made = synthesize_spec(&spec, "export function add(item: Item): void").expect("emit");
        assert_eq!(made.body.trim(), "this.items.push(item);");
    }

    #[test]
    fn a_guard_chain_and_a_state_body_explain() {
        let source = "export function wrap(value: number, limit: number): number {\n  if (value < 0) {\n    return limit - 1;\n  }\n  if (value >= limit) {\n    return 0;\n  }\n  return value;\n}\n";
        assert_eq!(
            explain_function(source, "wrap").expect("chain"),
            "`wrap` returns `limit - 1` when `value < 0`; returns `0` when `value >= limit`; otherwise `value`."
        );
        let source = "export function advance(body: number[], head: number, grow: boolean): void {\n  body.unshift(head);\n  if (!grow) {\n    body.pop();\n  }\n}\n";
        assert_eq!(
            explain_function(source, "advance").expect("state"),
            "`advance` inserts `head` at the front of `body`; drops the last `body` element when `grow` is false."
        );
    }

    #[test]
    fn an_early_return_chain_round_trips() {
        let source = "export function wrap(value: number, limit: number): number {\n  if (value < 0) {\n    return limit - 1;\n  }\n  if (value >= limit) {\n    return 0;\n  }\n  return value;\n}\n";
        let explanation = explain_function(source, "wrap").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(
            &spec,
            "export function wrap(value: number, limit: number): number",
        )
        .expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_switch_round_trips_and_a_pattern_refuses() {
        let source = r#"export function tag(kind: string): string {
  switch (kind) {
    case "a":
      return "first";
    default:
      return "other";
  }
}
"#;
        let explanation = explain_function(source, "tag").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made =
            synthesize_spec(&spec, "export function tag(kind: string): string").expect("emit");
        assert_eq!(made.source, source);
        // An enum member is a JavaScript expression, so it round-trips as the
        // source spells it (a real package reads `case MCPLogLevel.ERROR:`).
        let source = r#"export function level(kind: Level): number {
  switch (kind) {
    case Level.ERROR:
      return 1;
    default:
      return 2;
  }
}
"#;
        let explanation = explain_function(source, "level").expect("explain");
        assert!(explanation.contains("Level.ERROR"), "{explanation}");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made =
            synthesize_spec(&spec, "export function level(kind: Level): number").expect("emit");
        assert_eq!(made.source, source);
        // A Rust path is not a JavaScript value and refuses by name.
        let spec = rheo_reason::adapter::project_prose(
            "t",
            "`tag` returns `1` when `x` is `Self::A`; otherwise `2`.",
        )
        .expect("pattern arm");
        let reason = synthesize_spec(&spec, "export function tag(x: unknown): number")
            .expect_err("no pattern");
        assert!(reason.contains("no pattern"), "{reason}");
    }

    #[test]
    fn a_filter_value_tail_round_trips_with_its_prefix() {
        // The body binds a local, returns early, then returns a filter. The
        // writer must spell the two clauses before the filter, or the emitted
        // body is one the source never had.
        let source = r#"export function keepAbove(options: string[], searchTerm: string): string[] {
  const term = searchTerm.trim();
  if (!term) return options;
  return options.filter((option) => option.includes(term) || option.length > 0);
}
"#;
        let explanation = explain_function(source, "keepAbove").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(
            &spec,
            "export function keepAbove(options: string[], searchTerm: string): string[]",
        )
        .expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_class_method_is_read_and_a_function_field_is_named() {
        let source = r#"export class Fetcher {
  retry = () => 1;
  constructor(private base: string) {}
  async json(path: string): Promise<unknown> {
    return fetch(`${this.base}${path}`);
  }
}
"#;
        let names = function_names(source);
        assert!(names.iter().any(|name| name == "Fetcher.json"), "{names:?}");
        let unread = unread_names(source);
        assert!(
            unread.iter().any(|(name, _)| name == "Fetcher.retry"),
            "{unread:?}"
        );
        assert!(
            !unread.iter().any(|(name, _)| name == "Fetcher.json"),
            "{unread:?}"
        );
    }

    #[test]
    fn a_brace_inside_a_template_is_not_a_block() {
        // own_end used a raw find('{'), which finds the interpolation's brace
        // inside a template literal and slices the arm between `}` and the
        // closing backtick.
        let source = r#"export function describe(a: boolean, b: boolean, x: number): string {
  if (a) return `file:///${x}`;
  else if (b) return `id ${x}`;
  else {
    x += 1;
  }
  return `${x}`;
}
"#;
        let explanation = explain_function(source, "describe").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(
            &spec,
            "export function describe(a: boolean, b: boolean, x: number): string",
        )
        .expect("emit");
        assert!(made.source.contains("id"), "{}", made.source);
    }
    #[test]
    fn a_thrown_error_is_a_statement() {
        // No language spells `throw` as an expression; the restatement law
        // must accept it as a statement head.
        let source = r#"export function fail(error: Error): void {
  if (error) {
    throw error;
  }
}
"#;
        let explanation = explain_function(source, "fail").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made =
            synthesize_spec(&spec, "export function fail(error: Error): void").expect("emit");
        assert!(made.source.contains("throw error;"), "{}", made.source);
    }
    #[test]
    fn a_flat_guard_keeps_a_value_that_carries_backticks() {
        let source = r#"export function tag(x: string, c: number): string {
  if (c) x += `:${c}`;
  return x;
}
"#;
        let explanation = explain_function(source, "tag").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(&spec, "export function tag(x: string, c: number): string")
            .expect("emit");
        // The guard survives and the span keeps its closing backtick. The corpus
        // gate compares after normalizing blank lines and terminators.
        assert!(
            made.source.contains("if (c) x += `:${c}`;"),
            "{}",
            made.source
        );
        assert!(made.source.contains("return x;"), "{}", made.source);
    }
    #[test]
    fn a_quantified_regex_does_not_reopen_at_its_terminator() {
        // skip_regex returns the closing slash. A scan that resumes there sees
        // `/` after `+` and opens a second regex, swallowing the body.
        let source = r#"export function f(s: string): string {
  const t = s.replace(/x+/, "");
  return t;
}
"#;
        let explanation = explain_function(source, "f").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(&spec, "export function f(s: string): string").expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_statement_switch_is_restated_whole() {
        // Cases that run statements are not a value dispatch: the switch is
        // one statement, and the restatement keeps its span.
        let source = r#"export function p(kind: string): void {
  switch (kind) {
    case "a":
      run();
      break;
    default:
      stop();
      break;
  }
}
"#;
        let explanation = explain_function(source, "p").expect("explain");
        assert!(explanation.contains("switch (kind)"), "{explanation}");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(&spec, "export function p(kind: string): void").expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_regex_literal_is_one_value() {
        // A character class holds an unbalanced bracket; a scanner that
        // counts it as nesting loses the statement and the body refuses.
        let source = r#"export function origin(text: string): string {
  let match = /^eval at ([^(]+)$/.exec(text);
  if (match) return "yes";
  return "no";
}
"#;
        let explanation = explain_function(source, "origin").expect("explain");
        assert!(explanation.contains("[^(]+"), "{explanation}");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made =
            synthesize_spec(&spec, "export function origin(text: string): string").expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_guarded_return_fences_its_own_backticks() {
        // The clause is `when c, then `return v``, and `v` carries backticks of
        // its own: the fence must widen, not break, or the arm's value swallows
        // the rest of the chain.
        let source = r#"export function m(origin: string): string {
  let match = step(origin);
  if (match) {
    const position = step(match[1]);
    return `a ${position.source}`;
  }
  if (match) return `b ${origin}`;
  return origin;
}
"#;
        let explanation = explain_function(source, "m").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made =
            synthesize_spec(&spec, "export function m(origin: string): string").expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn the_same_row_spells_a_chain_in_typescript() {
        // The seam's falsifier: a second emitter reproduces the row without
        // touching the shared IR. TypeScript spells a conditional value as an
        // early-return chain.
        let spec = rheo_reason::adapter::project_prose(
            "body",
            "`pick` returns `Sense::Minimize` when `lower.is_empty()`; otherwise `Sense::Maximize`.",
        )
        .expect("project");
        let body = rheo_reason::adapter::from_spec(&spec).expect("body");
        assert!(
            matches!(body, rheo_reason::adapter::Body::ValueReturn { .. }),
            "{body:?}"
        );
        let text = ts_expression(&body).expect("ts");
        assert!(
            text.contains("if (lower.is_empty()) return Sense::Minimize;"),
            "{text}"
        );
        assert!(text.contains("return Sense::Maximize;"), "{text}");
    }

    #[test]
    fn a_reduction_with_a_trailing_operation_is_quoted() {
        let source = "export function average(values: number[]): number {\n  return values.reduce((a, b) => a + b, 0) / values.length;\n}\n";
        let explanation = explain_function(source, "average").expect("explain");
        assert!(explanation.contains("/ values.length"), "{explanation}");
    }

    #[test]
    fn a_binding_body_needs_the_declared_signature() {
        let reason = synthesize(
            "add a function named stem that binds name to file_name(file) and returns name.upper()",
        )
        .expect_err("no declared signature");
        assert!(reason.contains("declared signature"), "{reason}");
    }

    const SAMPLE: &str = r#"
export function sumOf(values: number[]): number {
  let total = 0;
  for (const value of values) {
    total += value;
  }
  return total;
}

export function productOf(values: number[]): number {
  let total = 1;
  for (const value of values) {
    total *= value;
  }
  return total;
}

export function doubled(values: number[]): number[] {
  return values.map((value) => value * 2);
}

export function positives(values: number[]): number[] {
  return values.filter((value) => value > 0);
}

export function sign(x: number): number {
  if (x < 0) {
    return -1;
  }
  return 1;
}
"#;

    #[test]
    fn a_typescript_loop_explains_as_the_same_law() {
        let text = explain_function(SAMPLE, "sumOf").expect("loop");
        assert_eq!(
            text,
            "`sumOf` binds `let total` to `0`; for each `value` in `values`, adds `value` to `total`; returns `total`."
        );
    }

    #[test]
    fn a_typescript_product_loop_and_map_explain() {
        assert_eq!(
            explain_function(SAMPLE, "productOf").expect("product"),
            "`productOf` binds `let total` to `1`; for each `value` in `values`, multiplies `total` by `value`; returns `total`."
        );
        assert_eq!(
            explain_function(SAMPLE, "doubled").expect("map"),
            "`doubled` maps each `value` in `values` to `value * 2`."
        );
    }

    #[test]
    fn a_typescript_min_or_max_is_null_on_empty() {
        let biggest = synthesize("add a function named biggest that returns the largest of values")
            .expect("max");
        assert!(
            biggest
                .source
                .contains("values.length === 0 ? null : Math.max(...values)"),
            "{}",
            biggest.source
        );
        assert!(
            biggest.source.contains(": number | null"),
            "{}",
            biggest.source
        );
        let smallest =
            synthesize("add a function named smallest that returns the smallest of values")
                .expect("min");
        assert!(
            smallest
                .source
                .contains("values.length === 0 ? null : Math.min(...values)"),
            "{}",
            smallest.source
        );
        assert!(
            smallest.source.contains(": number | null"),
            "{}",
            smallest.source
        );
    }

    #[test]
    fn a_typescript_synthesis_emits_the_same_spec() {
        let total =
            synthesize("add a function named total that returns the sum of values").expect("sum");
        assert!(
            total.source.contains("values.reduce((a, b) => a + b, 0)"),
            "{}",
            total.source
        );
        assert!(
            total
                .source
                .contains("export function total(values: number[]): number")
        );
        let product = synthesize("add a function named product that returns the product of values")
            .expect("product");
        assert!(
            product.source.contains("values.reduce((a, b) => a * b, 1)"),
            "{}",
            product.source
        );
        let positives =
            synthesize("add a function named positives that keeps the values when x > 0")
                .expect("filter");
        assert!(
            positives.source.contains("values.filter((x) => x > 0)"),
            "{}",
            positives.source
        );
        let doubled =
            synthesize("add a function named doubled that maps each x in values to x * 2")
                .expect("map");
        assert!(
            doubled.source.contains("values.map((x) => x * 2)"),
            "{}",
            doubled.source
        );
        let twice = synthesize("add a function named twice that returns a + b").expect("compute");
        assert!(twice.source.contains("return a + b;"), "{}", twice.source);
        // The identifier keeps the request's case.
        let sum =
            synthesize("add a function named sumOf that returns the sum of values").expect("case");
        assert!(sum.source.contains("function sumOf("), "{}", sum.source);
    }

    #[test]
    fn a_typescript_filter_then_map_emits_both() {
        let kept = synthesize(
            "add a function named kept that keeps the values when x > 0 and maps each x to x * 2",
        )
        .expect("filter+map");
        assert!(
            kept.source
                .contains("values.filter((x) => x > 0).map((x) => x * 2)"),
            "{}",
            kept.source
        );
        assert!(kept.source.contains(": number[]"), "{}", kept.source);
    }

    #[test]
    fn real_template_shapes_explain() {
        const REAL: &str = r#"
export function classNameFor(foreground: number, fontStyle: number): string | undefined {
    const parts: string[] = [];
    if (foreground > 0) { parts.push(`mdhl-fg-${foreground}`); }
    if (fontStyle > 0) { parts.push(`mdhl-fs-${fontStyle}`); }
    return parts.length ? parts.join('.') : undefined;
}

export function colorRules(colorMap: readonly string[]): string {
    return colorMap.map((color, index) => `.tok-mdhl-fg-${index} { color: ${color}; }`).join('
');
}

export function unstyledTokens(length: number): number[] {
    return length > 0 ? [{ length, className: undefined }] : [];
}
"#;
        let text = explain_function(REAL, "classNameFor").expect("sequence");
        assert!(text.contains("binds `parts: string[]` to `[]`"), "{text}");
        assert!(
            text.contains("appends `` `mdhl-fg-${foreground}` `` to `parts`"),
            "{text}"
        );
        // The tail is a conditional expression: a value, quoted whole.
        assert!(text.contains("returns `parts.length ?"), "{text}");
        let text = explain_function(REAL, "colorRules").expect("render");
        // The params are one tuple and the join is a second clause: "and" must
        // never read as two collections or as a per-element join.
        assert!(
            text.contains("maps each (`color`, `index`) in `colorMap` to"),
            "{text}"
        );
        assert!(text.contains("then joins the results with"), "{text}");
        let text = explain_function(REAL, "unstyledTokens").expect("ternary");
        // A conditional expression is a value and is stated as one: the span
        // keeps the form, which a guard chain would lose.
        assert!(text.contains("`length > 0 ?"), "{text}");
        assert!(text.contains(": []`"), "{text}");
    }

    #[test]
    fn a_template_literal_body_uses_a_double_fence() {
        let source = "export function label(x: number): string {\n  if (x < 0) {\n    return `neg ${x}`;\n  }\n  return `pos ${x}`;\n}\n";
        let text = explain_function(source, "label").expect("template guard");
        assert!(text.contains("`` `neg ${x}` ``"), "{text}");
        assert!(text.contains("`` `pos ${x}` ``"), "{text}");
    }

    #[test]
    fn a_typescript_filter_and_guard_explain() {
        assert_eq!(
            explain_function(SAMPLE, "positives").expect("filter"),
            "`positives` keeps each `value` in `values` when `value > 0`."
        );
        assert_eq!(
            explain_function(SAMPLE, "sign").expect("guard"),
            "`sign` returns `-1` when `x < 0`; otherwise `1`."
        );
    }

    #[test]
    fn every_production_row_renders() {
        // One statement per row, read by the grammar, so the row and the
        // reader agree on the shape it names.
        let cases = [
            ("append", "xs.push(v);", "appends `v` to `xs`"),
            ("sets", "count = 0;", "sets `count` to `0`"),
            ("adds", "this.count += 1;", "adds `1` to `this.count`"),
            (
                "subtracts",
                "this.count -= 1;",
                "subtracts `1` from `this.count`",
            ),
            (
                "multiplies",
                "this.count *= 2;",
                "multiplies `this.count` by `2`",
            ),
            ("divides", "this.count /= 2;", "divides `this.count` by `2`"),
            (
                "guarded_sets",
                "if (c) count = count + 1;",
                "when `c`, then sets `count` to `count + 1`",
            ),
            (
                "guarded_append",
                "if (c) xs.push(v);",
                "when `c`, then appends `v` to `xs`",
            ),
            ("statement", "log(v);", "then `log(v)`"),
        ];
        assert_eq!(cases.len(), PRODUCTIONS.len(), "one case per row");
        for (tag, source, expected) in cases {
            assert!(
                PRODUCTIONS.iter().any(|row| row.tag == tag),
                "`{tag}` is a row"
            );
            let (statement, rest) = next_statement(source).expect("a statement");
            assert!(rest.trim().is_empty(), "{source}");
            assert_eq!(
                statement_clause(&statement, true).expect("a clause"),
                vec![expected.to_string()],
                "{tag}"
            );
        }
        // A hole with no text, and a hole the template does not use, refuse by
        // name.
        assert_eq!(
            instantiate("sets {target} to {value}", &[("target", "`x`".to_string())]),
            Err("a template names an unfilled hole: `value`".to_string())
        );
        assert_eq!(
            instantiate(
                "sets {target}",
                &[("target", "`x`".to_string()), ("value", "`0`".to_string())]
            ),
            Err("a hole is not named by the template: `value`".to_string())
        );
    }

    #[test]
    fn a_guarded_compound_place_names_its_verb() {
        let (statement, rest) = next_statement("if (c) this.count += 1;").expect("guarded");
        assert!(rest.trim().is_empty());
        assert_eq!(
            statement_clause(&statement, true).expect("a clause"),
            vec!["when `c`, then adds `1` to `this.count`".to_string()]
        );
    }

    #[test]
    fn a_near_miss_is_not_a_production() {
        // An optional chain is not an append, and an else-if chain is not a
        // two-arm branch: both stay restated statements. An `else` belongs to
        // its branch, so the chain is one statement, not two.
        for (source, clause) in [
            ("a?.b.push(v);", "then `a?.b.push(v)`"),
            (
                "if (c) {} else if (d) {}",
                "then `if (c) {} else if (d) {}`",
            ),
        ] {
            let (statement, _) = next_statement(source).expect("a statement");
            assert!(
                matches!(&statement, TsStatement::Statement(_)),
                "`{source}` is not a production"
            );
            assert_eq!(
                statement_clause(&statement, true).expect("a clause"),
                vec![clause.to_string()],
                "{source}"
            );
        }
        assert_eq!(
            explain_function(
                "function pick(c: boolean, d: boolean): void {\n  if (c) {} else if (d) {}\n}\n",
                "pick"
            )
            .expect("restated"),
            "`pick` then `if (c) {} else if (d) {}`."
        );
        // A `for await` header is the same loop law with the source's own
        // keyword: the prose says `async for each`, and the emitter writes
        // `for await`.
        let source = "function drain(xs: AsyncIterable<number>): void {\n  for await (const x of xs) {}\n}\n";
        assert_eq!(
            explain_function(source, "drain").expect("async loop"),
            "`drain` async for each `x` in `xs` []."
        );
    }

    #[test]
    fn short_circuit_assignments_are_restated() {
        // `x &&= v` may not write at all and evaluates the place once. The
        // neutral `sets` relation cannot carry either fact, so the adapter
        // quotes the statement instead of claiming a law it would falsify.
        for (source, clause) in [
            (
                "opts.fs &&= { readdir: opts.fs.readdir };",
                "then `opts.fs &&= { readdir: opts.fs.readdir }`",
            ),
            (
                "opts.cwd ||= process.cwd();",
                "then `opts.cwd ||= process.cwd()`",
            ),
            ("opts.ignore ??= [];", "then `opts.ignore ??= []`"),
        ] {
            let (statement, rest) = next_statement(source).expect("a statement");
            assert!(rest.trim().is_empty(), "{source}");
            assert!(
                matches!(&statement, TsStatement::Statement(_)),
                "`{source}` is not a `sets`"
            );
            assert_eq!(
                statement_clause(&statement, true).expect("a clause"),
                vec![clause.to_string()],
                "{source}"
            );
        }
    }

    #[test]
    fn short_circuit_assignments_round_trip_raw_source() {
        let source = r#"export function logical(opts: any): any {
  opts.fs &&= {
    readdir: opts.fs.readdir,
    stat: opts.fs.stat
  };
  if (opts.debug) {
    opts.cwd ||= process.cwd();
  }
  opts.ignore ??= [];
  return opts;
}
"#;
        let explanation = explain_function(source, "logical").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(&spec, "export function logical(opts: any): any").expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn an_expanded_logical_assignment_is_not_compounded() {
        // The writer must not canonicalize `x = x && v` into `x &&= v`: that
        // spelling may skip the write, which the source did not do.
        let source = r#"export function keep(opts: any): any {
  opts.fs = opts.fs && 1;
  return opts;
}
"#;
        let explanation = explain_function(source, "keep").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(&spec, "export function keep(opts: any): any").expect("emit");
        assert_eq!(made.source, source);
    }

    #[test]
    fn a_restated_short_circuit_assignment_still_rebinds() {
        // A restated assignment is still an assignment: the binding it mutates
        // must be `let`, not `const`.
        let source = r#"export function rebind(opts: any): void {
  let fs = opts.fs;
  fs ??= {};
}
"#;
        let explanation = explain_function(source, "rebind").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &explanation).expect("project");
        let made = synthesize_spec(&spec, "export function rebind(opts: any): void").expect("emit");
        assert_eq!(made.source, source);
    }
}

#[cfg(test)]
mod closure_tests {
    use super::*;

    #[test]
    fn a_returned_closure_is_quoted() {
        let source = "const transform = toNumber => {\n  return value => toNumber === true ? Number(value) : String(value);\n};\n";
        let prose = explain_function(source, "transform").expect("explain");
        assert!(prose.contains("value =>"), "{prose}");
    }
}

#[cfg(test)]
mod locator_tests {
    use super::*;

    #[test]
    fn a_prefixed_fold_states_its_extra_bind() {
        // The tail may name a binding stated before the accumulator; the
        // writer must state it, or the tail is a ReferenceError.
        let sentence = "`scaled` binds `let t: number` to `0`; binds `let k: number` to `2`; for each `v` in `vs`, adds `v` to `t`; returns `t * k`.";
        let spec = rheo_reason::adapter::project_prose("x", sentence).expect("project");
        let made =
            synthesize_spec(&spec, "export function scaled(vs: number[]): number").expect("emit");
        assert!(made.source.contains("let k = 2"), "{}", made.source);
        assert!(made.source.contains("return t * k"), "{}", made.source);
    }

    #[test]
    fn a_fold_with_a_tail_keeps_its_tail() {
        // The reduction binds the accumulator and the tail is the value;
        // dropping the tail turned `sum * 2` into `sum`.
        let source = "export function doubled(vs: number[]): number {\n  let t = 0;\n  for (const v of vs) {\n    t += v;\n  }\n  return t * 2;\n}\n";
        let prose = explain_function(source, "doubled").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &prose).expect("project");
        let made =
            synthesize_spec(&spec, "export function doubled(vs: number[]): number").expect("emit");
        assert!(
            made.source.contains("const t = vs.reduce"),
            "{}",
            made.source
        );
        assert!(made.source.contains("return t *"), "{}", made.source);
    }

    #[test]
    fn a_place_accumulator_is_bracketed_and_reads_back() {
        // A subscript or a receiver field is not a name the fold law reads;
        // the bracketed body states its scope, and `sets` names the target
        // first (the accumulation verbs name the value first).
        for (source, name, clause) in [
            (
                "export function tally(values: string[]): Record<string, number> {\n  const counts: Record<string, number> = {};\n  for (const value of values) {\n    counts[value] = (counts[value] ?? 0) + 1;\n  }\n  return counts;\n}\n",
                "tally",
                "[sets `counts[value]` to `(counts[value] ?? 0) + 1`]",
            ),
            (
                "export class Cart {\n  total = 0;\n  addAll(values: number[]): number {\n    for (const value of values) {\n      this.total += value;\n    }\n    return this.total;\n  }\n}\n",
                "Cart.addAll",
                "[adds `value` to `this.total`]",
            ),
        ] {
            let text = explain_function(source, name).expect("place body");
            assert!(text.contains(clause), "{text}");
            // The name is not a clause: no empty clause before the loop.
            assert!(!text.contains("` ;"), "{text}");
        }
    }

    #[test]
    fn a_count_class_sentence_round_trips() {
        // The translator names a converted collection; the emitter appends
        // `.length`, and the reader must read that back as the same count.
        for sentence in [
            "returns the count of `text.trim().split(/\\s+/).filter(Boolean)`.",
            "returns the count of `text.split(/\\r?\\n/).filter((line, at, all) => at < all.length - 1 || line.length > 0)`.",
            "returns the count of `text.split(\"\").filter((ch) => /\\s/.test(ch))`.",
        ] {
            let spec = rheo_reason::adapter::project_prose("t", sentence).expect("project");
            let made = synthesize_spec(&spec, "export function countWords(text: string): number")
                .expect("emit");
            assert!(made.source.contains(".length"), "{}", made.source);
            let back = explain_slice(&made.source, "countWords").expect("read");
            let reread = rheo_reason::adapter::project_prose("t", &back).expect("project back");
            assert_eq!(spec.effects.len(), reread.effects.len(), "{back}");
            for (left, right) in spec.effects.iter().zip(&reread.effects) {
                assert_eq!(
                    (left.kind, &left.subject, &left.relation, &left.object),
                    (right.kind, &right.subject, &right.relation, &right.object),
                    "{back}"
                );
            }
        }
    }

    #[test]
    fn a_multiline_return_type_is_not_the_body() {
        // The first brace after the parameters opens the return type; the body
        // is the brace after it.
        let source = "export function digest(tasks: readonly Task[]): {\n  readonly counts: number;\n  readonly tags: string[];\n} {\n  const counts = group(tasks);\n  return { counts, tags: [] };\n}\n";
        let (start, end) = function_range(source, "digest").expect("range");
        let prose = explain_slice(&source[start..end], "digest").expect("explain");
        assert!(prose.contains("binds `counts`"), "{prose}");
        assert!(prose.contains("return"), "{prose}");
        assert!(!prose.contains("readonly tags"), "{prose}");
    }

    #[test]
    fn a_block_comment_with_a_backtick_does_not_close_the_body() {
        let source = "const f = () => {\n  /** ` */\n  return { x: 1 };\n};\n";
        let body = function_body(source, "f").expect("body");
        assert!(body.contains("return { x: 1 }"), "{body}");
    }

    #[test]
    fn an_arrow_object_expression_is_not_a_block() {
        let source = "const f = (x: number) => ({ value: x });\n";
        let prose = explain_function(source, "f").expect("explain");
        assert!(prose.contains("value: x"), "{prose}");
    }
}

#[cfg(test)]
mod do_form_tests {
    use super::*;

    #[test]
    fn a_do_while_keeps_its_condition_and_tail() {
        let source = "export function f(n: number): number {\n  let i = 0;\n  do {\n    i++;\n  } while (i < n);\n  return i;\n}\n";
        let prose = explain_function(source, "f").expect("explain");
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let made = synthesize_spec(&spec, "export function f(n: number): number").expect("emit");
        assert!(made.source.contains("while (i < n)"), "{}", made.source);
        assert!(made.source.contains("return i;"), "{}", made.source);
    }
}

#[cfg(test)]
mod loop_form_tests {
    use super::*;

    fn round_trip(source: &str) -> String {
        let prose = explain_function(source, "f").expect("explain");
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        synthesize_spec(&spec, "export function f(xs: string[]): void")
            .expect("emit")
            .source
    }

    #[test]
    fn a_property_write_is_not_a_local_rebinding() {
        assert!(assigned_here("state.globstar = true").is_empty());
        assert!(assigned_here("'a = b'").is_empty());
        assert_eq!(assigned_here("x = 1"), vec!["x"]);
    }

    #[test]
    fn a_declaration_file_has_signatures_not_bodies() {
        // A `.d.ts` spells signatures; there is no body to read or to refuse.
        assert!(declarations_only(
            "export declare function nanoid(size?: number): string;"
        ));
        assert!(declarations_only(
            r#"declare module "m" { function g(): void; }"#
        ));
        assert!(!declarations_only(
            "export function f(x: number): number {
  return x;
}
"
        ));
        assert!(!declarations_only("export const f = (x: number) => x;"));
    }

    #[test]
    fn a_reduction_keeps_the_binders_the_source_named() {
        // The sentence states the closure's own names, so the writer does not
        // rename `sum`/`x` to its default `(a, b)`.
        let source = "export function f(xs: number[]): number {\n  return xs.reduce((sum, x) => sum + x, 0);\n}\n";
        let prose = explain_function(source, "f").expect("explain");
        assert!(prose.contains("with binders `sum` and `x`"), "{prose}");
        assert!(round_trip(source).contains(".reduce((sum, x) => sum + x, 0)"));
        // The default pair is still the canonical spelling when the source has
        // no binders (a builtin reduction).
        let default = "export function f(xs: number[]): number {\n  return xs.reduce((a, b) => a + b, 0);\n}\n";
        assert!(round_trip(default).contains(".reduce((a, b) => a + b, 0)"));
        // Prose to code: the sentence's pair is the emitted closure's.
        let spec = rheo_reason::adapter::project_prose(
            "x",
            "`f` returns the sum of `xs` with binders `sum` and `x`.",
        )
        .expect("spec");
        let made = synthesize_spec(&spec, "export function f(xs: number[]): number").expect("emit");
        assert!(
            made.source.contains(".reduce((sum, x) => sum + x, 0)"),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_computed_accumulator_keeps_the_loop_form() {
        let source = "export function f(rows: string[][], index: number): number {\n  let sum = 0;\n  for (const row of rows) {\n    sum += Number(row[index] ?? 0);\n  }\n  return sum;\n}\n";
        let made = round_trip(source);
        assert!(made.contains("for (const row of rows)"), "{made}");
        assert!(!made.contains(".reduce("), "{made}");
    }

    #[test]
    fn an_assignment_keeps_its_operator() {
        let plain = "export function f(n: number): number {\n  let x = 0;\n  if (n > 0) {\n    x = x + n;\n  }\n  return x;\n}\n";
        assert!(round_trip(plain).contains("x = x + n"));
        let plus = "export function f(n: number): number {\n  let x = 0;\n  if (n > 0) {\n    x += n;\n  }\n  return x;\n}\n";
        assert!(round_trip(plus).contains("x += n"));
    }

    #[test]
    fn an_unmutated_let_for_of_keeps_its_declaration() {
        let source =
            "export function f(xs: string[]): void {\n  for (let x of xs) {\n    use(x);\n  }\n}\n";
        let made = round_trip(source);
        assert!(made.contains("for (let x of xs)"), "{made}");
    }

    #[test]
    fn a_loop_that_rebinds_its_pattern_is_let() {
        let source = "export function f(xs: string[]): void {\n  for (let x of xs) {\n    x = x + '!';\n  }\n}\n";
        let made = round_trip(source);
        assert!(made.contains("for (let x of xs)"), "{made}");
    }

    #[test]
    fn a_stated_average_is_a_total_reduction() {
        let spec = rheo_reason::spec::project_prose(
            "body",
            "returns the average of `values`, or `0` when there are none.",
        )
        .expect("average");
        let made =
            synthesize_spec(&spec, "export function f(values: number[]): number").expect("emit");
        assert!(
            made.source.contains(
                "values.length === 0 ? 0 : values.reduce((a, b) => a + b, 0) / values.length"
            ),
            "{}",
            made.source
        );
        let five = rheo_reason::spec::project_prose(
            "body",
            "returns the average of `values`, or `5` when there are none.",
        )
        .expect("average five");
        let made =
            synthesize_spec(&five, "export function f(values: number[]): number").expect("emit");
        assert!(
            made.source.contains("values.length === 0 ? 5 :"),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_predicate_filter_map_reduce_is_a_chain() {
        let spec = rheo_reason::spec::project_prose(
            "body",
            "keeps the `values` when `*value > 0` and maps each `value` to `value * 2` and returns the sum of them.",
        )
        .expect("spec");
        let made =
            synthesize_spec(&spec, "export function f(values: number[]): number").expect("emit");
        assert!(
            made.source.contains(
                "values.filter((value) => value > 0).map((value) => value * 2).reduce((a, b) => a + b, 0)"
            ),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_predicate_filter_is_a_closure() {
        let spec = rheo_reason::spec::project_prose(
            "body",
            "keeps the `values` when `value % 2 == 0` and returns the sum of them.",
        )
        .expect("spec");
        let made =
            synthesize_spec(&spec, "export function f(values: number[]): number").expect("emit");
        assert!(
            made.source
                .contains("values.filter((value) => value % 2 == 0).reduce((a, b) => a + b, 0)"),
            "{}",
            made.source
        );
        let negative = rheo_reason::spec::project_prose(
            "body",
            "keeps the `values` when `*value < 0` and returns the sum of them.",
        )
        .expect("spec");
        let made = synthesize_spec(&negative, "export function f(values: number[]): number")
            .expect("emit");
        assert!(
            made.source
                .contains("values.filter((value) => value < 0).reduce((a, b) => a + b, 0)"),
            "{}",
            made.source
        );
    }

    #[test]
    fn an_apostrophe_in_a_line_comment_does_not_open_a_string() {
        let source = "export function f(xs: string[]): number {\n  // don't stop here\n  /**\n   * doc\n   */\n  while (xs.length > 0) {\n    return 1;\n  }\n  return 2;\n}\n";
        let prose = explain_function(source, "f").expect("explain");
        assert!(prose.contains("while"), "{prose}");
    }

    #[test]
    fn a_semicolon_in_a_string_is_not_a_terminator() {
        assert!(normalize_body("if (next === ';') { continue; }").contains("';'"));
    }

    #[test]
    fn a_regex_quote_does_not_open_a_string() {
        let source = "export function f(input: string): boolean {\n  if (!/(^[*!]|[\\\"'])/.test(input)) {\n    return false;\n  }\n\n  /**\n   * Tokenize input\n   */\n\n  while (!done()) {\n    next();\n  }\n\n  return true;\n}\n";
        let prose = explain_function(source, "f").expect("explain");
        assert!(prose.contains("while"), "{prose}");
    }

    #[test]
    fn a_comment_before_a_loop_is_not_a_statement() {
        let source = "export function f(xs: string[]): number {\n  if (xs.length > 0) {\n    return 1;\n  }\n\n  /**\n   * Tokenize input until we reach end-of-string\n   */\n\n  while (!done()) {\n    next();\n  }\n\n  return 2;\n}\n";
        let prose = explain_function(source, "f").expect("explain");
        assert!(prose.contains("while"), "{prose}");
    }

    #[test]
    fn a_multi_declaration_index_loop_is_restated() {
        let source = "export function f(xs: string[]): void {\n  for (let i = 0, len = xs.length; i < len; i++) {\n    use(xs[i]);\n  }\n}\n";
        let prose = explain_function(source, "f").expect("explain");
        assert!(prose.contains("for (let i = 0, len = xs.length"), "{prose}");
    }

    #[test]
    fn a_brace_less_try_body_is_restated() {
        let source = "export function f(xs: string[]): void {\n  for (let i = 0; i < xs.length; i++) try {\n    use(xs[i]);\n  } catch (error) {\n    log(error);\n  }\n}\n";
        let prose = explain_function(source, "f").expect("explain");
        assert!(prose.contains("try {"), "{prose}");
        assert!(prose.contains("catch (error)"), "{prose}");
    }

    #[test]
    fn a_for_of_without_a_declaration_is_restated() {
        let source = "export function f(xs: string[], dir: string): void {\n  for (dir of xs) {\n    use(dir);\n  }\n}\n";
        let prose = explain_function(source, "f").expect("explain");
        assert!(prose.contains("then `for (dir of xs)"), "{prose}");
    }

    #[test]
    fn a_loop_that_only_reads_its_pattern_is_const() {
        let source = "export function f(xs: string[]): void {\n  for (const x of xs) {\n    use(x);\n  }\n}\n";
        let made = round_trip(source);
        assert!(made.contains("for (const x of xs)"), "{made}");
    }

    #[test]
    fn a_brace_less_indexed_assignment_body_is_the_loop() {
        // The body is one statement, not a brace block: an indexed write with
        // no `;` closes the callback. Its own end is the statement's end.
        let source = "export function f(xs: string[], out: string[]): void {\n  for (let i = 0; i < xs.length; i++) out[i] = xs[i]\n}\n";
        let prose = explain_function(source, "f").expect("explain");
        assert!(
            prose.contains("for (let i = 0; i < xs.length; i++) out[i] = xs[i]"),
            "{prose}"
        );
        let made = round_trip(source);
        assert!(
            made.contains("for (let i = 0; i < xs.length; i++) out[i] = xs[i];"),
            "{made}"
        );
    }

    #[test]
    fn an_assert_statement_is_a_value_call_even_with_a_short_word() {
        // `'L:'` and `'hi+…'` are strings whose first short word ends in `:`
        // or `+`; the next quote on the line is their own close, not a char
        // literal or a lifetime.
        let source = "export function f(path: string): void {\n  assert.equal(path, 'L:');\n  assert.strictEqual(path, 'hi+(@(!())))');\n}\n";
        let prose = explain_function(source, "f").expect("explain");
        assert!(prose.contains("assert.equal(path, 'L:')"), "{prose}");
        assert!(
            prose.contains("assert.strictEqual(path, 'hi+(@(!())))')"),
            "{prose}"
        );
    }
}

#[cfg(test)]
mod flat_form_tests {
    use super::*;

    #[test]
    fn a_flat_guarded_append_stays_flat() {
        let spec =
            rheo_reason::adapter::project_prose("x", "`f` when `c`, then appends `v` to `xs`.")
                .expect("project");
        let made = synthesize_spec(&spec, "export function f(xs: string[], c: boolean): void")
            .expect("emit");
        assert!(
            made.source.contains("if (c) xs.push(v);"),
            "{}",
            made.source
        );
    }

    #[test]
    fn a_flat_guarded_branch_stays_flat() {
        let source = "export function f(c: boolean): void {\n  if (c) a();\n  else b();\n}\n";
        let prose = explain_function(source, "f").expect("explain");
        let spec = rheo_reason::adapter::project_prose("x", &prose).expect("project");
        let made = synthesize_spec(&spec, "export function f(c: boolean): void").expect("emit");
        assert!(made.source.contains("if (c) a();"), "{}", made.source);
        assert!(made.source.contains("else b();"), "{}", made.source);
    }
}

#[cfg(test)]
mod fence_tests {
    use super::*;

    #[test]
    fn a_template_literal_in_a_render_keeps_its_delimiters() {
        // The sentence fences the value with two backticks because the value
        // itself is a template literal. The inverse must strip one matching
        // run, not every tick.
        let source = "function colorRules(colorMap: readonly string[]): string {\n\treturn colorMap.map((color, index) => `a${index}-${color}`).join('\\n');\n}\n";
        let prose = explain_function(source, "colorRules").expect("explain");
        assert!(prose.contains("`` `a${index}-${color}` ``"), "{prose}");
        let spec = rheo_reason::adapter::project_prose("body", &prose).expect("project");
        let made = synthesize_spec_in(
            &spec,
            "function colorRules(colorMap: readonly string[]): string",
            false,
        )
        .expect("emit");
        assert!(
            made.source.contains("=> `a${index}-${color}`"),
            "{}",
            made.source
        );
    }
}

#[cfg(test)]
mod arrow_tests {
    use super::*;

    #[test]
    fn a_multiline_expression_arrow_refuses_by_name() {
        let spec = rheo_reason::adapter::project_prose("body", "`f` returns `x > 0 ?\n  1 : 0`.")
            .expect("spec");
        let error = synthesize_spec_in(&spec, "const f = (x: number) =>", true)
            .expect_err("a multi-line expression arrow has no stated spelling");
        assert!(error.contains("multi-line body"), "{error}");
    }

    #[test]
    fn a_single_expression_arrow_is_exact() {
        let source = "const f = (x: number) => x > 0 ? 1 : 0;\n";
        let prose = explain_function(source, "f").expect("explain");
        let spec = rheo_reason::adapter::project_prose("body", &prose).expect("project");
        let (start, end) = function_range(source, "f").expect("range");
        let slice = &source[start..end];
        let header = function_header(slice).expect("header");
        let made = synthesize_spec_in(&spec, &header, arrow_expression(slice)).expect("synth");
        assert_eq!(made.source, source);
    }
}

#[cfg(test)]
mod binder_tests {
    use super::*;

    #[test]
    fn a_destructuring_map_binder_is_refused_by_name() {
        let spec =
            rheo_reason::adapter::project_prose("t", "maps each `a, b` in `pairs` to `a + b`.")
                .expect("spec");
        let error = synthesize_spec_in(
            &spec,
            "export function total(pairs: [number, number][]): number",
            false,
        )
        .expect_err("a Python tuple binder is not a TypeScript closure pattern");
        assert!(error.contains("destructuring map binder"), "{error}");
    }
}

#[cfg(test)]
mod reduction_tail_tests {
    use super::*;

    #[test]
    fn a_class_method_ending_in_a_count_is_byte_exact() {
        let source = "export class Store {\n  async load(url: string): Promise<number> {\n    const res = await fetch(url);\n    const data = (await res.json()) as Item[];\n    data.forEach((item) => this.add(item));\n    return data.length;\n  }\n}\n";
        let (start, end) = function_range(source, "Store.load").expect("range");
        let slice = &source[start..end];
        let header = function_header(slice).expect("header");
        let prose = explain_function(source, "Store.load").expect("explain");
        // The reader states a reduction clause, not a quoted phrase.
        assert!(prose.ends_with("returns the count of `data`."), "{prose}");
        let spec = rheo_reason::adapter::project_prose("body", &prose).expect("project");
        let made = synthesize_spec_in(&spec, &header, false)
            .expect("emit")
            .in_unit(indent_unit(source));
        assert_eq!(
            normalize_body(&made.source),
            normalize_body(slice),
            "{}",
            made.source
        );
        // The count is the collection's own length, not a quoted sentence.
        assert!(
            made.source.contains("return data.length;"),
            "{}",
            made.source
        );
        // And the body it wrote reads back to the same sentence.
        let wrapped = format!("export class Store {{\n{}\n}}\n", made.source);
        let again = explain_function(&wrapped, "Store.load").expect("re-explain");
        assert_eq!(again, prose);
    }
}

#[cfg(test)]
mod reduce_chain_tests {
    use super::*;

    /// A generated filter→map→reduce must read back to the same mechanism, or
    /// `request_loop`'s certificate fails. The clause may be written without
    /// fences: the translator fences the declared grammar.
    #[test]
    fn a_filtered_mapped_reduction_reads_back_to_its_mechanism() {
        let request = "add a function named totalItems(expenses: Expense[]): number that keeps each expense in expenses when expense.amount > 0 and maps each expense to expense.amount and returns the sum of them";
        let (made, _, _) = request_loop(request).expect("generate");
        assert!(
            made.source
                .contains("expenses.filter((expense) => expense.amount > 0).map((expense) => expense.amount).reduce((a, b) => a + b, 0)"),
            "{}",
            made.source
        );
        let prose = explain_function(&made.source, "totalItems").expect("read back");
        assert!(
            prose.contains("keeps each `expense` in `expenses` when `expense.amount > 0` and maps each `expense` to `expense.amount` and returns the sum of them"),
            "{prose}"
        );
    }
    #[test]
    fn a_guarded_value_emits_the_braced_early_return_chain() {
        let source = "export function sign(x: number): number {\n  if (x < 0) {\n    return -1;\n  }\n  return 1;\n}\n";
        let prose = explain_function(source, "sign").expect("explain");
        let spec = rheo_reason::adapter::project_prose("t", &prose).expect("spec");
        let made = synthesize_spec(&spec, "export function sign(x: number): number").expect("emit");
        assert_eq!(
            normalize_body(&made.source),
            normalize_body(source),
            "{}",
            made.source
        );
    }
}

#[cfg(test)]
mod comparison_surface_tests {
    use super::{
        call_site, entry_point, explain_function, function_names, function_range, name_collisions,
        normalize_body, synthesize_spec,
    };

    #[test]
    fn a_strict_comparison_re_emits_its_operator() {
        for (name, surface) in [("eqOne", "==="), ("neOne", "!==")] {
            let source = format!(
                "export function {name}(n: number): number {{\n  if (n {surface} 1) {{\n    return 10;\n  }}\n  return 0;\n}}\n"
            );
            let prose = explain_function(&source, name).expect("explain");
            assert!(prose.contains(&format!("`n {surface} 1`")), "{prose}");
            let spec = rheo_reason::adapter::project_prose("t", &prose).expect("project");
            let guard = spec
                .effects
                .iter()
                .find(|effect| effect.kind == "guard")
                .unwrap_or_else(|| panic!("no guard in {prose}"));
            assert_eq!(guard.form, surface, "{prose}");
            let header = format!("export function {name}(n: number): number");
            let made = synthesize_spec(&spec, &header).expect("emit");
            assert_eq!(
                normalize_body(&made.source),
                normalize_body(&source),
                "{prose}"
            );
            // The operator survives in the emitted text, not just the spec.
            assert!(
                made.source.contains(&format!("n {surface} 1")),
                "{}",
                made.source
            );
        }
    }

    #[test]
    fn a_callable_is_named_by_its_binding_site_and_round_trips() {
        let source = "import test from \"node:test\";\n\ntest(\"label\", () => {\n  assert.equal(label(\"a\"), \"first\");\n});\n";
        assert_eq!(function_names(source), vec!["test(\"label\")".to_string()]);
        assert_eq!(
            explain_function(source, "test(\"label\")").expect("body"),
            "`test(\"label\")` then `assert.equal(label(\"a\"), \"first\")`."
        );
        let (start, end) = function_range(source, "test(\"label\")").expect("range");
        // The span is the whole call, so the writer owns the arguments too.
        assert_eq!(
            &source[start..end],
            "test(\"label\", () => {\n  assert.equal(label(\"a\"), \"first\");\n})"
        );
        let site = call_site(source, "test(\"label\")").expect("site");
        let prose = explain_function(source, "test(\"label\")").expect("body");
        let spec = rheo_reason::adapter::project_prose("t", &prose).expect("spec");
        let made = site.synthesize(&spec, source).expect("emit");
        assert_eq!(
            normalize_body(&made.source),
            normalize_body(&source[start..end])
        );
        assert!(
            made.source.starts_with("test(\"label\", "),
            "{}",
            made.source
        );
        assert!(made.source.ends_with("})"), "{}", made.source);
        assert_eq!(
            &made.source[..],
            &source[start..end],
            "the call is not rewritten"
        );
    }

    #[test]
    fn a_repeated_label_is_line_qualified_and_a_bare_name_refuses() {
        let source =
            "test(\"same\", () => {\n  one();\n});\n\ntest(\"same\", () => {\n  two();\n});\n";
        assert_eq!(
            function_names(source),
            vec![
                "test(\"same\")@1".to_string(),
                "test(\"same\")@5".to_string()
            ]
        );
        let refusal = explain_function(source, "test(\"same\")").expect_err("ambiguous");
        assert!(refusal.contains("ambiguous"), "{refusal}");
        assert!(
            refusal.contains("@1") && refusal.contains("@5"),
            "{refusal}"
        );
        assert_ne!(
            explain_function(source, "test(\"same\")@1").expect("first"),
            explain_function(source, "test(\"same\")@5").expect("second")
        );
    }

    #[test]
    fn a_callable_is_an_entry_point() {
        let source = "test(\"x\", () => {\n  one();\n});\n";
        assert!(entry_point(source, "test(\"x\")"));
    }

    #[test]
    fn a_namespace_object_binds_its_callables() {
        // `export const Utils = { show() {}, hide: () => {} }` is a set of
        // callables with one owner; a data property is not a body.
        let source = "export const Utils = {\n  show() {\n    one();\n  },\n  hide: () => {\n    two();\n  },\n  data: 3,\n};\n";
        assert_eq!(
            function_names(source),
            vec!["Utils.show".to_string(), "Utils.hide".to_string()]
        );
        assert_eq!(
            explain_function(source, "Utils.show").expect("method"),
            "`Utils.show` then `one()`."
        );
        assert!(explain_function(source, "Utils.data").is_err());
    }

    #[test]
    fn a_repeated_declaration_keeps_its_bare_name() {
        // Only a callable is line-qualified; `f@3` is not a declaration name.
        let source = "function f() {\n  one();\n}\n\nfunction f() {\n  two();\n}\n";
        assert_eq!(function_names(source), vec!["f".to_string()]);
        assert_eq!(
            explain_function(source, "f").expect("first"),
            "`f` then `one()`."
        );
    }

    #[test]
    fn a_same_line_repeat_is_named_not_bound() {
        let source = "test(\"x\", () => { one(); }); test(\"x\", () => { two(); });\n";
        assert!(function_names(source).is_empty());
        let collisions = name_collisions(source);
        assert_eq!(collisions.len(), 1, "{collisions:?}");
        assert_eq!(collisions[0].0, "test(\"x\")@1");
    }

    #[test]
    fn a_nested_describe_names_both_ranks_and_keeps_the_group_call() {
        let source = "describe(\"group\", () => {\n  test(\"first\", () => {\n    one();\n  });\n  test(\"second\", () => {\n    two();\n  });\n});\n";
        assert_eq!(
            function_names(source),
            vec![
                "describe(\"group\")".to_string(),
                "test(\"first\")".to_string(),
                "test(\"second\")".to_string()
            ]
        );
        assert_eq!(
            explain_function(source, "describe(\"group\")").expect("group"),
            "`describe(\"group\")` then `test(\"first\", () => {\n    one();\n  })`; then `test(\"second\", () => {\n    two();\n  })`."
        );
        // The group's own call is the writer's: its arguments are preserved.
        let site = call_site(source, "describe(\"group\")").expect("site");
        let prose = explain_function(source, "describe(\"group\")").expect("group");
        let spec = rheo_reason::adapter::project_prose("t", &prose).expect("spec");
        let made = site.synthesize(&spec, source).expect("emit");
        assert!(
            made.source.contains("test(\"first\", () => {"),
            "{}",
            made.source
        );
        assert!(made.source.ends_with("})"), "{}", made.source);
    }

    #[test]
    fn a_callback_without_a_label_is_not_a_body() {
        let source = "export function doubles(xs: number[]): number[] {\n  return xs.map((x) => x * 2);\n}\n";
        assert_eq!(function_names(source), vec!["doubles".to_string()]);
        assert!(call_site(source, "map").is_none());
        assert!(call_site(source, "xs.map").is_none());
    }

    #[test]
    fn a_localized_syntax_gap_does_not_erase_the_clean_bodies() {
        // A real package's store file put an inline import type in one
        // parameter; the whole 1690-line class was unread. The gap is named,
        // and its clean siblings still read.
        let source = r#"export function broken(x: number): number {
  return (;
}
export function clean(x: number): number {
  return x + 1;
}
"#;
        let names = function_names(source);
        assert_eq!(names, ["clean"]);
        let reason = explain_function(source, "broken").expect_err("syntax gap");
        assert!(reason.contains("syntax error at 2:"), "{reason}");
        let unread = crate::unread_names(source);
        assert!(
            unread
                .iter()
                .any(|(name, why)| name == "broken" && why.contains("syntax error")),
            "{unread:?}"
        );
        let text = explain_function(source, "clean").expect("clean sibling");
        assert!(text.contains("x + 1"), "{text}");
    }
    #[test]
    fn a_callables_label_keeps_the_sources_quotes() {
        let source = "bench.add('rndm', () => {\n  return rndm();\n});\n";
        assert_eq!(
            function_names(source),
            vec!["bench.add('rndm')".to_string()]
        );
        assert_eq!(
            explain_function(source, "bench.add('rndm')").expect("body"),
            "`bench.add('rndm')` returns `rndm()`."
        );
    }
}

#[cfg(test)]
mod argmin_tests {
    use super::ts_expression;

    fn index_body() -> rheo_reason::adapter::Body {
        use rheo_reason::adapter::*;
        Body::ArgMin {
            transform: Transform {
                collection: "times".to_string(),
                filter: None,
                map: None,
                map_ref: false,
                fallible: false,
                copied: false,
                cloned: false,
                prefix: Vec::new(),
                binders: None,
            },
            key: ("sample".to_string(), "(sample - time).abs()".to_string()),
            target: ArgTarget::Index,
            tie: Tie::First,
            order: KeyOrder::Partial(KeyDomain::BelowPosInf),
            no_winner: NoWinner::FirstIndex,
        }
    }

    fn last_tie_body() -> rheo_reason::adapter::Body {
        let mut body = index_body();
        if let rheo_reason::adapter::Body::ArgMin { tie, .. } = &mut body {
            *tie = rheo_reason::adapter::Tie::Last;
        }
        body
    }

    #[test]
    fn an_inferred_argmin_binds_the_key_parameter() {
        let sentence = "returns the index of the `sample` in `times` with the smallest `(sample - time).abs()` while ignoring a key that is not below positive infinity or `0`";
        let spec = rheo_reason::adapter::project_prose("at", sentence).expect("spec");
        let header = super::inferred_header("at", &spec).expect("header");
        assert!(header.contains("times: number[]"), "{header}");
        assert!(header.contains("time: number"), "{header}");
    }

    #[test]
    fn a_typescript_argmin_is_a_null_safe_reduce() {
        let expression = ts_expression(&index_body()).expect("argmin");
        assert!(
            expression.contains("reduce<{ index: number; d: number } | null>"),
            "{expression}"
        );
        assert!(expression.contains("d < Infinity"), "{expression}");
        assert!(
            expression.contains("Math.abs(sample - time)"),
            "{expression}"
        );
        assert!(expression.contains(")?.index ?? 0"), "{expression}");
        assert!(ts_expression(&last_tie_body()).is_err());
    }
}
