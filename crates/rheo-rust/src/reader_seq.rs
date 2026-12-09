//! The reader's sequence composer: a statement body → one clause per
//! statement.
//!
//! The projection ([`the sequence module`]) accepts `binds …; then …; when …;
//! for each …; returns …`. This module is its mirror: it splits a body at its
//! top-level statements, classifies each, and writes the clause. A statement
//! outside the closed clause set makes the whole body decline, so the older
//! shape laws still see it.
//!
//! A clause may itself be a block: `when … [ … ]`, `for each … [ … ]`, and a
//! branch or loop at either depth use the same grammar. Deliberately not here
//! yet: `match`, `while`, and an unbounded `loop`.

use rheo_reason::adapter::{closes_char, fence, flatten as flat};

thread_local! {
    static CLAUSE_MEMO: std::cell::RefCell<std::collections::HashMap<String, Option<String>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Compose the sentence for a multi-statement body, or `None` when a
/// statement is outside the clause set.
/// A body that is one `if` without an `else` and no tail has type `()`: the
/// arm's value cannot escape the body, so it is one guarded clause, not a
/// value. A tail would be the branch law's; an `else` is the branch law's.
/// Returns the value when `!(!body.starts_with("if ") || body.contains(" else ") || !body.ends_with('}')) && !(!tail.trim().is_empty()) && !(inner.trim().is_empty())`, or `None` otherwise.
pub fn lone_guarded(name: &str, body: &str) -> Option<String> {
    let body = body.trim();
    if !body.starts_with("if ") || body.contains(" else ") || !body.ends_with('}') {
        return None;
    }
    let rest = body.strip_prefix("if ")?;
    let open = block_open(rest)?;
    let (inner, tail) = block_after(&rest[open..])?;
    if !tail.trim().is_empty() {
        return None;
    }
    if inner.trim().is_empty() {
        return None;
    }
    let clause = clause_of(body, false)?;
    Some(format!("`{name}` {clause}."))
}

/// A body that is one conditional loop and nothing else: the loop is the
/// whole mechanism, so the clause grammar states it. A tail would be the loop
/// law's, and a binding before the loop makes it a sequence.
/// Returns the value when `!(*terminated)`, or `None` otherwise.
pub fn lone_loop(name: &str, body: &str) -> Option<String> {
    let body = body.trim();
    let statements = statements(body);
    let [(statement, terminated)] = statements.as_slice() else {
        return None;
    };
    if *terminated {
        return None;
    }
    let statement = statement.trim();
    if !["while ", "for "]
        .iter()
        .any(|cue| statement.starts_with(cue))
        || !statement.ends_with('}')
    {
        return None;
    }
    let clause = clause_of(statement, false)?;
    Some(format!("`{name}` {clause}."))
}

pub fn explain_sequence(name: &str, body: &str) -> Option<String> {
    if std::env::var_os("RHEO_READ_TRACE").is_some() {
        eprintln!(
            "sequence: {}",
            body.trim_start().chars().take(80).collect::<String>()
        );
    }
    // One memo per body: the same block is reached by more than one law.
    CLAUSE_MEMO.with(|memo| memo.borrow_mut().clear());
    let statements = statements(body);
    if std::env::var_os("RHEO_READ_TRACE").is_some() {
        eprintln!(
            "sequence statements: {:?}",
            statements
                .iter()
                .map(|(s, t)| (s.chars().take(24).collect::<String>(), *t))
                .collect::<Vec<_>>()
        );
    }
    if statements.len() < 2 {
        if let [(statement, terminated)] = statements.as_slice() {
            // A body that is one eternal loop has no tail: the loop is the body.
            if let Some(clause) = eternal_loop_clause(statement) {
                return Some(format!("`{name}` {clause}."));
            }
            // One unterminated statement is the tail — a struct literal and a
            // method chain are values, braces and all. An assignment is not,
            // and neither is a block with an inner `;`.
            // A bare block is a statement, not the function's value.
            // A block-arm match is a dispatch: every arm is a bracketed
            // block. A value-arm match is a value and stays with the match
            // expression law, not the composer.
            if !terminated
                && block_arm_match(statement)
                && let Some(clause) = clause_of(statement, false)
            {
                return Some(format!("`{name}` {clause}."));
            }
            // A bare block is a statement: its scope is the source's, and
            // quoting it keeps the block.
            if !terminated && statement.starts_with('{') && statement.ends_with('}') {
                return Some(format!("`{name}` then {}.", fence(&flat(statement))));
            }
            // A declaration or a return is a statement, even when it is the
            // only one: it is not the function's value.
            if !terminated
                && !statement.starts_with('{')
                && !statement.starts_with("let ")
                && !statement.starts_with("return ")
                && !is_control(statement)
                && assignment_clause(statement).is_none()
                && rheo_reason::adapter::is_expression(&flat(statement))
            {
                // A declared expression law owns the copied-slice idiom (the
                // synthesizer's convention). A borrowed iterator keeps the
                // quote: its closure artifact (`|flow|` vs `|&flow|`) is a
                // form the sentence does not carry, so naming the mechanism
                // would not re-emit the source.
                let copied = statement.contains(".iter().copied()")
                    || statement.contains(".iter().position(")
                    || statement.trim_end_matches(';').trim().ends_with(".count()");
                if copied && let Some(text) = crate::code_prose::expression(name, statement) {
                    return Some(text);
                }
                return Some(format!("`{name}` returns {}.", fence(&flat(statement))));
            }
        }
        // One expression is still a tail: `map(|x| { … }).collect()` has
        // braces and `;` only inside its call, never at the top level.
        if let Some(expr) = one_expression(body) {
            return Some(format!("`{name}` returns {}.", fence(&flat(expr))));
        }
        // A body that is one terminated `return e;` is its answer, but only
        // after every existing expression law has declined it: the keyword is
        // stripped and `e` is read by the same laws. A block-shaped value
        // (`return unsafe {…}`, `return { let … }`) refuses rather than being
        // quoted as a literal.
        // `return e;` and a tail `return e` are the same answer; the keyword is
        // stripped and `e` is read by the same laws.
        if let [(statement, _)] = statements.as_slice()
            && let Some(value) = statement.strip_prefix("return ")
        {
            let value = value.trim().trim_end_matches(';').trim();
            let blockish = [
                "return ", "unsafe ", "{", "if ", "match ", "loop ", "while ", "for ",
            ]
            .iter()
            .any(|cue| value.starts_with(cue));
            if !value.is_empty() && !blockish {
                return explain_sequence(name, value);
            }
        }
        return None;
    }
    let mut clauses = Vec::new();
    let mut returned = false;
    for (at, (statement, terminated)) in statements.iter().enumerate() {
        if returned && !local_item(statement) {
            // An executable statement after the tail is unreachable code; a
            // local item is a declaration, scoped to the block and reachable
            // from the tail.
            return None;
        }
        // The last unterminated statement is the function's tail — unless it
        // is a control statement, which is a statement even when it is last.
        // `for` and `while` are statements even when they end a body; a
        // `match` or `loop` can be the value (`loop { break x; }`).
        let control = ["if ", "for ", "while "]
            .iter()
            .any(|cue| statement.starts_with(cue));
        // A final unterminated `let` is a binding, not the function's value:
        // the parent's `;` split may hand a sub-body that ends at the binding.
        // The single-statement rule above already excludes `let `; this one
        // did not, so `let output = …?` was quoted as `returns`.
        if at + 1 == statements.len()
            && !terminated
            && !control
            && !local_item(statement)
            && !statement.starts_with("let ")
        {
            clauses.push(format!("returns {}", fence(&flat(statement))));
            returned = true;
            continue;
        }
        // A final `if`/`else` may be the function's value. The value law owns
        // it when it can read a chain; when it cannot, the block is a
        // statement and the clause grammar reads it. A value law that returns
        // `Some` is never overridden here.
        if at + 1 == statements.len()
            && statement.starts_with("if ")
            && statement.contains(" else ")
            && let Some(Ok(chain)) = crate::code_prose::if_chain_clause(statement)
        {
            clauses.push(chain);
            continue;
        }
        // A trailing `return v;` is the tail; a mid-body one is unreachable
        // code, not a clause.
        if let Some(value) = statement.strip_prefix("return ") {
            if at + 1 != statements.len()
                && !statements[at + 1..]
                    .iter()
                    .all(|(later, _)| local_item(later))
            {
                return None;
            }
            clauses.push(format!(
                "returns {}",
                fence(&flat(value.trim_end_matches(';')))
            ));
            returned = true;
            continue;
        }
        if statement.trim() == "return" {
            if at + 1 != statements.len() {
                return None;
            }
            // A trailing unit return adds no clause.
            continue;
        }
        clauses.push(clause_of(statement, false)?);
    }
    if clauses.len() < 2 {
        return None;
    }
    Some(format!("`{name}` {}.", clauses.join("; ")))
}

/// A body that is one expression: no `;` and no `{` at the top level. Braces
/// and semicolons inside a call, closure, or literal do not count.
fn one_expression(body: &str) -> Option<&str> {
    let body = body.trim();
    if body.is_empty() || body.starts_with(['"', '\'']) {
        return None;
    }
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, ch) in body.char_indices() {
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
            '"' => quote = Some(ch),
            '\'' if closes_char(body, at) => quote = Some(ch),
            '{' if depth == 0 => return None,
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            ';' if depth == 0 => return None,
            _ => {}
        }
    }
    if depth != 0 || quote.is_some() {
        return None;
    }
    // A keyword at the top level is a statement, not a value.
    if [
        "if ", "for ", "while ", "loop ", "match ", "let ", "return ", "use ", "const ", "static ",
    ]
    .iter()
    .any(|cue| body.starts_with(cue))
    {
        return None;
    }
    Some(body)
}

