//! The Rust emitter: `Body` and `Stmt` to Rust source and its derived tests.
//!
//! Moved verbatim out of `spec.rs` so a language is a module, not a branch in
//! the projector. The laws live in `synth_body`; this file only spells them.

use rheo_reason::adapter::Value;
use rheo_reason::adapter::matching_brace;
use rheo_reason::adapter::{
    ComposedSpec, DeviceBody, Effect, Generated, PlanLit, Spec, bridge_relation,
    declared_signature, device_clause_plan, guard_operator, ident, identifier as is_identifier,
    literal_kind, normalize_mechanism, pascal_case, plain_ident, project_prose, render_prose,
    slot_name, state_guard, state_name, type_kind,
};
use std::collections::BTreeMap;

/// Synthesize a leaf operation from its engine-side argument layout.
fn synth_rust_leaf(
    leaf: &rheo_reason::adapter::Leaf,
    signature: Option<&str>,
) -> Result<Generated, String> {
    use rheo_reason::adapter::LeafOp;
    match leaf.op {
        LeafOp::QuotientRemainder => {
            let signature =
                signature.ok_or("a quotient/remainder body needs the declared signature")?;
            let value = leaf.value(0)?;
            let divisor = leaf.value(1)?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            // The request states the product with each operand grouped, so the
            // certificate can find the quoted product in the source.
            let body = format!("(({value}) / {divisor}, ({value}) % {divisor})");
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        LeafOp::DigitCount => {
            let signature = signature.ok_or("a digit-count body needs the declared signature")?;
            let value = leaf.value(0)?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let body = format!("{value}.unsigned_abs().checked_ilog10().unwrap_or(0) as i64 + 1");
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        LeafOp::PathTail => Err("a normalized path name is not declared for Rust".to_string()),
        LeafOp::GuardedJoin => Err("a guarded list join is not declared for Rust".to_string()),
        LeafOp::WriteBackwards => {
            let signature = signature
                .ok_or("a backwards write needs the declared signature of the function")?;
            let value = leaf.value(0)?;
            let out = leaf.place(1)?;
            // The body dereferences a raw pointer: the function is unsafe.
            let signature = if signature.starts_with("pub unsafe fn ") {
                signature.to_string()
            } else if let Some(rest) = signature.strip_prefix("pub fn ") {
                format!("pub unsafe fn {rest}")
            } else {
                signature.to_string()
            };
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let body = format!(
                "while {value} >= 10 {{\n    {out} = {out}.sub(1);\n    *{out} = b'0' + ({value} % 10) as u8;\n    {value} /= 10;\n}}\n{out} = {out}.sub(1);\n*{out} = b'0' + {value} as u8;"
            );
            Ok(Generated {
                source: function_source(&signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        LeafOp::Utf8Slice => {
            let signature =
                signature.ok_or("a UTF-8 slice needs the declared signature of the function")?;
            let source = leaf.value(0)?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let body = format!("core::str::from_utf8({source})");
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        LeafOp::EmptyDefault => {
            let signature =
                signature.ok_or("an empty value needs the declared signature of the function")?;
            let ty = leaf.value(0)?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let body = format!("{ty}::default()");
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        LeafOp::JsonPairs => Err("a JSON key-value recovery is not declared for Rust".to_string()),
        LeafOp::LastSegment => {
            let signature = signature
                .ok_or("a last path segment needs the declared signature of the function")?;
            let source = leaf.value(0)?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let body = format!("{source}.rsplit(['/', '\\\\']).next().unwrap_or(\"\")");
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        LeafOp::Scan => {
            let source = leaf.value(0)?;
            let delimiter = leaf.value(1)?;
            let default = leaf.value(2)?;
            let signature = signature
                .map(str::to_string)
                .unwrap_or_else(|| format!("pub fn scan({source}: &str) -> Option<usize>"));
            let delimiter = delimiter.replace('"', "\\\"");
            let otherwise = if default.parse::<usize>().is_ok() {
                format!("Some({default})")
            } else {
                "None".to_string()
            };
            let body = format!(
                "let indices: Vec<usize> = {source}.match_indices(\"{delimiter}\").map(|(index, _)| index).collect();\n    if indices.len() % 2 == 1 {{ indices[indices.len() - 1] }} else {{ {otherwise} }}"
            );
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .unwrap_or_else(|| "scan".to_string());
            Ok(Generated {
                source: function_source(&signature, &body),
                name,
                body,
                params: vec![source.to_string()],
                sample: Vec::new(),
                expected: false,
            })
        }
    }
}

pub(crate) fn synth_rust_body(
    body: &rheo_reason::adapter::Body,
    signature: Option<&str>,
    claim: &str,
) -> Result<Generated, String> {
    use rheo_reason::adapter::{ArgTarget, Body, KeyDomain, KeyOrder, NoWinner, Reduction, Tie};
    match body {
        Body::Leaf(leaf) => synth_rust_leaf(leaf, signature),
        Body::FoldBy(_) => Err("a fold with a stated step is not declared for Rust".to_string()),
        Body::GroupBy {
            collection,
            item,
            key,
        } => {
            let signature =
                signature.ok_or("a group-by needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .ok_or("the signature has no function name")?
                .to_string();
            let body = format!(
                "let mut groups: std::collections::BTreeMap<_, Vec<_>> = std::collections::BTreeMap::new();\nfor &{item} in {collection} {{\n    groups.entry({key}).or_default().push({item});\n}}\ngroups"
            );
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: vec![collection.clone()],
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Dedup { collection, item } => {
            let signature =
                signature.ok_or("a dedup needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .ok_or("the signature has no function name")?
                .to_string();
            let body = format!(
                "let mut seen = std::collections::BTreeSet::new();\nlet mut out = Vec::new();\nfor &{item} in {collection} {{\n    if seen.insert({item}) {{\n        out.push({item});\n    }}\n}}\nout"
            );
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: vec![collection.clone()],
                sample: Vec::new(),
                expected: false,
            })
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
                    "an argmin with a filter, map, or prefix is not declared for Rust".to_string(),
                );
            }
            let signature =
                signature.ok_or("an argmin body needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let collection = &transform.collection;
            let (param, expression) = key;
            let body = match (target, tie, order, no_winner) {
                (
                    ArgTarget::Index,
                    Tie::First,
                    KeyOrder::Partial(KeyDomain::BelowPosInf),
                    NoWinner::FirstIndex,
                ) => format!(
                    "{collection}.iter().enumerate().map(|(index, {param})| (index, {expression})).filter(|(_, d)| *d < f64::INFINITY).min_by(|(_, a), (_, b)| a.partial_cmp(b).unwrap()).map(|(index, _)| index as i64).unwrap_or(0)"
                ),
                (ArgTarget::Element, Tie::First, KeyOrder::Total, NoWinner::Partial) => {
                    if signature.contains("f64") || signature.contains("f32") {
                        return Err(
                            "a total-order argmin needs an ordered key, not a float".to_string()
                        );
                    }
                    format!("{collection}.iter().min_by_key(|{param}| {expression}).copied()")
                }
                _ => {
                    return Err("an argmin policy is not declared for Rust".to_string());
                }
            };
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Fallback { values, default } => {
            let signature =
                signature.ok_or("a fallback needs the declared signature of the function")?;
            let mut expression = values[0].clone();
            for value in &values[1..] {
                expression = format!("{expression}.or({value})");
            }
            expression = format!("{expression}.unwrap_or({default})");
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let body = expression.clone();
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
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
        Body::FirstIndex {
            item,
            collection,
            condition,
            default,
        } => {
            let signature = signature
                .ok_or("a first-index body needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let body = format!(
                "{collection}.iter().position(|&{item}| {condition}).map(|index| index as i64).unwrap_or({default})"
            );
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::First {
            item,
            collection,
            condition,
            default,
        } => {
            let signature = signature
                .ok_or("a first-match body needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            // The sentence's item carries the receiver form: `&x` is a
            // reference receiver, `x` is the copied element.
            let (item, reference) = match item.strip_prefix('&') {
                Some(bare) => (bare.to_string(), true),
                None => (item.clone(), false),
            };
            let found = if reference {
                // `find` on `iter()` passes `&&T`; `|&x|` gives `x: &T`, so
                // the source's `*x` condition is the one that compiles.
                format!("{collection}.iter().find(|&{item}| {condition})")
            } else {
                format!("{collection}.iter().copied().find(|&{item}| {condition})")
            };
            let body = if default.eq_ignore_ascii_case("none") || default.is_empty() {
                found
            } else {
                format!("{found}.unwrap_or({default})")
            };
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
            // A quoted call in a unit-return function is a statement; every
            // other quote is the function's value. A sentence that names two
            // values is neither, so name the shape instead of demanding a
            // signature for a body that cannot be one.
            if !rheo_reason::adapter::is_expression(value) && !value.trim_end().ends_with(';') {
                return Err(format!(
                    "`{value}` is not one expression; a second value needs a tuple or a quoted expression"
                ));
            }
            // `and` is not an operator in Rust: a top-level one joins two
            // values, which is a tuple, not one expression.
            let mask = rheo_reason::adapter::code_mask(value);
            if value
                .match_indices(" and ")
                .any(|(at, _)| mask.get(at).copied().unwrap_or(true))
            {
                return Err(format!(
                    "`{value}` is not one expression; a second value needs a tuple or a quoted expression"
                ));
            }
            let signature =
                signature.ok_or("a quoted value needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            // A quoted call in a unit-return function is a statement, not the
            // function's value: the source writes the semicolon. A value
            // product is one tuple and needs its parentheses.
            let body = if rheo_reason::adapter::declares_unit(signature)
                && !value.trim_end().ends_with([';', '}'])
            {
                format!("{value};")
            } else if rheo_reason::adapter::is_value_product(value) {
                format!("({value})")
            } else {
                value.clone()
            };
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Sequence { stmts, tail, .. } => {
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
            let unit = rheo_reason::adapter::declares_unit(signature);
            let mut text = rust_sequence(stmts, 0, unit, !unit && tail.is_none())?;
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
        Body::SequenceBody { stmts, tail } => {
            let signature = signature.ok_or(
                "a sequence with a mechanism tail needs the declared signature of the function",
            )?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let mut text = rust_sequence(stmts, 0, false, false)?;
            let made = synth_rust_body(tail, Some(signature), claim)?;
            text.push_str(&made.body);
            Ok(Generated {
                source: function_source(signature, &text),
                name,
                body: text,
                params: made.params,
                sample: Vec::new(),
                expected: false,
            })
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
            let signature = signature
                .ok_or("a loop continuation needs the declared signature of the function")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            // The sentence carries the source's iterator: `for each x in xs`
            // and `for each x in xs.iter()` are different forms, and the
            // reader states each one. Appending `.iter()` here rewrote every
            // plain `for x in xs` into a form the source did not have.
            let collection = iter.clone();
            let op = if *sum { "+=" } else { "*=" };
            let mut text = format!("let mut {seed} = {init};\n");
            text.push_str(&format!(
                "for {pattern} in {collection} {{\n    {seed} {op} {value};\n}}\n"
            ));
            for (decl, value) in steps {
                text.push_str(&format!("{decl} = {value};\n"));
            }
            // The tail is the source's expression; Rust emits only a closed
            // term, so a TypeScript object literal refuses by name.
            let tail = rheo_reason::adapter::SpannedTerm::parse(tail)
                .ok_or("a loop continuation tail is not a closed term")?
                .emit_rust();
            let unit = rheo_reason::adapter::declares_unit(signature);
            text.push_str(&tail);
            if unit && !tail.trim_end().ends_with([';', '}']) {
                text.push(';');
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
                // A bare comma list is Python's pattern; Rust spells a tuple
                // `(a, b)`, which the sentence carries in its brackets.
                // Rust destructures names and nested patterns (`let (a, Some(b))
                // = v;`). A bare comma list has no `let` spelling here, and a
                // place (`self.a`) is Python's: the writer must invent neither.
                let bare =
                    rheo_reason::adapter::is_binder_pattern(binding) && binding.contains(',');
                if bare || rheo_reason::adapter::has_place_element(binding) {
                    return Err("a destructuring binding is not declared for Rust".to_string());
                }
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
            // A collection is iterated as its own type spells it: a slice is
            // `xs.iter()`, an expression that already yields an iterator
            // (`text.split(",")`) is used as it is.
            let iter = if collection.contains('(') {
                collection.clone()
            } else {
                format!("{collection}.iter()")
            };
            let body =
                format!("{iter}.map(|{param}| {value}).collect::<Vec<_>>().join({separator})");
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::ListJoin { .. } => Err("a literal-list join is not declared for Rust".to_string()),
        Body::Join {
            collection,
            separator,
        } => {
            let signature =
                signature.ok_or("a join needs the declared signature of the function")?;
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
            let body = format!("{collection}.join({separator})");
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::FilterJoin {
            collection,
            param,
            condition,
            map,
            separator,
        } => {
            let signature =
                signature.ok_or("a filter+join needs the declared signature of the function")?;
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
            // The collect owns the elements the join consumes; `cloned` covers
            // both `&[&str]` and `&[String]`. A projection yields values, so
            // there is nothing to clone after it.
            let body = match map {
                Some((binder, value)) => format!(
                    "{collection}.iter().filter(|{param}| {condition}).map(|{binder}| {value}).collect::<Vec<_>>().join({separator})"
                ),
                None => format!(
                    "{collection}.iter().filter(|{param}| {condition}).cloned().collect::<Vec<_>>().join({separator})"
                ),
            };
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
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
                    rheo_reason::adapter::StateRelation::InsertFront => {
                        format!("{}.insert(0, {});", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::Append => {
                        format!("{}.push({});", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::DropLast => {
                        format!("{}.pop();", step.collection)
                    }
                    rheo_reason::adapter::StateRelation::DropFirst => {
                        format!("{}.remove(0);", step.collection)
                    }
                    rheo_reason::adapter::StateRelation::Set => {
                        format!("{} = {};", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::Add => {
                        format!("{} += {};", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::Subtract => {
                        format!("{} -= {};", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::Multiply => {
                        format!("{} *= {};", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::Divide => {
                        format!("{} /= {};", step.collection, step.value)
                    }
                    rheo_reason::adapter::StateRelation::AppendText => {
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
        Body::Fold {
            iter,
            method,
            init: _,
            acc,
            tail,
            prefix,
        } => {
            let signature = signature.ok_or("a fold needs the declared signature")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            // The bindings the sentence stated before the accumulator. The
            // tail may name them, so the body states them in order.
            let mut lead = String::new();
            for (keyword, name, value) in prefix {
                let keyword = match keyword.as_str() {
                    "mut" => "let mut",
                    "const" | "static" => keyword.as_str(),
                    _ => "let",
                };
                lead.push_str(&format!("{keyword} {name} = {value};\n"));
            }
            let (body, source) = match (acc, tail) {
                (Some(acc), Some(tail)) => {
                    let term = rheo_reason::adapter::SpannedTerm::parse(tail)
                        .ok_or("a fold tail must be a closed term")?
                        .emit_rust();
                    let body = format!(
                        "{lead}let {acc} = {iter}.iter().copied().{method}::<i64>();\n{term}"
                    );
                    let source = function_source(signature, &body);
                    (body, source)
                }
                _ => {
                    let body = format!("{lead}{iter}.iter().copied().{method}()");
                    let source = function_source(signature, &body);
                    (body, source)
                }
            };
            Ok(Generated {
                source,
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        // A value return is an `if`/`else` expression: the language's spelling
        // of a conditional value.
        Body::ValueReturn { arms, default } => {
            let signature = signature.ok_or("a value return needs the declared signature")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let mut body = String::new();
            for (at, (condition, value)) in arms.iter().enumerate() {
                let branch = if at == 0 { "if" } else { " else if" };
                body.push_str(&format!("{branch} {condition} {{\n    {value}\n}}"));
            }
            body.push_str(&format!(" else {{\n    {default}\n}}"));
            let source = crate::function_source(signature, &body);
            Ok(Generated {
                source,
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Recover { .. } => Err("a recovery is not declared for Rust".to_string()),
        Body::ValueDispatch {
            scrutinee,
            arms,
            default,
        } => {
            let signature = signature.ok_or("a pattern dispatch needs the declared signature")?;
            let name = signature
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .map(|name| name.trim().to_string())
                .ok_or("the signature has no function name")?;
            let mut body = format!("match {scrutinee} {{\n");
            for (key, value) in arms {
                body.push_str(&format!("    {key} => {value},\n"));
            }
            if let Some(default) = default {
                body.push_str(&format!("    _ => {default},\n"));
            }
            body.push('}');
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
            let (signature_text, name, declared, ret) = match signature {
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
                    // The body is the source's own arithmetic; its declared
                    // width is authoritative. Any integer width is the same
                    // law; a float or a non-numeric return refuses.
                    if rheo_reason::adapter::type_kind(&ret) != Some("int") {
                        return Err(format!("the signature returns `{ret}`, not an integer"));
                    }
                    (signature.to_string(), name, declared, ret)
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
                    (
                        signature_text,
                        "computed".to_string(),
                        identifiers.clone(),
                        "i64".to_string(),
                    )
                }
            };
            // The declared signature binds the prose slots positionally:
            // `a + b` with `(x, y)` is `x + y`.
            let mapped = |side: &str| -> String {
                // A prose slot that names a declared parameter *is* that
                // parameter: `limit - used` must not be swapped into the
                // signature's order. Only a generic slot (`a + b`) binds
                // positionally.
                if declared.iter().any(|param| param == side) {
                    return side.to_string();
                }
                identifiers
                    .iter()
                    .position(|identifier| identifier == side)
                    .and_then(|at| declared.get(at))
                    .cloned()
                    .unwrap_or_else(|| side.to_string())
            };
            let term = rheo_reason::adapter::SpannedTerm::parse(&format!(
                "{} {op} {}",
                mapped(left),
                mapped(right)
            ))
            .ok_or("a compute body must be a closed term")?;
            let body = term.emit_rust();
            let mut source = format!("{signature_text} {{\n    {body}\n}}\n");
            let test = match declared.as_slice() {
                [param] => derived_unary_test(&name, param, &body, &ret),
                [first, second] => derived_binary_test(&name, first, second, &body, &ret),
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
        Body::FilterMap {
            collection,
            param,
            value,
        } => {
            let signature = signature.ok_or("a filter_map body needs the declared signature")?;
            let (name, _parameter, _ret) = signature_parts(signature)
                .ok_or("the signature has no function name, parameter, and return")?;
            let body = format!(
                "{collection}.into_iter().filter_map(|{param}| {value}).collect::<Vec<_>>()"
            );
            Ok(Generated {
                source: function_source(signature, &body),
                name,
                body,
                params: Vec::new(),
                sample: Vec::new(),
                expected: false,
            })
        }
        Body::Transform(transform) => {
            // The declared return fixes the chain's element and its tail. The
            // element is the signature's: a map is a projection, not integer
            // arithmetic. A primitive element is copied; a reference or an
            // owned value is iterated as it is.
            let (signature_text, name, iter, kind, element) = match signature {
                Some(signature) => {
                    let (name, param, ret) = signature_parts(signature)
                        .ok_or("the signature has no function name, parameter, and return")?;
                    let kind = ret_kind(&ret).ok_or_else(|| {
                        format!(
                            "the signature returns `{ret}`, not a collection, an `Option`, a \
                             `Result<Vec<_>>` or an `impl Iterator`"
                        )
                    })?;
                    let element = ret_element(&ret, kind).ok_or_else(|| {
                        format!("the signature's return `{ret}` states no element")
                    })?;
                    (signature.to_string(), name, param, kind, element)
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
                        RetKind::Collection,
                        "i64".to_string(),
                    )
                }
            };
            // A `Result<Vec<…>>` collects a `Result` per element; a chain with
            // no map cannot produce one, so it refuses by name instead of
            // emitting a turbofish the compiler would reject. The map's own
            // value is the source's expression: the compiler checks that it is
            // a `Result`, and the emitter never sniffs its spelling.
            if kind == RetKind::ResultCollection && transform.map.is_none() {
                return Err(
                    "a `Result<Vec<…>>` transform needs a map whose value is a `Result`"
                        .to_string(),
                );
            }
            let primitive = matches!(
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
            // A binder the sentence quoted as a *pattern* (`|&value|`) is the
            // source's closure form. The element is not copied again, and the
            // pattern is written verbatim; only a bare-name binder takes the
            // type-derived `.copied()` and the `|&name|` spelling.
            let pattern_binder = transform
                .filter
                .as_ref()
                .and_then(|filter| filter.variable())
                .is_some_and(|binder| !is_identifier(binder));
            // A predicate the source wrote with its own deref (`**value`) is
            // a reference read: adding `.copied()` would make the same text a
            // double deref of an owned integer (E0614). Keep the source's
            // borrowed chain; the map and its reference arithmetic compile.
            let deref_predicate = transform
                .filter
                .as_ref()
                .and_then(|filter| filter.predicate())
                .is_some_and(|predicate| predicate.trim_start().starts_with('*'));
            if transform.copied && deref_predicate {
                return Err(
                    "a copied chain carries an owned predicate; state the deref form".to_string(),
                );
            }
            // A map whose value reads a field or calls a method on the element
            // (`|v| v.id`) borrows it: the source wrote no `.copied()`, and
            // inserting one would change the chain the sentence states.
            let map_receiver = transform.map.as_ref().is_some_and(|(param, value)| {
                let value = value.trim_start();
                value == param || value.starts_with(&format!("{param}."))
            });
            let copied = match kind {
                // An `Option` is a value, not a slice: it has no `.copied()`,
                // and its map already receives `T` (its filter receives `&T`).
                RetKind::Option => false,
                // A fallible map yields `Result<T, E>` per element, so the
                // return's element says nothing about the input's; only the
                // sentence's own `copied` is trusted.
                RetKind::ResultCollection => transform.copied,
                RetKind::Collection | RetKind::Iterator => {
                    transform.copied
                        || (primitive && !pattern_binder && !deref_predicate && !map_receiver)
                }
            };
            let cloned = transform.cloned;
            // A borrowed slice filtered into an owned collection needs a copy
            // form: `Vec<T>` has no `FromIterator<&T>`, so a plain `.collect()`
            // cannot build it. The sentence, not a guess, states the element's
            // ownership.
            if kind == RetKind::Collection
                && transform.filter.is_some()
                && !copied
                && !cloned
                && transform.map.is_none()
                && rheo_reason::adapter::place(&transform.collection)
                && !transform.collection.contains('(')
                && !element.trim_start().starts_with('&')
            {
                return Err("the declared return needs owned elements; state `cloned`".to_string());
            }
            // The declared return type fixes the tail: a collection collects,
            // a fallible collection collects a `Result`, and an `Option` or a
            // lazy iterator is the chain itself.
            let body = format!(
                "{}{}",
                rust_chain(transform, copied, signature, kind, claim)?,
                kind.tail()
            );
            let mut source = format!("{signature_text} {{\n    {body}\n}}\n");
            if kind == RetKind::Collection
                && let Some(test) = derived_test(&name, &iter, &body, &[&[-1, 2, 3], &[1, 2, 3]])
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
        Body::Reduce {
            collection,
            reduction,
            transform,
            identity,
        } => {
            let identity_text = identity.as_deref().unwrap_or("0");
            // The prefix is the clause sequence before the value. This emitter
            // does not carry it, and dropping it would drop the binds the
            // collection depends on: refuse by name rather than emit them away.
            if !transform.prefix.is_empty() {
                return Err("a reduction after statements is not declared for Rust".to_string());
            }
            // The declaration states an integer reduction's type: `i64` is the
            // unannotated default, not a fact that overrides `-> i32`. The
            // iterator's `.sum()` infers the declared type from the return.
            let declared_integer = |ty: &str| {
                matches!(
                    ty,
                    "i8" | "i16"
                        | "i32"
                        | "i64"
                        | "i128"
                        | "isize"
                        | "u8"
                        | "u16"
                        | "u32"
                        | "u64"
                        | "u128"
                        | "usize"
                )
            };
            let expected: String = match reduction {
                Reduction::Count => "usize".to_string(),
                Reduction::Average => "f64".to_string(),
                Reduction::Min | Reduction::Max if identity.is_none() => signature
                    .and_then(signature_parts)
                    .map(|(_, _, ret)| ret)
                    .filter(|ret| ret.starts_with("Option<"))
                    .unwrap_or_else(|| "Option<i64>".to_string()),
                _ => signature
                    .and_then(signature_parts)
                    .map(|(_, _, ret)| {
                        if transform.fallible {
                            result_ok(&ret).unwrap_or(ret)
                        } else {
                            ret
                        }
                    })
                    .filter(|ty| declared_integer(ty))
                    .unwrap_or_else(|| "i64".to_string()),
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
                Reduction::Max => ".max()",
                Reduction::Min => ".min()",
                Reduction::Count => ".count()",
                Reduction::Average => "",
            };
            // A fold's map is read through the loop variable's reference (the
            // source iterated `&T`); a request's map is written in values and
            // copies first. An identity reduction copies.
            // Count needs no owned elements unless its filter is a threshold:
            // that closure dereferences (`|x| *x < 0`), while a predicate
            // filter reads the reference directly (`|line| line.level`). Copy
            // only when a map, a value reduction, or a threshold reads `T`.
            let copies_filter = transform
                .filter
                .as_ref()
                .is_some_and(|filter| filter.predicate().is_none());
            // A projection borrows the element; only a computed element is
            // copied before the reduction.
            let copied = !transform.map_ref
                && !transform.map_borrows()
                && (!matches!(reduction, Reduction::Count) || copies_filter);
            // A fallible element sums into a `Result`; the writer unwraps it
            // with `?` inside the function's own `Ok`. The error type is
            // inferred from the return.
            let body = if transform.fallible {
                let chain = rust_chain(transform, false, signature, RetKind::Collection, claim)?;
                let suffix = match reduction {
                    Reduction::Sum => format!(".sum::<Result<{expected}, _>>()"),
                    Reduction::Product => format!(".product::<Result<{expected}, _>>()"),
                    _ => return Err("a fallible reduction is a sum or a product".to_string()),
                };
                format!("Ok({chain}{suffix}?)")
            } else if matches!(reduction, Reduction::Average) {
                let chain = rust_chain(transform, copied, signature, RetKind::Collection, claim)?;
                format!(
                    "if {chain}.count() == 0 {{ {identity_text} as f64 }} else {{ {chain}.sum::<i64>() as f64 / {chain}.count() as f64 }}"
                )
            } else if matches!(reduction, Reduction::Count)
                && transform.filter.is_none()
                && transform.map.is_none()
                && signature_text
                    .split(&format!("{iter}:"))
                    .nth(1)
                    .is_some_and(|rest| {
                        let ty = rest.split([',', ')']).next().unwrap_or("").trim();
                        ty == "&str" || ty == "String" || ty == "&String"
                    })
            {
                // A bare `&str` has no `.iter()`; counting its words is
                // the only count a text parameter supports.
                format!("{iter}.split_whitespace().count()")
            } else {
                format!(
                    "{}{tail}",
                    rust_chain(transform, copied, signature, RetKind::Collection, claim)?
                )
            };
            let mut source = format!("{signature_text} {{\n    {body}\n}}\n");
            let testable = !transform.fallible
                && !matches!(reduction, Reduction::Average)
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

/// The tail policy of a declared return: what the chain ends with, and whether
/// its head is iterated.
///
/// One consumer today (the Rust emitter); promote to a shared `RetShape` when a
/// second language emits optional, fallible, or lazy tails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RetKind {
    /// `Vec<T>`, a set, a deque: `.collect()`.
    Collection,
    /// `Option<T>`: the value's own chain, no tail.
    Option,
    /// `Result<Vec<T>, E>`: `.collect()`; the declared return fixes the
    /// collected type, so the source's own spelling is kept.
    ResultCollection,
    /// `impl Iterator<Item = T> + …`: the chain itself.
    Iterator,
}

impl RetKind {
    /// The suffix that turns the chain into the declared return.
    fn tail(self) -> &'static str {
        match self {
            RetKind::Collection => ".collect()",
            RetKind::ResultCollection => ".collect()",
            RetKind::Option | RetKind::Iterator => "",
        }
    }

    /// Whether the receiver is a slice-like value that the chain iterates. An
    /// `Option` is a value, not a slice, so it has no `.iter()`.
    fn iterates(self) -> bool {
        !matches!(self, RetKind::Option)
    }
}

/// The declared type spelling → its tail policy, in precedence order: a
/// `Vec<T>` is a collection before it is anything else, and an
/// `Option<Vec<T>>` is an `Option`.
fn ret_kind(ret: &str) -> Option<RetKind> {
    let ret = ret.trim();
    [
        (RetKind::Collection, container_element(ret).is_some()),
        (RetKind::Option, option_element(ret).is_some()),
        (
            RetKind::ResultCollection,
            result_collection_element(ret).is_some(),
        ),
        (RetKind::Iterator, iterator_item(ret).is_some()),
    ]
    .into_iter()
    .find_map(|(kind, matches)| matches.then_some(kind))
}

/// The element of the declared return under its tail policy.
fn ret_element(ret: &str, kind: RetKind) -> Option<String> {
    match kind {
        RetKind::Collection => container_element(ret).map(|element| element.trim().to_string()),
        RetKind::Option => option_element(ret),
        RetKind::ResultCollection => result_collection_element(ret),
        RetKind::Iterator => iterator_item(ret),
    }
}

/// The element type of a declared collection return (`Vec<T>`, `BTreeSet<T>`,
/// `HashSet<T>`, `VecDeque<T>`). A collection consumer states its own element;
/// the container is the signature's, and `.collect()` infers it.
fn container_element(ret: &str) -> Option<&str> {
    let ret = ret.trim();
    ["Vec<", "BTreeSet<", "HashSet<", "VecDeque<"]
        .iter()
        .find_map(|prefix| ret.strip_prefix(prefix)?.strip_suffix('>'))
}

/// `Option<T>`'s element. `Option<Vec<T>>` is an `Option`, not a collection.
fn option_element(ret: &str) -> Option<String> {
    let inner = ret.trim().strip_prefix("Option<")?.strip_suffix('>')?;
    let inner = inner.trim();
    (!inner.is_empty()).then(|| inner.to_string())
}

/// `Result<Vec<T>, E>`'s element.
fn result_collection_element(ret: &str) -> Option<String> {
    let ok = result_ok(ret)?;
    container_element(&ok).map(|element| element.trim().to_string())
}

/// `impl Iterator<Item = T> + …`'s item. Only the outer type is an iterator; a
/// nested `Item` type (`(i64, i64)`) is still one element.
fn iterator_item(ret: &str) -> Option<String> {
    let generics = ret.trim().strip_prefix("impl Iterator<")?;
    let mut depth = 1usize;
    let mut close = None;
    for (at, ch) in generics.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(at);
                    break;
                }
            }
            _ => {}
        }
    }
    let (binding, item) = generics[..close?].split_once('=')?;
    let item = item.trim();
    (binding.trim() == "Item" && !item.is_empty()).then(|| item.to_string())
}

/// The `Ok` type of a declared `Result<T, E>` return.
fn result_ok(ret: &str) -> Option<String> {
    let inner = ret.trim().strip_prefix("Result<")?.strip_suffix('>')?;
    let (ok, _) = inner.split_once(',')?;
    let ok = ok.trim();
    (!ok.is_empty()).then(|| ok.to_string())
}

/// `xs.iter()[.copied()][.filter(...)][.map(...)]`.
/// The declared type of a parameter, from the signature string.
fn param_type<'a>(signature: &'a str, name: &str) -> Option<&'a str> {
    let open = signature.find('(')?;
    let close = signature[open..].find(')')? + open;
    for param in signature[open + 1..close].split(',') {
        let (param_name, ty) = param.split_once(':')?;
        if param_name.trim() == name {
            return Some(ty.trim());
        }
    }
    None
}

fn rust_chain(
    transform: &rheo_reason::adapter::Transform,
    copied: bool,
    signature: Option<&str>,
    kind: RetKind,
    claim: &str,
) -> Result<String, String> {
    let mut out = if kind.iterates()
        && rheo_reason::adapter::place(&transform.collection)
        && !transform.collection.contains('(')
    {
        format!("{}.iter()", transform.collection)
    } else {
        transform.collection.clone()
    };
    if copied {
        out.push_str(".copied()");
    }
    if let Some(filter) = &transform.filter {
        if let Some(predicate) = filter.value_predicate() {
            // `Iterator::filter` passes `&Item`, so a value predicate must
            // destructure even after `.copied()`. A field/method receiver
            // keeps the reference (`|flow| flow.dimension`), exactly as the
            // source wrote it; a value use destructures (`|&value|`).
            // An element that is already a reference (`&[&str]`) binds
            // `|word|`; a value element (`&[i64]`) destructures `|&word|`.
            let element_ref = signature
                .and_then(|signature| param_type(signature, &transform.collection))
                .is_some_and(|ty| ty.starts_with("&[&"));
            let destructures = !element_ref
                && (filter
                    .predicate()
                    .is_some_and(|text| text.trim_start().starts_with('*'))
                    || !filter.by_ref());
            // A cloned element is still a reference at the filter; the
            // closure reads it directly. A value predicate would compare a
            // reference, so it needs `copied`.
            if transform.cloned && destructures {
                return Err(
                    "a cloned filter needs a field or method predicate; use `copied` for a value"
                        .to_string(),
                );
            }
            // A predicate that keeps the source's own deref (`*x`, `**x`) is
            // bound by the source's name: `|&x|` would remove one reference
            // under a deref the source already wrote. A binder the sentence
            // *stated* (`keeps each copied v in …`) is the source's own
            // closure shape; only a binder *derived* from the element (the
            // legacy `keeps the xs when …`) is made to destructure.
            let stated = claim.contains("keeps each ");
            let by_value = destructures
                && !stated
                && !transform.cloned
                && !predicate.trim_start().starts_with('*');
            match filter.variable() {
                // The sentence's binder may already be the pattern.
                Some(var) if !is_identifier(var) => {
                    out.push_str(&format!(".filter(|{var}| {predicate})"))
                }
                Some(var) if by_value => out.push_str(&format!(".filter(|&{var}| {predicate})")),
                Some(var) => out.push_str(&format!(".filter(|{var}| {predicate})")),
                None => out.push_str(&format!(".filter(|_| {predicate})")),
            }
        } else {
            let threshold = filter
                .threshold()
                .parse::<i64>()
                .map_err(|_| "a filter threshold must be a literal".to_string())?;
            let binder = filter.binder().unwrap_or("x");
            if is_identifier(binder) {
                out.push_str(&format!(
                    ".filter(|{binder}| *{binder} {} {threshold})",
                    filter.operator()
                ));
            } else {
                // A pattern binder (`&x`) already destructures: the source's
                // predicate names the inner binding, and a `*` would deref a
                // reference the pattern removed (`|&x| *&x > 0` is E0614).
                let inner = binder.trim_start_matches(['&', '*']);
                out.push_str(&format!(
                    ".filter(|{binder}| {inner} {} {threshold})",
                    filter.operator()
                ));
            }
        }
    }
    if let Some((param, value)) = &transform.map {
        // A destructuring binder is the source's pattern; this emitter spells
        // the Rust patterns it has (a name, `&name`, a tuple). A bare comma
        // list is Python's spelling and refuses.
        if !closure_pattern(param) {
            return Err("a destructuring map binder is not declared for Rust".to_string());
        }
        out.push_str(&format!(".map(|{param}| {value})"));
    }
    // A cloned element is owned after the transform; a copied one was owned
    // before the filter.
    if transform.cloned {
        out.push_str(".cloned()");
    }
    Ok(out)
}

/// An `if` statement, collapsing `else { if … }` to `else if …`. A single
/// nested `When` with no sibling statement is the else-if form.
fn rust_when(
    cond: &str,
    then: &[rheo_reason::adapter::Stmt],
    otherwise: &[rheo_reason::adapter::Stmt],
    indent: usize,
    lead: &str,
    value: bool,
) -> Result<String, String> {
    use rheo_reason::adapter::Stmt;
    let pad = "    ".repeat(indent);
    let mut out = format!("{pad}{lead}if {cond} {{\n");
    out.push_str(&rust_sequence(then, indent + 1, false, value)?);
    // Only a composed chain collapses to `else if`: its arms were flattened
    // from `else if` in the source. A braced `else` keeps its nested `if`.
    if let [
        Stmt::When {
            cond,
            then,
            otherwise,
            chained: true,
            ..
        },
    ] = otherwise
    {
        out.push_str(&rust_when(cond, then, otherwise, indent, "} else ", value)?);
    } else if otherwise.is_empty() {
        out.push_str(&format!("{pad}}}\n"));
    } else {
        out.push_str(&format!("{pad}}} else {{\n"));
        out.push_str(&rust_sequence(otherwise, indent + 1, false, value)?);
        out.push_str(&format!("{pad}}}\n"));
    }
    Ok(out)
}

/// The Rust spelling of a neutral mutation: one row per `StateRelation`.
/// The place and the value are holes; the row decides only the surface.
fn rust_state_call(
    collection: &str,
    op: &rheo_reason::adapter::StateRelation,
    value: Option<&rheo_reason::adapter::Expr>,
) -> Result<String, String> {
    use rheo_reason::adapter::{Expr, StateRelation};
    let rendered = match value {
        Some(Expr::Text(text) | Expr::Code(text)) => Some(text.clone()),
        _ => None,
    };
    let needs_value = || {
        rendered
            .clone()
            .ok_or_else(|| "a mutation needs one value".to_string())
    };
    Ok(match op {
        StateRelation::InsertFront => format!("{collection}.insert(0, {});", needs_value()?),
        StateRelation::Append => format!("{collection}.push({});", needs_value()?),
        StateRelation::DropLast => format!("{collection}.pop();"),
        StateRelation::DropFirst => format!("{collection}.remove(0);"),
        StateRelation::Set => format!("{collection} = {};", needs_value()?),
        StateRelation::Add => format!("{collection} += {};", needs_value()?),
        StateRelation::Subtract => format!("{collection} -= {};", needs_value()?),
        StateRelation::Multiply => format!("{collection} *= {};", needs_value()?),
        StateRelation::Divide => format!("{collection} /= {};", needs_value()?),
        StateRelation::AppendText => format!("{collection}.push({});", needs_value()?),
    })
}

fn reindent(value: &str, pad: &str) -> String {
    let mut lines = value.lines();
    let Some(first) = lines.next() else {
        return String::new();
    };
    let mut out = first.trim_start().to_string();
    for line in lines {
        if line.trim().is_empty() {
            out.push('\n');
            continue;
        }
        let shift = line.len() - line.trim_start().len();
        out.push_str(&format!(
            "\n{pad}{}{}",
            " ".repeat(shift),
            line.trim_start()
        ));
    }
    out
}

fn rust_sequence(
    stmts: &[rheo_reason::adapter::Stmt],
    indent: usize,
    unit: bool,
    value_tail: bool,
) -> Result<String, String> {
    use rheo_reason::adapter::{Expr, Stmt};
    let pad = "    ".repeat(indent);
    let inner = "    ".repeat(indent + 1);
    let mut out = String::new();
    for (at, stmt) in stmts.iter().enumerate() {
        match stmt {
            Stmt::Let {
                decl,
                value: Expr::Text(text) | Expr::Code(text),
                ..
            } => out.push_str(&format!("{pad}let {decl} = {};\n", reindent(text, &pad))),
            Stmt::Let { .. } => return Err("a sequence binding is a quoted value".to_string()),
            Stmt::Store { value, .. } => {
                // A block statement (`if`, `match`, `loop`, …) is not
                // terminated: a `;` after the brace is a separate empty
                // statement, and the source does not carry one.
                let value = reindent(value, &pad);
                // An unterminated expression in the last position of a
                // value-producing sequence *is* the value: the source wrote
                // `if c { text } else { tail }`, not `text;`.
                if value_tail
                    && at + 1 == stmts.len()
                    && !value.trim_end().ends_with(';')
                    && !rheo_reason::adapter::block_statement(&value)
                {
                    out.push_str(&format!("{pad}{value}\n"));
                } else if value.trim_end().ends_with(';') {
                    // A restated span carries its own terminator.
                    out.push_str(&format!("{pad}{value}\n"));
                } else if rheo_reason::adapter::block_statement(&value) {
                    out.push_str(&format!("{pad}{value}\n"));
                } else {
                    out.push_str(&format!("{pad}{};\n", reindent(&value, &pad)));
                }
            }
            Stmt::Return { value, .. } => {
                // In a unit function, a control expression or macro at the
                // tail is a statement: the source writes `match …` or
                // `println!(…);`, not `return …`. A return inside an arm is an
                // early return and keeps the keyword (`unit` is false there).
                if rheo_reason::adapter::is_value_product(value) {
                    return Err("a tuple return is not declared for Rust".to_string());
                }
                let tail = unit && at + 1 == stmts.len();
                if value.trim().is_empty() {
                    out.push_str(&format!("{pad}return;\n"));
                } else if tail && rheo_reason::adapter::block_statement(value) {
                    out.push_str(&format!("{pad}{value}\n"));
                } else if tail {
                    out.push_str(&format!("{pad}{value};\n"));
                } else {
                    out.push_str(&format!("{pad}return {};\n", reindent(value, &pad)));
                }
            }
            Stmt::Match { scrutinee, arms } => {
                out.push_str(&format!("{pad}match {scrutinee} {{\n"));
                let arm_pad = format!("{pad}    ");
                for (pattern, body, tail, inline) in arms {
                    // An unbraced arm is one statement: the comma is its
                    // separator, so it keeps the inline position. An
                    // expression and an early return both survive there; a
                    // block statement needs braces.
                    if *inline {
                        let text = match body.as_slice() {
                            [Stmt::Store { value, .. }] => Some(value.clone()),
                            [Stmt::Return { value, .. }] if value.trim().is_empty() => {
                                Some("return".to_string())
                            }
                            [Stmt::Return { value, .. }] => Some(format!("return {value}")),
                            _ => None,
                        };
                        if let Some(text) = text {
                            out.push_str(&format!("{arm_pad}{pattern} => {text},\n"));
                            continue;
                        }
                    }
                    out.push_str(&format!("{arm_pad}{pattern} => {{\n"));
                    out.push_str(&rust_sequence(body, indent + 2, false, false)?);
                    if let Some(tail) = tail {
                        out.push_str(&format!("{arm_pad}    {tail}\n"));
                    }
                    out.push_str(&format!("{arm_pad}}}\n"));
                }
                out.push_str(&format!("{pad}}}\n"));
            }
            Stmt::ReturnIf { cond, value, .. } => {
                if rheo_reason::adapter::is_value_product(value) {
                    return Err("a tuple return is not declared for Rust".to_string());
                }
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
                ..
            } => {
                let call = rust_state_call(collection, op, mutated.as_ref())?;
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
                // Only the last statement of a value-producing sequence is the
                // function's value; an earlier `if` is a statement.
                let arm_value = value_tail && at + 1 == stmts.len();
                out.push_str(&rust_when(cond, then, otherwise, indent, "", arm_value)?);
            }
            Stmt::While {
                cond,
                body,
                completion,
            } => {
                if completion.is_some() {
                    return Err("a Rust while has no completion arm".to_string());
                }
                out.push_str(&format!("{pad}while {cond} {{\n"));
                out.push_str(&rust_sequence(body, indent + 1, unit, false)?);
                out.push_str(&format!("{pad}}}\n"));
            }
            Stmt::With { .. } => {
                return Err("a with scope is not declared for Rust".to_string());
            }
            Stmt::Try { .. } => {
                return Err("a try recovery is not declared for Rust".to_string());
            }
            Stmt::Loop {
                keyword,
                pattern,
                iter,
                body,
                completion,
            } => {
                let eternal = pattern.trim().is_empty() && iter.trim().is_empty();
                if !(keyword == "for" || (keyword == "loop" && eternal)) {
                    return Err(format!("`{keyword}` is not declared for Rust"));
                }
                if completion.is_some() {
                    return Err("a loop's completion arm is not declared for Rust".to_string());
                }
                // No header is the eternal loop.
                if pattern.trim().is_empty() && iter.trim().is_empty() {
                    out.push_str(&format!("{pad}loop {{\n"));
                } else {
                    out.push_str(&format!("{pad}for {pattern} in {iter} {{\n"));
                }
                out.push_str(&rust_sequence(body, indent + 1, unit, false)?);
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

/// A statement with its own terminator: a control block needs none, an
/// expression block keeps the `;` the source wrote, and a plain statement is
/// terminated.
fn terminated(statement: &str) -> String {
    let statement = statement.trim();
    if rheo_reason::adapter::expression_block(statement) {
        format!("{statement};\n")
    } else if rheo_reason::adapter::block_statement(statement) {
        format!("{statement}\n")
    } else {
        format!("{statement};\n")
    }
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
    rheo_reason::adapter::SpannedTerm::parse(text)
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
    let value = rheo_reason::adapter::evaluate(text, &[], &std::collections::BTreeMap::new())
        .ok()?
        .value;
    match value {
        rheo_reason::adapter::Value::Int(number) => Some(number.to_string()),
        rheo_reason::adapter::Value::Bool(flag) => Some(flag.to_string()),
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

/// A Rust closure pattern the emitter can spell: a name, a reference to a
/// name or a tuple (`&x`, `(a, b)`, `&(a, b)`).
fn closure_pattern(text: &str) -> bool {
    let text = text.trim();
    let rest = text.strip_prefix('&').map(str::trim_start).unwrap_or(text);
    is_identifier(rest) || (rest.starts_with('(') && rest.ends_with(')'))
}

/// A derived test for one integer parameter: evaluate the body at 3.
fn derived_unary_test(name: &str, param: &str, body: &str, ret: &str) -> Option<String> {
    // A sample must be a literal the declared type accepts: `3` is valid for
    // every integer width, so a unary sample needs no type test beyond int.
    let _ = ret;
    let outcome =
        rheo_reason::adapter::evaluate(body, &[(param, Value::Int(3))], &BTreeMap::new()).ok()?;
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
    // The list closes at the parenthesis that balances the first one: a
    // parameter type (`&[u32]`, `Option<(A, B)>`) may carry its own.
    let params = signature.split_once('(')?.1;
    let mut depth = 1i32;
    let mut end = params.len();
    for (offset, ch) in params.char_indices() {
        match ch {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' => {
                depth -= 1;
                if depth == 0 {
                    end = offset;
                    break;
                }
            }
            _ => {}
        }
    }
    // A method's receiver is not a named parameter; a parameterless function
    // has none at all, and its body may still be a collection projection.
    let param = params[..end]
        .split(',')
        .filter_map(|part| part.split_once(':').map(|(name, _)| name))
        .map(|name| name.trim().trim_start_matches("mut ").trim())
        .find(|name| !name.is_empty() && !name.contains("self"))
        .unwrap_or_default()
        .to_string();
    let ret = rheo_reason::adapter::declared_return(signature)?;
    Some((name, param, ret))
}

/// Every named parameter of a declared signature. A method receiver (`self`,
/// `&self`) is not a parameter name; a type's own `,` stays inside its
/// `<>`/`()`/`[]`.
fn signature_params(signature: &str) -> Vec<String> {
    let Some((_, params)) = signature.split_once('(') else {
        return Vec::new();
    };
    let mut depth = 1i32;
    let mut end = params.len();
    let mut parts: Vec<&str> = Vec::new();
    let mut start = 0usize;
    for (offset, ch) in params.char_indices() {
        match ch {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' => {
                depth -= 1;
                if depth == 0 {
                    end = offset;
                    break;
                }
            }
            ',' if depth == 1 => {
                parts.push(&params[start..offset]);
                start = offset + 1;
            }
            _ => {}
        }
    }
    parts.push(&params[start..end]);
    parts
        .into_iter()
        .filter_map(|part| part.split_once(':').map(|(name, _)| name))
        .map(|name| name.trim().trim_start_matches("mut ").trim())
        .filter(|name| !name.is_empty() && !name.contains("self"))
        .map(str::to_string)
        .collect()
}

/// A lowercase bare identifier in a pattern position is an irrefutable
/// binding, not a value: `match x { empty => ... }` binds everything. Rust
/// warns; it does not reject, so the emitter must refuse it by name.
fn irrefutable_binding(pattern: &str) -> bool {
    pattern
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_lowercase() || first == '_')
        && pattern != "_"
        && !matches!(pattern, "true" | "false")
        && pattern
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// A test module for a derived body, with expected values computed by the
/// evaluator on integer-list samples. `None` when the body cannot be run.
fn derived_test(name: &str, iter: &str, body: &str, samples: &[&[i64]]) -> Option<String> {
    let consts = std::collections::BTreeMap::new();
    let mut lines = Vec::new();
    for sample in samples {
        let value = rheo_reason::adapter::Value::List(
            sample
                .iter()
                .map(|v| rheo_reason::adapter::Value::Int(*v))
                .collect(),
        );
        let out = rheo_reason::adapter::evaluate(body, &[(iter, value)], &consts)
            .ok()?
            .value;
        let expected = match &out {
            rheo_reason::adapter::Value::Int(number) => number.to_string(),
            rheo_reason::adapter::Value::List(items) => format!(
                "vec![{}]",
                items
                    .iter()
                    .filter_map(|item| match item {
                        rheo_reason::adapter::Value::Int(number) => Some(number.to_string()),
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
    let ret = rheo_reason::adapter::declared_return(signature)?;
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
        if rheo_reason::adapter::type_kind(ty) != Some("int") {
            return None;
        }
        names.push(name.trim().trim_start_matches("mut ").to_string());
    }
    let ret = rheo_reason::adapter::declared_return(signature)?;
    (names.len() == 2).then_some((name, names, ret))
}

/// A test module for a derived binary body; expected values come from the
/// evaluator on two integer samples that avoid a zero divisor.
fn derived_binary_test(
    name: &str,
    left: &str,
    right: &str,
    body: &str,
    ret: &str,
) -> Option<String> {
    let consts = std::collections::BTreeMap::new();
    // The declared width is the sample's law: an unsigned parameter cannot
    // take `-7`, and an unsigned subtraction cannot take a negative result.
    let unsigned = ret.trim().starts_with('u');
    // Both orders: a subtraction is safe only when the left slot is the
    // larger, and the sample must not panic in debug.
    let pairs: &[(i64, i64)] = if unsigned {
        &[(6, 3), (3, 6), (9, 2), (2, 9)]
    } else {
        &[(6, 3), (-7, 2)]
    };
    let mut lines = Vec::new();
    for (a, b) in pairs {
        let out = rheo_reason::adapter::evaluate(
            body,
            &[
                (left, rheo_reason::adapter::Value::Int(*a)),
                (right, rheo_reason::adapter::Value::Int(*b)),
            ],
            &consts,
        )
        .ok()?
        .value;
        let rheo_reason::adapter::Value::Int(expected) = out else {
            return None;
        };
        if unsigned && expected < 0 {
            continue;
        }
        lines.push(format!("assert_eq!({name}({a}, {b}), {expected});"));
    }
    if lines.is_empty() {
        return None;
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

/// Synthesize a small Rust function and its test from a mechanism `Spec`.
/// Only a declared guard relation and action vocabulary are accepted; anything
/// else refuses.
pub fn synth(spec: &Spec) -> Result<Generated, String> {
    synth_with(spec, None)
}

/// The effects a body mechanism may carry, and the ones that make it a body.
/// The two sets are the mechanism table's body row: a spec is a body when it
/// carries a body-required kind and nothing outside the body kinds. Value laws
/// (`fold`, `case`, `eval`, a string predicate) are disjoint from it, so a spec
/// is claimed by exactly one law.
pub(crate) const BODY_KINDS: &[&str] = &[
    "unit",
    "bind",
    "return",
    "state",
    "guard",
    "arm",
    "when",
    "otherwise",
    "endwhen",
    "dispatch",
    "map_ref",
    "any",
    "all",
    "arm",
    "endarm",
    "enddispatch",
    "fold",
    "if_value",
    "completed",
    "if_value_block",
    "if_default",
    "first",
    "first_index",
    "argmin_index",
    "argmin_element",
    "if_default_block",
    "match_value",
    "match_default",
    "compute",
    "reduce",
    "filter",
    "map",
    "loop",
    "while",
    "endwhile",
    "endwith",
    "try",
    "except",
    "endtry",
    "loop_sum",
    "loop_product",
    "quote",
    "stmt",
    "join",
    "endloop",
    "retif",
    "if_value",
    "if_value_block",
];
pub const BODY_REQUIRED: &[&str] = &[
    "fold",
    "unit",
    "bind",
    "state",
    "any",
    "all",
    "first",
    "first_index",
    "argmin_index",
    "argmin_element",
    "when",
    "dispatch",
    "arm",
    "compute",
    "reduce",
    "map_ref",
    "filter",
    "map",
    "loop",
    "while",
    "loop_sum",
    "loop_product",
    "quote",
    "stmt",
    "join",
    "endloop",
    "retif",
];

pub fn body_shaped(spec: &Spec) -> bool {
    spec.effects
        .iter()
        .any(|effect| BODY_REQUIRED.contains(&effect.kind))
        && spec
            .effects
            .iter()
            .all(|effect| BODY_KINDS.contains(&effect.kind))
}

/// Synthesize with the declared signature of the function being recomposed.
/// A binding needs it; a self-contained return does not.
pub fn synth_with(spec: &Spec, signature: Option<&str>) -> Result<Generated, String> {
    let made = synth_inner(spec, signature)?;
    // A backtick *outside a string* is a sentence that leaked past the
    // projection; inside a string it is data (`format!("`{}`", x)`).
    if let Some(at) = leaked_at(&made.source).or_else(|| leaked_at(&made.body)) {
        // Show the offending neighbourhood, not the head: the leak is rarely
        // in the first line.
        let body = &made.body;
        let low = at.saturating_sub(60);
        let high = (at + 60).min(body.len());
        let low = body.floor_char_boundary(low);
        let high = body.ceil_char_boundary(high);
        return Err(format!(
            "the body is a sentence, not code: …{}…",
            &body[low..high]
        ));
    }
    Ok(made)
}

/// Compose clause specs about one subject into one program: a marker struct
/// plus an `impl` block whose associated functions are the clause bodies
/// verbatim (each clause synthesized by the one clause law, then seated),
/// and one generated test per clause. A clause that refuses, or two clauses
/// naming the same method, refuses the whole composition by name.
pub fn synth_composed(composed: &ComposedSpec) -> Result<Generated, String> {
    let subject = ident(&composed.subject);
    let ty = pascal_case(&subject);
    let mut methods: Vec<String> = Vec::new();
    let mut tests: Vec<String> = Vec::new();
    let mut bodies: Vec<String> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (index, spec) in composed.clauses.iter().enumerate() {
        let plan = device_clause_plan(spec, &subject)
            .map_err(|error| format!("clause {}: {error}", index + 1))?;
        if seen.contains(&plan.name) {
            return Err(format!(
                "clause {} repeats method `{}`",
                index + 1,
                plan.name
            ));
        }
        seen.push(plan.name.clone());
        let lit = |lit: &PlanLit| match lit {
            PlanLit::Bool(b) => b.to_string(),
            PlanLit::Int(n) => n.to_string(),
            PlanLit::Str(text) => format!("\"{text}\""),
        };
        let params: Vec<String> = plan
            .params
            .iter()
            .map(|(name, kind)| format!("{name}: {}", if *kind == "bool" { "bool" } else { "i64" }))
            .collect();
        let (ret, body_text) = match &plan.body {
            DeviceBody::Identity(name) => ("bool", name.clone()),
            DeviceBody::Negated(name) => ("bool", format!("!{name}")),
            DeviceBody::Compare { lhs, op, rhs } => ("bool", format!("{lhs} {op} {rhs}")),
            DeviceBody::ReportIf {
                subject,
                negated,
                value,
            } => (
                "&'static str",
                format!(
                    "if {}{subject} {{ \"{value}\" }} else {{ \"\" }}",
                    if *negated { "!" } else { "" }
                ),
            ),
            DeviceBody::ConstBool(value) => ("bool", value.to_string()),
            DeviceBody::ConstStr(text) => ("&'static str", format!("\"{text}\"")),
        };
        let mut fn_src = format!(
            "pub fn {}({}) -> {} {{\n    {}\n}}",
            plan.name,
            params.join(", "),
            ret,
            body_text
        );
        let mut asserts: Vec<String> = plan
            .asserts
            .iter()
            .map(|(inputs, expected)| {
                let call_args = inputs.iter().map(lit).collect::<Vec<_>>().join(", ");
                format!(
                    "assert!( {ty}::{}({call_args}) == {} );",
                    plan.name,
                    lit(expected)
                )
            })
            .collect();
        if let Some(seconds) = plan.period {
            let pname = format!("{}_period", plan.name);
            if seen.contains(&pname) {
                return Err(format!("clause {} repeats method `{pname}`", index + 1));
            }
            seen.push(pname.clone());
            fn_src.push_str(&format!("\npub fn {pname}() -> u32 {{\n    {seconds}\n}}"));
            asserts.push(format!("assert!( {ty}::{pname}() == {seconds} );"));
        }
        if asserts.is_empty() {
            return Err(format!(
                "clause {} synthesized no test to compose",
                index + 1
            ));
        }
        let seated = fn_src
            .trim_end()
            .lines()
            .map(|line| {
                if line.is_empty() {
                    line.to_string()
                } else {
                    format!("    {line}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        methods.push(seated);
        tests.push(format!(
            "    #[test]\n    fn clause_{}() {{\n{}\n    }}",
            index + 1,
            asserts
                .iter()
                .map(|line| format!("        {line}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
        bodies.push(body_text);
    }
    let source = format!(
        "pub struct {ty};\n\nimpl {ty} {{\n{}\n}}\n\n#[cfg(test)]\nmod tests {{\n    use super::*;\n{}\n}}\n",
        methods.join("\n"),
        tests.join("\n")
    );
    Ok(Generated {
        source,
        name: subject,
        body: bodies.join("\n"),
        params: Vec::new(),
        sample: Vec::new(),
        expected: true,
    })
}

/// The closure pattern the sentence quoted for `param`: `maps each `&x` in
/// …`. The spec's `ident` dropped the `&`, which is syntax, not a name.
fn map_pattern(claim: &str, param: &str) -> Option<String> {
    let rest = claim.split("maps each `").nth(1)?;
    let quoted = &rest[..rest.find('`')?];
    (quoted.strip_prefix('&') == Some(param)).then(|| quoted.to_string())
}

/// The binder a threshold sentence states: `keeps the x when v > 0`. The
/// projector keeps the relation and the bound; the closure's name is the
/// sentence's, exactly as a map pattern is.
fn threshold_binder(claim: &str) -> Option<String> {
    let keeps = claim.split("keeps ").nth(1)?;
    let rest = keeps.split(" when ").nth(1)?;
    let token = rest.split_whitespace().next()?;
    let binder = token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
    is_identifier(binder).then(|| binder.to_string())
}

/// A backtick that is *code*: the reader's mask decides, so a backtick in a
/// string, a char literal, a raw string, or a comment is data. Only one that
/// survives as syntax is a leaked prose sentence.
fn leaked_at(text: &str) -> Option<usize> {
    // Rust has no template literal: a backtick is code unless a string, char
    // literal, raw string, or comment holds it.
    let mask = rheo_reason::adapter::code_mask_without_templates(text);
    text.char_indices()
        .find(|(at, ch)| *ch == '`' && mask.get(*at).copied().unwrap_or(false))
        .map(|(at, _)| at)
}

fn synth_inner(spec: &Spec, signature: Option<&str>) -> Result<Generated, String> {
    // A delimiter scan is a statement body its emitter spells; the generic
    // action table has no row for it.
    if spec.effects.iter().any(|effect| effect.kind == "scan") {
        let body = rheo_reason::adapter::from_spec(spec)?;
        return crate::synth_rust_body(&body, signature, &spec.claim);
    }
    if spec
        .effects
        .iter()
        .any(|effect| effect.kind == "write_backwards")
    {
        let body = rheo_reason::adapter::from_spec(spec)?;
        return crate::synth_rust_body(&body, signature, &spec.claim);
    }
    if spec
        .effects
        .iter()
        .any(|effect| effect.kind == "utf8_slice")
    {
        let body = rheo_reason::adapter::from_spec(spec)?;
        return crate::synth_rust_body(&body, signature, &spec.claim);
    }
    if spec
        .effects
        .iter()
        .any(|effect| effect.kind == "empty_default")
    {
        let body = rheo_reason::adapter::from_spec(spec)?;
        return crate::synth_rust_body(&body, signature, &spec.claim);
    }
    if spec
        .effects
        .iter()
        .any(|effect| effect.kind == "last_segment")
    {
        let body = rheo_reason::adapter::from_spec(spec)?;
        return crate::synth_rust_body(&body, signature, &spec.claim);
    }
    if spec
        .effects
        .iter()
        .any(|effect| effect.kind == "fallback_default")
    {
        let body = rheo_reason::adapter::from_spec(spec)?;
        return crate::synth_rust_body(&body, signature, &spec.claim);
    }

    // A collection that is an expression (`text.split_whitespace()`) needs an
    // ambient argument; only a declared signature can name it. Inferring one
    // from the expression produced `fn f(text.split_whitespace(): &[i64])`.
    if signature.is_none()
        && spec.effects.iter().any(|effect| {
            matches!(effect.kind, "reduce" | "filter" | "map" | "map_ref")
                && !is_identifier(&effect.subject)
        })
    {
        return Err("the collection is an expression; declare the function signature".to_string());
    }
    // A descriptive predicate is a claim, not a program.
    if spec.effects.iter().all(|effect| effect.kind == "predicate") {
        return Err("a predicate is a claim, not a program".to_string());
    }
    // The four slice/compute mechanisms are selected once, by the shared
    // `synth_body`; this module is the Rust emitter for that body.
    // A body the shared IR owns must speak through it: a refusal from
    // `from_spec` is the mechanism's own named refusal, not a cue for the
    // next law to guess.
    // A body is one row of the mechanism table: it carries a body-required
    // kind and nothing outside the body kinds. A refusal from the shared IR is
    // that row's own refusal — the value laws below never see this spec.
    if body_shaped(spec) {
        // A threshold sentence states its closure's binder (`when v > 0`), but
        // the projector keeps only the relation and the bound. The claim
        // carries the source's name, as it does for a map pattern; a derived
        // binder (`x`) would silently rename the source's closure. Restoring
        // the binder into the effect's declaration is the spec layer's, not the
        // emitter's, so the adapter still speaks only the shared API.
        let mut normalized = spec.clone();
        if let Some(effect) = normalized.effects.iter_mut().find(|effect| {
            effect.kind == "filter" && matches!(effect.relation.as_str(), "lt" | "gt")
        }) && effect.declaration.is_empty()
            && let Some(binder) = threshold_binder(&normalized.claim)
        {
            effect.declaration = binder;
        }
        let mut body = rheo_reason::adapter::from_spec(&normalized)?;
        // The spec canonicalizes a map variable (`&x` and `x` are one name),
        // but the sentence quoted the source's closure pattern. A `&x` pattern
        // destructures the reference; writing `|x|` states a different binding.
        if let rheo_reason::adapter::Body::Transform(transform) = &mut body
            && let Some((param, value)) = transform.map.take()
        {
            let pattern = map_pattern(&spec.claim, &param).unwrap_or(param);
            transform.map = Some((pattern, value));
        }
        // A chain has no generic emitter signature: the cases are the source's
        // own parameters, so the signature is inferred from the claim and the
        // outcomes when the caller declares none.
        if matches!(body, rheo_reason::adapter::Body::Guards { .. }) && signature.is_none() {
            let declared = crate::infer_chain_signature(spec)?;
            return crate::synth_rust_body(&body, Some(&declared), &spec.claim);
        }
        return crate::synth_rust_body(&body, signature, &spec.claim);
    }
    // A total literal dispatch: an early-return chain. The `match` and the
    // chain are extensionally equal on the whole primitive domain because the
    // keys are distinct ground literals and the default covers the rest. The
    // compiler checks the types; the funnel checks every key and a miss.
    // A predicate chain whose outcomes are quoted spans is an if/else value.
    // A chain is one value: it owns the body only when no other effect rides
    // beside it. A mixed spec is the sequence row's, where a prefix is kept.
    if spec
        .effects
        .iter()
        .any(|effect| matches!(effect.kind, "if_value" | "if_value_block"))
        && spec.effects.iter().all(|effect| {
            matches!(
                effect.kind,
                "if_value" | "if_value_block" | "if_default" | "if_default_block"
            )
        })
    {
        let signature =
            signature.ok_or("a predicate chain needs the declared signature of the function")?;
        let name = signature
            .split("fn ")
            .nth(1)
            .and_then(|rest| rest.split('(').next())
            .map(|name| name.trim().to_string())
            .ok_or("the signature has no function name")?;
        let default = spec
            .effects
            .iter()
            .find(|effect| matches!(effect.kind, "if_default" | "if_default_block"))
            .ok_or("a predicate chain needs an `otherwise`")?;
        let mut body = String::new();
        for (at, effect) in spec
            .effects
            .iter()
            .filter(|effect| matches!(effect.kind, "if_value" | "if_value_block"))
            .enumerate()
        {
            let branch = if at == 0 { "if" } else { " else if" };
            if effect.kind == "if_value_block" {
                // An arm that runs statements before its value:
                // `if c { S1; S2; V } else { W }`.
                body.push_str(&format!("{branch} {} {{\n", effect.subject));
                for statement in rheo_reason::adapter::split_statements(&effect.relation) {
                    body.push_str(&format!("    {}", terminated(&statement)));
                }
                body.push_str(&format!("    {}\n}}", effect.object));
            } else {
                body.push_str(&format!(
                    "{branch} {} {{\n    {}\n}}",
                    effect.subject, effect.object
                ));
            }
        }
        if default.kind == "if_default_block" {
            body.push_str(" else {\n");
            for statement in rheo_reason::adapter::split_statements(&default.relation) {
                body.push_str(&format!("    {}", terminated(&statement)));
            }
            body.push_str(&format!("    {}\n}}", default.object));
        } else {
            body.push_str(&format!(" else {{\n    {}\n}}", default.object));
        }
        let source = crate::function_source(signature, &body);
        return Ok(Generated {
            source,
            name,
            body,
            params: Vec::new(),
            sample: Vec::new(),
            expected: false,
        });
    }
    // A one-arm `match` expression: the pattern and both outcomes are quoted
    // spans, so the emitter writes them verbatim and the compiler checks the
    // binding and the type.
    if spec
        .effects
        .iter()
        .any(|effect| effect.kind == "match_value")
    {
        let signature =
            signature.ok_or("a pattern arm needs the declared signature of the function")?;
        let name = signature
            .split("fn ")
            .nth(1)
            .and_then(|rest| rest.split('(').next())
            .map(|name| name.trim().to_string())
            .ok_or("the signature has no function name")?;
        let mut slots: Vec<&str> = Vec::new();
        for effect in spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "match_value")
        {
            if let Some(existing) = slots.first()
                && *existing != effect.relation.as_str()
            {
                return Err("a pattern arm has one scrutinee".to_string());
            }
            slots.push(&effect.relation);
        }
        let slot = *slots.first().ok_or("a pattern arm needs a scrutinee")?;
        // The scrutinee must be the function's own state: a declared
        // parameter or a `self` path. A goal that names another variable
        // (`match x` against `fn total(values: ...)`) is a different
        // function, not a healing of this one; the emitter used to write it
        // and call the preview "healed".
        let params = signature_params(signature);
        // A tuple scrutinee is a tuple of the function's own parameters:
        // `match (a, b)` is the same state as `match a`/`match b`, not a
        // match on another function's variable.
        let tuple_of_params = {
            let trimmed = slot.trim();
            trimmed.starts_with('(')
                && trimmed.ends_with(')')
                && trimmed[1..trimmed.len() - 1]
                    .split(',')
                    .map(str::trim)
                    .all(|part| {
                        let mut chars = part.chars();
                        let Some(first) = chars.next() else {
                            return false;
                        };
                        (first.is_ascii_alphabetic() || first == '_')
                            && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                            && (part == "self" || params.iter().any(|param| *param == part))
                    })
        };
        // `*self`, `&self`, and `*self.field` are the function's own state;
        // the deref/borrow is syntax, not a different variable.
        let state = slot.trim_start_matches(['*', '&', ' ']);
        let state = state.strip_prefix("mut ").unwrap_or(state);
        let head = state
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
            .next()
            .unwrap_or("");
        if !tuple_of_params && head != "self" && !params.iter().any(|param| param == head) {
            return Err(format!(
                "the pattern arm matches `{slot}`, which is not a parameter of this function ({})",
                if params.is_empty() {
                    "it takes none".to_string()
                } else {
                    format!("parameters: {}", params.join(", "))
                }
            ));
        }
        let default = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "match_default");
        let mut body = format!("match {slot} {{\n");
        for effect in spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "match_value")
        {
            // A bare lowercase word is an irrefutable binding, not a value:
            // `match x { empty => ... }` binds everything and swallows the
            // next arm. The compiler warns, it does not reject, so the
            // emitter must refuse.
            if irrefutable_binding(&effect.subject) {
                return Err(format!(
                    "the pattern `{}` is a binding, not a value; quote a literal or write a path",
                    effect.subject
                ));
            }
            body.push_str(&format!("    {} => {},\n", effect.subject, effect.object));
        }
        if let Some(default) = default {
            body.push_str(&format!("    _ => {},\n", default.object));
        }
        body.push('}');
        let source = crate::function_source(signature, &body);
        return Ok(Generated {
            source,
            name,
            body,
            params: Vec::new(),
            sample: Vec::new(),
            expected: false,
        });
    }
    if spec.effects.iter().any(|effect| effect.kind == "case") {
        let signature =
            signature.ok_or("a dispatch needs the declared signature of the function")?;
        // The dispatch is over the sentence's own scrutinee (`kind`, or a
        // method call like `self.outcome()`); it need not be the first
        // parameter. The key kind is the ground literal's own kind.
        let (name, param, ret) = signature_parts(signature)
            .ok_or("a dispatch needs a declared signature with a return")?;
        let ret_kind = type_kind(&ret).ok_or("a dispatch needs a primitive return")?;
        let param_kind = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "case")
            .and_then(|effect| literal_kind(&effect.subject))
            .ok_or("a dispatch needs literal keys")?;
        let scrutinee = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "case")
            .map(|effect| effect.relation.clone())
            .filter(|scrutinee| !scrutinee.is_empty())
            .unwrap_or_else(|| param.clone());
        let mut parts = Vec::new();
        for case in spec.effects.iter().filter(|effect| effect.kind == "case") {
            if literal_kind(&case.subject) != Some(param_kind) {
                return Err(format!(
                    "the key `{}` is not a `{param_kind}` literal",
                    case.subject
                ));
            }
            if literal_kind(&case.object) != Some(ret_kind) {
                return Err(format!(
                    "the value `{}` is not a `{ret_kind}` literal",
                    case.object
                ));
            }
            parts.push(format!("{} => {},", case.subject, case.object));
        }
        let default = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "default")
            .ok_or("a dispatch needs a default")?;
        if literal_kind(&default.object) != Some(ret_kind) {
            return Err(format!(
                "the default `{}` is not a `{ret_kind}` literal",
                default.object
            ));
        }
        // The declared mechanism is a total literal dispatch: its canonical
        // form is a `match`, not a chain of `if` guards.
        parts.push(format!("_ => {},", default.object));
        let body = format!("match {scrutinee} {{\n    {}\n}}", parts.join("\n    "));
        let source = format!("{signature} {{\n    {body}\n}}\n");
        let params = if param.is_empty() {
            Vec::new()
        } else {
            vec![param]
        };
        return Ok(Generated {
            source,
            name,
            body,
            params,
            sample: Vec::new(),
            expected: false,
        });
    }
    // A fold: an integer slice summed.
    if let Some(fold) = spec.effects.iter().find(|effect| effect.kind == "fold") {
        let signature = signature.ok_or("a fold needs the declared signature of the function")?;
        let params_text = signature
            .split_once('(')
            .and_then(|(_, rest)| rest.split_once(')'))
            .map(|(params, _)| params)
            .ok_or("the signature has no parameter list")?;
        let returns = signature
            .rsplit_once("->")
            .map(|(_, ret)| ret.trim())
            .ok_or("a fold needs a declared return type")?;
        let iter = ident(&fold.relation);
        let element = params_text
            .split_once(':')
            .map(|(_, ty)| ty.trim())
            .ok_or("a fold needs one parameter")?;
        let integer_slice =
            matches!(element, "&[i64]" | "Vec<i64>" | "&Vec<i64>") && returns == "i64";
        if !integer_slice {
            return Err("a fold needs an integer slice and an i64 return".to_string());
        }
        let name = signature
            .split("fn ")
            .nth(1)
            .and_then(|rest| rest.split('(').next())
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .ok_or("the signature has no function name")?
            .to_string();
        let method = match fold.object.as_str() {
            "sum" => "sum",
            "product" => "product",
            other => return Err(format!("no fold emitter for `{other}`")),
        };
        let reduction = format!("{iter}.iter().copied().{method}()");
        // The loop's value is bound, then the tail (a term over it) is the
        // body: one more composition, not a new mechanism.
        let tail = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "return")
            .map(|effect| effect.relation.clone());
        let (body, source) = match tail {
            Some(tail) if tail != iter => {
                let acc = spec
                    .effects
                    .iter()
                    .find(|effect| effect.kind == "bind")
                    .map(|effect| ident(&effect.subject))
                    .ok_or("a fold tail needs its accumulator binding")?;
                let term = rheo_reason::adapter::SpannedTerm::parse(&tail)
                    .ok_or("a fold tail must be a closed term")?
                    .emit_rust();
                // The binding needs the element type: `2 * sum` alone leaves
                // the integer width open (E0283).
                let body = format!("let {acc} = {iter}.iter().copied().{method}::<i64>();\n{term}");
                let source = crate::function_source(signature, &body);
                (body, source)
            }
            _ => (
                reduction.clone(),
                crate::function_source(signature, &reduction),
            ),
        };
        return Ok(Generated {
            source,
            name,
            body,
            params: vec![iter],
            sample: Vec::new(),
            expected: false,
        });
    }

    // A string predicate: an early return over the declared `&str` parameter.
    if let Some(guard) = spec
        .effects
        .iter()
        .find(|effect| effect.relation == "str_cond")
    {
        let signature =
            signature.ok_or("a string-predicate return needs the declared signature")?;
        let (name, param, ty, ret) = crate::signature_one_param(signature)
            .ok_or("a string-predicate return needs one declared parameter and a return")?;
        if ty != "&str" {
            return Err(format!(
                "a string predicate needs a `&str` parameter, not `{ty}`"
            ));
        }
        if ret != "&'static str" && ret != "&str" {
            return Err(format!(
                "a string predicate returns `{ret}`, not a string literal"
            ));
        }
        if guard.subject != param {
            return Err("the predicate must be on the declared parameter".to_string());
        }
        let then = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "return" && effect.object == "then")
            .ok_or("a string predicate needs a then value")?;
        let otherwise = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "return" && effect.object == "otherwise")
            .ok_or("a string predicate needs an otherwise value")?;
        if literal_kind(&then.relation) != Some("str")
            || literal_kind(&otherwise.relation) != Some("str")
        {
            return Err("a string predicate returns string literals only".to_string());
        }
        let body = format!(
            "if {} {{ return {}; }} {}",
            guard.object, then.relation, otherwise.relation
        );
        let source = format!("{signature} {{\n    {body}\n}}\n");
        return Ok(Generated {
            source,
            name,
            body,
            params: vec![param],
            sample: Vec::new(),
            expected: false,
        });
    }
    // A value return: `returns A when <guard> otherwise B`.
    let returns: Vec<&Effect> = spec
        .effects
        .iter()
        .filter(|effect| effect.kind == "return")
        .collect();
    if !returns.is_empty() {
        if returns.len() != 2 {
            return Err("a return needs a then and an otherwise".to_string());
        }
        let guard = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "guard")
            .ok_or("a return needs a condition")?;
        let operator = guard_operator(guard)
            .ok_or_else(|| format!("unsupported guard relation `{}`", guard.relation))?;
        let subject = ident(&guard.subject);
        // The threshold is any expression; only the derived test needs it to
        // be an integer literal.
        let threshold_text = guard.object.trim().to_string();
        if threshold_text.is_empty() {
            return Err("a return threshold must be a value".to_string());
        }
        let threshold = threshold_text.parse::<i64>().ok();
        let (then, otherwise) = if returns[0].object == "then" {
            (returns[0].relation.clone(), returns[1].relation.clone())
        } else {
            (returns[1].relation.clone(), returns[0].relation.clone())
        };
        // The values are typed by the declared signature; without one, the
        // literals decide and the derived test can check them. A string return
        // writes its bare words quoted.
        let string_values = signature.is_some_and(|text| {
            text.rsplit_once("->")
                .is_some_and(|(_, ret)| matches!(ret.trim(), "&'static str" | "&str"))
        }) && plain_ident(&then)
            && plain_ident(&otherwise);
        let (shown_then, shown_otherwise) = if string_values {
            (format!("\"{then}\""), format!("\"{otherwise}\""))
        } else {
            (then.clone(), otherwise.clone())
        };
        let body = format!(
            "if {subject} {operator} {threshold_text} {{ {shown_then} }} else {{ {shown_otherwise} }}"
        );
        if let Some(signature) = signature {
            if !rheo_reason::adapter::is_expression(&shown_then)
                || !rheo_reason::adapter::is_expression(&shown_otherwise)
            {
                return Err("a returned value is not an expression".to_string());
            }
            let (name, _, _) = crate::signature_parts(signature)
                .ok_or("the signature has no function name, parameter, and return")?;
            return Ok(Generated {
                source: format!("{signature} {{\n    {body}\n}}\n"),
                name,
                body,
                params: vec![subject],
                sample: Vec::new(),
                expected: false,
            });
        }
        // No signature: an integer or a boolean literal, with a derived test.
        let value_type = |text: &str| -> Option<&'static str> {
            if text == "true" || text == "false" {
                Some("bool")
            } else if text.parse::<i64>().is_ok() {
                Some("i64")
            } else {
                None
            }
        };
        let then_type =
            value_type(&then).ok_or("a returned value must be an integer or a boolean")?;
        let otherwise_type =
            value_type(&otherwise).ok_or("a returned value must be an integer or a boolean")?;
        if then_type != otherwise_type {
            return Err("a return needs one value type".to_string());
        }
        let default_name = if returns[0].subject.trim().is_empty() {
            "value".to_string()
        } else {
            ident(&returns[0].subject)
        };
        let header = format!("pub fn {default_name}({subject}: i64) -> {then_type}");
        let threshold = threshold.ok_or("a return threshold must be a literal")?;
        let (then_input, otherwise_input) = match operator {
            "<" => (threshold - 1, threshold + 1),
            ">" => (threshold + 1, threshold - 1),
            "!=" => (threshold + 1, threshold),
            _ => (threshold, threshold + 1),
        };
        let source = format!(
            "{header} {{\n    {body}\n}}\n\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn synthesized() {{\n        assert!( {default_name}({then_input}) == {then} );\n        assert!( {default_name}({otherwise_input}) == {otherwise} );\n    }}\n}}\n"
        );
        return Ok(Generated {
            source,
            name: default_name,
            body,
            params: vec![subject],
            sample: vec![then_input],
            expected: then == "true" || then.parse::<i64>().is_ok_and(|value| value != 0),
        });
    }

    // A transform maps one state to another: `A turns into B` is `B = A`.
    if let Some(transform) = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "transform")
    {
        let from = ident(&transform.subject);
        let to = ident(&transform.object);
        let name = format!("{from}_to_{to}");
        let mut source = format!("pub fn {name}({from}: bool) -> bool {{\n    {from}\n}}\n");
        source.push_str(&format!(
            "\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn synthesized() {{\n        assert!( {name}(true) );\n        assert!( !{name}(false) );\n    }}\n}}\n"
        ));
        return Ok(Generated {
            source,
            name,
            body: from.clone(),
            params: vec![from],
            sample: vec![1],
            expected: true,
        });
    }
    // A group-by is one fold into buckets; the sentence path dispatches it to
    // the same writer the `Body` path uses.
    if let Ok(body) = rheo_reason::adapter::body_from_spec(spec)
        && matches!(
            body,
            rheo_reason::adapter::Body::GroupBy { .. } | rheo_reason::adapter::Body::Dedup { .. }
        )
    {
        return synth_rust_body(&body, signature, &spec.claim);
    }
    let action = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "action")
        .ok_or_else(|| {
            let kinds: Vec<&str> = spec.effects.iter().map(|effect| effect.kind).collect();
            format!(
                "no action to synthesize: the request carries {}",
                if kinds.is_empty() {
                    "no effects".to_string()
                } else {
                    kinds.join(", ")
                }
            )
        })?;
    let positive = action.object == "true";
    let state = state_name(&action.relation, positive);
    let target = ident(&action.subject);
    let mut name = format!("{target}_{state}");
    let guard = spec.effects.iter().find(|effect| effect.kind == "guard");
    if let Some(guard) = guard
        && matches!(guard.relation.as_str(), "absent" | "present")
    {
        return state_guard(&target, &action.relation, guard);
    }
    let period = spec.effects.iter().find(|effect| effect.kind == "period");

    let mut source = String::new();
    let mut tests = String::new();
    let (body, params, sample, expected) = if let Some(guard) = guard {
        let operator = guard_operator(guard)
            .ok_or_else(|| format!("unsupported guard relation `{}`", guard.relation))?;
        let subject = ident(&guard.subject);
        if !slot_name(&subject) {
            return Err("a guard subject must be a lowercase identifier".to_string());
        }
        if let Ok(threshold) = guard.object.parse::<i64>() {
            // A numeric threshold is a literal, not a parameter: the request
            // says `below 10`, not `below some value`.
            let body = format!("{subject} {operator} {threshold}");
            if bridge_relation(&action.relation) {
                name = format!("{target}__{}", ident(&action.relation));
            }
            source.push_str(&format!(
                "pub fn {name}({subject}: i64) -> bool {{\n    {body}\n}}\n"
            ));
            let (input, other) = match operator {
                "<" => (threshold - 1, threshold + 1),
                ">" => (threshold + 1, threshold - 1),
                "!=" => (threshold + 1, threshold),
                _ => (threshold, threshold + 1),
            };
            tests.push_str(&format!(
                "        assert!( {name}({input}) == true );\n        assert!( {name}({other}) == false );\n"
            ));
            (body, vec![subject], vec![input], true)
        } else {
            let object = ident(&guard.object);
            if !slot_name(&object) {
                return Err("a guard object must be a lowercase identifier".to_string());
            }
            let body = format!("{subject} {operator} {object}");
            // A spaced relation (`report temperature`) is carried in the name: the
            // body is the guard, so the relation has nowhere else to live.
            if bridge_relation(&action.relation) {
                name = format!("{target}__{}", ident(&action.relation));
            }
            source.push_str(&format!(
                "pub fn {name}({subject}: i64, {object}: i64) -> bool {{\n    {body}\n}}\n"
            ));
            // One pair that satisfies the guard, one that misses it.
            let (first, second, expected, miss) = match operator {
                "<" => (9, 10, true, (11, 10)),
                "<=" => (10, 10, true, (11, 10)),
                ">" => (9, 10, false, (11, 10)),
                ">=" => (10, 10, true, (9, 10)),
                "!=" => (9, 10, true, (10, 10)),
                _ => (10, 10, true, (11, 10)),
            };
            let (miss_first, miss_second) = miss;
            tests.push_str(&format!(
                "        assert!( {name}({first}, {second}) == {expected} );\n        assert!( {name}({miss_first}, {miss_second}) == {} );\n",
                !expected
            ));
            (body, vec![subject, object], vec![first, second], expected)
        }
    } else {
        // A constant action: a state holds, or a policy/quantity is reported.
        match action.relation.as_str() {
            "on" | "open" | "run" => {
                source.push_str(&format!("pub fn {name}() -> bool {{\n    true\n}}\n"));
                tests.push_str(&format!(
                    "        assert!( {name}() );
"
                ));
                ("true".to_string(), Vec::new(), Vec::new(), true)
            }
            relation => {
                let text = relation.replace('"', "");
                source.push_str(&format!(
                    "pub fn {name}() -> &'static str {{\n    \"{text}\"\n}}\n"
                ));
                tests.push_str(&format!(
                    "        assert!( {name}() == \"{text}\" );
"
                ));
                (format!("\"{text}\""), Vec::new(), Vec::new(), true)
            }
        }
    };
    if let Some(period) = period {
        let seconds = period.object.trim_end_matches('s');
        let seconds = seconds.parse::<u32>().map_err(|_| "bad period")?;
        let period_name = format!("{name}_period");
        source.push_str(&format!(
            "pub fn {period_name}() -> u32 {{\n    {seconds}\n}}\n"
        ));
        tests.push_str(&format!(
            "        assert!( {period_name}() == {seconds} );
"
        ));
    }
    source.push_str(&format!(
        "\n#[cfg(test)]\nmod tests {{\n    use super::*;\n    #[test]\n    fn synthesized() {{\n{tests}    }}\n}}\n"
    ));
    Ok(Generated {
        source,
        name,
        body,
        params,
        sample,
        expected,
    })
}

/// A quoted tail's signature: the signature of the mechanism it reads as.
/// The quote is restated, so its parameter types are the ones its own body
/// infers; when the body is not a mechanism (an opaque chain), there is
/// nothing to infer and the declaration is still required.
fn infer_quote_signature(spec: &Spec, name: &str) -> Option<String> {
    if !spec.effects.iter().any(|effect| effect.kind == "quote") {
        return None;
    }
    let quote = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "quote")?
        .object
        .clone();
    // A value product is its own tuple: the two expressions name the
    // parameters; the element type is the integer default.
    if rheo_reason::adapter::is_value_product(&quote) {
        let mut params: Vec<String> = Vec::new();
        for part in quote.split(',') {
            for token in part.split(|ch: char| !(ch.is_alphanumeric() || ch == '_')) {
                if token.is_empty()
                    || token.chars().all(|ch| ch.is_ascii_digit())
                    || params.iter().any(|seen| seen == token)
                {
                    continue;
                }
                params.push(token.to_string());
            }
        }
        let params = params
            .iter()
            .map(|param| format!("{param}: i64"))
            .collect::<Vec<_>>()
            .join(", ");
        return Some(format!("pub fn {name}({params}) -> (i64, i64)"));
    }
    let wrapper = format!("fn {name}() -> i64 {{\n    {quote}\n}}");
    let sentence = crate::code_prose::explain_function_with_render(&wrapper).ok()?;
    let re_read = rheo_reason::adapter::project_prose("quote", &sentence).ok()?;
    let made = synth_with(&re_read, None).ok()?;
    let header = made.source.split('{').next()?.trim().to_string();
    let at = header.find("fn ")? + "fn ".len();
    let open = header[at..].find('(')? + at;
    Some(format!("{}{}{}", &header[..at], name, &header[open..]))
}
/// A request -> checked function and its prose explanation. The requested name
/// wins; the synthesized name is the fallback.
/// `returns how many digits `v` has` over a declared integer: the base-10
/// length, not a character class. The declared type chooses the numeric form;
/// a text subject keeps the class and returns None.
fn integer_digit_count(clause: &str, signature: &str) -> Option<String> {
    let rest = clause.trim().strip_prefix("returns how many digits ")?;
    let owner = rest
        .trim()
        .strip_suffix(" has")?
        .trim()
        .trim_matches('`')
        .trim();
    let open = signature.find('(')?;
    let close = signature[open..].find(')')? + open;
    let params = &signature[open + 1..close];
    let mut ty = None;
    for param in params.split(',') {
        let (name, declared) = param.split_once(':')?;
        if name.trim() == owner {
            ty = Some(declared.trim().trim_start_matches('&').trim().to_string());
            break;
        }
    }
    let ty = ty?;
    let unsigned = matches!(ty.as_str(), "u8" | "u16" | "u32" | "u64" | "u128" | "usize");
    let signed = matches!(ty.as_str(), "i8" | "i16" | "i32" | "i64" | "i128" | "isize");
    if !unsigned && !signed {
        return None;
    }
    let expression = if unsigned {
        format!("{owner}.checked_ilog10().unwrap_or(0) + 1")
    } else {
        format!("{owner}.unsigned_abs().checked_ilog10().unwrap_or(0) + 1")
    };
    // `checked_ilog10` returns the operand's own width; a signed operand's
    // returns the unsigned twin. A declared return of another type needs the
    // cast the source would need.
    let natural = if unsigned {
        ty.clone()
    } else {
        format!("u{}", &ty[1..])
    };
    let ret = signature
        .split_once("->")
        .map(|(_, ret)| ret.trim().to_string());
    let expression = match ret {
        Some(ret) if ret != natural && !ret.is_empty() => format!("{expression} as {ret}"),
        _ => expression,
    };
    Some(format!("returns `{expression}`."))
}

/// A quantifier's covering test, derived from its body and its simple
/// comparison: `any` is false on an empty slice, `all` is true; a satisfying
/// and a failing non-empty sample come from the condition when it is a
/// `*x <op> <int>` comparison. A complex condition gets the empty case only.
pub fn derived_quantifier_test(generated: &Generated) -> Option<String> {
    let body = generated.body.trim();
    let rest = body.split_once(".iter().")?.1;
    let (verb, rest) = rest.split_once("(|")?;
    if verb != "any" && verb != "all" {
        return None;
    }
    let any = verb == "any";
    let (pattern, condition) = rest.split_once("| ")?;
    let condition = condition.trim().trim_end_matches(')').trim();
    let name = &generated.name;
    let empty = if any { "false" } else { "true" };
    let mut tests = format!("        assert_eq!({name}(&[]), {empty});\n");
    if let Some((sat, fail)) = comparison_samples(pattern, condition) {
        let unsigned = ["u8", "u16", "u32", "u64", "u128", "usize"]
            .iter()
            .any(|ty| generated.source.contains(&format!("&[{ty}]")));
        if !(unsigned && (sat < 0 || fail < 0)) {
            tests.push_str(&format!("        assert_eq!({name}(&[{sat}]), true);\n"));
            tests.push_str(&format!("        assert_eq!({name}(&[{fail}]), false);\n"));
        }
    }
    Some(format!(
        "#[cfg(test)]\nmod {name}_tests {{\n    use super::*;\n\n    #[test]\n    fn {name}_cases() {{\n{tests}    }}\n}}\n"
    ))
}

/// A satisfying and a failing sample for `*<pattern> <op> <int>`, or `None`
/// for a condition the sample law does not cover.
fn comparison_samples(pattern: &str, condition: &str) -> Option<(i64, i64)> {
    let mut tokens = condition.split_whitespace();
    let lhs = tokens.next()?;
    if lhs != format!("*{pattern}") {
        return None;
    }
    let op = tokens.next()?;
    let rhs = tokens.next()?.parse::<i64>().ok()?;
    if tokens.next().is_some() {
        return None;
    }
    let (sat, fail) = match op {
        ">" => (rhs.saturating_add(1), rhs),
        "<" => (rhs.saturating_sub(1), rhs),
        ">=" => (rhs, rhs.saturating_sub(1)),
        "<=" => (rhs, rhs.saturating_add(1)),
        "==" => (rhs, rhs.saturating_add(1)),
        "!=" => (rhs.saturating_add(1), rhs),
        _ => return None,
    };
    Some((sat, fail))
}

/// A `first` chain's covering test: the empty and failing cases are `None` (or
/// the stated default), the satisfying case is the first match; a failing
/// first element is skipped.
pub fn derived_first_test(generated: &Generated) -> Option<String> {
    let body = generated.body.trim();
    let rest = body.split_once(".find(|")?.1;
    let (pattern, condition) = rest.split_once("| ")?;
    let condition = condition.trim().trim_end_matches(')').trim();
    let name = &generated.name;
    let default = body
        .split_once(".unwrap_or(")
        .and_then(|(_, tail)| tail.trim_end_matches(')').trim().parse::<i64>().ok());
    let empty = default
        .map(|value| value.to_string())
        .unwrap_or_else(|| "None".to_string());
    let mut tests = format!("        assert_eq!({name}(&[]), {empty});\n");
    if let Some((sat, fail)) = comparison_samples(pattern.trim_start_matches('&'), condition) {
        let unsigned = ["u8", "u16", "u32", "u64", "u128", "usize"]
            .iter()
            .any(|ty| generated.source.contains(&format!("&[{ty}]")));
        if !(unsigned && (sat < 0 || fail < 0)) {
            let some = if generated.source.contains("Option<&") {
                format!("Some(&{sat})")
            } else if default.is_some() {
                sat.to_string()
            } else {
                format!("Some({sat})")
            };
            let fail_expected = default
                .map(|value| value.to_string())
                .unwrap_or_else(|| "None".to_string());
            tests.push_str(&format!("        assert_eq!({name}(&[{sat}]), {some});\n"));
            tests.push_str(&format!(
                "        assert_eq!({name}(&[{fail}, {sat}]), {some});\n"
            ));
            tests.push_str(&format!(
                "        assert_eq!({name}(&[{fail}]), {fail_expected});\n"
            ));
        }
    }
    Some(format!(
        "#[cfg(test)]\nmod {name}_tests {{\n    use super::*;\n\n    #[test]\n    fn {name}_cases() {{\n{tests}    }}\n}}\n"
    ))
}

/// A group-by's covering test is a property over the key, not a parity
/// special case: every input appears once and every bucket key is the key
/// expression evaluated on its value. `% n`, `/ n`, `abs()`, and a helper all
/// derive the same shape; only an empty key keeps the empty-map case alone.
pub fn derived_group_by_test(generated: &Generated) -> Option<String> {
    let body = generated.body.trim();
    let key = body.split_once(".entry(")?.1.split_once(')')?.0.trim();
    let binder = body
        .split_once("for &")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .filter(|name| !name.is_empty())
        .unwrap_or("x");
    let name = &generated.name;
    let mut tests = String::new();
    if !key.is_empty() {
        let evaluated = replace_ident(key, binder, "value");
        tests.push_str(&format!(
            "        let inputs = [0, 1, 2, 3, 4, 5, 6, 7];\n        let groups = {name}(&inputs);\n        let mut seen = Vec::new();\n        for (&key, bucket) in &groups {{\n            for &value in bucket {{\n                assert_eq!(key, {evaluated});\n                seen.push(value);\n            }}\n        }}\n        seen.sort_unstable();\n        let mut expected = inputs.to_vec();\n        expected.sort_unstable();\n        assert_eq!(seen, expected);\n"
        ));
    }
    tests.push_str(&format!("        assert!( {name}(&[]).is_empty() );\n"));
    Some(format!(
        "#[cfg(test)]\nmod {name}_tests {{\n    use super::*;\n\n    #[test]\n    fn {name}_cases() {{\n{tests}    }}\n}}\n"
    ))
}

/// A composite filter+map+sum's two covering tests: the sum and the filter.
/// The expected values are evaluated from the body, not hard-coded.
pub fn derived_composite_test(generated: &Generated) -> Option<String> {
    let body = generated.body.trim();
    if !(body.contains(".filter(") && body.contains(".map(") && body.contains(".sum()")) {
        return None;
    }
    let name = &generated.name;
    let iter = generated.params.first()?;
    let mut values = Vec::new();
    for sample in [&[1, -2, -3][..], &[1, -2][..], &[1][..]] {
        let list = rheo_reason::adapter::Value::List(
            sample
                .iter()
                .map(|value| rheo_reason::adapter::Value::Int(*value))
                .collect(),
        );
        let out = rheo_reason::adapter::evaluate(
            body,
            &[(iter.as_str(), list)],
            &std::collections::BTreeMap::new(),
        )
        .ok()?
        .value;
        match out {
            rheo_reason::adapter::Value::Int(number) => values.push(number),
            _ => return None,
        }
    }
    let arg = |sample: &[i64]| {
        format!(
            "&[{}]",
            sample
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    Some(format!(
        "#[cfg(test)]\nmod {name}_composite_tests {{\n    use super::*;\n\n    #[test]\n    fn sums_the_mapped_negatives() {{\n        assert_eq!({name}({}), {});\n        assert_eq!({name}({}), {});\n    }}\n\n    #[test]\n    fn excludes_the_positive() {{\n        assert_eq!({name}({}), {});\n    }}\n}}\n",
        arg(&[1, -2, -3]),
        values[0],
        arg(&[1, -2]),
        values[1],
        arg(&[1]),
        values[2]
    ))
}

/// A dedup's covering test: the output is the first occurrence of each value,
/// in source order, and the empty slice is empty. The expected list is built
/// from the same property, not a hard-coded answer.
pub fn derived_dedup_test(generated: &Generated) -> Option<String> {
    if !generated.body.contains("seen.insert(") {
        return None;
    }
    let name = &generated.name;
    Some(format!(
        "#[cfg(test)]\nmod {name}_tests {{\n    use super::*;\n\n    #[test]\n    fn {name}_cases() {{\n        let inputs = [1, 1, 2, 1, 3, 2];\n        let out = {name}(&inputs);\n        let mut expected: Vec<i64> = Vec::new();\n        for &value in &inputs {{\n            if !expected.contains(&value) {{\n                expected.push(value);\n            }}\n        }}\n        assert_eq!(out, expected);\n        assert!( {name}(&[]).is_empty() );\n    }}\n}}\n"
    ))
}

/// Replace a whole identifier in a key expression: the binder becomes the
/// bucket value, so `x % 2` -> `value % 2` and `x / 10` -> `value / 10`.
fn replace_ident(expr: &str, from: &str, to: &str) -> String {
    let is_ident = |ch: char| ch.is_ascii_alphanumeric() || ch == '_';
    let mut out = String::with_capacity(expr.len());
    let mut rest = expr;
    while let Some(index) = rest.find(from) {
        let before_ok = rest[..index].chars().next_back().is_none_or(|ch| !is_ident(ch));
        let after = &rest[index + from.len()..];
        let after_ok = after.chars().next().is_none_or(|ch| !is_ident(ch));
        out.push_str(&rest[..index]);
        if before_ok && after_ok {
            out.push_str(to);
        } else {
            out.push_str(from);
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

pub fn request_loop(text: &str) -> Result<(Generated, Spec, String), String> {
    use rheo_reason::adapter::{Language, certify_body, translate};
    let (requested, signature, clause) = rheo_reason::adapter::request_clause(text)?;
    // A natural phrase goes through the language's translator. A clause that
    // is already code, or that opens with a declared clause cue, is the
    // projector's grammar. An unfenced prose phrase is neither: it refuses,
    // so the projector's quoted fallback never turns prose into a body.
    let clause = clause.replace("counts the code fences in ", "counts the \"```\" in ");
    let sentence = if let Some(sentence) = signature
        .as_deref()
        .and_then(|signature| integer_digit_count(&clause, signature))
    {
        // A digit count of a declared integer is its base-10 length, not a
        // character class: the translator's `chars()` form is for text.
        sentence
    } else {
        match translate(Language::Rust, &clause) {
            Ok(sentence) => sentence,
            Err(_) if rheo_reason::adapter::request_clause_declared(&clause) => clause,
            Err(reason) => return Err(format!("the request is outside the lexicon: {reason}")),
        }
    };
    let spec = rheo_reason::adapter::project_prose("request", &sentence)?;
    let name = if requested.is_empty() {
        "computed"
    } else {
        requested.as_str()
    };
    // An empty value has no declared signature: the name and the type noun
    // are the whole header.
    let signature = match signature {
        Some(signature) => Some(signature),
        None => spec
            .effects
            .iter()
            .find(|effect| effect.kind == "empty_default")
            .map(|effect| format!("pub fn {name}() -> {}", effect.subject)),
    };
    // A 128x128 wide product is a fixed limb algorithm: the operands are u128
    // and the high half is u128.
    if signature.is_none()
        && let Some(rest) = spec.claim.split("the high 128 bits of ").nth(1)
        && let Some((left, right)) = rest.split_once(" times ")
    {
        let left = left.trim().trim_matches('`').trim();
        let right = right.trim().trim_matches('`').trim();
        if !left.is_empty() && !right.is_empty() {
            let header = format!("pub fn {name}({left}: u128, {right}: u128) -> u128");
            let mut generated = synth_with(&spec, Some(&header))?;
            let back_sentence = crate::code_prose::explain_function_with_render(&generated.source)
                .map_err(|reason| format!("the generated body does not read back: {reason}"))?;
            let back = rheo_reason::adapter::project_prose("generated", &back_sentence)
                .map_err(|reason| format!("the generated sentence does not project: {reason}"))?;
            rheo_reason::adapter::certify_body(&spec, &back, &generated.source)?;
            let explanation = rheo_reason::adapter::render_prose(&spec)?;
            generated.name = name.to_string();
            return Ok((generated, spec, explanation));
        }
    }
    // A quote without a declared signature infers it from the mechanism the
    // quote reads as: the same inference the mechanism's own writer uses.
    let inferred = match signature {
        Some(_) => None,
        None => infer_quote_signature(&spec, name),
    };
    let signature = signature.or(inferred);
    let mut generated = synth_with(&spec, signature.as_deref())?;
    let name = if requested.is_empty() {
        generated.name.clone()
    } else {
        requested
    };
    if name != generated.name {
        generated.source = generated.source.replace(&generated.name, &name);
        generated.name = name;
    }
    // The construct certificate: the emitted body must read back to the same
    // mechanism. A body that does not is a wrong program, not a draft.
    let back_sentence = crate::code_prose::explain_function_with_render(&generated.source)
        .map_err(|reason| format!("the generated body does not read back: {reason}"))?;
    let back = rheo_reason::adapter::project_prose("generated", &back_sentence)
        .map_err(|reason| format!("the generated sentence does not project: {reason}"))?;
    certify_body(&spec, &back, &generated.source)?;
    let explanation = render_prose(&spec)?;
    Ok((generated, spec, explanation))
}

/// One declared update: the new function source and the byte range of the old
/// one. The caller splices; the engine does no file I/O.
#[derive(Debug, Clone)]
pub struct Update {
    pub name: String,
    pub range: (usize, usize),
    pub source: String,
    /// The derived test module; `change` splices it, `refactor` does not.
    pub test: String,
    pub body: String,
}

/// `update function <name> in <file> to <mechanism>`. The mechanism must be
/// declared; the prose's parameter is bound to the signature's first parameter.
pub fn update_request(text: &str, source: &str) -> Result<Update, String> {
    let lower = text.trim().to_lowercase();
    let rest = lower
        .strip_prefix("update function ")
        .ok_or("not an update request; `update function <name> in <file> to <mechanism>`")?;
    let (name, rest) = rest
        .split_once(" in ")
        .ok_or("an update needs `in <file>`")?;
    let (_file, mechanism) = rest
        .split_once(" to ")
        .ok_or("an update needs `to <mechanism>`")?;
    let name = name.trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return Err(format!("`{name}` is not a function name"));
    }
    let (line_start, header) =
        function_at(source, name).ok_or_else(|| format!("no function `{name}` in the file"))?;
    if source[line_start..].starts_with([' ', '\t']) {
        return Err("an update mutates a top-level function only".to_string());
    }
    let open = source[line_start..]
        .find('{')
        .map(|offset| line_start + offset)
        .ok_or("the function has no body")?;
    let close = matching_brace(source, open).ok_or("the function body is not closed")?;
    let param = crate::first_param(&header).ok_or("the function needs one parameter")?;
    let mechanism = normalize_mechanism(mechanism);
    // Dedup has no shape in the declared mechanism table: refuse by name
    // instead of synthesizing a plain count that silently drops the
    // uniqueness the mechanism asked for.
    if mechanism
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| matches!(word, "unique" | "distinct" | "dedup" | "deduplicate"))
    {
        return Err(
            "counting unique values is not in the declared mechanism table yet;              spell the body out with a replace-the-function request"
                .to_string(),
        );
    }
    // A reduction phrase with a trailing arithmetic modifier (`sum of values
    // plus one`) is outside the declared table. Refuse it before parameter
    // binding can overwrite the collection and silently drop the modifier.
    let normalized = mechanism.to_ascii_lowercase();
    let reduction = [
        "returns the sum of ",
        "returns the product of ",
        "returns the largest of ",
        "returns the smallest of ",
        "returns the count of ",
        "returns the number of ",
    ]
    .iter()
    .any(|prefix| normalized.starts_with(prefix));
    if reduction
        && [
            " plus ",
            " minus ",
            " times ",
            " divided ",
            " multiplied ",
            " modulo ",
        ]
        .iter()
        .any(|cue| normalized.contains(cue))
    {
        return Err(
            "the reduction has a trailing modifier outside the declared mechanism table; spell the body out with a replace-the-function request"
                .to_string(),
        );
    }
    let mut spec = project_prose("update", &mechanism)?;
    crate::bind_parameter(&mut spec, &param);
    let made = synth_with(&spec, Some(&header))?;
    let (source, test) = split_test(&made.source);
    Ok(Update {
        name: name.to_string(),
        range: (line_start, close + 1),
        source,
        test,
        body: made.body,
    })
}

fn split_test(source: &str) -> (String, String) {
    match source.find("\n#[cfg(test)]\nmod ") {
        Some(at) => (source[..at].to_string(), source[at..].to_string()),
        None => (source.to_string(), String::new()),
    }
}

fn function_at(source: &str, name: &str) -> Option<(usize, String)> {
    let needle = format!("fn {name}(");
    let at = source.find(&needle)?;
    let line_start = source[..at].rfind('\n').map(|index| index + 1).unwrap_or(0);
    let header = declared_signature(&source[line_start..])?;
    Some((line_start, header))
}

/// `(name, first parameter, return type)` from a declared header.
/// The Rust emitter for a shared synthesis body.
/// Turn `add a function [named X] that <mechanism> to <file>` into the quoted
/// source clause the LSP mutation already accepts. The test module is not
/// inserted; the function body is the same checked synthesis.
pub fn lsp_request(text: &str) -> Result<Option<String>, String> {
    // The clause keeps its case: a code span (`Level::Error`) is data, and
    // only the cue match is case-insensitive.
    let trimmed = text.trim();
    let Some((head, file)) = trimmed.rsplit_once(" to ") else {
        return Ok(None);
    };
    if !head.to_lowercase().contains(" that ") {
        return Ok(None);
    }
    let file = file.trim();
    if file.is_empty() || !file.ends_with(".rs") {
        return Ok(None);
    }
    // The whole request, not the ` to <file>` head: the mechanism may itself
    // end in a ` to <call>` (`maps each note in notes to note.title.clone()`),
    // and only the full text lets the clause stripper find the real target.
    let _ = head;
    let (generated, _, _) = request_loop(trimmed)?;
    // The function and its generated test travel together, in an existing file
    // as in a new one. The quoted-source mutation carries layout as `\n`
    // escapes, so the inserted code keeps the lines it was written with.
    let mut source = generated.source.clone();
    for test in [
        derived_quantifier_test(&generated),
        derived_first_test(&generated),
        derived_group_by_test(&generated),
        derived_dedup_test(&generated),
        derived_composite_test(&generated),
    ].into_iter().flatten() {
        source.push_str(&test);
    }
    let escaped = source
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\t', "\\t");
    Ok(Some(format!("add a function \"{escaped}\" to {file}")))
}

#[cfg(test)]
mod restate_tests {
    use super::synth_with;

    #[test]
    fn a_destructuring_binding_is_not_declared_for_rust() {
        // A comma pattern is Python's surface; Rust would emit
        // `let items, errors = …`, which is not a program.
        let spec = rheo_reason::adapter::project_prose(
            "p",
            "`f` binds `items, errors` to `parse_lines(text)`; returns `items`.",
        )
        .expect("spec");
        assert_eq!(
            synth_with(&spec, Some("fn f(text: String) -> Vec<String>"))
                .expect_err("a comma pattern has no Rust spelling"),
            "a destructuring binding is not declared for Rust"
        );
    }
}

#[cfg(test)]
mod deref_chain_tests {
    use super::synth_with;

    #[test]
    fn a_mutation_row_covers_every_relation() {
        use rheo_reason::adapter::{Expr, StateRelation};
        let value = Some(Expr::Text("x".to_string()));
        for op in [
            StateRelation::InsertFront,
            StateRelation::Append,
            StateRelation::DropLast,
            StateRelation::DropFirst,
            StateRelation::Set,
            StateRelation::Add,
            StateRelation::Subtract,
            StateRelation::Multiply,
            StateRelation::Divide,
            StateRelation::AppendText,
        ] {
            let row = super::rust_state_call("p", &op, value.as_ref()).expect("row");
            assert!(!row.is_empty(), "{op:?}");
        }
        assert!(super::rust_state_call("p", &StateRelation::DropLast, None).is_ok());
        assert!(super::rust_state_call("p", &StateRelation::Append, None).is_err());
    }

    #[test]
    fn a_deref_predicate_keeps_the_borrowed_chain() {
        let spec = rheo_reason::adapter::project_prose(
            "p",
            "`f` maps each `value` in `values` to `value * 2` when `**value % 2 == 0`.",
        )
        .expect("spec");
        let made = synth_with(&spec, Some("pub fn f(values: &[i64]) -> Vec<i64>")).expect("emit");
        assert!(!made.body.contains(".copied()"), "{}", made.body);
        assert!(
            made.body.contains(".filter(|value| **value % 2 == 0)"),
            "{}",
            made.body
        );
    }
}

#[cfg(test)]
mod comparison_surface_tests {
    use super::synth_with;

    #[test]
    fn a_threshold_comparison_re_emits_its_operator() {
        for surface in [">=", "<=", "!="] {
            let sentence = format!("`f` returns `10` when `n {surface} 1`; otherwise `0`.");
            let spec = rheo_reason::adapter::project_prose("p", &sentence).expect("spec");
            let made = synth_with(&spec, Some("pub fn f(n: i64) -> i64")).expect("emit");
            let flat = made.body.split_whitespace().collect::<Vec<_>>().join(" ");
            assert_eq!(
                flat,
                format!("if n {surface} 1 {{ 10 }} else {{ 0 }}"),
                "{sentence}"
            );
        }
    }
}

#[cfg(test)]
mod binding_tail_tests {
    use super::synth_with;

    #[test]
    fn a_fallible_binding_keeps_the_value_return_tail() {
        // `run_test`'s shape: a `let …?` binding, then an if/else value. The
        // declaration is a binding (not a returned value), so the tail lives.
        let sentence = "`run_test` then `command.arg(\"test\")`; returns `let output = command.output().map_err(|error| format!(\"cargo test: {error}\"))?`; returns `Ok(())` when `output.status.success()`; otherwise `Err(format!(\"cargo test failed\"))`.";
        let spec = rheo_reason::adapter::project_prose("p", sentence).expect("spec");
        let made =
            synth_with(&spec, Some("pub fn run_test() -> Result<(), String>")).expect("emit");
        let flat = made.body.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            flat.contains(
                "let output = command.output().map_err(|error| format!(\"cargo test: {error}\"))?;"
            ),
            "{flat}"
        );
        assert!(
            flat.ends_with(
                "if output.status.success() { Ok(()) } else { Err(format!(\"cargo test failed\")) }"
            ),
            "{flat}"
        );
    }

    #[test]
    fn a_bound_fallback_never_borrows_typescripts_spelling() {
        let spec = rheo_reason::adapter::project_prose(
            "t",
            "`f` binds `x` to `a`; returns `x` when present; otherwise `None`",
        )
        .expect("spec");
        let body = rheo_reason::adapter::from_spec(&spec).expect("body");
        let made = crate::synth_rust_body(
            &body,
            Some("pub fn f(a: Option<i64>) -> Option<i64>"),
            &spec.claim,
        )
        .expect("emit");
        assert!(!made.body.contains("??"), "{}", made.body);
        assert!(made.body.contains("unwrap_or"), "{}", made.body);
    }

    #[test]
    fn a_declared_integer_digit_count_is_base_10_length() {
        let sentence = super::integer_digit_count(
            "returns how many digits `v` has",
            "pub fn f(v: u32) -> u32",
        )
        .expect("digit count");
        assert_eq!(sentence, "returns `v.checked_ilog10().unwrap_or(0) + 1`.");
        let signed = super::integer_digit_count(
            "returns how many digits `v` has",
            "pub fn f(v: i64) -> u32",
        )
        .expect("signed");
        assert!(
            signed.contains("unsigned_abs().checked_ilog10()") && signed.contains(" as u32"),
            "{signed}"
        );
        assert!(
            super::integer_digit_count(
                "returns how many digits `s` has",
                "pub fn f(s: &str) -> usize"
            )
            .is_none()
        );
        let digits = |v: u32| v.checked_ilog10().unwrap_or(0) + 1;
        assert_eq!(
            (digits(0), digits(9), digits(10), digits(u32::MAX)),
            (1, 1, 2, 10)
        );
    }

    #[test]
    fn a_declared_integer_digit_request_writes_and_reads_back() {
        let (made, _, _) = super::request_loop(
            "add a function named decimal_length9(v: u32) -> u32 that returns how many digits `v` has",
        )
        .expect("digit count");
        assert!(made.body.contains("checked_ilog10"), "{}", made.body);
    }

    #[test]
    fn an_after_run_keeps_a_for_blocks_own_terminator() {
        let source = "pub fn f(x: i32) -> i32 { if x > 0 { g(); for i in 0..x { h(i); } k(); x } else { 0 } }";
        let sentence = crate::code_prose::explain_function(source).expect("explain");
        assert!(
            sentence.contains("after `g(); for i in 0..x {"),
            "{sentence}"
        );
        let spec = rheo_reason::adapter::project_prose("f", &sentence).expect("project");
        let made = synth_with(&spec, Some("pub fn f(x: i32) -> i32")).expect("emit");
        assert!(!made.body.contains("};"), "{}", made.body);
    }

    #[test]
    fn a_block_expression_condition_keeps_its_block() {
        let source = "pub fn f(buf: &[u8]) -> bool { if unsafe { *buf.get_unchecked(0) } == b'-' { true } else { false } }";
        let sentence = crate::code_prose::explain_function(source).expect("explain");
        assert!(
            sentence.contains("when `unsafe { *buf.get_unchecked(0) } == b'-'`"),
            "{sentence}"
        );
        let spec = rheo_reason::adapter::project_prose("f", &sentence).expect("project");
        let made = synth_with(&spec, Some("pub fn f(buf: &[u8]) -> bool")).expect("emit");
        assert!(
            made.body
                .contains("if unsafe { *buf.get_unchecked(0) } == b'-'"),
            "{}",
            made.body
        );
    }

    #[test]
    fn a_last_path_segment_writes_and_reads_back() {
        let (made, _, _) = super::request_loop(
            "add a function named basename(path: &str) -> &str that returns the last path segment of `path`",
        )
        .expect("last segment");
        assert!(
            made.body.contains("rsplit(['/', '\\\\']).next()"),
            "{}",
            made.body
        );
    }

    #[test]
    fn the_wide_product_wording_writes() {
        let (made, _, _) = super::request_loop(
            "add a function named mulhi(x: u128, y: u128) -> u128 that returns the upper 128 bits of the product of `x` and `y`",
        )
        .expect("high half");
        assert!(
            made.body.contains("x_hi * y_hi + high1 + high2"),
            "{}",
            made.body
        );
    }

    #[test]
    fn an_empty_value_writes_and_reads_back() {
        let (made, _, _) =
            super::request_loop("add a function named empty_buffer that returns an empty Buffer")
                .expect("empty value");
        assert!(made.body.contains("Buffer::default()"), "{}", made.body);
    }

    #[test]
    fn a_safe_utf8_slice_writes_and_reads_back() {
        let (made, _, _) = super::request_loop(
            "add a function named slice_buffer_to_str(buf: &[u8]) -> Result<&str, core::str::Utf8Error> that returns the string formed by the bytes of `buf`, or the UTF-8 error",
        )
        .expect("utf8 slice");
        assert!(
            made.body.contains("core::str::from_utf8(buf)"),
            "{}",
            made.body
        );
    }

    #[test]
    fn a_backwards_write_writes_and_reads_back() {
        let (made, _, _) = super::request_loop(
            "add a function named write_mantissa(mut output: u32, mut result: *mut u8) that writes the decimal digits of `output` backwards into `result`",
        )
        .expect("backwards write");
        assert!(
            made.source.starts_with("pub unsafe fn write_mantissa("),
            "{}",
            made.source
        );
        assert!(made.body.contains("while output >= 10"), "{}", made.body);
    }
}

#[cfg(test)]
mod argmin_tests {
    use super::synth_rust_body;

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

    fn float_element_body() -> rheo_reason::adapter::Body {
        let mut body = index_body();
        if let rheo_reason::adapter::Body::ArgMin {
            target,
            order,
            no_winner,
            ..
        } = &mut body
        {
            *target = rheo_reason::adapter::ArgTarget::Element;
            *order = rheo_reason::adapter::KeyOrder::Total;
            *no_winner = rheo_reason::adapter::NoWinner::Partial;
        }
        body
    }

    #[test]
    fn a_float_total_element_argmin_refuses_by_name() {
        let error = synth_rust_body(
            &float_element_body(),
            Some("pub fn at(times: &[f64]) -> Option<i64>"),
            "claim",
        )
        .expect_err("a float total key has no Ord");
        assert!(error.contains("ordered key"), "{error}");
    }

    #[test]
    fn a_rust_argmin_is_the_domain_filtered_single_scan() {
        let made = synth_rust_body(
            &index_body(),
            Some("pub fn at(times: &[f64], time: f64) -> i64"),
            "claim",
        )
        .expect("argmin");
        assert!(
            made.body.contains(".filter(|(_, d)| *d < f64::INFINITY)"),
            "{}",
            made.body
        );
        assert!(
            made.body
                .contains(".map(|(index, _)| index as i64).unwrap_or(0)"),
            "{}",
            made.body
        );
        assert!(
            synth_rust_body(
                &last_tie_body(),
                Some("pub fn at(times: &[f64], time: f64) -> i64"),
                "c"
            )
            .is_err()
        );
    }

    #[test]
    fn the_argmin_writer_re_reads_to_the_same_body_key() {
        use rheo_reason::adapter::{ArgTarget, Body, KeyOrder, NoWinner, Tie, Transform};
        let body = Body::ArgMin {
            transform: Transform {
                collection: "candidates".to_string(),
                filter: None,
                map: None,
                map_ref: false,
                fallible: false,
                copied: false,
                cloned: false,
                prefix: Vec::new(),
                binders: None,
            },
            key: ("x".to_string(), "x.score".to_string()),
            target: ArgTarget::Element,
            tie: Tie::First,
            order: KeyOrder::Total,
            no_winner: NoWinner::Partial,
        };
        let generated = synth_rust_body(
            &body,
            Some("fn pick(candidates: Vec<Item>) -> Option<Item>"),
            "pick",
        )
        .expect("writer");
        let read = match crate::core_ast::body_from_ast(&generated.source, "pick") {
            Ok(body) => body,
            Err(error) => panic!("read: {error}\nsource: {}", generated.source),
        };
        assert_eq!(body.key(), read.key(), "source: {}", generated.source);
    }
}

#[cfg(test)]
mod quantifier_test {
    use super::*;

    #[test]
    fn a_quantifier_derives_its_test() {
        let generated = Generated {
            source: "pub fn has_positive(xs: &[i64]) -> bool {\n    xs.iter().any(|x| *x > 0)\n}\n"
                .to_string(),
            name: "has_positive".to_string(),
            body: "xs.iter().any(|x| *x > 0)".to_string(),
            params: Vec::new(),
            sample: Vec::new(),
            expected: false,
        };
        let test = derived_quantifier_test(&generated).expect("test");
        assert!(test.contains("has_positive(&[]), false"), "{test}");
        assert!(test.contains("has_positive(&[1]), true"), "{test}");
        assert!(test.contains("has_positive(&[0]), false"), "{test}");
    }

    #[test]
    fn an_all_quantifier_derives_its_test() {
        let generated = Generated {
            source: "pub fn all_positive(xs: &[i64]) -> bool {\n    xs.iter().all(|x| *x > 0)\n}\n"
                .to_string(),
            name: "all_positive".to_string(),
            body: "xs.iter().all(|x| *x > 0)".to_string(),
            params: Vec::new(),
            sample: Vec::new(),
            expected: false,
        };
        let test = derived_quantifier_test(&generated).expect("test");
        assert!(test.contains("all_positive(&[]), true"), "{test}");
        assert!(test.contains("all_positive(&[1]), true"), "{test}");
        assert!(test.contains("all_positive(&[0]), false"), "{test}");
    }

    #[test]
    fn a_first_shape_derives_its_test() {
        let generated = Generated {
            source: "pub fn first_positive(xs: &[i64]) -> Option<&i64> {\n    xs.iter().find(|&x| *x > 0)\n}\n"
                .to_string(),
            name: "first_positive".to_string(),
            body: "xs.iter().find(|&x| *x > 0)".to_string(),
            params: Vec::new(),
            sample: Vec::new(),
            expected: false,
        };
        let test = derived_first_test(&generated).expect("test");
        assert!(test.contains("first_positive(&[]), None"), "{test}");
        assert!(test.contains("first_positive(&[1]), Some(&1)"), "{test}");
        assert!(
            test.contains("first_positive(&[0, 1]), Some(&1)"),
            "{test}"
        );
        assert!(test.contains("first_positive(&[0]), None"), "{test}");
    }

    #[test]
    fn a_group_by_derives_its_test() {
        let generated = Generated {
            source: "pub fn group_by_parity(xs: &[i64]) -> std::collections::BTreeMap<i64, Vec<i64>> {\n    let mut groups: std::collections::BTreeMap<_, Vec<_>> = std::collections::BTreeMap::new();\n    for &x in xs {\n        groups.entry(x % 2).or_default().push(x);\n    }\n    groups\n}\n"
                .to_string(),
            name: "group_by_parity".to_string(),
            body: "let mut groups: std::collections::BTreeMap<_, Vec<_>> = std::collections::BTreeMap::new();\nfor &x in xs {\n    groups.entry(x % 2).or_default().push(x);\n}\ngroups".to_string(),
            params: Vec::new(),
            sample: Vec::new(),
            expected: false,
        };
        let test = derived_group_by_test(&generated).expect("test");
        assert!(test.contains("assert_eq!(key, value % 2)"), "{test}");
        assert!(test.contains("seen.sort_unstable()"), "{test}");
        assert!(test.contains("group_by_parity(&[]).is_empty()"), "{test}");
    }

    #[test]
    fn a_group_by_property_follows_a_non_parity_key() {
        let generated = Generated {
            source: String::new(),
            name: "group_by_decade".to_string(),
            body: "let mut groups: std::collections::BTreeMap<_, Vec<_>> = std::collections::BTreeMap::new();\nfor &x in xs {\n    groups.entry(x / 10).or_default().push(x);\n}\ngroups".to_string(),
            params: Vec::new(),
            sample: Vec::new(),
            expected: false,
        };
        let test = derived_group_by_test(&generated).expect("test");
        assert!(test.contains("assert_eq!(key, value / 10)"), "{test}");
        assert!(test.contains("assert_eq!(seen, expected)"), "{test}");
        assert!(test.contains("group_by_decade(&[]).is_empty()"), "{test}");
    }

    #[test]
    fn an_unmodeled_reduction_modifier_is_refused_not_dropped() {
        let source = "pub fn total(values: &[i64]) -> i64 {\n    values.iter().sum()\n}\n";
        let error = update_request(
            "update function total in src/lib.rs to returns the sum of values plus one",
            source,
        )
        .expect_err("trailing modifier must refuse");
        assert!(error.contains("trailing modifier"), "{error}");
        let update = update_request(
            "update function total in src/lib.rs to returns the sum of values",
            source,
        )
        .expect("plain sum remains declarable");
        assert!(update.body.contains("sum"), "{}", update.body);
    }
}
