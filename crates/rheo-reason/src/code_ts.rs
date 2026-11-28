//! TypeScript code → prose for the same declared shapes as `code_prose`.
//!
//! The sentences are shared; only the syntax is TypeScript. A body outside
//! the shapes refuses with a name. This is an adapter, not a second law: the
//! reduction, filter, map, early return, and accumulator loop mean the same
//! thing in `sumOf` and `sum_of`.

use crate::code_prose::strip_comments;

/// Explain the free function `name` in `source` (a `.ts`/`.js` file).
pub fn explain_function(source: &str, name: &str) -> Result<String, String> {
    let body = function_body(source, name)?;
    let body = strip_block_comments(&strip_comments(body));
    if body.contains('`') {
        return Err("a body with a backtick cannot be quoted".to_string());
    }
    explain_body(name, &body)
}

/// The body between the outer braces of `function name(…) { … }`.
fn function_body<'a>(source: &'a str, name: &str) -> Result<&'a str, String> {
    let needle = format!("function {name}");
    let at = source
        .find(&needle)
        .ok_or_else(|| format!("no function `{name}` in the file"))?;
    let after = &source[at + needle.len()..];
    let after = after.trim_start();
    let open = after.find('{').ok_or("no body")?;
    let close = matching(after, open, '{', '}').ok_or("unbalanced body")?;
    Ok(after[open + 1..close].trim())
}

fn explain_body(name: &str, body: &str) -> Result<String, String> {
    let mut rest = body.trim();
    let mut bindings = Vec::new();
    while let Some(after) = rest
        .strip_prefix("let ")
        .or_else(|| rest.strip_prefix("const "))
    {
        let (binding, tail) = leading_binding(after)?;
        bindings.push(binding);
        rest = tail.trim_start();
    }
    if !bindings.is_empty() {
        return explain_bound(name, &bindings, rest);
    }
    explain_after(name, rest)
}

fn explain_after(name: &str, body: &str) -> Result<String, String> {
    if body.starts_with("if ") {
        return guard(name, body);
    }
    if body.starts_with("for ") {
        return loop_tail(name, "", body);
    }
    if let Some(expr) = body.strip_prefix("return ") {
        return expression(name, expr.trim().trim_end_matches(';').trim());
    }
    Err("a TypeScript body is outside the declared shapes".to_string())
}

fn explain_bound(name: &str, bindings: &[(String, String)], rest: &str) -> Result<String, String> {
    let prefix = bindings
        .iter()
        .map(|(binding, value)| format!("binds `{binding}` to `{value}`"))
        .collect::<Vec<_>>()
        .join("; ");
    if rest.starts_with("for ") {
        return loop_tail(name, &prefix, rest);
    }
    if let Some(expr) = rest.strip_prefix("return ") {
        return Ok(format!(
            "`{name}` {prefix}; returns `{}`.",
            flat(expr.trim().trim_end_matches(';'))
        ));
    }
    Err("a TypeScript binding body is outside the declared shapes".to_string())
}

/// `let name[: Type] = value;` at the body's start.
fn leading_binding(after: &str) -> Result<((String, String), &str), String> {
    let eq = after
        .find(" = ")
        .ok_or_else(|| "a binding has no `=`".to_string())?;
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
    let semi = top_level(tail, ';').ok_or_else(|| "a binding has no `;`".to_string())?;
    let value = flat(tail[..semi].trim());
    Ok(((name.to_string(), value), &tail[semi + 1..]))
}

/// `for (const x of xs) { acc += v; } return acc;`
fn loop_tail(name: &str, prefix: &str, body: &str) -> Result<String, String> {
    let after = body
        .strip_prefix("for ")
        .ok_or("not a for loop")?
        .trim_start();
    let (header, rest) = parens(after)?;
    let (pattern, iter) = header.split_once(" of ").ok_or("a for loop needs ` of `")?;
    let pattern = pattern
        .trim()
        .strip_prefix("const ")
        .or_else(|| pattern.trim().strip_prefix("let "))
        .unwrap_or(pattern.trim())
        .trim();
    let iter = flat(iter.trim());
    let rest = rest.trim_start();
    let open = rest.find('{').ok_or("no loop body")?;
    let close = matching(rest, open, '{', '}').ok_or("unbalanced loop body")?;
    let statement = rest[open + 1..close].trim().trim_end_matches(';').trim();
    let (verb, target, value) = loop_statement(statement)?;
    let tail = rest[close + 1..].trim();
    let ret = tail
        .strip_prefix("return ")
        .ok_or("a loop needs a returned accumulator")?
        .trim()
        .trim_end_matches(';')
        .trim();
    Ok(crate::prose::loop_sentence(crate::prose::Loop {
        name,
        prefix,
        pattern,
        iter: &iter,
        verb,
        target: &target,
        value: &value,
        tail: &flat(ret),
    }))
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
    if let Some((target, value)) = statement
        .strip_suffix(')')
        .and_then(|body| body.split_once(".push("))
    {
        return Ok(("appends", target.trim().to_string(), flat(value.trim())));
    }
    if let Some((target, value)) = statement.split_once(" = ") {
        return Ok(("sets", target.trim().to_string(), flat(value.trim())));
    }
    Err("a loop statement is not an accumulator update".to_string())
}