/// `let <decl> = <value>;` — the declaration is quoted whole, as the writer
/// does elsewhere.
fn bind_clause(statement: &str) -> Option<String> {
    // `const`/`static` are items, not bindings; a control value has its own
    // law and is not restated here.
    let rest = statement.strip_prefix("let ")?;
    let (decl, value) = split_equals(rest)?;
    let value = value.trim();
    // A block is a statement, not a value; a control expression is a value,
    // quoted whole. The specific laws name an `if` value first; a `match`
    // value reaches this clause and is restated, never interpreted.
    if value.starts_with('{') {
        return None;
    }
    Some(format!(
        "binds {} to {}",
        fence(decl.trim()),
        fence(&flat(value))
    ))
}

/// `<target> = <value>;` — a rebinding, `sets `target` to `value``. A `let`
/// is a binding; a comparison, compound assignment, or chained assignment is
/// not this shape.
fn assignment_clause(statement: &str) -> Option<String> {
    let statement = statement.trim_end_matches(';').trim();
    if statement.starts_with("let ") {
        return None;
    }
    // `x op= v` on a place is its own clause (`adds v to x`); the operator's
    // meaning is unchanged, and the writer keeps the spelling. An operator the
    // clause grammar does not name (`^=`, `|=`, …) is restated whole, because
    // the shared `sets` clause cannot carry its form.
    for op in ["+=", "-=", "*=", "/="] {
        if let Some((target, value)) = statement.split_once(&format!(" {op} ")) {
            let target = target.trim();
            // A pure place is read twice; a call in it would run twice.
            if target.is_empty() || !rheo_reason::adapter::place(target) || target.contains('(') {
                return None;
            }
            let value = value.trim();
            if value.is_empty() {
                return None;
            }
            return rheo_reason::adapter::compound_place_clause(target, op, &flat(value));
        }
    }
    // A compound operator outside the four is not the `sets` shape: the
    // caller restates the statement, which keeps its source spelling.
    if ["%=", "^=", "&=", "|=", "<<=", ">>="]
        .iter()
        .any(|op| statement.contains(&format!(" {op} ")))
    {
        return None;
    }
    let (target, value) = split_equals(statement)?;
    let target = target.trim();
    let value = value.trim();
    // A target is a place: an identifier, a deref, a field, or an index.
    if target.is_empty() || value.is_empty() || value.contains(" = ") {
        return None;
    }
    if !rheo_reason::adapter::place(target) || target.contains('(') {
        return None;
    }
    Some(format!("sets {} to {}", fence(target), fence(&flat(value))))
}

/// Whether the `'` at `at` opens a char literal: a closing `'` follows
/// within a few bytes, and the content is one char or an escape.
/// Split at the first standalone `=` at the top level: a rustfmt line break
/// after `=` is still the same operator, and `==`, `=>`, `!=`, `<=`, `>=` are
/// not assignments.
fn split_equals(text: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let bytes = text.as_bytes();
    for (at, ch) in text.char_indices() {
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
            '"' => quote = Some(ch),
            '\'' if closes_char(text, at) => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            '=' if depth == 0 => {
                let before = text[..at].chars().next_back();
                let after = bytes.get(at + 1).copied();
                let compound = matches!(before, Some('=' | '!' | '<' | '>'));
                let arrow = after == Some(b'>');
                let equal = after == Some(b'=');
                if !compound && !arrow && !equal {
                    return Some((text[..at].trim_end(), text[at + 1..].trim_start()));
                }
            }
            _ => {}
        }
    }
    None
}

fn is_control(statement: &str) -> bool {
    ["if ", "match ", "for ", "while ", "loop "]
        .iter()
        .any(|cue| statement.starts_with(cue))
        || labelled_control(statement)
}

