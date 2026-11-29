//! The Rust emitter: `Body` and `Stmt` to Rust source and its derived tests.
//!
//! Moved verbatim out of `spec.rs` so a language is a module, not a branch in
//! the projector. The laws live in `synth_body`; this file only spells them.

use crate::code_eval::Value;
use crate::spec::{Generated, Spec};
use std::collections::BTreeMap;

pub(crate) fn synth_rust_body(
    body: &crate::synth_body::Body,
    signature: Option<&str>,
) -> Result<Generated, String> {
    use crate::synth_body::{Body, Reduction};
    match body {
        Body::Quantify {
            any,
            pattern,
            iter,
            condition,
        } => {
            let signature = signature
                .ok_or("a quantified body needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let verb = if *any { "any" } else { "all" };
            let body = format!("{iter}.iter().{verb}(|{pattern}| {condition})");
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Quote { value } => {
            let signature =
                signature.ok_or("a quoted value needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            Ok(Generated {
                source: function_source(signature, value),
                name,
                body: value.clone(),
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Sequence { stmts, tail } => {
            let signature =
                signature.ok_or("a statement body needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            // A function that declares no return type returns `()`: its final
            // expression is a statement, and the source writes the semicolon.
            let unit = !signature.contains("->");
            let mut text = rust_sequence(stmts, 0)?;
            if let Some(tail) = tail {
                text.push_str(tail);
                if unit && !tail.trim_end().ends_with([';', '}']) {
                    text.push(';');
                }
            } else {
                text = text.trim_end().to_string();
            }
            Ok(Generated {
                source: function_source(signature, &text),
                name,
                body: text,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        // The loop continuation's tail is the source language's code; only
        // that language's adapter may emit it.
        Body::LoopThen { .. } => Err(
            "a loop continuation has a quoted tail; the Rust emitter is not declared".to_string(),
        ),
        Body::Restate { steps, tail } => {
            let signature =
                signature.ok_or("a binding body needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let mut body = String::new();
            for (binding, value) in steps {
                body.push_str(&format!("let {binding} = {value};\n"));
            }
            body.push_str(tail);
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Guards { arms, otherwise } => {
            let signature =
                signature.ok_or("a guard chain needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let ret = signature
                .rsplit_once("->")
                .map(|(_, ret)| ret.trim().to_string())
                .ok_or("a guard chain needs an integer or boolean return type")?;
            let boolean_chain = arms
                .iter()
                .map(|(_, outcome)| outcome.trim())
                .chain(std::iter::once(otherwise.trim()))
                .all(|outcome| matches!(outcome, "true" | "false"));
            // A chain whose outcomes are quoted spans is a span projection: the
            // declared return type is the signature's, and the compiler checks
            // it. Only a literal chain goes through the integer/bool law below.
            let literal_chain = arms
                .iter()
                .map(|(_, outcome)| outcome.trim())
                .chain(std::iter::once(otherwise.trim()))
                .all(|outcome| {
                    outcome.parse::<i64>().is_ok() || matches!(outcome, "true" | "false")
                });
            if !literal_chain && !integer_type(&ret) && ret != "bool" {
                let mut body = String::new();
                for (condition, outcome) in arms {
                    body.push_str(&format!(
                        "if {condition} {{
        return {outcome};
    }}
    "
                    ));
                }
                body.push_str(otherwise.trim());
                return Ok(Generated {
                    source: function_source(signature, &body),
                    name,
                    body,
                    params: Vec::new(),
                    sample: Vec::new(),
                    expected: false,
                });
            }
            if !integer_type(&ret) && !(ret == "bool" && boolean_chain) {
                return Err(format!(
                    "a guard chain returns `{ret}`, not an integer type or `bool`"
                ));
            }
            let declared = declared_params(signature);
            for (condition, outcome) in arms
                .iter()
                .map(|(condition, outcome)| (condition, outcome))
                .chain(std::iter::once((&String::new(), otherwise)))
            {
                for token in condition
                    .split_whitespace()
                    .chain(outcome.split_whitespace())
                {
                    let token =
                        token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
                    if token.is_empty()
                        || token.chars().all(|ch| ch.is_ascii_digit())
                        || matches!(token, "true" | "false")
                    {
                        continue;
                    }
                    if !declared.iter().any(|param| param == token) {
                        return Err(format!(
                            "the chain uses `{token}`, which the signature does not declare"
                        ));
                    }
                }
            }
            let mut body = String::new();
            for (at, (condition, outcome)) in arms.iter().enumerate() {
                let outcome = chain_outcome_text(outcome)?;
                let branch = if at == 0 { "if" } else { "} else if" };
                body.push_str(&format!("{branch} {condition} {{\n    {outcome}\n"));
            }
            let otherwise = chain_outcome_text(otherwise)?;
            body.push_str(&format!("}} else {{\n    {otherwise}\n}}"));
            let mut source = function_source(signature, &body);
            if let Some(test) = derived_chain_test(&name, arms, &otherwise, &declared) {
                source.push_str(&test);
            }
            Ok(Generated {
                source,
                name,
                body,
                params: declared,
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Render {
            collection,
            param,
            value,
            separator,
        } => {
            let signature =
                signature.ok_or("a render needs the declared signature of the function")?;
            let (name, _, ret) = signature_parts(signature)
                .ok_or("the signature has no function name, parameter, and return")?;
            if ret != "String" {
                return Err(format!("the signature returns `{ret}`, not `String`"));
            }
            let separator = match separator.as_str() {
                "newline" => "\"\\n\"",
                "comma" => "\", \"",
                "space" => "\" \"",
                "empty" => "\"\"",
                other => other,
            };
            let body = format!(
                "{collection}.iter().map(|{param}| {value}).collect::<Vec<_>>().join({separator})"
            );
            return Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            });
        }
        Body::State(steps) => {
            let signature =
                signature.ok_or("a state body needs the declared signature of the function")?;
            if signature
                .rsplit_once("->")
                .is_some_and(|(_, ret)| ret.trim() != "()")
            {
                return Err("a state body returns nothing".to_string());
            }
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let mut lines = Vec::new();
            for step in steps {
                let call = match step.relation {
                    crate::synth_body::StateRelation::InsertFront => {
                        format!("{}.insert(0, {});", step.collection, step.value)
                    }
                    crate::synth_body::StateRelation::Append => {
                        format!("{}.push({});", step.collection, step.value)
                    }
                    crate::synth_body::StateRelation::DropLast => {
                        format!("{}.pop();", step.collection)
                    }
                    crate::synth_body::StateRelation::DropFirst => {
                        format!("{}.remove(0);", step.collection)
                    }
                    crate::synth_body::StateRelation::Set => {
                        format!("{} = {};", step.collection, step.value)
                    }
                    crate::synth_body::StateRelation::AppendText => {
                        format!("{}.push({});", step.collection, step.value)
                    }
                };
                match &step.guard {
                    Some(guard) => {
                        let condition = if guard.negated {
                            format!("!{}", guard.subject)
                        } else {
                            guard.subject.clone()
                        };
                        lines.push(format!("if {condition} {{\n    {call}\n}}"));
                    }
                    None => lines.push(call),
                }
            }
            let body = lines.join("\n");
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Compute { left, op, right } => {
            let sides = [left.clone(), right.clone()];
            let identifiers: Vec<String> = sides
                .iter()
                .filter(|side| is_identifier(side))
                .cloned()
                .collect();
            let (signature_text, name, declared) = match signature {
                Some(signature) => {
                    let (name, declared, ret) = match identifiers.len() {
                        1 => {
                            let (name, param, ret) = signature_parts(signature).ok_or(
                                "the signature has no function name, parameter, and return",
                            )?;
                            (name, vec![param], ret)
                        }
                        2 => {
                            let (name, params, ret) = signature_two_params(signature).ok_or(
                                "the signature needs a name, two parameters, and a return",
                            )?;
                            (name, params, ret)
                        }
                        _ => {
                            return Err(
                                "a compute needs one or two declared parameters".to_string()
                            );
                        }
                    };
                    if ret != "i64" {
                        return Err(format!("the signature returns `{ret}`, not `i64`"));
                    }
                    (signature.to_string(), name, declared)
                }
                None => {
                    let signature_text = match identifiers.as_slice() {
                        [param] => format!("pub fn computed({param}: i64) -> i64"),
                        [first, second] => {
                            format!("pub fn computed({first}: i64, {second}: i64) -> i64")
                        }
                        _ => {
                            return Err(
                                "a compute needs one or two declared parameters".to_string()
                            );
                        }
                    };
                    (signature_text, "computed".to_string(), identifiers.clone())
                }
            };
            // The declared signature binds the prose slots positionally:
            // `a + b` with `(x, y)` is `x + y`.
            let mapped = |side: &str| -> String {
                identifiers
                    .iter()
                    .position(|identifier| identifier == side)
                    .and_then(|at| declared.get(at))
                    .cloned()
                    .unwrap_or_else(|| side.to_string())
            };
            let term = crate::term::SpannedTerm::parse(&format!(
                "{} {op} {}",
                mapped(left),
                mapped(right)
            ))
            .ok_or("a compute body must be a closed term")?;
            let body = term.emit_rust();
            let mut source = format!("{signature_text} {{\n    {body}\n}}\n");
            let test = match declared.as_slice() {
                [param] => derived_unary_test(&name, param, &body),
                [first, second] => derived_binary_test(&name, first, second, &body),
                _ => None,
            };
            if let Some(test) = test {
                source.push_str(&test);
            }
            Ok(Generated {
                source,
                name,
                body,
                params: declared,
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Transform(transform) => {
            // The element type is the signature's: a map is a projection, not
            // integer arithmetic. A primitive element is copied; a reference
            // or an owned value is iterated as it is.
            let (signature_text, name, iter, element) = match signature {
                Some(signature) => {
                    let (name, param, ret) = signature_parts(signature)
                        .ok_or("the signature has no function name, parameter, and return")?;
                    let element = ret
                        .strip_prefix("Vec<")
                        .and_then(|rest| rest.strip_suffix('>'))
                        .ok_or_else(|| format!("the signature returns `{ret}`, not a `Vec`"))?;
                    (
                        signature.to_string(),
                        name,
                        param,
                        element.trim().to_string(),
                    )
                }
                None => {
                    let default = match (transform.filter.is_some(), transform.map.is_some()) {
                        (true, true) => "filtered_mapped",
                        (true, false) => "filtered",
                        _ => "mapped",
                    };
                    (
                        format!(
                            "pub fn {default}({}: &[i64]) -> Vec<i64>",
                            transform.collection
                        ),
                        default.to_string(),
                        transform.collection.clone(),
                        "i64".to_string(),
                    )
                }
            };
            let copied = matches!(
                element.as_str(),
                "i64"
                    | "u64"
                    | "u32"
                    | "u16"
                    | "u8"
                    | "i32"
                    | "i16"
                    | "i8"
                    | "usize"
                    | "isize"
                    | "f64"
                    | "f32"
                    | "bool"
                    | "char"
            );
            // The function's declared return type fixes the collection type, so
            // the source writes a plain `.collect()`.
            let body = format!("{}.collect()", rust_chain(transform, copied)?);
            let mut source = format!("{signature_text} {{\n    {body}\n}}\n");
            if let Some(test) = derived_test(&name, &iter, &body, &[&[-1, 2, 3], &[1, 2, 3]]) {
                source.push_str(&test);
            }
            Ok(Generated {
                source,
                name,
                body,
                params: vec![iter],
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Reduce {
            collection,
            reduction,
            transform,
            ..
        } => {
            let expected = match reduction {
                Reduction::Count => "usize",
                _ => "i64",
            };
            let (signature_text, name, iter) = match signature {
                Some(signature) => {
                    let (name, param, ret) = signature_parts(signature)
                        .ok_or("the signature has no function name, parameter, and return")?;
                    let returned = if transform.fallible {
                        result_ok(&ret).ok_or_else(|| {
                            format!("a fallible reduction needs a `Result` return, not `{ret}`")
                        })?
                    } else {
                        ret.clone()
                    };
                    if returned != expected {
                        return Err(format!(
                            "the signature returns `{returned}`, not `{expected}`"
                        ));
                    }
                    (signature.to_string(), name, param)
                }
                None => (
                    format!("pub fn reduce({collection}: &[i64]) -> {expected}"),
                    "reduce".to_string(),
                    collection.clone(),
                ),
            };
            let tail = match reduction {
                Reduction::Sum => ".sum()",
                Reduction::Product => ".product()",
                Reduction::Max => ".max().unwrap_or(0)",
                Reduction::Min => ".min().unwrap_or(0)",
                Reduction::Count => ".count()",
            };
            // A fold's map is read through the loop variable's reference (the
            // source iterated `&T`); a request's map is written in values and
            // copies first. An identity reduction copies.
            let copied = !transform.map_ref
                && (!matches!(reduction, Reduction::Count) || transform.filter.is_some());
            // A fallible element sums into a `Result`; the writer unwraps it
            // with `?` inside the function's own `Ok`. The error type is
            // inferred from the return.
            let body = if transform.fallible {
                let chain = rust_chain(transform, false)?;
                let suffix = match reduction {
                    Reduction::Sum => format!(".sum::<Result<{expected}, _>>()"),
                    Reduction::Product => format!(".product::<Result<{expected}, _>>()"),
                    _ => return Err("a fallible reduction is a sum or a product".to_string()),
                };
                format!("Ok({chain}{suffix}?)")
            } else {
                format!("{}{tail}", rust_chain(transform, copied)?)
            };
            let mut source = format!("{signature_text} {{\n    {body}\n}}\n");
            let testable = !transform.fallible
                && transform
                    .collection
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
            if testable
                && let Some(test) = derived_test(&name, &iter, &body, &[&[1, 2, 3], &[2, 3, 4]])
            {
                source.push_str(&test);
            }
            Ok(Generated {
                source,
                name,
                body,
                params: vec![iter],
                sample: Vec::new(),
                expected: false,
            })
        }
    }
}

/// The `Ok` type of a declared `Result<T, E>` return.
fn result_ok(ret: &str) -> Option<String> {
    let inner = ret.trim().strip_prefix("Result<")?.strip_suffix('>')?;
    let (ok, _) = inner.split_once(',')?;
    let ok = ok.trim();
    (!ok.is_empty()).then(|| ok.to_string())
}

/// The statements of an arm block, split outside a span.
pub(crate) fn split_statements(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cursor = text;
    while let Some((part, tail)) = crate::prose::split_outside_fences(cursor, "; ") {
        out.push(part.trim().to_string());
        cursor = tail;
    }
    out.push(cursor.trim().to_string());
    out.into_iter()
        .filter(|statement| !statement.is_empty())
        .collect()
}

/// `xs.iter()[.copied()][.filter(...)][.map(...)]`.
fn rust_chain(transform: &crate::synth_body::Transform, copied: bool) -> Result<String, String> {
    let mut out =
        if crate::block::place(&transform.collection) && !transform.collection.contains('(') {
            format!("{}.iter()", transform.collection)
        } else {
            transform.collection.clone()
        };
    if copied {
        out.push_str(".copied()");
    }
    if let Some(filter) = &transform.filter {
        let threshold = filter
            .threshold()
            .parse::<i64>()
            .map_err(|_| "a filter threshold must be a literal".to_string())?;
        out.push_str(&format!(
            ".filter(|x| *x {} {threshold})",
            filter.operator()
        ));
    }
    if let Some((param, value)) = &transform.map {
        out.push_str(&format!(".map(|{param}| {value})"));
    }
    Ok(out)
}

fn rust_sequence(stmts: &[crate::block::Stmt], indent: usize) -> Result<String, String> {
    use crate::block::{Expr, Stmt};
    use crate::synth_body::StateRelation;
    let pad = "    ".repeat(indent);
    let inner = "    ".repeat(indent + 1);
    let mut out = String::new();
    let value = |value: &Option<Expr>| -> Result<String, String> {
        match value {
            Some(Expr::Text(text)) => Ok(text.clone()),
            _ => Err("a mutation needs one value".to_string()),
        }
    };
    for stmt in stmts {
        match stmt {
            Stmt::Let {
                decl,
                value: Expr::Text(text),
            } => out.push_str(&format!("{pad}let {decl} = {text};\n")),
            Stmt::Let { .. } => return Err("a sequence binding is a quoted value".to_string()),
            Stmt::Store { value } => {
                // A block statement (`if`, `match`, `loop`, …) is not
                // terminated: a `;` after the brace is a separate empty
                // statement, and the source does not carry one.
                let value = crate::block::compound_update(value).unwrap_or_else(|| value.clone());
                if crate::block::block_statement(&value) {
                    out.push_str(&format!("{pad}{value}\n"));
                } else {
                    out.push_str(&format!("{pad}{value};\n"));
                }
            }
            Stmt::Return { value } => {
                if value.trim().is_empty() {
                    out.push_str(&format!("{pad}return;\n"));
                } else {
                    out.push_str(&format!("{pad}return {value};\n"));
                }
            }
            Stmt::Match { scrutinee, arms } => {
                out.push_str(&format!("{pad}match {scrutinee} {{\n"));
                let arm_pad = format!("{pad}    ");
                for (pattern, body) in arms {
                    out.push_str(&format!("{arm_pad}{pattern} => {{\n"));
                    out.push_str(&rust_sequence(body, indent + 2)?);
                    out.push_str(&format!("{arm_pad}}}\n"));
                }
                out.push_str(&format!("{pad}}}\n"));
            }
            Stmt::ReturnIf { cond, value } => {
                let returned = if value.trim().is_empty() {
                    "return;".to_string()
                } else {
                    format!("return {value};")
                };
                out.push_str(&format!("{pad}if {cond} {{\n{inner}{returned}\n{pad}}}\n"));
            }
            Stmt::Mutate {
                collection,
                op,
                value: mutated,
                guard,
            } => {
                let call = match op {
                    StateRelation::InsertFront => {
                        format!("{collection}.insert(0, {});", value(mutated)?)
                    }
                    StateRelation::Append => format!("{collection}.push({});", value(mutated)?),
                    StateRelation::DropLast => format!("{collection}.pop();"),
                    StateRelation::DropFirst => format!("{collection}.remove(0);"),
                    StateRelation::Set => {
                        let text = format!("{collection} = {}", value(mutated)?);
                        // The sentence carries one form; the writer spells it
                        // the way a person does: `x += v`.
                        let text = crate::block::compound_update(&text).unwrap_or(text);
                        format!("{text};")
                    }
                    StateRelation::AppendText => format!("{collection}.push({});", value(mutated)?),
                };
                match guard {
                    Some(guard) => {
                        let cond = if guard.negated {
                            format!("!{}", guard.text)
                        } else {
                            guard.text.clone()
                        };
                        out.push_str(&format!("{pad}if {cond} {{\n{inner}{call}\n{pad}}}\n"));
                    }
                    None => out.push_str(&format!("{pad}{call}\n")),
                }
            }
            Stmt::When {
                cond,
                then,
                otherwise,
                ..
            } => {
                out.push_str(&format!("{pad}if {cond} {{\n"));
                out.push_str(&rust_sequence(then, indent + 1)?);
                if otherwise.is_empty() {
                    out.push_str(&format!("{pad}}}\n"));
                } else {
                    out.push_str(&format!("{pad}}} else {{\n"));
                    out.push_str(&rust_sequence(otherwise, indent + 1)?);
                    out.push_str(&format!("{pad}}}\n"));
                }
            }
            Stmt::While { cond, body } => {
                out.push_str(&format!("{pad}while {cond} {{\n"));
                out.push_str(&rust_sequence(body, indent + 1)?);
                out.push_str(&format!("{pad}}}\n"));
            }
            Stmt::Loop {
                pattern,
                iter,
                body,
            } => {
                // No header is the eternal loop.
                if pattern.trim().is_empty() && iter.trim().is_empty() {
                    out.push_str(&format!("{pad}loop {{\n"));
                } else {
                    out.push_str(&format!("{pad}for {pattern} in {iter} {{\n"));
                }
                out.push_str(&rust_sequence(body, indent + 1)?);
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
                out.push_str(&format!(
                    "{pad}let mut {seed} = {init};\n{pad}for {pattern} in {iter} {{\n{inner}{seed} {op} {step};\n{pad}}}\n"
                ));
            }
        }
    }
    Ok(out)
}

/// A function from its signature and a body whose lines carry their own
/// relative indentation; the body is indented one level inside the braces.
pub(crate) fn function_source(signature: &str, body: &str) -> String {
    let indented = body
        .lines()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("    {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("{signature} {{\n{indented}\n}}\n")
}

/// An outcome expression: a boolean literal, or a closed term.
fn chain_outcome_text(text: &str) -> Result<String, String> {
    let text = text.trim();
    if matches!(text, "true" | "false") {
        return Ok(text.to_string());
    }
    crate::term::SpannedTerm::parse(text)
        .map(|term| term.emit_rust())
        .ok_or_else(|| "a guard outcome must be a closed term".to_string())
}

/// A chain's signature from its own names: parameters are the identifiers the
/// conditions and outcomes use; the return is `bool` when every outcome is a
/// boolean literal, `i64` otherwise.
pub(crate) fn infer_chain_signature(spec: &Spec) -> Result<String, String> {
    let name = spec
        .claim
        .split('`')
        .nth(1)
        .map(str::to_string)
        .unwrap_or_else(|| "computed".to_string());
    let mut params: Vec<String> = Vec::new();
    let mut boolean = true;
    let mut arms = 0usize;
    for effect in &spec.effects {
        match effect.kind {
            "arm" => arms += 1,
            "otherwise" => {}
            _ => continue,
        }
        boolean &= matches!(effect.object.trim(), "true" | "false");
        for token in effect
            .subject
            .split_whitespace()
            .chain(effect.object.split_whitespace())
        {
            let token = token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
            if token.is_empty()
                || token.chars().all(|ch| ch.is_ascii_digit())
                || matches!(token, "true" | "false")
            {
                continue;
            }
            if !params.iter().any(|param| param == token) {
                params.push(token.to_string());
            }
        }
    }
    if arms == 0 || params.is_empty() {
        return Err("a guard chain needs a parameter".to_string());
    }
    let ret = if boolean { "bool" } else { "i64" };
    Ok(format!(
        "fn {name}({}) -> {ret}",
        params
            .iter()
            .map(|param| format!("{param}: i64"))
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

/// A sample that satisfies one arm's comparison, and one that misses it.
fn arm_sample(condition: &str) -> Option<i64> {
    let (op, rhs) = comparison_literal(condition)?;
    Some(match op {
        "<" => rhs - 1,
        "<=" | "==" => rhs,
        ">" => rhs + 1,
        ">=" => rhs,
        "!=" => rhs + 1,
        _ => return None,
    })
}

fn miss_sample(condition: &str) -> Option<i64> {
    let (op, rhs) = comparison_literal(condition)?;
    Some(match op {
        "<" => rhs,
        "<=" | ">" => rhs - 1,
        ">=" => rhs - 1,
        "==" => rhs + 1,
        "!=" => rhs,
        _ => return None,
    })
}

/// `x > 0` with the parameter on the left and a literal on the right.
fn comparison_literal(condition: &str) -> Option<(&'static str, i64)> {
    let tokens: Vec<&str> = condition.split_whitespace().collect();
    let [_, op, rhs] = tokens.as_slice() else {
        return None;
    };
    let op = match *op {
        "<" => "<",
        "<=" => "<=",
        ">" => ">",
        ">=" => ">=",
        "==" => "==",
        "!=" => "!=",
        _ => return None,
    };
    Some((op, rhs.parse().ok()?))
}

/// Does this arm hold at `sample` for the declared parameter?
fn comparison_holds(condition: &str, param: &str, sample: i64) -> Option<bool> {
    let tokens: Vec<&str> = condition.split_whitespace().collect();
    let [left, op, right] = tokens.as_slice() else {
        return None;
    };
    let (op, rhs) = if *left == param {
        comparison_literal(condition)?
    } else if *right == param {
        let (op, rhs) = comparison_literal(&format!("{param} {op} {left}"))?;
        // Flip the relation: `0 < x` is `x > 0`.
        (
            match op {
                "<" => ">",
                "<=" => ">=",
                ">" => "<",
                ">=" => "<=",
                other => other,
            },
            rhs,
        )
    } else {
        return None;
    };
    Some(match op {
        "<" => sample < rhs,
        "<=" => sample <= rhs,
        ">" => sample > rhs,
        ">=" => sample >= rhs,
        "==" => sample == rhs,
        "!=" => sample != rhs,
        _ => return None,
    })
}

/// The outcome the chain returns at one sample, in source form.
fn chain_outcome(
    arms: &[(String, String)],
    otherwise: &str,
    param: &str,
    sample: i64,
) -> Option<String> {
    for (condition, outcome) in arms {
        if comparison_holds(condition, param, sample)? {
            return chain_value(outcome);
        }
    }
    chain_value(otherwise)
}

fn chain_value(text: &str) -> Option<String> {
    let text = text.trim();
    if matches!(text, "true" | "false") {
        return Some(text.to_string());
    }
    let value = crate::code_eval::evaluate(text, &[], &std::collections::BTreeMap::new())
        .ok()?
        .value;
    match value {
        crate::code_eval::Value::Int(number) => Some(number.to_string()),
        crate::code_eval::Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

/// A derived test for a one-parameter chain: each arm's satisfying sample, the
/// first arm's miss, and the evaluator's outcome for each.
fn derived_chain_test(
    name: &str,
    arms: &[(String, String)],
    otherwise: &str,
    params: &[String],
) -> Option<String> {
    let [param] = params else {
        return None;
    };
    let mut samples = Vec::new();
    for (condition, _) in arms {
        let sample = arm_sample(condition)?;
        if !samples.contains(&sample) {
            samples.push(sample);
        }
    }
    let miss = miss_sample(&arms.first()?.0)?;
    if !samples.contains(&miss) {
        samples.push(miss);
    }
    let mut lines = Vec::new();
    for sample in samples {
        let outcome = chain_outcome(arms, otherwise, param, sample)?;
        lines.push(format!("assert_eq!({name}({sample}), {outcome});"));
    }
    Some(format!(
        "\n#[cfg(test)]\nmod {name}_tests {{\n    use super::*;\n    #[test]\n    fn derived() {{\n        {}\n    }}\n}}\n",
        lines.join("\n        ")
    ))
}

/// The integer types a guard chain may return.
fn integer_type(text: &str) -> bool {
    matches!(
        text,
        "i8" | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "isize"
            | "usize"
    )
}

/// The declared parameter names, splitting only at top-level commas.
fn declared_params(signature: &str) -> Vec<String> {
    let Some(params) = signature.split_once('(').map(|(_, rest)| rest) else {
        return Vec::new();
    };
    let mut depth = 0usize;
    let mut names = Vec::new();
    let mut start = 0usize;
    let push = |part: &str, names: &mut Vec<String>| {
        if let Some((name, _)) = part.split_once(':') {
            let name = name.trim().trim_start_matches("mut ").trim();
            if !name.is_empty() {
                names.push(name.to_string());
            }
        }
    };
    for (offset, ch) in params.char_indices() {
        match ch {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' if depth > 0 => depth -= 1,
            ')' if depth == 0 => break,
            ',' if depth == 0 => {
                push(&params[start..offset], &mut names);
                start = offset + 1;
            }
            _ => {}
        }
    }
    push(&params[start..], &mut names);
    names
}

fn is_identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// A derived test for one integer parameter: evaluate the body at 3.
fn derived_unary_test(name: &str, param: &str, body: &str) -> Option<String> {
    let outcome =
        crate::code_eval::evaluate(body, &[(param, Value::Int(3))], &BTreeMap::new()).ok()?;
    let Value::Int(expected) = outcome.value else {
        return None;
    };
    Some(format!(
        "\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn synthesized() {{\n        assert_eq!({name}(3), {expected});\n    }}\n}}\n"
    ))
}

pub(crate) fn signature_parts(signature: &str) -> Option<(String, String, String)> {
    let name = signature
        .split("fn ")
        .nth(1)?
        .split('(')
        .next()?
        .trim()
        .to_string();
    let params = signature.split_once('(')?.1.split_once(')')?.0;
    let first = params.split(',').next()?.trim();
    let param = first
        .split_once(':')?
        .0
        .trim()
        .trim_start_matches("mut ")
        .to_string();
    let ret = signature.rsplit_once("->")?.1.trim().to_string();
    Some((name, param, ret))
}

/// A test module for a derived body, with expected values computed by the
/// evaluator on integer-list samples. `None` when the body cannot be run.
fn derived_test(name: &str, iter: &str, body: &str, samples: &[&[i64]]) -> Option<String> {
    let consts = std::collections::BTreeMap::new();
    let mut lines = Vec::new();
    for sample in samples {
        let value = crate::code_eval::Value::List(
            sample
                .iter()
                .map(|v| crate::code_eval::Value::Int(*v))
                .collect(),
        );
        let out = crate::code_eval::evaluate(body, &[(iter, value)], &consts)
            .ok()?
            .value;
        let expected = match &out {
            crate::code_eval::Value::Int(number) => number.to_string(),
            crate::code_eval::Value::List(items) => format!(
                "vec![{}]",
                items
                    .iter()
                    .filter_map(|item| match item {
                        crate::code_eval::Value::Int(number) => Some(number.to_string()),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            _ => return None,
        };
        let arg = format!(
            "&[{}]",
            sample
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        );
        lines.push(format!("assert_eq!({name}({arg}), {expected});"));
    }
    Some(format!(
        "\n#[cfg(test)]\nmod {name}_tests {{\n    use super::*;\n    #[test]\n    fn derived() {{\n        {}\n    }}\n}}\n",
        lines.join("\n        ")
    ))
}

/// A name, exactly one parameter with its type, and a return type.
pub(crate) fn signature_one_param(signature: &str) -> Option<(String, String, String, String)> {
    let name = signature
        .split("fn ")
        .nth(1)?
        .split('(')
        .next()?
        .trim()
        .to_string();
    let params = signature.split_once('(')?.1.split_once(')')?.0;
    if params.contains(',') {
        return None;
    }
    let (param, ty) = params.split_once(':')?;
    let ret = signature.rsplit_once("->")?.1.trim().to_string();
    Some((
        name,
        param.trim().trim_start_matches("mut ").to_string(),
        ty.trim().to_string(),
        ret,
    ))
}

/// A name, exactly two `i64` parameters in order, and a return type.
fn signature_two_params(signature: &str) -> Option<(String, Vec<String>, String)> {
    let name = signature
        .split("fn ")
        .nth(1)?
        .split('(')
        .next()?
        .trim()
        .to_string();
    let params = signature.split_once('(')?.1.split_once(')')?.0;
    let mut names = Vec::new();
    for param in params.split(',') {
        let (name, ty) = param.trim().split_once(':')?;
        if ty.trim() != "i64" {
            return None;
        }
        names.push(name.trim().trim_start_matches("mut ").to_string());
    }
    let ret = signature.rsplit_once("->")?.1.trim().to_string();
    (names.len() == 2).then_some((name, names, ret))
}

/// A test module for a derived binary body; expected values come from the
/// evaluator on two integer samples that avoid a zero divisor.
fn derived_binary_test(name: &str, left: &str, right: &str, body: &str) -> Option<String> {
    let consts = std::collections::BTreeMap::new();
    let mut lines = Vec::new();
    for (a, b) in [(6, 3), (-7, 2)] {
        let out = crate::code_eval::evaluate(
            body,
            &[
                (left, crate::code_eval::Value::Int(a)),
                (right, crate::code_eval::Value::Int(b)),
            ],
            &consts,
        )
        .ok()?
        .value;
        let crate::code_eval::Value::Int(expected) = out else {
            return None;
        };
        lines.push(format!("assert_eq!({name}({a}, {b}), {expected});"));
    }
    Some(format!(
        "\n#[cfg(test)]\nmod {name}_tests {{\n    use super::*;\n    #[test]\n    fn derived() {{\n        {}\n    }}\n}}\n",
        lines.join("\n        ")
    ))
}

pub(crate) fn first_param(signature: &str) -> Option<String> {
    let params = signature.split_once('(')?.1.split_once(')')?.0;
    let first = params.split(',').next()?.trim();
    let (name, _) = first.split_once(':')?;
    Some(name.trim().trim_start_matches("mut ").to_string())
}

/// The prose names a parameter (`xs`); the signature names it (`values`).
pub(crate) fn bind_parameter(spec: &mut Spec, param: &str) {
    for effect in &mut spec.effects {
        match effect.kind {
            "reduce" | "filter" | "map" | "guard" => effect.subject = param.to_string(),
            "fold" => effect.relation = param.to_string(),
            _ => {}
        }
    }
}