/// `if (cond) { return a; } return b;`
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
    let returned = returned
        .strip_prefix("return ")
        .ok_or("a branch does not return")?
        .trim()
        .trim_end_matches(';')
        .trim();
    let otherwise = tail
        .strip_prefix("return ")
        .ok_or("a conditional needs a returned tail")?
        .trim()
        .trim_end_matches(';')
        .trim();
    Ok(crate::prose::guard_sentence(
        name,
        &flat(&condition),
        &flat(returned),
        &flat(otherwise),
    ))
}

/// A returned expression: reduction, filter, map, composition, or arithmetic.
fn expression(name: &str, expr: &str) -> Result<String, String> {
    let expr = flat(expr);
    if let Some((base, op, init)) = reduction(&expr) {
        let noun = match op.as_str() {
            "+" if init == "0" => "sum",
            "*" if init == "1" => "product",
            _ => return Err("a reduction is not a declared mechanism".to_string()),
        };
        return Ok(crate::prose::reduce_sentence(name, noun, &base));
    }
    if let Some(transform) = transforms(&expr) {
        let base = flat(&transform.base);
        return Ok(match transform.map {
            Some((param, value)) => crate::prose::composition_sentence(
                name,
                &base,
                &transform.predicate,
                &param,
                &value,
            ),
            None => crate::prose::filter_sentence(name, &base, &transform.predicate),
        });
    }
    if let Some((base, param, value)) = map_only(&expr) {
        return Ok(crate::prose::map_sentence(
            name,
            &flat(&base),
            &param,
            &value,
        ));
    }
    if let Some(base) = expr.strip_suffix(".length").filter(|base| simple(base)) {
        return Ok(crate::prose::reduce_sentence(name, "count", base));
    }
    if let [left, op, right] = expr.split(' ').collect::<Vec<_>>().as_slice()
        && matches!(*op, "+" | "-" | "*" | "/")
        && simple(left)
        && simple(right)
        && left != right
    {
        return Ok(crate::prose::arithmetic_sentence(name, left, op, right));
    }
    Err("a TypeScript expression is outside the declared mechanisms".to_string())
}

/// `base.reduce((a, b) => a + b, 0)`
fn reduction(expr: &str) -> Option<(String, String, String)> {
    let at = expr.find(".reduce(")?;
    let base = expr[..at].trim();
    if !simple(base) {
        return None;
    }
    let inside = group_at(expr, at + ".reduce".len())?;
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
    Some((base.to_string(), op.to_string(), init.to_string()))
}

/// A filter, with an optional map, over one collection.
struct Transform {
    base: String,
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
        predicate: pred,
        map,
    })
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
    Some((param.to_string(), flat(&body)))
}