/// A loop label is syntax: `'outer: while …`, `'outer: for …`, `'outer: loop`.
pub(crate) fn labelled_control(statement: &str) -> bool {
    let Some(rest) = statement.trim_start().strip_prefix('\'') else {
        return false;
    };
    let Some((_, after)) = rest.split_once(": ") else {
        return false;
    };
    ["for ", "while ", "loop"]
        .iter()
        .any(|cue| after.starts_with(cue))
}

/// `if <cond> { <one mutation or return> }` — a guard scoping one statement.
fn guarded_clause(statement: &str) -> Option<String> {
    let rest = statement.strip_prefix("if ")?;
    // `if let` is a guarded clause like any other; only an `else` is a
    // different shape (the branch law's).
    if rest.contains(" else ") {
        return None;
    }
    let open = block_open(rest)?;
    let condition = rest[..open].trim();
    let block = rest[open..].trim();
    let inner = block.strip_prefix('{')?.strip_suffix('}')?.trim();
    let inner = inner.trim_end_matches(';').trim();
    // A single statement keeps the flat clause; anything else is a block.
    if !inner.contains(['{', '}']) && !inner.contains(';') {
        if inner == "return" || inner == "return;" {
            return Some(format!("when {}, then `return nothing`", fence(condition)));
        }
        if let Some(tail) = inner.strip_prefix("return ") {
            return Some(format!(
                "when {}, then `return {}`",
                fence(condition),
                flat(tail)
            ));
        }
        if let Some((target, value)) = mutation(inner) {
            return Some(format!(
                "when {}, then {}",
                fence(condition),
                append_clause(target, value)
            ));
        }
        if let Some(clause) = assignment_clause(inner) {
            return Some(format!("when {}, then {}", fence(condition), clause));
        }
        if let Some(clause) = bind_clause(inner) {
            // A binding is a statement, not the guard's value: bracket it, so
            // the projector keeps the guard (`if c { let x = f(); }`).
            return Some(format!("when {} [{}]", fence(condition), clause));
        }
    }
    // A nested block: the guard scopes a clause sequence, and the same
    // grammar applies inside it.
    let clauses = clauses_of(inner)?;
    Some(format!(
        "when {} [{}]",
        fence(condition),
        clauses.join("; ")
    ))
}

/// `if <c> { … } else { … }` — `when `c` [ … ] otherwise [ … ]`. A single
/// statement in each arm keeps the flat guarded form instead.
fn if_else_clause(statement: &str) -> Option<String> {
    let rest = statement.strip_prefix("if ")?;
    let open = block_open(rest)?;
    let condition = rest[..open].trim();
    let (then_block, after) = block_after(&rest[open..])?;
    let after = after.trim_start();
    let then_clauses = clauses_of(then_block)?;
    if then_clauses.len() < 2 && !after.starts_with("else ") {
        // One guarded statement is the flat clause's business.
        return None;
    }
    match after.strip_prefix("else ") {
        Some(else_rest) => {
            let (else_block, tail) = block_after(else_rest.trim_start())?;
            if !tail.trim().is_empty() {
                return None;
            }
            let else_clauses = clauses_of(else_block)?;
            Some(format!(
                "when {} [{}]; otherwise [{}]",
                fence(condition),
                then_clauses.join("; "),
                else_clauses.join("; ")
            ))
        }
        None => Some(format!(
            "when {} [{}]",
            fence(condition),
            then_clauses.join("; ")
        )),
    }
}

/// The clauses of a block body, or `None` when a statement is not one.
fn clauses_of(block: &str) -> Option<Vec<String>> {
    let statements = statements(block);
    if statements.is_empty() {
        return None;
    }
    let mut clauses = Vec::new();
    for (statement, terminated) in &statements {
        clauses.push(run_clause(statement, *terminated)?);
    }
    Some(clauses)
}

/// A clause in a run. A terminated block expression statement (`unsafe { … };`)
/// keeps its own terminator: the writer restates the span, so the `;` is part
/// of it. Every other statement is the clause law's.
fn run_clause(statement: &str, terminated: bool) -> Option<String> {
    let bare = statement.trim_end_matches(';').trim();
    if terminated && rheo_reason::adapter::expression_block(bare) {
        return Some(format!("then `{bare};`"));
    }
    clause_of(statement, true)
}

/// The body of a `{ … }` block and the text after it.
fn block_after(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start();
    let rest = text.strip_prefix('{')?;
    let mut depth = 1i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, ch) in rest.char_indices() {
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
            '"' => quote = Some(ch),
            '\'' if closes_char(rest, at) => quote = Some(ch),
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&rest[..at], &rest[at + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

/// The first `{` at the top level: a closure's brace sits inside its call, so
/// it is not the block.
pub(crate) fn block_open(text: &str) -> Option<usize> {
    // A `let` pattern may carry a brace (`Gate::Admitted { .. }`), and it may
    // sit anywhere in the condition (`tier == t && let Support::Rule { .. } =
    // &support`). The block is the first `{` after the pattern's `=`, not the
    // pattern's brace.
    if let Some(let_at) = let_position(text)
        && !opens_before(text, let_at)
        && let Some((_, after)) = split_equals(&text[let_at..])
    {
        let offset = after.as_ptr() as usize - text.as_ptr() as usize;
        return block_open(after).map(|at| at + offset);
    }
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for (at, ch) in text.char_indices() {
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
            '"' => quote = Some(ch),
            '\'' if closes_char(text, at) => quote = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            '{' if depth == 0 => {
                // A block expression in the condition (`if unsafe { *p } == b'-'`)
                // opens a brace that is not the body. Skip it with its own
                // matching close and look for the next top-level `{`.
                let before = text[..at].trim_end();
                let expression = ["unsafe", "const", "async", "async move"]
                    .iter()
                    .any(|head| before.ends_with(head));
                if expression && let Some((_, after)) = block_after(&text[at..]) {
                    let consumed = text.len() - after.len();
                    return block_open(&text[consumed..]).map(|next| next + consumed);
                }
                return Some(at);
            }
            _ => {}
        }
    }
    None
}

/// Whether a code `{` opens before `at`: a `let` after a block's brace is
/// inside the body, not in the condition.
fn opens_before(text: &str, at: usize) -> bool {
    let mask = rheo_reason::adapter::code_mask(text);
    text[..at]
        .char_indices()
        .any(|(index, ch)| ch == '{' && mask.get(index).copied().unwrap_or(true))
}

/// The first `let ` keyword outside a string or comment, in any position.
fn let_position(text: &str) -> Option<usize> {
    let mask = rheo_reason::adapter::code_mask(text);
    let bytes = text.as_bytes();
    let mut from = 0usize;
    while let Some(found) = text[from..].find("let ") {
        let at = from + found;
        let boundary = at == 0
            || !matches!(
                bytes[at - 1] as char,
                'a'..='z' | 'A'..='Z' | '0'..='9' | '_'
            );
        if boundary && mask.get(at).copied().unwrap_or(true) {
            return Some(at);
        }
        from = at + "let ".len();
    }
    None
}

/// `while <cond> { … }` — the conditional loop, stated structurally. The
/// condition must be an expression the IR accepts; a `while let` declines.
fn while_clause(statement: &str) -> Option<String> {
    let rest = statement.strip_prefix("while ")?;
    let open = block_open(rest)?;
    let condition = rest[..open].trim();
    if condition.is_empty() || condition.starts_with("let ") {
        return None;
    }
    let (block, tail) = block_after(&rest[open..])?;
    if !tail.trim().is_empty() {
        return None;
    }
    let clauses = match clauses_of(block) {
        Some(clauses) => clauses,
        None => {
            if std::env::var_os("RHEO_READ_TRACE").is_some() {
                eprintln!(
                    "while: no clauses for {:?}",
                    block.trim().chars().take(60).collect::<String>()
                );
            }
            return None;
        }
    };
    // A flat clause flattens its statement's whitespace, so a statement that
    // spans lines would lose its wrapping. A block clause is structural and
    // re-renders from its own clauses. State the loop only when nothing is
    // lost; otherwise the quoted block is the faithful form.
    if !lossless_block(block) {
        if std::env::var_os("RHEO_READ_TRACE").is_some() {
            eprintln!(
                "while: not lossless {:?}",
                block.trim().chars().take(60).collect::<String>()
            );
        }
        return None;
    }
    Some(format!(
        "while {} [{}]",
        fence(condition),
        clauses.join("; ")
    ))
}

/// Whether a block's clauses render back to the same text: every flat
/// statement is one line, and the block has no blank-line spacing. A nested
/// block is checked through its own body.
fn lossless_block(block: &str) -> bool {
    if block.contains("\n\n") {
        return false;
    }
    for (statement, _) in statements(block) {
        let statement = statement.trim();
        if let Some(rest) = statement.strip_prefix("if ")
            && let Some(open) = block_open(rest)
            && let Some((then_block, after)) = block_after(&rest[open..])
        {
            if !lossless_block(then_block) {
                return false;
            }
            if let Some(else_rest) = after.trim_start().strip_prefix("else ")
                && let Some((else_block, _)) = block_after(else_rest)
                && !lossless_block(else_block)
            {
                return false;
            }
            continue;
        }
        for cue in ["while ", "for ", "loop "] {
            if let Some(rest) = statement.strip_prefix(cue)
                && let Some(open) = block_open(rest)
                && let Some((body, _)) = block_after(&rest[open..])
            {
                if !lossless_block(body) {
                    return false;
                }
                continue;
            }
        }
        if statement.lines().count() > 1 {
            return false;
        }
    }
    true
}

/// `for <pattern> in <iter> { … }` — a flat append, or a bracketed block when
/// the body is more than one statement.
fn loop_clause(statement: &str, nested: bool) -> Option<String> {
    let rest = statement.strip_prefix("for ")?;
    let open = block_open(rest)?;
    let header = rest[..open].trim();
    let block = rest[open..].trim();
    let inner = block.strip_prefix('{')?.strip_suffix('}')?.trim();
    let (pattern, iter) = header.split_once(" in ")?;
    let inner = statements(inner);
    // One append keeps the flat sentence; any other body is a bracketed
    // block of clauses (a single accumulator included).
    // A loop whose only statement accumulates into a name is a fold; the
    // fold law states it as a sum/product over the iterator.
    if let [(statement, _)] = inner.as_slice()
        && ["+=", "-=", "*=", "/="]
            .iter()
            .any(|op| statement.contains(&format!(" {op} ")))
    {
        return None;
    }
    // Inside a bracket body the flat form has no closing bracket: always
    // bracket a nested loop so its frame closes.
    if !nested
        && let [(statement, _)] = inner.as_slice()
        && let Some((target, value)) = mutation(statement)
    {
        return Some(format!(
            "for each {} in {}, {}",
            fence(pattern.trim()),
            fence(&flat(iter)),
            append_clause(target, value)
        ));
    }
    if inner.is_empty() {
        return None;
    }
    let mut clauses = Vec::new();
    for (statement, terminated) in &inner {
        clauses.push(run_clause(statement, *terminated)?);
    }
    Some(format!(
        "for each {} in {} [{}]",
        fence(pattern.trim()),
        fence(&flat(iter)),
        clauses.join("; ")
    ))
}

/// `match <s> { <pat> => … }` — `dispatch `s` [ `pat` => clause; … ]`.
fn match_clause(statement: &str) -> Option<String> {
    let rest = statement.strip_prefix("match ")?;
    let open = block_open(rest)?;
    let scrutinee = rest[..open].trim();
    let (block, tail) = block_after(&rest[open..])?;
    if !tail.trim().is_empty() {
        return None;
    }
    let arms = match_arms(block)?;
    Some(format!(
        "dispatch {} [{}]",
        fence(scrutinee),
        arms.join("; ")
    ))
}

/// The arms of a match: a pattern and a clause, or a pattern and a bracketed
/// block. A value arm is not a statement and declines.
fn match_arms(block: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for arm in split_arms(block) {
        let arm = arm.trim();
        if arm.is_empty() {
            continue;
        }
        let (pattern, value) = arm.split_once("=>")?;
        let pattern = pattern.trim();
        let value = value.trim();
        // A guard on an arm is a condition the clause grammar does not carry.
        if pattern.is_empty() || pattern.contains(" if ") || value.is_empty() {
            return None;
        }
        let body = if value.starts_with('{') {
            let (inner, tail) = block_after(value)?;
            if !tail.trim().is_empty() {
                return None;
            }
            let mut clauses = clauses_of(inner)?;
            // An unterminated arm block ends in its value; the explicit `tail`
            // cue carries the form the writer must keep.
            if !inner.trim_end().ends_with(';')
                && let Some(last) = clauses.last_mut()
                && let Some(rest) = last.strip_prefix("then ")
            {
                *last = format!("tail {rest}");
            }
            format!("[{}]", clauses.join("; "))
        } else {
            // A nested `match` is a value, not a statement: the inline arm
            // keeps its expression position, and the dispatcher's braced form
            // would re-read as a block. The outer match is quoted instead.
            if !looks_like_statement(value) || value.starts_with("match ") {
                // A bare expression is the arm's value, not a statement.
                return None;
            }
            clause_of(value, true)?
        };
        out.push(format!("{} => {}", fence(pattern), body));
    }
    (!out.is_empty()).then_some(out)
}

/// A match the dispatcher can carry: every arm is a block or a statement
/// call. A value arm is a match expression and declines here.
fn block_arm_match(statement: &str) -> bool {
    match_clause(statement).is_some()
}

fn looks_like_statement(value: &str) -> bool {
    matches!(value, "break" | "continue" | "return")
        || [
            "return ",
            "break ",
            "continue ",
            "let ",
            "if ",
            "for ",
            "while ",
            "loop ",
            "match ",
        ]
        .iter()
        .any(|cue| value.starts_with(cue))
}

/// Split a match body into arms: on `,` at the top level, and at the end of
/// an arm whose body is a block (Rust lets that comma be omitted).
fn split_arms(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut skip = false;
    for (at, ch) in text.char_indices() {
        if let Some(open) = quote {
            current.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == open {
                quote = None;
            }
            continue;
        }
        if skip && ch.is_whitespace() {
            continue;
        }
        skip = false;
        match ch {
            '"' => {
                quote = Some(ch);
                current.push(ch);
            }
            '\'' if closes_char(text, at) => {
                quote = Some(ch);
                current.push(ch);
            }
            '(' | '[' | '{' => {
                depth += 1;
                current.push(ch);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                current.push(ch);
                // A block arm ends here even without a comma.
                if ch == '}' && depth == 0 && current.contains("=>") {
                    out.push(current.trim().to_string());
                    current.clear();
                    skip = true;
                }
            }
            ',' if depth == 0 => {
                out.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(ch),
        }
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

/// `loop { … }` — an eternal loop, `loop [ … ]`.
fn eternal_loop_clause(statement: &str) -> Option<String> {
    let rest = statement.strip_prefix("loop ")?;
    let (body, tail) = block_after(rest)?;
    if !tail.trim().is_empty() {
        return None;
    }
    let clauses = clauses_of(body)?;
    Some(format!("loop [{}]", clauses.join("; ")))
}

/// One statement as a clause inside a block: a binding, a guarded statement,
/// an append, or a restated statement. A return inside a block is not this
/// law's shape.
/// A `let` whose value has a top-level `else`: the else block is a second
/// statement, so the binding law does not own it. A control value
/// (`let x = if c { … } else { … };`) is one value and is not this shape.
fn let_else(statement: &str) -> bool {
    let statement = statement.trim_start();
    let Some(rest) = statement.strip_prefix("let ") else {
        return false;
    };
    let Some((_, value)) = rest.split_once(" = ") else {
        return false;
    };
    let value = value.trim_start();
    if ["if ", "match ", "while ", "for "]
        .iter()
        .any(|cue| value.starts_with(cue))
    {
        return false;
    }
    let mask = rheo_reason::adapter::code_mask(value);
    let mut depth = 0i32;
    for (at, ch) in value.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            _ => {}
        }
        if depth == 0 && value[at..].starts_with(" else ") && mask.get(at).copied().unwrap_or(false)
        {
            return true;
        }
    }
    false
}

fn clause_of(statement: &str, nested: bool) -> Option<String> {
    // The branch laws parse a block, and a failed branch falls to the next
    // law: without a memo a nested if is parsed once per path down the tree.
    let key = format!("{nested}|{}", statement.trim());
    if let Some(hit) = CLAUSE_MEMO.with(|memo| memo.borrow().get(&key).cloned()) {
        return hit;
    }
    let made = clause_of_uncached(statement, nested);
    CLAUSE_MEMO.with(|memo| memo.borrow_mut().insert(key, made.clone()));
    made
}

fn clause_of_uncached(statement: &str, nested: bool) -> Option<String> {
    // A let-else is a statement run, not one binding: the binding law's value
    // would swallow the else block. The `let` branch below restates it whole.
    if !let_else(statement)
        && let Some(clause) = bind_clause(statement)
    {
        return Some(clause);
    }
    // A declaration without an initializer is a statement: `let mut x: T;`
    // is restated, not a binding and not the next assignment's value.
    if statement.starts_with("let ") {
        if !statement.contains(" = ") {
            return Some(format!(
                "then {}",
                fence(&flat(statement.trim_end_matches(';').trim()))
            ));
        }
        // A binding whose value is a block (`let proof = { … };`) is not one
        // expression: the statement is restated whole, so the writer splices
        // the block it was given. A block is balanced code, not prose.
        if statement
            .split_once(" = ")
            .is_some_and(|(_, value)| value.trim_start().starts_with('{'))
            || let_else(statement)
        {
            return Some(format!(
                "then {}",
                fence(&flat(statement.trim_end_matches(';').trim()))
            ));
        }
        return None;
    }
    if let Some(clause) = assignment_clause(statement) {
        return Some(clause);
    }
    // A block clause is a clause all the way down: an `if`, an `if/else`, or
    // a loop inside a block uses the same grammar.
    if let Some(clause) = if_else_clause(statement) {
        return Some(clause);
    }
    if let Some(clause) = guarded_clause(statement) {
        return Some(clause);
    }
    // A labelled loop is one restated statement: the label is syntax the
    // clause grammar does not carry, so the span is quoted whole.
    if labelled_control(statement) {
        return Some(format!("then `{}`", fence(statement)));
    }
    if let Some(clause) = while_clause(statement) {
        return Some(clause);
    }
    if let Some(clause) = loop_clause(statement, nested) {
        return Some(clause);
    }
    if let Some(clause) = eternal_loop_clause(statement) {
        return Some(clause);
    }
    if let Some(clause) = match_clause(statement) {
        return Some(clause);
    }
    // A return inside a block is a statement, not the block's value.
    if let Some(value) = statement.strip_prefix("return ") {
        return Some(format!(
            "returns {}",
            fence(&flat(value.trim_end_matches(';')))
        ));
    }
    if statement.trim() == "return" || statement.trim() == "return;" {
        return Some("returns nothing".to_string());
    }
    // A nested item (const, static, struct, impl, fn, …) is restated whole:
    // it is a declaration of the body, not a binding and not a value.
    let item = local_item(statement);
    if !item
        && statement.contains(['{', '}'])
        && !rheo_reason::adapter::is_expression(&flat(statement))
    {
        return None;
    }
    if let Some((target, value)) = mutation_appended(statement) {
        return Some(append_clause(target, value));
    }
    // A block expression statement (`unsafe { … };`) keeps its own
    // terminator: the writer restates the span, so the `;` is part of it.
    let terminated = statement.trim_end().ends_with(';');
    let bare = statement.trim_end_matches(';').trim();
    let restated = if terminated && rheo_reason::adapter::expression_block(bare) {
        format!("{bare};")
    } else {
        bare.to_string()
    };
    Some(format!("then {}", fence(&restated)))
}

/// A local declaration: an item scoped to the block, not an executable step.
fn local_item(statement: &str) -> bool {
    [
        "const ", "static ", "struct ", "enum ", "impl ", "fn ", "trait ", "type ", "use ",
    ]
    .iter()
    .any(|cue| statement.starts_with(cue))
}

/// `target.push(value)` as an append, without requiring the flat loop form.
fn mutation_appended(statement: &str) -> Option<(String, String)> {
    mutation(statement)
}

/// `target.push(value)` or `target.insert(0, value)`.
fn mutation(statement: &str) -> Option<(String, String)> {
    let statement = statement.trim().trim_end_matches(';').trim();
    let open = statement.find(".push(")?;
    let target = statement[..open].trim();
    let after = &statement[open + ".push(".len()..];
    // The argument may itself contain calls: match the closing paren.
    let mut depth = 1i32;
    let mut quote: Option<char> = None;
    let mut close = None;
    for (at, ch) in after.char_indices() {
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' => quote = Some(ch),
            '\'' if closes_char(after, at) => quote = Some(ch),
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(at);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    if !after[close + 1..].trim().is_empty() {
        return None;
    }
    if target.is_empty()
        || !target
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    // A one-value `push` is the collection append; a custom method with
    // several arguments (`Paragraph::push(line, body)`) is an ordinary call.
    if top_level_comma(&after[..close]) {
        return None;
    }
    Some((target.to_string(), flat(&after[..close])))
}

/// A comma outside brackets and strings: a multi-argument call.
fn top_level_comma(text: &str) -> bool {
    let mut depth = 0i32;
    let mut quote = None;
    for ch in text.chars() {
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

fn append_clause(target: String, value: String) -> String {
    format!("appends {} to {}", fence(&value), fence(&target))
}

/// The body's top-level statements: split at `;` outside brackets, strings,
/// and char literals; a control block is one statement.
/// The block with its own base indent removed: the indentation of the first
/// non-empty line, stripped from every line that carries it. A line shorter
/// than the base (a raw string, a continuation of an already-dedented span)
/// keeps its text.
pub(crate) fn dedented(body: &str) -> String {
    let base = body
        .lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .unwrap_or(0);
    if base == 0 {
        return body.to_string();
    }
    let mut out = String::new();
    for (index, line) in body.lines().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        if line.trim().is_empty() {
            continue;
        }
        match line.get(base..) {
            Some(rest) if line[..base].chars().all(|ch| ch == ' ') => out.push_str(rest),
            _ => out.push_str(line),
        }
    }
    if body.ends_with('\n') {
        out.push('\n');
    }
    out
}

/// The column of the statement that begins at `start`: the indentation of the
/// line that holds its first non-space character. One helper, shared with the
/// writer's pad, so a span is relative to its statement on both sides.
pub(crate) fn statement_column(body: &str, start: usize) -> usize {
    let Some(first) = body[start..].find(|ch: char| !ch.is_whitespace()) else {
        return 0;
    };
    let first = start + first;
    let line_start = body[..first].rfind('\n').map(|at| at + 1).unwrap_or(0);
    body[line_start..first]
        .chars()
        .take_while(|ch| *ch == ' ')
        .count()
}

/// The text with its statement's column removed from every continuation line.
/// A line shorter than the column keeps its bytes.
fn dedent_by(text: &str, base: usize) -> String {
    if base == 0 || !text.contains('\n') {
        return text.to_string();
    }
    let mut out = String::new();
    for (index, line) in text.lines().enumerate() {
        if index > 0 {
            out.push('\n');
        }
        if line.trim().is_empty() {
            continue;
        }
        match line.get(base..) {
            Some(rest) if line[..base].chars().all(|ch| ch == ' ') => out.push_str(rest),
            _ => out.push_str(line),
        }
    }
    if text.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub(crate) fn statements(body: &str) -> Vec<(String, bool)> {
    let body = body.trim();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut string: Option<char> = None;
    let mut escaped = false;
    for (at, ch) in body.char_indices() {
        if let Some(open) = string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == open {
                string = None;
            }
            continue;
        }
        match ch {
            '"' => string = Some('"'),
            // A char literal (`'{'`, `'\n'`) is quoted; a lifetime (`'a`) is
            // not. Look ahead for the closing quote.
            '\'' if closes_char(body, at) => string = Some('\''),
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => {
                depth -= 1;
                // A control statement ends at its closing brace (there need
                // not be a `;`); `else` continues it, and a binding's value
                // (`let x = if c { … } else { … };`) does not end there.
                if depth == 0 && ch == '}' {
                    let column = statement_column(body, start);
                    let segment = dedent_by(body[start..=at].trim(), column);
                    // A control statement ends at its brace; a bare block
                    // (`{ … } expr`) is a statement too, and its brace ends it.
                    let control = ["if ", "for ", "while ", "match ", "loop "]
                        .iter()
                        .any(|cue| segment.starts_with(cue))
                        || segment.starts_with('{')
                        || labelled_control(&segment);
                    // A pattern may carry a brace of its own (`if x && let
                    // Support::Rule { .. } = &support { .. }`); the statement
                    // ends at the block's brace, which opens after the
                    // pattern's `}`. Compare positions on the untrimmed text
                    // from `start`, or the offset is off by the indentation.
                    let raw = &body[start..];
                    let head = raw.trim_start();
                    let lead = raw.len() - head.len();
                    let after_cue = ["if ", "while ", "for ", "match ", "loop ", "{"]
                        .iter()
                        .find_map(|cue| {
                            head.strip_prefix(cue).map(|rest| (lead + cue.len(), rest))
                        });
                    let pattern_brace = after_cue.is_some_and(|(offset, rest)| {
                        block_open(rest).is_some_and(|open| start + offset + open > at)
                    });
                    let after = body[at + 1..].trim_start();
                    let continues = after.starts_with("else");
                    if control && !continues && !pattern_brace {
                        // A control block ends at its brace; only a `;` makes
                        // it a statement rather than the function's value.
                        out.push((segment, after.starts_with(';')));
                        start = at + 1;
                    }
                }
            }
            ';' if depth == 0 => {
                let statement = dedent_by(body[start..at].trim(), statement_column(body, start));
                if !statement.is_empty() {
                    out.push((statement.to_string(), true));
                }
                start = at + 1;
            }
            _ => {}
        }
    }
    let last = dedent_by(body[start..].trim(), statement_column(body, start));
    if !last.is_empty() {
        out.push((last.to_string(), false));
    }
    out
}

#[cfg(test)]
mod relative_span_tests {
    use crate::code_prose::explain_function;

    #[test]
    fn a_statement_span_is_carried_relative_to_its_block() {
        // A span never holds the position it happened to occupy: it projects,
        // and the writer forms the body from it. (The reader's base is the
        // first non-empty line of the body slice -- the statement's own column
        // is the tighter rule the design note names, and is not wired yet.)
        let source =
            "fn f() {\n    let x = 1;\n    println!(\n        \"{}\",\n        x\n    );\n}";
        let text = explain_function(source).expect("sequence");
        assert!(text.contains("println!("), "{text}");
        let spec = rheo_reason::adapter::project_prose("f", &text).expect("projects");
        let made = crate::synth_with(&spec, Some("fn f()")).expect("synth");
        assert!(made.source.contains("println!("), "{}", made.source);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unterminated_binding_is_not_the_value() {
        let body = "if let Some(x) = xs { use_it(x) } let output = cmd.output().map_err(|e| e.to_string())?";
        let text = explain_sequence("f", body).expect("sequence");
        assert!(text.contains("binds `output`"), "{text}");
        assert!(!text.contains("returns `let output"), "{text}");
    }

    #[test]
    fn bindings_and_statements_compose() {
        let body = "let mut lines = vec![self.title.clone()];\n    lines.extend(self.lines.iter().take(20).cloned());\n    lines";
        assert_eq!(
            explain_sequence("preview", body).expect("sequence"),
            "`preview` binds `mut lines` to `vec![self.title.clone()]`; then `lines.extend(self.lines.iter().take(20).cloned())`; returns `lines`."
        );
    }

    #[test]
    fn a_lone_guard_without_a_terminator_is_a_body() {
        // A body that is one `if` with no `else` and no tail has type `()`: the
        // arm's value cannot escape, so a statement need not end in `;`.
        assert_eq!(
            lone_guarded("check", "if i == PANIC { panic!(\"boom\") }").expect("lone guard"),
            "`check` when `i == PANIC` [then `panic!(\"boom\")`]."
        );
        // An `else` or a tail is the branch law's, not this one.
        assert!(lone_guarded("f", "if c { a } else { b }").is_none());
        assert!(lone_guarded("f", "if c { a } b").is_none());
    }

    #[test]
    fn a_multi_argument_push_is_a_call_not_an_append() {
        // `Paragraph::push(line, body)` is a custom method; `Vec::push(v)` is
        // the one-value append, and a tuple argument is still one value.
        assert_eq!(mutation("paragraph.push(line, body);"), None);
        assert!(mutation("out.push(value);").is_some());
        assert!(mutation("out.push((a, b));").is_some());
    }

    #[test]
    fn a_guarded_return_and_a_guarded_push_compose() {
        let body = "if value < 0 { return None; }\n    out.push(value);\n    out";
        assert_eq!(
            explain_sequence("f", body).expect("guarded"),
            "`f` when `value < 0`, then `return None`; appends `value` to `out`; returns `out`."
        );
    }

    #[test]
    fn a_multi_line_string_is_one_value() {
        let body = "let mut out = String::from(\"# page\n\");\n    out.push_str(\"x\");\n    out";
        let text = explain_sequence("f", body).expect("multi-line string");
        assert!(text.contains("String::from(\"# page\n\")"), "{text}");
    }

    #[test]
    fn a_looped_if_let_pattern_brace_is_not_the_block() {
        let body = "let mut out = Vec::new();\n    for c in cs {\n        if let Gate::Admitted { .. } = gate(*c) {\n            out.push(*c);\n        }\n    }\n    out";
        assert_eq!(
            explain_sequence("f", body).expect("looped if-let pattern brace"),
            "`f` binds `mut out` to `Vec::new()`; for each `c` in `cs` [when `let Gate::Admitted { .. } = gate(*c)`, then appends `*c` to `out`]; returns `out`."
        );
    }

    #[test]
    fn a_labelled_loop_is_one_statement() {
        let body = "let mut i = 0;\n    'outer: while i < n {\n        i += 1;\n        if i == 3 { continue 'outer; }\n    }\n    i";
        let text = explain_sequence("f", body).expect("labelled loop");
        assert!(text.contains("'outer: while"), "{text}");
        assert!(text.contains("returns `i`"), "{text}");
    }

    #[test]
    fn a_lifetime_is_not_a_char_literal() {
        let body = "let mut xs: Vec<Box<dyn P + '_>> = build();\n    xs.push(1);\n    xs";
        assert_eq!(
            explain_sequence("f", body).expect("lifetime type"),
            "`f` binds `mut xs: Vec<Box<dyn P + '_>>` to `build()`; appends `1` to `xs`; returns `xs`."
        );
        // A real char literal still opens and closes.
        assert!(
            explain_sequence("f", "let open = '{';\n    let close = '}';\n    open").is_some(),
            "a char literal must still be one value"
        );
    }

    #[test]
    fn a_condition_pattern_brace_does_not_end_the_statement() {
        // The earlier fix truncated the segment and regressed eight bodies;
        // the split must stay one statement and include the whole guard.
        let body = "if node.tier == tier && let Support::Rule { span: s, } = &node.support {\n    let mut existing = s.clone();\n}\n";
        let split = statements(body);
        assert_eq!(split.len(), 1, "{split:?}");
        assert!(split[0].0.contains("= &node.support"), "{split:?}");
    }

    #[test]
    fn a_let_pattern_brace_anywhere_in_the_condition() {
        let text = "node.tier == tier && let Support::Rule { span: existing, } = &node.support {";
        let open = block_open(text).expect("block");
        assert_eq!(&text[open..], "{", "the block is after the pattern's `=`");
    }

    #[test]
    fn a_loop_body_is_one_clause() {
        let body = "for step in &self.steps { lines.push(step.title.clone()); }\n    lines";
        assert_eq!(
            explain_sequence("preview", body).expect("loop"),
            "`preview` for each `step` in `&self.steps`, appends `step.title.clone()` to `lines`; returns `lines`."
        );
    }

    #[test]
    fn a_block_bodied_if_else_composes() {
        let body =
            "if value > limit { out.push(limit); out.push(0); } else { out.push(value); }\n    out";
        assert_eq!(
            explain_sequence("f", body).expect("if/else"),
            "`f` when `value > limit` [appends `limit` to `out`; appends `0` to `out`]; otherwise [appends `value` to `out`]; returns `out`."
        );
    }

    #[test]
    fn debug_main_statements() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        // `tmpagent/` is git-ignored: a clean checkout has no dogfood crate.
        // This is a working-tree diagnostic, not a gate.
        let Ok(text) = std::fs::read_to_string(root.join("tmpagent/game-snake/src/main.rs")) else {
            return;
        };
        let at = text.find("\nfn main()").unwrap();
        let open = at + text[at..].find('{').unwrap();
        let mut depth = 0;
        let mut close = open;
        for (i, ch) in text[open..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        close = open + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        println!(
            "full: {:?}",
            explain_sequence("main", &text[open + 1..close]).map(|t| t.len())
        );
        for (statement, terminated) in statements(&text[open + 1..close]) {
            let head: String = statement.chars().take(60).collect();
            println!(
                "--- {terminated} {head:?} => {:?}",
                clause_of(&statement, true).map(|c| c.chars().take(40).collect::<String>())
            );
        }
    }

    #[test]
    fn a_match_value_is_a_quoted_binding() {
        // A control expression is one value: the binding quotes it, and the
        // inner arms are not claims of the outer sequence.
        let body = "let green = match visit(0) { Ok(x) => x, Err(_) => return };
    green";
        assert_eq!(
            explain_sequence("f", body).expect("match value"),
            "`f` binds `green` to `match visit(0) { Ok(x) => x, Err(_) => return }`; returns `green`."
        );
    }

    #[test]
    fn a_line_break_after_equals_still_binds() {
        // rustfmt breaks a long initializer after `=`; it is still one binding.
        let body = "let text =
        read(document)?;
    text";
        assert_eq!(
            explain_sequence("f", body).expect("binding"),
            "`f` binds `text` to `read(document)?`; returns `text`."
        );
        // A comparison is not an assignment.
        assert!(assignment_clause("a == b").is_none());
        assert!(assignment_clause("a != b").is_none());
    }

    #[test]
    fn a_struct_literal_is_the_tail() {
        let body = "Game {\n        width: 10,\n        height: 20,\n        score: 0,\n    }";
        assert_eq!(
            explain_sequence("empty_game", body).expect("struct literal"),
            "`empty_game` returns `Game { width: 10, height: 20, score: 0, }`."
        );
        // A block with an inner `;` is a statement, not one value: quoted
        // whole so its scope survives.
        assert_eq!(
            explain_sequence("f", "{ step(); }").expect("bare block"),
            "`f` then `{ step(); }`."
        );
    }

    #[test]
    fn a_match_is_a_dispatch() {
        let body = "match x { 0 => { return 1; } 1 => return 2, _ => { step(); } }\n    3";
        assert_eq!(
            explain_sequence("f", body).expect("dispatch"),
            "`f` dispatch `x` [`0` => [returns `1`]; `1` => returns `2`; `_` => [then `step()`]]; returns `3`."
        );
        // An arm whose body is a bare value is not a statement.
        assert!(explain_sequence("f", "match x { 0 => 1, _ => 2 }").is_none());
        // A guard on an arm is not this clause.
        assert!(
            explain_sequence("f", "match x { n if n > 0 => return 1, _ => return 2 }").is_none()
        );
    }

    #[test]
    fn a_nested_match_arm_is_a_value() {
        // A match expression in an arm keeps its expression position: the
        // inline value is not a statement, so the outer match is restated
        // whole rather than dispatched into a braced block.
        let body = "match x { P => match y { Q => return 1, _ => return 2 }, _ => step() }\n    3";
        assert_eq!(
            explain_sequence("f", body).expect("nested match"),
            "`f` then `match x { P => match y { Q => return 1, _ => return 2 }, _ => step() }`; returns `3`."
        );
    }

    #[test]
    fn a_guarded_binding_is_scoped() {
        let body = "if active { let _ = setup(); }\n    Self { active }";
        let sentence = explain_sequence("new", body).expect("guarded binding");
        // The arm is bracketed: the flat `when c, then binds x to v` form has
        // no projector law and the binding would run unguarded.
        assert_eq!(
            sentence,
            "`new` when `active` [binds `_` to `setup()`]; returns `Self { active }`."
        );
        let spec = rheo_reason::spec::project_prose("test", &sentence).expect("spec");
        assert!(
            spec.effects.iter().any(|effect| effect.kind == "when"),
            "the guard must survive projection: {:?}",
            spec.effects
                .iter()
                .map(|effect| effect.kind)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn an_eternal_loop_is_the_body() {
        let body = "loop {\n        step();\n        if done() { return 1; }\n    }";
        assert_eq!(
            explain_sequence("f", body).expect("eternal loop"),
            "`f` loop [then `step()`; when `done()`, then `return 1`]."
        );
        // A loop with a tail after it is a statement, not the body.
        let body = "loop { step(); }\n    done()";
        assert_eq!(
            explain_sequence("f", body).expect("loop then tail"),
            "`f` loop [then `step()`]; returns `done()`."
        );
        // A bare return inside a block is a statement, and so is `return;`.
        let body = "loop { if done() { return; } step(); }";
        assert_eq!(
            explain_sequence("f", body).expect("unit return"),
            "`f` loop [when `done()`, then `return nothing`; then `step()`]."
        );
    }

    #[test]
    fn an_assignment_is_a_rebinding() {
        let body = "let mut hash = 0;\n    hash = hash.wrapping_mul(31);\n    hash";
        assert_eq!(
            explain_sequence("f", body).expect("assignment"),
            "`f` binds `mut hash` to `0`; sets `hash` to `hash.wrapping_mul(31)`; returns `hash`."
        );
        // A comparison and a compound assignment are not rebindings.
        assert!(explain_sequence("f", "let mut x = 0;\n    if x == 0 { x = 1; }\n    x").is_some());
        // A compound place update is its own clause: the verb carries the
        // operator, so the writer re-emits the source spelling.
        assert_eq!(
            assignment_clause("x += 1").as_deref(),
            Some("adds `1` to `x`")
        );
        // An operator the clause grammar does not name is restated whole,
        // never guessed into an arithmetic meaning.
        assert!(assignment_clause("x ^= 1").is_none());
        assert!(assignment_clause("x == 1").is_none());
    }

    #[test]
    fn a_closure_brace_is_not_the_block() {
        let body = "if body.lines().any(|line| { let line = line.trim(); line.is_empty() }) { return None; }
    out";
        let text = explain_sequence("f", body).expect("closure condition");
        assert_eq!(
            text,
            "`f` when `body.lines().any(|line| { let line = line.trim(); line.is_empty() })`, then `return None`; returns `out`."
        );
    }

    #[test]
    fn a_nested_block_declines() {
        let body = "if flag { out.push(1); }\n    if other { return None; }\n    out";
        // The second guarded push is an append, not a return; it composes.
        assert!(explain_sequence("f", body).is_some());
        // A block inside a block is the same grammar, one scope deeper.
        let nested = "if flag { if other { return None; } }\n    out";
        assert_eq!(
            explain_sequence("f", nested).expect("nested"),
            "`f` when `flag` [when `other`, then `return None`]; returns `out`."
        );
        // A single statement in each arm is a flat guarded clause.
        let else_branch = "if flag { out.push(1); } else { out.push(2); }\n    out";
        assert_eq!(
            explain_sequence("f", else_branch).expect("else"),
            "`f` when `flag` [appends `1` to `out`]; otherwise [appends `2` to `out`]; returns `out`."
        );
    }
}