fn simple(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        && !text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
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
    for (index, ch) in text.char_indices() {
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
            _ if ch == open_ch => depth += 1,
            _ if ch == close_ch => {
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

/// Remove `/* … */` outside strings.
fn strip_block_comments(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    let mut string = None;
    while let Some(ch) = chars.next() {
        if let Some(open) = string {
            out.push(ch);
            if ch == open {
                string = None;
            }
            continue;
        }
        if matches!(ch, '"' | '\'' | '`') {
            string = Some(ch);
            out.push(ch);
            continue;
        }
        if ch == '/' && chars.peek() == Some(&'*') {
            chars.next();
            while let Some(ch) = chars.next() {
                if ch == '*' && chars.peek() == Some(&'/') {
                    chars.next();
                    break;
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

/// A TypeScript function synthesized from the same `Spec` as Rust.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedTs {
    pub source: String,
    pub name: String,
    pub body: String,
}

/// Synthesize a TypeScript function from a prose request. The mechanism parse
/// is `spec::project_request`; only the emission is TypeScript. A mechanism
/// the adapter does not emit refuses by name.
pub fn synthesize(request: &str) -> Result<GeneratedTs, String> {
    // A build request (`add a function named X that …`) or an update request
    // (`update function X in <file> to …`); the mechanism is the same.
    let (name, spec) = match crate::spec::project_request("request", request) {
        Ok(parts) => parts,
        Err(original) => match update_parts(request) {
            Some((name, clause)) => {
                let clause = crate::spec::normalize_mechanism(&clause);
                let spec = crate::spec::project_prose("request", &clause)?;
                (name, spec)
            }
            None => return Err(original),
        },
    };
    if let Some(compute) = spec.effects.iter().find(|effect| effect.kind == "compute") {
        if spec.effects.len() != 1 {
            return Err("a compute request carries one expression".to_string());
        }
        let (a, op, b) = (&compute.subject, &compute.relation, &compute.object);
        if !identifier(a) || !identifier(b) || !matches!(op.as_str(), "+" | "-" | "*" | "/") {
            return Err("a compute request needs two parameters and one operator".to_string());
        }
        let body = format!("{a} {op} {b}");
        return Ok(GeneratedTs {
            source: format!(
                "export function {name}({a}: number, {b}: number): number {{\n  return {body};\n}}\n"
            ),
            name,
            body,
        });
    }
    let reduce = spec.effects.iter().find(|effect| effect.kind == "reduce");
    let filter = spec.effects.iter().find(|effect| effect.kind == "filter");
    let map = spec.effects.iter().find(|effect| effect.kind == "map");
    if reduce.is_none() && filter.is_none() && map.is_none() {
        return Err(format!(
            "a TypeScript synthesis does not declare `{}`",
            spec.effects
                .first()
                .map(|effect| effect.kind)
                .unwrap_or("nothing")
        ));
    }
    let collection = reduce
        .or(filter)
        .or(map)
        .map(|effect| effect.subject.as_str())
        .unwrap_or("");
    if !identifier(collection) {
        return Err("the collection is not a parameter name".to_string());
    }
    let mut body = collection.to_string();
    if let Some(filter) = filter {
        let op = match filter.relation.as_str() {
            "gt" => ">",
            "lt" => "<",
            _ => return Err("a TypeScript filter takes `gt` or `lt`".to_string()),
        };
        if !number_or_name(&filter.object) {
            return Err("a filter threshold is not a literal or a parameter".to_string());
        }
        body.push_str(&format!(".filter((x) => x {op} {})", filter.object));
    }
    if let Some(map) = map {
        if !identifier(&map.relation) || !expression_text(&map.object) {
            return Err("a map needs a parameter and an expression".to_string());
        }
        body.push_str(&format!(".map(({}) => {})", map.relation, map.object));
    }
    let ret = if let Some(reduce) = reduce {
        let (op, init) = match reduce.relation.as_str() {
            "sum" => ("+", "0"),
            "product" => ("*", "1"),
            other => return Err(format!("a TypeScript reduction `{other}` is not declared")),
        };
        body.push_str(&format!(".reduce((a, b) => a {op} b, {init})"));
        "number"
    } else {
        "number[]"
    };
    Ok(GeneratedTs {
        source: format!(
            "export function {name}({collection}: number[]): {ret} {{\n  return {body};\n}}\n"
        ),
        name,
        body,
    })
}

/// `update function <name> in <file> to <mechanism>`; the name keeps case.
fn update_parts(request: &str) -> Option<(String, String)> {
    let lowered = request.trim().to_lowercase();
    let rest = lowered.strip_prefix("update function ")?;
    let (head, clause) = rest.split_once(" to ")?;
    let name_end = head.find(" in ").unwrap_or(head.len());
    let name = request
        .trim()
        .get("update function ".len().."update function ".len() + name_end)?
        .trim();
    if !identifier(name) {
        return None;
    }
    Some((name.to_string(), clause.to_string()))
}

/// The byte range of `export function <name>(…) { … }` (the `export` included).
pub fn function_range(source: &str, name: &str) -> Option<(usize, usize)> {
    let needle = format!("function {name}");
    let at = source.find(&needle)?;
    let start = if source[..at].ends_with("export ") {
        at - "export ".len()
    } else {
        at
    };
    let open = source[at..].find('{')? + at;
    let close = matching(source, open, '{', '}')?;
    Some((start, close + 1))
}

fn identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        && !text.chars().next().is_some_and(|ch| ch.is_ascii_digit())
}

fn number_or_name(text: &str) -> bool {
    !text.is_empty()
        && (text
            .chars()
            .all(|ch| ch.is_ascii_digit() || ch == '.' || ch == '-')
            || identifier(text))
}

fn expression_text(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|ch| {
            ch.is_ascii_alphanumeric()
                || matches!(ch, '_' | ' ' | '+' | '-' | '*' | '/' | '(' | ')' | '.')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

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
            "`sumOf` binds `total` to `0`; for each `value` in `values`, adds `value` to `total`; returns `total`."
        );
    }

    #[test]
    fn a_typescript_product_loop_and_map_explain() {
        assert_eq!(
            explain_function(SAMPLE, "productOf").expect("product"),
            "`productOf` binds `total` to `1`; for each `value` in `values`, multiplies `total` by `value`; returns `total`."
        );
        assert_eq!(
            explain_function(SAMPLE, "doubled").expect("map"),
            "`doubled` maps each `value` in `values` to `value * 2`."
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
    fn a_typescript_filter_and_guard_explain() {
        assert_eq!(
            explain_function(SAMPLE, "positives").expect("filter"),
            "`positives` keeps the `values` when `value > 0`."
        );
        assert_eq!(
            explain_function(SAMPLE, "sign").expect("guard"),
            "`sign` returns `-1` when `x < 0`; otherwise `1`."
        );
    }
}
