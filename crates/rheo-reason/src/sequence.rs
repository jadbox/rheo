//! The sequence law: a body that is a run of clauses, not one expression.
//!
//! code→prose explains a statement body as a series of clauses —
//! ``binds `x` to `v`; then `statement`; returns `y` `` — and a guarded one as
//! ``when `c`, then `a`; otherwise `b` ``. This module projects those clauses
//! to effects; `synth_body` lowers them to `Block` statements and each adapter
//! emits them. One law for bindings, restated statements, guarded statements,
//! loops with a body, and the returned tail.

use crate::spec::{Effect, Span};

/// Project a sequence sentence, or `None` when any clause is outside the
/// grammar (the caller then tries the narrower value laws).
pub fn sequence_spec(text: &str, span: &Span) -> Option<Vec<Effect>> {
    let clauses = split_clauses(without_name(text)?);
    // A lone block is a body: one eternal loop or one branch block.
    if clauses.len() == 1 {
        let only = clauses[0].trim();
        // A lone restated statement is a unit body (`f then `call()`.`).
        let trimmed = only.trim_end_matches('.');
        // A lone statement is a unit body: a restated span, a set, an append,
        // or a binding.
        // A lone binding or return is the value law's, not a sequence's.
        // A lone statement is a unit body: a restated span, a set, an append.
        let lone_statement = (trimmed.starts_with("then `") && trimmed.ends_with('`'))
            || ["sets ", "adds ", "subtracts ", "multiplies ", "divides "]
                .iter()
                .any(|cue| trimmed.starts_with(cue))
            || trimmed.starts_with("appends ");
        // A lone flat guard is a unit body when its arm is a statement: a
        // mutation, an early return, or any clause that is not a value (the
        // clause law then validates it, so a bad arm refuses one layer in).
        let flat_arm = crate::prose::split_outside_fences(trimmed, ", then ")
            .map(|(_, arm)| arm.trim())
            .is_some_and(|arm| {
                // A mutation is a cue clause or an increment: `counts.files++`
                // changes state as surely as `appends` does. The arm is a
                // fenced span, so the fence comes off before the test.
                let bare = fenced(arm).unwrap_or_else(|| arm.trim().to_string());
                // A guarded return is an early return (`retif`), not a
                // restated statement: the clause law owns it, so a lone
                // guard with a return arm is a body.
                bare.starts_with("return ")
                    || [
                        "appends ",
                        "sets ",
                        "writes ",
                        "adds ",
                        "subtracts ",
                        "multiplies ",
                        "divides ",
                    ]
                    .iter()
                    .any(|cue| bare.starts_with(cue))
                    || bare.ends_with("++")
                    || bare.ends_with("--")
                    // A statement arm (`then `raise …``) is a step the guard
                    // scopes; the clause law refuses it if it is not one.
                    || ["raise ", "throw ", "assert ", "yield ", "del ", "break", "continue"]
                        .iter()
                        .any(|cue| bare.starts_with(cue))
                    || !crate::code_source::is_expression(&bare)
            });
        if !(only.starts_with("loop [")
            // A loop is a body with no tail: a void function ends in one.
            || only.starts_with("for each ")
            || only.starts_with("async for each ")
            || only.starts_with("with ")
            || only.starts_with("async with ")
            || only.starts_with("match ")
            || only.starts_with("dispatch ")
            || only.starts_with("while ")
            || only.starts_with("try [")
            || (only.starts_with("when ") && only.contains('['))
            || (only.starts_with("when ") && flat_arm)
            || lone_statement)
        {
            return None;
        }
    }
    if clauses.is_empty() {
        return None;
    }
    // A pure guard chain (`returns a when c; otherwise b`) is a value, not a
    // statement sequence: the arm law owns its shape and its diagnosis.
    // A value chain is `returns V when C` arms closed by `otherwise W`. The
    // chain is decided by the clause's own shape, not by a bracket anywhere in
    // it: a condition may index or hold an array literal and is still a value.
    // The value laws own that run; the sequence law must not claim it as an
    // early return, or the writer prints a guard the source did not have.
    let chain = clauses.iter().all(|clause| {
        let clause = clause.trim();
        (clause.starts_with("returns ") && clause.contains(" when "))
            || clause.starts_with("otherwise ")
    });
    if chain {
        return None;
    }
    // Decision 0160: a body is a clause list with a value tail. The prefix
    // is any clause the block law projects — bindings, guarded statements,
    // loops — and the tail is the chain. An `S is K` arm that shares a
    // subject is a dispatch (the reader's `match` form); a code condition is
    // an `if`.
    if let Some(at) = clauses.iter().position(|clause| is_chain_arm(clause))
        && at > 0
        && let Some(chain) = tail_chain(&clauses[at..], span)
    {
        let mut effects = Vec::new();
        if block_effects(&clauses[..at], span, &mut effects).is_some() {
            effects.extend(chain);
            return Some(effects);
        }
    }
    let mut effects = Vec::new();
    block_effects(&clauses, span, &mut effects)?;
    (!effects.is_empty()).then_some(effects)
}

/// A chain arm: `returns V when C` or `when C, returns V`. An arm with
/// statements before its value (`… when C after S`) is the arm-block law's,
/// which carries the leading statements; the tail chain does not.
fn is_chain_arm(clause: &str) -> bool {
    let clause = clause.trim();
    !clause.contains(" after ")
        && ((clause.starts_with("returns ") && clause.contains(" when "))
            || (clause.starts_with("when ") && clause.contains(", returns ")))
}

/// A guarded return run closed by `otherwise`: the value tail of a sequence.
/// Pattern arms over one subject are a dispatch; code conditions are an `if`.
fn tail_chain(clauses: &[String], span: &Span) -> Option<Vec<Effect>> {
    let default_text = clauses.last()?.trim().trim_end_matches('.');
    // An `after` block is the arm-block law's: it carries leading statements,
    // and this tail chain does not.
    if default_text.contains(" after ") {
        return None;
    }
    let default = crate::spec::unfence_code(default_text.strip_prefix("otherwise ")?);
    if default.is_empty() || !crate::code_source::is_expression(&default) {
        return None;
    }
    let mut match_arms: Vec<(String, String, String)> = Vec::new();
    let mut if_arms: Vec<(String, String)> = Vec::new();
    for clause in &clauses[..clauses.len() - 1] {
        let clause = clause.trim().trim_end_matches('.');
        let (value, condition) = if let Some(rest) = clause.strip_prefix("returns ") {
            rest.split_once(" when ")?
        } else {
            let (condition, value) = clause.strip_prefix("when ")?.split_once(", returns ")?;
            (value, condition)
        };
        let value = crate::spec::unfence_code(value);
        if value.is_empty() || !crate::code_source::is_expression(&value) {
            return None;
        }
        if condition.contains(" after ") {
            return None;
        }
        let condition = crate::spec::unfence_code(condition);
        if let Some((subject, key)) = crate::prose::split_outside_fences(&condition, " is ") {
            let subject = subject.trim();
            let key = key.trim();
            if crate::spec::pattern_shaped(subject, key) {
                match_arms.push((subject.to_string(), key.to_string(), value));
                continue;
            }
        }
        let condition = crate::spec::arm_condition(&condition)?;
        if_arms.push((condition, value));
    }
    if !match_arms.is_empty() {
        if !if_arms.is_empty() {
            return None;
        }
        let subject = match_arms[0].0.clone();
        if !match_arms.iter().all(|(seen, _, _)| *seen == subject) {
            return None;
        }
        let mut effects = Vec::new();
        for (_, key, value) in match_arms {
            effects.push(effect("match_value", &key, &subject, &value, span));
        }
        effects.push(effect("match_default", "", "", &default, span));
        return Some(effects);
    }
    let mut effects = Vec::new();
    for (condition, value) in if_arms {
        effects.push(effect("if_value", &condition, "", &value, span));
    }
    effects.push(effect("if_default", "", "otherwise", &default, span));
    Some(effects)
}

/// A clause run at any depth. A branch and a loop are bodies of clauses, so
/// the same projector serves the top level and every nested block.
fn block_effects(clauses: &[String], span: &Span, effects: &mut Vec<Effect>) -> Option<()> {
    let mut at = 0;
    while at < clauses.len() {
        let clause = clauses[at].trim().trim_end_matches('.');
        // A bare `otherwise v` is a tail too, and only the last clause may be
        // one; the bracketed form is a branch and is handled below.
        // A bare `otherwise` is a tail unless it closes a flat branch pair.
        // An `otherwise` closes a branch when the clause before it is a
        // `when`, flat or bracketed. Only a bare `otherwise` after any other
        // statement is a tail, and then it must be the last clause.
        let prev_pair = at > 0 && clauses[at - 1].trim().starts_with("when ");
        if clause.starts_with("otherwise ")
            && bracketed(clause.trim_start_matches("otherwise ")).is_none()
            && at + 1 < clauses.len()
            && !prev_pair
        {
            return None;
        }
        // A plain tail must be the last clause of its block; `returns v when c`
        // is an early return and may sit before others. A declaration that
        // follows the tail is scoped to the block, not an executable step, so
        // the return may precede it.
        if clause.starts_with("returns ")
            && !clause.contains(" when ")
            && at + 1 < clauses.len()
            && !clauses[at + 1..]
                .iter()
                .all(|later| declaration_clause(later.trim()))
        {
            return None;
        }
        if let Some(rest) = clause.strip_prefix("dispatch ")
            && let Some((scrutinee, inner)) = bracket(rest)
        {
            effects.push(effect("dispatch", &fenced(scrutinee)?, "", "", span));
            for arm in split_clauses(inner) {
                let (pattern, body) = arm.split_once(" => ")?;
                let body = body.trim();
                // An unbraced arm is an expression; a bracketed one is a block.
                let mut arm_effect = effect("arm", &fenced(pattern.trim())?, "", "", span);
                if bracketed(body).is_none() {
                    arm_effect.form = "expr".to_string();
                }
                let arm_pos = effects.len();
                effects.push(arm_effect);
                match bracketed(body) {
                    Some(inner) => {
                        let clauses = split_clauses(inner);
                        let (tail, body_clauses) = match clauses.last() {
                            Some(last) if last.trim_start().starts_with("tail ") => {
                                let value = last.trim_start().trim_start_matches("tail ");
                                (Some(fenced(value)?), &clauses[..clauses.len() - 1])
                            }
                            _ => (None, clauses.as_slice()),
                        };
                        if let Some(tail) = tail {
                            effects[arm_pos].declaration = tail;
                        }
                        block_effects(body_clauses, span, effects)?;
                    }
                    None => clause_effects(body, span, effects)?,
                }
                effects.push(effect("endarm", "", "", "", span));
            }
            effects.push(effect("enddispatch", "", "", "", span));
            at += 1;
            continue;
        }
        // An explicit chain: `when c [A]; else when d [B]; …; otherwise [C]`.
        // A bare `when` after a `when` is an independent if; only `else when`
        // continues the chain, so the cue is unambiguous.
        if let Some(first) = bracketed_when(clause) {
            let mut arms = vec![first];
            let mut end = at + 1;
            while end < clauses.len() {
                let next = clauses[end].trim().trim_end_matches('.');
                let Some(rest) = next.strip_prefix("else ") else {
                    break;
                };
                let Some(arm) = bracketed_when(rest) else {
                    break;
                };
                arms.push(arm);
                end += 1;
            }
            if arms.len() >= 2 {
                let else_arm = clauses
                    .get(end)
                    .map(|clause| clause.trim().trim_end_matches('.'))
                    .and_then(|clause| clause.strip_prefix("otherwise "))
                    .and_then(bracket);
                let has_else = else_arm.is_some();
                for (index, (condition, inner)) in arms.iter().enumerate() {
                    let mut when = effect(
                        "when",
                        &crate::prose::flatten(&fenced(condition)?),
                        "",
                        "",
                        span,
                    );
                    when.form = "braced-chain".to_string();
                    effects.push(when);
                    block_effects(&split_clauses(inner), span, effects)?;
                    if index + 1 < arms.len() || has_else {
                        effects.push(effect("otherwise", "", "", "", span));
                    }
                }
                if let Some((_, tail)) = else_arm {
                    block_effects(&split_clauses(tail), span, effects)?;
                }
                for _ in &arms {
                    effects.push(effect("endwhen", "", "", "", span));
                }
                at = end + usize::from(has_else);
                continue;
            }
        }
        // A bracketed arm, with a body or empty: `when `c` []` is the
        // source's reachable no-op (often with a comment inside), not a
        // malformed clause.
        if let Some((condition, inner)) = bracketed_when(clause) {
            // The body may follow a comma (`when c, [ … ]`, the reader's
            // form) or a space; the comma is not part of the condition.
            let condition = fenced(condition.trim().trim_end_matches(',').trim())?;
            effects.push(effect(
                "when",
                &crate::prose::flatten(&condition),
                "",
                "",
                span,
            ));
            block_effects(&split_clauses(inner), span, effects)?;
            // The next sibling may carry the else arm; otherwise the when
            // closes here.
            let next_is_otherwise = clauses
                .get(at + 1)
                .is_some_and(|next| next.trim_start().starts_with("otherwise "));
            if !next_is_otherwise {
                effects.push(effect("endwhen", "", "", "", span));
            }
            at += 1;
            continue;
        }
        // A flat branch with several statements: `when c, then A, then B`.
        // The comma chain is the reader's spelling for a block of plain
        // statements; each `then` segment is one step.
        if let Some(guarded) = clause.strip_prefix("when ")
            && let Some((condition, then)) = crate::prose::split_outside_fences(guarded, ", then ")
            && crate::prose::split_outside_fences(then, ", then ").is_some()
        {
            let mut when = effect(
                "when",
                &crate::prose::flatten(&fenced(condition)?),
                "",
                "",
                span,
            );
            when.form = "flat".to_string();
            effects.push(when);
            let mut cursor = then;
            while let Some((step, rest)) = crate::prose::split_outside_fences(cursor, ", then ") {
                branch_effects(step, span, effects)?;
                cursor = rest;
            }
            branch_effects(cursor, span, effects)?;
            let next_is_otherwise = clauses
                .get(at + 1)
                .is_some_and(|next| next.trim_start().starts_with("otherwise "));
            if !next_is_otherwise {
                effects.push(effect("endwhen", "", "", "", span));
            }
            at += 1;
            continue;
        }
        // A statement chain: a run of flat `when …, then …` arms closed by
        // `otherwise` is one if/else-if/else. Independent guards read as
        // separate `if` statements only when no `otherwise` follows.
        if flat_when_arm(clause).is_some() {
            let mut end = at;
            while end < clauses.len()
                && flat_when_arm(clauses[end].trim().trim_end_matches('.')).is_some()
            {
                end += 1;
            }
            let else_arm = clauses
                .get(end)
                .map(|clause| clause.trim().trim_end_matches('.'))
                .and_then(|clause| clause.strip_prefix("otherwise "));
            if end - at >= 2
                && let Some(tail) = else_arm
                && bracket(tail).is_none()
            {
                for clause in clauses.iter().take(end).skip(at) {
                    let (condition, then) = flat_when_arm(clause.trim().trim_end_matches('.'))?;
                    let mut when = effect(
                        "when",
                        &crate::prose::flatten(&fenced(condition)?),
                        "",
                        "",
                        span,
                    );
                    when.form = "chain".to_string();
                    effects.push(when);
                    branch_effects(then, span, effects)?;
                    effects.push(effect("otherwise", "", "", "", span));
                }
                let mut cursor = tail;
                while let Some((step, rest)) =
                    crate::prose::split_outside_fences(cursor, ", otherwise ")
                {
                    branch_effects(step, span, effects)?;
                    cursor = rest;
                }
                branch_effects(cursor, span, effects)?;
                for _ in at..end {
                    effects.push(effect("endwhen", "", "", "", span));
                }
                at = end + 1;
                continue;
            }
        }
        // A flat guarded clause followed by \`otherwise\` is one branch pair.
        if let Some(guarded) = clause.strip_prefix("when ")
            && let Some((condition, then)) = crate::prose::split_outside_fences(guarded, ", then ")
            && clauses
                .get(at + 1)
                .is_some_and(|next| next.trim_start().starts_with("otherwise "))
        {
            let mut when = effect(
                "when",
                &crate::prose::flatten(&fenced(condition)?),
                "",
                "",
                span,
            );
            when.form = "flat".to_string();
            effects.push(when);
            branch_effects(then, span, effects)?;
            at += 1;
            continue;
        }
        // A lone flat guard: `when c, then S`. A statement branch is a
        // guarded statement whether or not an `otherwise` follows; only the
        // pair path above leaves the frame open for its else.
        if let Some(guarded) = clause.strip_prefix("when ")
            && let Some((condition, then)) = crate::prose::split_outside_fences(guarded, ", then ")
            && crate::prose::split_outside_fences(then, ", then ").is_none()
            // A guarded return is an early return (`retif`), not a guarded
            // block; the clause law owns it.
            && let Some(arm) = fenced(then)
            && !arm.starts_with("return")
            && !clauses
                .get(at + 1)
                .is_some_and(|next| next.trim_start().starts_with("otherwise "))
        {
            let mut when = effect(
                "when",
                &crate::prose::flatten(&fenced(condition)?),
                "",
                "",
                span,
            );
            when.form = "flat".to_string();
            effects.push(when);
            branch_effects(then, span, effects)?;
            effects.push(effect("endwhen", "", "", "", span));
            at += 1;
            continue;
        }
        // An else body that contains a bracket is a clause list: the bracket
        // may be a bare block, a loop body, or a clause followed by more
        // (`… [ … ]; then S`). Project every clause inside the else, or the
        // text after the bracket escapes it. A bracketless `otherwise X` keeps
        // its later law.
        if let Some(tail) = clause.strip_prefix("otherwise ")
            && crate::prose::contains_outside_fences(tail, '[')
        {
            // An else-if arm: `otherwise [when c2 [B]]` followed by
            // `otherwise [C]` is one if/elif/else. The inner when must absorb
            // the following `otherwise` clauses, or it closes first and the
            // trailing else is orphaned. The writer collapses a sole nested
            // `When` to `elif`/`else`.
            let parts = split_clauses(tail);
            if let [only] = parts.as_slice()
                && let Some(inner) = only
                    .trim()
                    .strip_prefix('[')
                    .and_then(|rest| rest.strip_suffix(']'))
                && inner.trim_start().starts_with("when ")
            {
                let mut list: Vec<String> = split_clauses(inner);
                let mut consumed = 0usize;
                while let Some(next) = clauses.get(at + 1 + consumed) {
                    let next = next.trim().trim_end_matches('.');
                    if !next.starts_with("otherwise ") {
                        break;
                    }
                    list.push(next.to_string());
                    consumed += 1;
                }
                effects.push(effect("otherwise", "", "", "", span));
                let mark = effects.len();
                block_effects(&list, span, effects)?;
                // A flat arm inside an `otherwise` block is an else-if: the
                // reader states a flattened `else if` as `when c, then X`, and
                // the writer collapses it rather than nesting a second `if`
                // inside the `else`. A *bracketed* arm (`when c [ … ]`) is the
                // source's `else { if … }` and keeps its block: the form the
                // source wrote is the one the writer spells.
                if let Some(when) = effects[mark..]
                    .iter_mut()
                    .find(|effect| effect.kind == "when" && effect.form == "flat")
                {
                    when.form = "chain".to_string();
                }
                effects.push(effect("endwhen", "", "", "", span));
                at += 1 + consumed;
                continue;
            }
            effects.push(effect("otherwise", "", "", "", span));
            for part in parts {
                let part = part.trim();
                if part.is_empty() {
                    continue;
                }
                if let Some(inner) = part
                    .strip_prefix('[')
                    .and_then(|rest| rest.strip_suffix(']'))
                {
                    block_effects(&split_clauses(inner), span, effects)?;
                } else {
                    block_effects(&[part.to_string()], span, effects)?;
                }
            }
            effects.push(effect("endwhen", "", "", "", span));
            at += 1;
            continue;
        }
        // The else of that pair: a bare statement clause belongs to it.
        let flat_pair = at > 0 && {
            // A flat branch arm may contain a code bracket (`vec![…]`); only
            // the block form has no `, then ` split. A bracketed `when` also
            // owns the following `otherwise`.
            let prev = clauses[at - 1].trim();
            (prev.starts_with("when ")
                && crate::prose::split_outside_fences(prev, ", then ").is_some())
                || (prev.starts_with("when ") && prev.contains('['))
        };
        if flat_pair
            && let Some(tail) = clause.strip_prefix("otherwise ")
            && bracket(tail).is_none()
            && !tail.trim().is_empty()
        {
            let mut otherwise = effect("otherwise", "", "", "", span);
            // The sentence's else is bracketless: one statement, no block.
            otherwise.form = "flat".to_string();
            effects.push(otherwise);
            // The else of a flat multi-step branch: `otherwise A, otherwise B`.
            let mut cursor = tail;
            while let Some((step, rest)) =
                crate::prose::split_outside_fences(cursor, ", otherwise ")
            {
                branch_effects(step, span, effects)?;
                cursor = rest;
            }
            branch_effects(cursor, span, effects)?;
            effects.push(effect("endwhen", "", "", "", span));
            at += 1;
            continue;
        }
        // `while `cond` [steps]`: a conditional loop stated structurally.
        if let Some(guarded) = clause.strip_prefix("while ") {
            // The completion arm is split first, exactly as a `for` loop's:
            // the ` else ` is outside the body's bracket and any fence, and
            // `bracket` then sees a clause whose last character is its `]`.
            let (loop_text, completion) = loop_completion(guarded);
            if let Some((condition, inner)) = bracket(loop_text)
                && !inner.is_empty()
            {
                effects.push(effect(
                    "while",
                    &crate::prose::flatten(&fenced(condition)?),
                    "",
                    "",
                    span,
                ));
                block_effects(&split_clauses(inner), span, effects)?;
                // A `while … else …` arm is the loop's own, exactly as a
                // `for … else …`'s is: the same `completed` frame closes it.
                if let Some(arm) = completion {
                    effects.push(effect("completed", "", "", "body", span));
                    block_effects(&split_clauses(arm), span, effects)?;
                }
                effects.push(effect("endwhile", "", "", "", span));
                at += 1;
                continue;
            }
        }
        if let Some(inner) = clause.strip_prefix("loop [") {
            // An eternal loop: no pattern, no iterator, one body.
            let inner = inner.strip_suffix(']')?;
            let mut eternal = effect("loop", "", "", "body", span);
            eternal.form = "loop".to_string();
            effects.push(eternal);
            block_effects(&split_clauses(inner), span, effects)?;
            effects.push(effect("endloop", "", "", "", span));
            at += 1;
            continue;
        }
        // A dispatch on one scrutinee: `match `S` [case `P` [clauses]; ...]`.
        // Each arm is a block in the clause grammar's own form, so an arm that
        // holds a nested scope or a guard nests the same way.
        if let Some(rest) = clause.strip_prefix("match ")
            && let Some((scrutinee, inner)) = bracket(rest)
        {
            effects.push(effect("dispatch", &fenced(scrutinee)?, "", "body", span));
            for arm in split_clauses(inner) {
                let arm = arm.trim().trim_end_matches('.');
                let rest = arm.strip_prefix("case ")?;
                let (pattern, body) = bracket(rest)?;
                // An arm marked value is a channel of the arm relation, not of
                // one spelling: `case P [clauses; tail v]` states it as
                // `P => [clauses; tail v]` does. Without it the tail is read as
                // a statement and the block loses the value.
                let clauses = split_clauses(body);
                let (tail, body_clauses) = match clauses.last() {
                    Some(last) if last.trim_start().starts_with("tail ") => {
                        let value = last.trim_start().trim_start_matches("tail ");
                        (Some(fenced(value)?), &clauses[..clauses.len() - 1])
                    }
                    _ => (None, clauses.as_slice()),
                };
                let arm_pos = effects.len();
                effects.push(effect("arm", &fenced(pattern)?, "", "", span));
                if let Some(tail) = tail {
                    effects[arm_pos].declaration = tail;
                }
                block_effects(body_clauses, span, effects)?;
                effects.push(effect("endarm", "", "", "", span));
            }
            effects.push(effect("enddispatch", "", "", "", span));
            at += 1;
            continue;
        }
        // A scope: `with `<r1>` as `b1`, `<r2>` as `b2` [clauses]`. One scope
        // opens a comma-separated binding list; the body is the clause
        // grammar's own block form, so nesting is the same scan. The header's
        // operands are code spans, emitted verbatim by the adapter that spells
        // the scope. The first binding opens the frame; each later binding
        // extends it. A top-level comma separates managers; a comma inside a
        // fence or a call is data.
        // A scope keyword is the source's own: `with`, or `async with` where
        // the language spells a coroutine scope. The form carries it, so the
        // writer cannot emit a plain `with` for an async one.
        let scope_keyword = if let Some(rest) = clause.strip_prefix("async with ") {
            Some(("async with", rest))
        } else {
            clause.strip_prefix("with ").map(|rest| ("with", rest))
        };
        if let Some((keyword, rest)) = scope_keyword
            && let Some((header, inner)) = bracket(rest)
        {
            for (index, (resource, binder)) in with_bindings(header)?.iter().enumerate() {
                if index == 0 {
                    let mut scope = effect("stmt", resource, binder, "body", span);
                    scope.form = keyword.to_string();
                    effects.push(scope);
                } else {
                    let mut more = effect("with", resource, binder, "", span);
                    more.form = "with".to_string();
                    effects.push(more);
                }
            }
            block_effects(&split_clauses(inner), span, effects)?;
            effects.push(effect("endwith", "", "", "", span));
            at += 1;
            continue;
        }
        // A recovery region: `try [attempt] except `<E>` [fallback]`. The
        // bodies are the clause grammar's own block form, so nesting is the
        // same scan. `try` opens, `except` carries the caught type as its
        // subject, `endtry` closes — the same three-marker frame as a scope.
        if let Some((attempt, handlers, success, finally)) = try_parts(clause) {
            effects.push(effect("try", "", "", "body", span));
            block_effects(&split_clauses(attempt), span, effects)?;
            for (error, fallback) in handlers {
                effects.push(effect("except", &fenced(error)?, "", "body", span));
                block_effects(&split_clauses(fallback), span, effects)?;
            }
            if let Some(body) = success {
                effects.push(effect("success", "", "", "body", span));
                block_effects(&split_clauses(body), span, effects)?;
            }
            if let Some(closing) = finally {
                effects.push(effect("finally", "", "", "body", span));
                block_effects(&split_clauses(closing), span, effects)?;
            }
            effects.push(effect("endtry", "", "", "", span));
            at += 1;
            continue;
        }
        // A value chain after earlier clauses: the sequence ends in a
        // conditional expression, not in a guard. Collect every `else if` arm
        // before the closing `otherwise`, or the chain loses its middle.
        if let Some(first) = clause.strip_prefix("returns ")
            && first.contains(" when ")
        {
            let mut arms: Vec<(String, String, Option<String>)> = Vec::new();
            let mut cursor = at;
            while cursor < clauses.len() {
                let arm = clauses[cursor].trim().trim_end_matches('.').trim();
                let Some(rest) = arm.strip_prefix("returns ") else {
                    break;
                };
                let Some((value, rest)) = rest.split_once(" when ") else {
                    break;
                };
                let (condition, after) = match crate::prose::split_outside_fences(rest, " after ") {
                    Some((condition, statements)) => (condition, Some(fenced(statements)?)),
                    None => (rest, None),
                };
                arms.push((fenced(value)?, fenced(condition)?, after));
                cursor += 1;
            }
            let default = clauses
                .get(cursor)
                .and_then(|next| next.trim_start().strip_prefix("otherwise "));
            if !arms.is_empty()
                && let Some(default) = default
            {
                for (value, condition, after) in arms {
                    let kind = if after.is_some() {
                        "if_value_block"
                    } else {
                        "if_value"
                    };
                    effects.push(effect(
                        kind,
                        &condition,
                        after.as_deref().unwrap_or(""),
                        &value,
                        span,
                    ));
                }
                // An `otherwise V after S` arm runs statements before its
                // value, exactly like a braced `else`.
                let default = default.trim_end_matches(['.', ';']).trim();
                let (value, relation) = match crate::prose::split_outside_fences(default, " after ")
                {
                    Some((value, statements)) => (fenced(value)?, fenced(statements)?),
                    None => (fenced(default)?, "otherwise".to_string()),
                };
                let kind = if relation == "otherwise" {
                    "if_default"
                } else {
                    "if_default_block"
                };
                effects.push(effect(kind, "", &relation, &value, span));
                at = cursor + 1;
                continue;
            }
        }
        // A value mechanism may be the block's value tail: the body binds a
        // local and returns a filter or a map. Only the last clause is a value;
        // a mechanism in the middle would be a value with no consumer.
        if at + 1 == clauses.len()
            && let Some(tail) = crate::spec::clause_value(clause, span)
        {
            effects.extend(tail);
            at += 1;
            continue;
        }
        clause_effects(clause, span, effects)?;
        at += 1;
    }
    Some(())
}

/// The first clause the grammar cannot parse, for a named refusal.
pub fn first_unknown_clause(text: &str) -> Option<String> {
    let clauses = split_clauses(without_name(text)?);
    for clause in clauses {
        let clause = clause.trim().trim_end_matches('.');
        let mut effects = Vec::new();
        let span = Span {
            source: "probe".to_string(),
            line: 1,
        };
        if clause_effects(clause, &span, &mut effects).is_none() {
            return Some(clause.chars().take(80).collect());
        }
    }
    None
}

fn without_name(text: &str) -> Option<&str> {
    let text = text.trim();
    if let Some(rest) = crate::prose::bare_owner(text) {
        return Some(rest);
    }
    let Some(after) = text.strip_prefix('`') else {
        return Some(text);
    };
    let close = after.find('`')?;
    Some(after[close + 1..].trim_start())
}

/// One clause → its effects. A bracketed loop body recurses through the same
/// grammar, so a block is clauses all the way down.
/// A single-step flat guard: `when \`c\`, then \`S\``.
/// `when C [clauses]` — a bracketed arm.
fn bracketed_when(clause: &str) -> Option<(&str, &str)> {
    let guarded = clause.strip_prefix("when ")?;
    // An empty arm is reachable and legal: `when `c` []` is a no-op the source
    // wrote (often with a comment inside). It is a step with no clauses, not a
    // malformed clause; the emitter writes `if (c) {}`.
    if let Some((condition, rest)) = guarded.rsplit_once(" [")
        && rest.trim() == "]"
    {
        return Some((condition.trim(), ""));
    }
    bracket(guarded)
}

fn flat_when_arm(clause: &str) -> Option<(&str, &str)> {
    let guarded = clause.strip_prefix("when ")?;
    let (condition, then) = crate::prose::split_outside_fences(guarded, ", then ")?;
    if crate::prose::split_outside_fences(then, ", then ").is_some() {
        return None;
    }
    Some((condition, then))
}

/// A `return` span in statement position: `return v` or a bare `return`.
/// The source terminated it, so it is a step, not the value tail — the same
/// law that makes a terminated call a step. The kind is the statement the
/// source wrote; the form names which statement, so the body builder emits
/// `return`, never a restated store and never the block's value.
fn return_statement(inner: &str, span: &Span) -> Option<Effect> {
    let (relation, value) = match inner {
        "return" | "return nothing" => ("", ""),
        _ => ("then", inner.strip_prefix("return ")?.trim()),
    };
    let mut returned = effect("stmt", "", relation, value, span);
    returned.form = "return".to_string();
    Some(returned)
}

/// One flat branch arm. A cue clause (`binds`, `appends`, …) keeps its
/// meaning; anything else is a restated statement, which is what the reader
/// writes when the source arm ends in `;`.
fn branch_effects(then: &str, span: &Span, effects: &mut Vec<Effect>) -> Option<()> {
    let inner = fenced(then)?;
    // A return is control flow, not a restated statement: inside a branch it
    // is the block's (or the unit) return.
    if let Some(returned) = return_statement(&inner, span) {
        effects.push(returned);
        return Some(());
    }
    if [
        "binds ",
        "sets ",
        "writes ",
        "appends ",
        "adds ",
        "subtracts ",
        "multiplies ",
        "divides ",
        "for each ",
    ]
    .iter()
    .any(|cue| inner.starts_with(cue))
    {
        clause_effects(&inner, span, effects)
    } else {
        effects.push(effect("stmt", "", "then", &inner, span));
        Some(())
    }
}

/// One clause, with the source's terminator spelling. The reader appends
/// ` (unterminated)` when the source wrote no `;`; the suffix is removed here
/// and the statement effects it produced carry `form = open`.
fn clause_effects(clause: &str, span: &Span, effects: &mut Vec<Effect>) -> Option<()> {
    let clause = clause.trim();
    let (clause, open) = match clause.strip_suffix(crate::block::UNTERMINATED) {
        Some(rest) => (rest.trim_end(), true),
        None => (clause, false),
    };
    let start = effects.len();
    let outcome = clause_effects_inner(clause, span, effects);
    if open && outcome.is_some() {
        for effect in &mut effects[start..] {
            if matches!(effect.kind, "bind" | "state" | "stmt" | "return" | "retif") {
                effect.form = "open".to_string();
            }
        }
    }
    outcome
}

fn clause_effects_inner(clause: &str, span: &Span, effects: &mut Vec<Effect>) -> Option<()> {
    let clause = clause.trim();
    if let Some(rest) = clause.strip_prefix("declares ")
        && let Some((name, ty)) = rest.split_once(" to be ")
    {
        // A type annotation is its own clause; the binding keeps its sentence.
        effects.push(effect("type_hint", &fenced(name)?, &fenced(ty)?, "", span));
        return Some(());
    }
    // A collection quantifier is one value clause: its binder, collection and
    // predicate are the fields the adapters spell.
    if let Some((any, pattern, iter, condition)) = crate::spec::quantify_clause(clause) {
        effects.push(effect(
            if any { "any" } else { "all" },
            &pattern,
            &iter,
            &condition,
            span,
        ));
        return Some(());
    }
    // A loop-control statement is a statement: `continue` and `break` have no
    // operand and no clause of their own, so they are restated verbatim.
    if matches!(clause.trim_end_matches(';'), "continue" | "break") {
        effects.push(effect(
            "stmt",
            "",
            "then",
            clause.trim_end_matches(';'),
            span,
        ));
        return Some(());
    }
    if let Some(binding) = clause.strip_prefix("binds ") {
        if std::env::var("RHEO_BIND_DEBUG").is_ok() {
            eprintln!("BIND clause={clause:?}");
        }
        let (decl, rest) = binding.split_once(" to ")?;
        let (keyword, name) = crate::code_source::declaration(&fenced(decl)?);
        if let Some((value, tail)) = crate::prose::split_outside_fences(rest, " and returns ") {
            effects.push(effect_with(
                "bind",
                &name,
                &quoted(value)?,
                "let",
                keyword,
                span,
            ));
            effects.push(effect("return", "", "then", &fenced(tail)?, span));
        } else {
            effects.push(effect_with(
                "bind",
                &name,
                &quoted(rest)?,
                "let",
                keyword,
                span,
            ));
        }
        return Some(());
    }
    // A nullish fallback is one value clause: its `when present` arms are the
    // values, the last arm the default.
    if let Some((values, default)) = crate::spec::fallback_clause(clause) {
        for value in values {
            effects.push(effect("fallback_item", "", "", &value, span));
        }
        effects.push(effect("fallback_default", "", "", &default, span));
        return Some(());
    }
    if let Some(statement) = clause.strip_prefix("then ") {
        let inner = fenced(statement)?;
        // A `return` span is control flow in statement position too: the
        // source terminated it, so it is a step, not the value tail.
        effects.push(
            return_statement(&inner, span)
                .unwrap_or_else(|| effect("stmt", "", "then", &inner, span)),
        );
        return Some(());
    }
    if let Some(guarded) = clause.strip_prefix("when ") {
        let (condition, then) = crate::prose::split_outside_fences(guarded, ", then ")?;
        let condition = crate::prose::flatten(&fenced(condition)?);
        let then = fenced(then)?;
        // A guarded return is an early return; a guarded append is a scoped
        // mutation; anything else is a restated statement.
        if then.trim() == "return nothing" || then.trim() == "return" {
            effects.push(effect("retif", &condition, "then", "", span));
        } else if let Some(value) = then.strip_prefix("return ") {
            effects.push(effect("retif", &condition, "then", value.trim(), span));
        } else {
            // The guard scopes whatever clause follows: a statement, a
            // binding, a rebinding, or an append. The clause is flat: the
            // source wrote it without brackets.
            let mut guard_effect = effect("guard", &condition, "holds", "true", span);
            guard_effect.form = "flat".to_string();
            effects.push(guard_effect);
            if [
                "binds ",
                "sets ",
                "appends ",
                "writes ",
                "adds ",
                "subtracts ",
                "multiplies ",
                "divides ",
            ]
            .iter()
            .any(|cue| then.starts_with(cue))
            {
                clause_effects(&then, span, effects)?;
            } else {
                effects.push(effect("stmt", "", "then", &then, span));
            }
        }
        return Some(());
    }
    // A postfix guard is the same claim as a prefix one: `returns v when c`
    // is an early return, and it may sit inside a longer clause sequence.
    // The value may quote ` when ` (`contains(" when ")`): only the last
    // occurrence outside its span is the postfix guard.
    if let Some((value, condition)) = clause
        .strip_prefix("returns ")
        .and_then(|rest| crate::prose::rsplit_outside_fences(rest, " when "))
    {
        // A pattern condition (`S is `P``) is the value chain's, not an early
        // return: the chain law owns the shape and its default.
        if let Some((slot, pattern)) = crate::prose::split_outside_fences(condition, " is ")
            && fenced(slot).is_some()
            && fenced(pattern).is_some()
        {
            return None;
        }
        effects.push(effect(
            "retif",
            &crate::prose::flatten(&fenced(condition)?),
            "then",
            &fenced(value)?,
            span,
        ));
        return Some(());
    }
    // A reduction is the value tail of a clause sequence, read through the
    // mechanism law's own clause grammar: `returns the count of `data``. The
    // sequence supplies the statements; the reduction supplies the value.
    if let Some((name, op, iter, binders)) = crate::spec::reduction(clause)
        && name.is_empty()
        && !iter.is_empty()
    {
        // The same fields the whole-body reduction clause carries: subject is
        // the collection, relation is the operation, and the object is the
        // stated-value marker (the identity is the reduction's own).
        let mut reduce = effect("reduce", &iter, &op, "value", span);
        reduce.binders = binders
            .map(|(accumulator, element)| format!("{accumulator} and {element}"))
            .unwrap_or_default();
        // The tail form: a reduction that is the sequence's value, not the
        // whole body's mechanism.
        reduce.form = "tail".to_string();
        effects.push(reduce);
        return Some(());
    }
    if let Some(value) = clause.strip_prefix("otherwise ")
        && bracketed(value).is_none()
    {
        effects.push(effect("return", "", "then", &fenced(value)?, span));
        return Some(());
    }
    if let Some(returned) = clause.strip_prefix("returns ") {
        // A returned clause may state a value mechanism rather than a fenced
        // value (`returns the first x in xs when c`, `returns the a and b
        // joined by s`): the mechanism laws own it, and it is the sequence's
        // value tail, carried as a body rather than spliced as text.
        if let Some(value) = crate::spec::clause_value(clause, span) {
            effects.extend(value);
            return Some(());
        }
        // `returns nothing` is the unit return; any other span is a value.
        if returned.trim() == "nothing" {
            effects.push(effect("return", "", "", "", span));
        } else {
            let value = fenced(returned)?;
            // The clause already says the value is returned: a `return` the
            // reader kept inside the span is the writer's keyword, not part of
            // the value (`returns `return Ok(x)`` is `return Ok(x)`).
            let value = value
                .strip_prefix("return ")
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .unwrap_or(&value);
            effects.push(effect("return", "", "then", value, span));
        }
        return Some(());
    }
    // A loop keyword is the source's own: `for each`, or `async for each` where
    // the language spells an asynchronous iterator. The form carries it.
    let loop_keyword = if let Some(rest) = clause.strip_prefix("async for each ") {
        Some(("async for", rest))
    } else {
        clause.strip_prefix("for each ").map(|rest| ("for", rest))
    };
    if let Some((keyword, loop_text)) = loop_keyword {
        // A loop may state what runs when it finished without `break`:
        // `for each x in xs [ … ] else [ … ]`. The arm is the loop's, not a
        // guard's, so it is a distinct keyword resolved by the frame stack.
        let (loop_text, completion) = loop_completion(loop_text);
        let (pattern, rest) = loop_text.split_once(" in ")?;
        // The body bracket is the first one outside a fence: an iter may be a
        // list literal (`["a", "b"]`), whose brackets are data.
        let (iter, body, blocked) = match bracket(rest) {
            Some((iter, inner)) => (iter, inner.trim(), true),
            None => {
                // The body separator is the first `, ` outside a fence: an
                // iter may be a fenced list literal, whose commas are data.
                let (iter, body) = match crate::prose::split_outside_fences(rest, ", ") {
                    Some(pair) => pair,
                    None => rest.split_once(", ")?,
                };
                (iter, body.trim(), false)
            }
        };
        let mut loop_effect = effect("loop", &fenced(pattern)?, &fenced(iter)?, "body", span);
        loop_effect.form = keyword.to_string();
        effects.push(loop_effect);
        if blocked {
            block_effects(&split_clauses(body), span, effects)?;
        } else if body == "does nothing" {
            // An empty loop body is a loop, not nothing: the frame closes and
            // the writer spells the empty block.
        } else {
            // The flat form is a loop whose body is one clause: `appends x to
            // xs`, `adds v to sum`, or a guarded step. It is the same body
            // law as the bracketed form, one clause deep — a nested arm that
            // carries a loop is not a second grammar. (An accumulating *loop
            // with a returned tail* is the fold law's, and it claims that
            // sentence before this one.) A comma-separated run (`then a, then
            // b`) is not one clause: it has no delimiter between the loop's
            // scope and the run, so the reader brackets it and this form must
            // refuse it rather than read one step whose text holds a comma.
            if crate::prose::split_outside_fences(body, ", ").is_some() {
                return None;
            }
            block_effects(&split_clauses(body), span, effects)?;
        }
        if let Some(inner) = completion {
            effects.push(effect("completed", "", "", "body", span));
            block_effects(&split_clauses(inner), span, effects)?;
        }
        // The flat form is still a loop: its frame closes here.
        effects.push(effect("endloop", "", "", "", span));
        return Some(());
    }
    // A compound place update is its own sentence: `adds v to t`,
    // `subtracts v from t`, `multiplies t by v`, `divides t by v`. The verb
    // is the relation, so `t += v` and `t = t + v` keep their spelling.
    for (verb, separator, relation) in [
        ("adds ", " to ", "add"),
        ("subtracts ", " from ", "subtract"),
    ] {
        if let Some(rest) = clause.strip_prefix(verb) {
            // The target is a place and sits last: the value may itself contain
            // the separator (`a.to_b()`), so the last one splits.
            let (value, target) = rest.rsplit_once(separator)?;
            effects.push(effect(
                "state",
                &fenced(target)?,
                relation,
                &quoted(value)?,
                span,
            ));
            return Some(());
        }
    }
    for (verb, relation) in [("multiplies ", "multiply"), ("divides ", "divide")] {
        if let Some(rest) = clause.strip_prefix(verb) {
            let (target, value) = rest.split_once(" by ")?;
            effects.push(effect(
                "state",
                &fenced(target)?,
                relation,
                &quoted(value)?,
                span,
            ));
            return Some(());
        }
    }
    if let Some(assigned) = clause.strip_prefix("sets ") {
        // `sets `x` to `v`` rebinds one place.
        let (target, value) = assigned.split_once(" to ")?;
        effects.push(effect(
            "state",
            &fenced(target)?,
            "set",
            &quoted(value)?,
            span,
        ));
        return Some(());
    }
    if let Some(written) = clause.strip_prefix("writes ") {
        // `writes `v` to `t`` is text accumulation: one value at a time, in
        // the target's own way (push in Rust, += elsewhere).
        let (value, target) = written.split_once(" to ")?;
        effects.push(effect(
            "state",
            &fenced(target)?,
            "append_text",
            &quoted(value)?,
            span,
        ));
        return Some(());
    }
    // An insert is the front of the same state relation an append writes.
    // Its value may be a code span and its guard is optional, exactly as an
    // append's.
    if let Some(inserted) = clause.strip_prefix("inserts ") {
        let (insert, guard) = match crate::prose::rsplit_outside_fences(inserted, " when ") {
            Some((insert, guard)) => (insert, Some(fenced(guard)?)),
            None => (inserted, None),
        };
        let (value, target) = insert.rsplit_once(" at the front of ")?;
        // A clause the *code* reader wrote fences its spans. A prose sentence
        // (`inserts head at the front of body`) is the state law's, not this
        // grammar's: declining here lets that law read it with its own guard
        // vocabulary (`when grow is false` is prose, not code).
        span_content(target)?;
        span_content(value)?;
        if let Some(guard) = guard {
            effects.push(effect("guard", &guard, "holds", "true", span));
        }
        effects.push(effect(
            "state",
            &fenced(target)?,
            "insert_front",
            &quoted(value)?,
            span,
        ));
        return Some(());
    }
    if let Some(appended) = clause.strip_prefix("appends ") {
        // The writer may put the guard after the append: `appends v to t
        // when c`. One clause, two effects.
        // A ` when ` inside the appended value's own span is data
        // (`format!("{} when {}", …)`); only a top-level one is a guard.
        let (append, guard) = match crate::prose::rsplit_outside_fences(appended, " when ") {
            Some((append, guard)) => (append, Some(fenced(guard)?)),
            None => (appended, None),
        };
        // The value is opaque (`… defaults to every member`); the target is
        // a place, so the separator is the last ` to `.
        let (value, target) = append.rsplit_once(" to ")?;
        if let Some(guard) = guard {
            effects.push(effect("guard", &guard, "holds", "true", span));
        }
        effects.push(effect(
            "state",
            &fenced(target)?,
            "append",
            &quoted(value)?,
            span,
        ));
        return Some(());
    }
    if let Some(rest) = clause.strip_prefix("drops the last ") {
        // A drop inside a block is a statement of that block: the same state
        // relation `appends` carries, with no value. A guard may follow the
        // drop (`… element when c`), exactly as it may follow an append.
        let (rest, guard) = match crate::prose::rsplit_outside_fences(rest, " when ") {
            Some((body, guard)) => (body, Some(fenced(guard)?)),
            None => (rest, None),
        };
        let target = rest.trim().trim_end_matches(" element").trim();
        // Only a fenced target is the code reader's: a prose sentence is the
        // state law's, which reads its own guard vocabulary.
        if guard.is_some() {
            span_content(target)?;
        }
        if let Some(guard) = guard {
            effects.push(effect("guard", &guard, "holds", "true", span));
        }
        effects.push(effect("state", &fenced(target)?, "drop_last", "", span));
        return Some(());
    }
    // A clause outside the closed grammar: this law declines.
    None
}

/// `\`x\` [ inner ]` → (`\`x\``, `inner`). The bracket is the block delimiter.
/// A body that is one bracketed block.
fn bracketed(text: &str) -> Option<&str> {
    text.trim().strip_prefix('[')?.strip_suffix(']')
}

/// The parts of a recovery clause: `try [attempt] except `<E>` [fallback]
/// finally [closing]`. A handler and a closing block are each optional, but
/// at least one must be stated; the remainder must be empty, so a clause the
/// source did not state is never read as one.
type TryParts<'a> = (
    &'a str,
    Vec<(&'a str, &'a str)>,
    Option<&'a str>,
    Option<&'a str>,
);

fn try_parts(clause: &str) -> Option<TryParts<'_>> {
    let rest = clause.strip_prefix("try ")?;
    let (attempt, rest) = leading_block(rest)?;
    let mut rest = rest;
    // A recovery may catch more than one type: each `except `E` [body]` is
    // one handler, in source order.
    let mut handlers = Vec::new();
    while let Some(after) = rest.strip_prefix("except ") {
        let (error, after) = leading_fenced(after)?;
        let (fallback, after) = leading_block(after)?;
        handlers.push((error, fallback));
        rest = after;
    }
    let mut success = None;
    if let Some(after) = rest.strip_prefix("else ") {
        let (body, after) = leading_block(after)?;
        success = Some(body);
        rest = after;
    }
    let mut finally = None;
    if let Some(after) = rest.strip_prefix("finally ") {
        let (closing, after) = leading_block(after)?;
        finally = Some(closing);
        rest = after;
    }
    if !rest.is_empty() || (handlers.is_empty() && finally.is_none()) {
        return None;
    }
    Some((attempt, handlers, success, finally))
}

/// The leading `[ … ]` block: its inner clauses and the text after it. A
/// bracket inside a fenced span is data; a nested block closes its own pair.
fn leading_block(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start();
    let rest = text.strip_prefix('[')?;
    let bytes = rest.as_bytes();
    let mut depth = 1i32;
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'`' => {
                let run = bytes[index..].iter().take_while(|b| **b == b'`').count();
                let mut end = index + run;
                while end < bytes.len() {
                    if bytes[end] == b'`' {
                        let close = bytes[end..].iter().take_while(|b| **b == b'`').count();
                        end += close;
                        if close == run {
                            break;
                        }
                        continue;
                    }
                    end += 1;
                }
                index = end;
            }
            b'[' => {
                depth += 1;
                index += 1;
            }
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some((rest[..index].trim(), rest[index + 1..].trim()));
                }
                index += 1;
            }
            _ => index += 1,
        }
    }
    None
}

/// The leading fenced span and the text after it (`\`E\` …`).
fn leading_fenced(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start();
    let open = text.chars().take_while(|ch| *ch == '`').count();
    if open == 0 {
        return None;
    }
    let bytes = text.as_bytes();
    let mut index = open;
    while index < bytes.len() {
        if bytes[index] == b'`' {
            let run = bytes[index..].iter().take_while(|b| **b == b'`').count();
            if run == open {
                return Some((text[open..index].trim(), text[index + run..].trim_start()));
            }
            index += run;
        } else {
            index += 1;
        }
    }
    None
}

fn bracket(text: &str) -> Option<(&str, &str)> {
    // The block delimiter is the first `[` *outside* a fenced span: an iter
    // may be `iters[0]`, whose bracket is part of the code, not the body.
    // A fence is a run of backticks closed by a run of the same length — a
    // condition that contains a backtick is double-fenced, and toggling on
    // every backtick would leave the scan on the wrong side.
    let bytes = text.as_bytes();
    let mut at = None;
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'`' => {
                let run = bytes[index..].iter().take_while(|b| **b == b'`').count();
                let mut end = index + run;
                while end < bytes.len() {
                    if bytes[end] == b'`' {
                        let close = bytes[end..].iter().take_while(|b| **b == b'`').count();
                        end += close;
                        if close == run {
                            break;
                        }
                        continue;
                    }
                    end += 1;
                }
                index = end;
            }
            b'[' => {
                at = Some(index);
                break;
            }
            _ => index += 1,
        }
    }
    let at = at?;
    let head = text[..at].trim();
    let inner = text[at + 1..].strip_suffix(']')?.trim();
    (!inner.is_empty()).then_some((head, inner))
}

/// A loop clause split at its completion arm: the loop text and the arm's
/// clauses. A ` else ` inside a fence or a bracket is data (an `if` inside the
/// body belongs to the body's own clause list, which is fenced by `[ … ]`).
fn loop_completion(text: &str) -> (&str, Option<&str>) {
    let bytes = text.as_bytes();
    let mut depth = 0i32;
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'`' => {
                let run = bytes[index..].iter().take_while(|b| **b == b'`').count();
                let mut end = index + run;
                while end < bytes.len() {
                    if bytes[end] == b'`' {
                        let close = bytes[end..].iter().take_while(|b| **b == b'`').count();
                        end += close;
                        if close == run {
                            break;
                        }
                        continue;
                    }
                    end += 1;
                }
                index = end;
            }
            b'[' => {
                depth += 1;
                index += 1;
            }
            b']' => {
                depth -= 1;
                index += 1;
            }
            b' ' if depth == 0 && text[index..].starts_with(" else [") => {
                let head = text[..index].trim_end();
                let arm = text[index + " else ".len()..].trim();
                return (head, bracketed(arm));
            }
            _ => index += 1,
        }
    }
    (text, None)
}

/// A scope header as its `(resource, binder)` pairs: `with `<r1>` as `b1`,
/// `<r2>` as `b2` …`. A top-level comma separates managers; a comma inside a
/// fence, a call, a string, or a bracket is data. A manager with no ` as `, an
/// empty manager, or a trailing comma is outside the grammar.
fn with_bindings(header: &str) -> Option<Vec<(String, String)>> {
    let parts = split_managers(header);
    if parts.iter().any(|part| part.trim().is_empty()) {
        return None;
    }
    parts
        .into_iter()
        .map(|part| {
            let part = part.trim();
            // A manager that names no binding states only its resource: the
            // scope still opens and closes, it just has no name for the value.
            match crate::prose::rsplit_outside_fences(part, " as ") {
                Some((resource, binder)) => Some((fenced(resource)?, fenced(binder)?)),
                None => Some((fenced(part)?, String::new())),
            }
        })
        .collect()
}

/// Split a scope header at top-level commas. A comma inside a fence, a quoted
/// string, or a bracketed call is data; a backslash escapes the next character.
/// Split on top-level commas outside quotes and brackets; when `backticks` is
/// true, backtick runs are skipped as fences too. Shared by `sequence` and the
/// Python adapter (`split_with_managers`).
pub(crate) fn split_commas(text: &str, backticks: bool) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut index = 0usize;
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(close) = quote {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == close {
                quote = None;
            }
            index += 1;
            continue;
        }
        match byte {
            b'`' if backticks => {
                let run = bytes[index..].iter().take_while(|b| **b == b'`').count();
                let mut end = index + run;
                while end < bytes.len() {
                    if bytes[end] == b'`' {
                        let close = bytes[end..].iter().take_while(|b| **b == b'`').count();
                        end += close;
                        if close == run {
                            break;
                        }
                        continue;
                    }
                    end += 1;
                }
                index = end;
            }
            b'"' | b'\'' => {
                quote = Some(byte);
                index += 1;
            }
            b'(' | b'[' | b'{' => {
                depth += 1;
                index += 1;
            }
            b')' | b']' | b'}' => {
                depth -= 1;
                index += 1;
            }
            b',' if depth == 0 => {
                parts.push(&text[start..index]);
                index += 1;
                start = index;
            }
            _ => index += 1,
        }
    }
    parts.push(&text[start..]);
    parts
}

fn split_managers(text: &str) -> Vec<&str> {
    split_commas(text, true)
}

/// Split on `;` at the top level, outside fences and brackets. A value may
/// contain `;` inside its backticks; a loop body is one bracketed clause.
/// A restated local declaration: `then `struct …``, `then `impl …``, and the
/// other items scoped to a block. It is not an executable step.
fn declaration_clause(clause: &str) -> bool {
    let Some(body) = clause.strip_prefix("then ") else {
        return false;
    };
    let Some(bare) = fenced(body) else {
        return false;
    };
    [
        "const ", "static ", "struct ", "enum ", "impl ", "fn ", "trait ", "type ", "use ",
    ]
    .iter()
    .any(|cue| bare.trim_start().starts_with(cue))
}

/// Whether the text carries a clause separator (`;`) at the top level: outside
/// a fence and outside a bracketed body (the `[…]` form; a brace or paren value
/// is fenced). One scan with `split_clauses`, so a law that asks "is this one
/// clause" and the sequence law that splits it cannot disagree about where a
/// clause ends.
pub(crate) fn has_clause_separator(text: &str) -> bool {
    split_clauses(text).len() > 1
}

fn split_clauses(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    // A fence is a run of backticks; a double fence closes only on a double
    // run, so a span that itself contains a backtick is not split.
    let mut fence = 0usize;
    let mut depth = 0i32;
    let mut chars = text.char_indices().peekable();
    while let Some((idx, ch)) = chars.next() {
        if ch == '`' {
            let mut run = 1usize;
            while chars.peek().is_some_and(|(_, next)| *next == '`') {
                chars.next();
                run += 1;
            }
            if fence == 0 {
                fence = run;
            } else if fence == run {
                fence = 0;
            }
            for _ in 0..run {
                current.push(ch);
            }
            continue;
        }
        if fence == 0 {
            match ch {
                '[' => depth += 1,
                ']' => depth -= 1,
                ';' if depth == 0 => {
                    // A nullish fallback is one value clause: its `when
                    // present` is the presence test, not a condition, so the
                    // `; otherwise` that closes it stays in the clause.
                    let rest = text[idx + 1..].trim_start();
                    if rest.starts_with("otherwise ")
                        && current.trim_end().ends_with(" when present")
                    {
                        current.push(';');
                        continue;
                    }
                    out.push(current.trim().to_string());
                    current.clear();
                    if chars.peek().is_some_and(|(_, next)| *next == ' ') {
                        chars.next();
                    }
                    continue;
                }
                _ => {}
            }
        }
        current.push(ch);
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

fn effect(kind: &'static str, subject: &str, relation: &str, object: &str, span: &Span) -> Effect {
    effect_with(kind, subject, relation, object, "", span)
}

/// The same effect with a declaration keyword.
fn effect_with(
    kind: &'static str,
    subject: &str,
    relation: &str,
    object: &str,
    declaration: &str,
    span: &Span,
) -> Effect {
    Effect {
        form: String::new(),
        binders: String::new(),
        kind,
        subject: subject.to_string(),
        relation: relation.to_string(),
        object: object.to_string(),
        declaration: declaration.to_string(),
        span: span.clone(),
    }
}

/// Split on `; ` outside a fenced span. A value may contain `;` inside its
/// backticks (a template literal, a char literal); the fence protects it.
/// A fenced span, trimmed of its fence and sentence punctuation.
/// The inverse of `fence`: one delimited span denotes its content, and only a
/// run of the same length closes it. Stripping every backtick at both ends is
/// not the inverse: a trailing run may belong to a span inside the text.
/// A value span as the sentence stated it: the quote is kept when the source
/// wrote one, because it is the code provenance `build_sequence` reads
/// (decision 0180). An unquoted phrase stays unquoted and must pass the
/// prose/code marker at validation.
fn quoted(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches(['.', ',', ';']).trim();
    match span_content(text) {
        Some(inner) => {
            let inner = inner.trim();
            (!inner.is_empty()).then(|| crate::prose::fence(inner))
        }
        None => fenced(text),
    }
}

fn fenced(text: &str) -> Option<String> {
    let text = text.trim();
    // Clause punctuation after the closing fence is not part of the span;
    // punctuation inside it is data.
    let text = text.trim_end_matches(['.', ',', ';']).trim();
    let inner = span_content(text).map(|inner| inner.trim()).unwrap_or(text);
    (!inner.is_empty()).then(|| inner.to_string())
}

/// The content of a fully fenced span, when the whole text is one span.
pub(crate) fn span_content(text: &str) -> Option<&str> {
    let open = text.chars().take_while(|ch| *ch == '`').count();
    if open == 0 {
        return None;
    }
    let bytes = text.as_bytes();
    let mut end = bytes.len();
    let mut close = 0usize;
    while end > open && bytes[end - 1] == b'`' {
        close += 1;
        end -= 1;
    }
    (close == open).then(|| &text[open..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span() -> Span {
        Span {
            source: "t".to_string(),
            line: 1,
        }
    }

    #[test]
    fn a_sequence_projects_clause_by_clause() {
        let effects = sequence_spec(
            "`preview` binds `mut lines` to `vec![self.title.clone()]`; then `lines.extend(self.lines.iter().take(20).cloned())`; returns `lines`.",
            &span(),
        )
        .expect("sequence");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["bind", "stmt", "return"]);
        // The keyword is the declaration's, the name is the binding's.
        assert_eq!(effects[0].subject, "lines");
        assert_eq!(effects[0].declaration, "mut");
        assert!(effects[1].object.contains("lines.extend("));
    }

    #[test]
    fn a_reduction_clause_is_the_sequence_tail() {
        let effects = sequence_spec(
            "`Store.load` binds `res` to `await fetch(url)`; binds `data` to `(await res.json()) as Item[]`; then `data.forEach((item) => this.add(item))`; returns the count of `data`.",
            &span(),
        )
        .expect("sequence");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        // The reduction is its own clause, not a returned quoted phrase.
        assert_eq!(kinds, vec!["bind", "bind", "stmt", "reduce"]);
        let tail = effects.last().expect("tail");
        assert_eq!(tail.subject, "data");
        assert_eq!(tail.relation, "count");
        assert_eq!(tail.form, "tail");
    }

    #[test]
    fn a_lone_restated_statement_projects() {
        let span = crate::spec::Span {
            source: "t".to_string(),
            line: 1,
        };
        let effects = sequence_spec("`f` then `xs.push(1)`.", &span).expect("lone statement");
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0].kind, "stmt");
    }

    #[test]
    fn a_guarded_statement_is_a_guard_and_a_statement() {
        let effects = sequence_spec(
            "`truncate` then `std::fs::remove_file(&path)`; when `value < 0`, then `return None`; returns `out`.",
            &span(),
        )
        .expect("guarded");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        // A guarded return is an early return, not a restated statement.
        assert_eq!(kinds, vec!["stmt", "retif", "return"]);
        assert_eq!(effects[1].subject, "value < 0");
        assert_eq!(effects[1].object, "None");
    }

    #[test]
    fn a_loop_body_is_one_scoped_statement() {
        let effects = sequence_spec(
            "`preview` for each `step` in `&self.steps`, appends `step.title.clone()` to `lines`; returns `lines`.",
            &span(),
        )
        .expect("loop");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        // The flat form still closes its frame.
        assert_eq!(kinds, vec!["loop", "state", "endloop", "return"]);
    }

    #[test]
    fn an_eternal_loop_and_a_bare_return_project() {
        let effects = sequence_spec(
            "`f` loop [then `step()`; when `done()`, then `return 1`]; returns nothing.",
            &span(),
        )
        .expect("eternal loop");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["loop", "stmt", "retif", "endloop", "return"]);
        assert!(effects[0].subject.is_empty());
        // `returns nothing` is the unit return, not a value named nothing.
        let effects = sequence_spec("`f` loop [then `step()`; returns nothing]", &span())
            .expect("unit return");
        assert_eq!(
            effects.iter().map(|effect| effect.kind).collect::<Vec<_>>(),
            vec!["loop", "stmt", "return", "endloop"]
        );
    }

    #[test]
    fn a_with_scope_is_a_block_statement() {
        let effects = sequence_spec(
            "`load` with `open(path)` as `handle` [returns `json.load(handle)`].",
            &span(),
        )
        .expect("with scope");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        // The scope opens as a statement whose form names it, brackets its
        // body, and closes — the same frame shape as a loop.
        assert_eq!(kinds, vec!["stmt", "return", "endwith"]);
        assert_eq!(effects[0].form, "with");
        assert_eq!(effects[0].subject, "open(path)");
        assert_eq!(effects[0].relation, "handle");
    }

    #[test]
    fn a_scope_header_is_a_binding_list() {
        let effects = sequence_spec(
            "`pair` with `open(a)` as `left`, `open(b, mode)` as `right` [returns `left.read()`].",
            &span(),
        )
        .expect("two bindings");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        // One frame opens with the first binding; each later binding extends it.
        assert_eq!(kinds, vec!["stmt", "with", "return", "endwith"]);
        assert_eq!(effects[0].subject, "open(a)");
        assert_eq!(effects[0].relation, "left");
        // The comma inside the call is data, not a manager separator.
        assert_eq!(effects[1].subject, "open(b, mode)");
        assert_eq!(effects[1].relation, "right");
        // A manager may name no binding: only its resource is stated. A
        // trailing comma is still outside the grammar.
        let bare = with_bindings("`open(a)`, `open(b)`").expect("no binders");
        assert_eq!(bare[0], ("open(a)".to_string(), String::new()));
        assert_eq!(bare[1], ("open(b)".to_string(), String::new()));
        assert!(with_bindings("`open(a)` as `x`,").is_none());
        assert_eq!(
            split_managers("`open(a, b)` as `x`, `open(c)` as `y`").len(),
            2
        );
    }

    #[test]
    fn a_try_recovery_is_a_block_statement() {
        let effects = sequence_spec(
            "`parse_int` try [sets `value` to `int(text)`] except `ValueError` [sets `value` to `0`]; returns `value`.",
            &span(),
        )
        .expect("try recovery");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        // The recovery opens, names its caught type, brackets each body, and
        // closes — the same frame shape as a scope.
        assert_eq!(
            kinds,
            vec!["try", "state", "except", "state", "endtry", "return"]
        );
        assert_eq!(effects[2].subject, "ValueError");
        assert_eq!(effects[2].relation, "");
    }

    #[test]
    fn an_assignment_projects() {
        let effects = sequence_spec(
            "`f` binds `mut hash` to `0`; sets `hash` to `hash.wrapping_mul(31)`; returns `hash`.",
            &span(),
        )
        .expect("assignment");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["bind", "state", "return"]);
        assert_eq!(effects[1].relation, "set");
        assert_eq!(effects[1].subject, "hash");
        // A value keeps its quote: that is the code provenance (0180).
        assert_eq!(effects[1].object, "`hash.wrapping_mul(31)`");
    }

    #[test]
    fn a_bracketed_loop_body_is_a_block() {
        let effects = sequence_spec(
            "`rules` binds `out` to `[]`; for each `i` in `1..=3` [appends `'odd'` to `out` when `i & 1`; appends `'row'` to `out`]; returns `out.join('')`.",
            &span(),
        )
        .expect("block loop");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(
            kinds,
            vec![
                "bind", "loop", "guard", "state", "state", "endloop", "return"
            ]
        );
    }

    #[test]
    fn a_flat_arm_keeps_a_separator_inside_its_span() {
        // `, then ` is data inside the condition's fence, not the arm split.
        let effects = sequence_spec(
            "`f` when `then.contains(\", then \")`, then `return None`; returns `x`.",
            &span(),
        )
        .expect("flat arm");
        assert_eq!(effects[0].kind, "retif");
        assert_eq!(effects[0].subject, "then.contains(\", then \")");
    }

    #[test]
    fn a_fenced_semicolon_does_not_split() {
        let effects = sequence_spec("`f` binds `x` to `\"a; b\"`; returns `x`.", &span())
            .expect("fenced semicolon");
        assert_eq!(effects.len(), 2);
        assert_eq!(effects[0].relation, "`\"a; b\"`");
        // No keyword was declared, so the effect carries none; the object
        // slot stays the bind key it has always been.
        assert_eq!(effects[0].object, "let");
    }

    #[test]
    fn a_statement_return_is_a_step_not_the_tail() {
        // The source terminated it, so `return a` is a statement: the form
        // carries the exit, and the value is the statement's own.
        let effects = sequence_spec("`j` then `return a`.", &span()).expect("statement return");
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0].kind, "stmt");
        assert_eq!(effects[0].form, "return");
        assert_eq!(effects[0].object, "a");
        let spec = crate::spec::Spec {
            claim: "`j` then `return a`.".to_string(),
            effects,
        };
        let block = crate::block::Block::from_spec(&spec).expect("block");
        assert_eq!(
            block.stmts,
            vec![crate::block::Stmt::Return {
                value: "a".to_string(),
                terminator: crate::block::Terminator::Terminated,
            }]
        );
        assert!(block.tail.is_none());
    }

    #[test]
    fn a_bare_statement_return_is_the_unit_step() {
        let effects =
            sequence_spec("`f` binds `x` to `a`; then `return`.", &span()).expect("bare return");
        assert_eq!(effects[1].kind, "stmt");
        assert_eq!(effects[1].form, "return");
        assert!(effects[1].object.is_empty());
    }

    #[test]
    fn a_value_tail_is_not_a_sequence() {
        // `returns v` is the value law's; only a terminated `return v` is a
        // statement, so the two can never be read as one body.
        assert!(sequence_spec("`j` returns `a`.", &span()).is_none());
    }

    #[test]
    fn a_bracketed_guard_run_is_a_branch_and_a_tail() {
        // An early return closes the branch, so the bind run is bracketed and
        // the clauses after the bracket are the outer sequence's tail.
        let effects = sequence_spec(
            "`f` when `let Some((verb, object)) = relation.split_once(' ')`, [binds `cue` to `match verb { \"evict\" => \"evicts\", other => return Err(other) }`; then `return Ok(format!(\"{cue} the {object}\"))`]; binds `cue` to `match (relation, positive) { (\"skip\", true) => \"skip\", other => return Err(other) }` and returns `Ok(cue.to_string())`.",
            &span(),
        )
        .expect("guard run");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(
            kinds,
            vec!["when", "bind", "stmt", "endwhen", "bind", "return"]
        );
        // The branch's return is a statement: its form names the exit, and the
        // object is the value the source returned, without the keyword the
        // writer re-emits.
        assert_eq!(effects[2].kind, "stmt");
        assert_eq!(effects[2].form, "return");
        assert_eq!(effects[2].object, "Ok(format!(\"{cue} the {object}\"))");
        // The tail is the function's value, not a second branch step.
        assert_eq!(effects[5].object, "Ok(cue.to_string())");
    }

    #[test]
    fn a_returned_value_does_not_carry_the_return_keyword() {
        // The clause already says the value is returned; a `return` the reader
        // kept inside the span would write `return return …`.
        let effects = sequence_spec(
            "`f` when `c`, [returns `return Ok(1)`]; returns nothing.",
            &span(),
        )
        .expect("redundant return");
        let kinds: Vec<&str> = effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, vec!["when", "return", "endwhen", "return"]);
        assert_eq!(effects[1].object, "Ok(1)");
    }

    #[test]
    fn only_a_top_level_semicolon_is_a_clause_boundary() {
        assert!(has_clause_separator("a; b"));
        assert!(has_clause_separator("a `x`; `y`"));
        // A fence is one value; a bracket is one clause.
        assert!(!has_clause_separator("a `x; y` b"));
        assert!(!has_clause_separator("a `x ``y; z`` w` b"));
        assert!(!has_clause_separator("a [x; y] b"));
    }
}

#[cfg(test)]
mod span_cue_tests {
    use super::*;

    #[test]
    fn a_when_inside_the_appended_value_is_data() {
        // The value's own span holds the word `when`; the clause is one append.
        let text = "`collect` for each `m` in `msgs` [when `m.online` [appends `format!(\"{} when {}\", m.text, m.online)` to `out`]]; returns `out`.";
        let span = Span {
            source: "t".to_string(),
            line: 1,
        };
        let effects = sequence_spec(text, &span).expect("sequence");
        assert!(
            effects.iter().any(|effect| effect.kind == "when"),
            "{effects:?}"
        );
        assert!(
            effects
                .iter()
                .any(|effect| effect.kind == "state" && effect.relation == "append"),
            "{effects:?}"
        );
    }
}

/// A compound update of a place: `t += v` -> `adds `v` to `t``. One clause for
/// both readers and for an edit prompt written in the older `sets t to t + v`
/// wording.
/// Returns the value when `!(!crate::block::place(target))`, or `None` otherwise.
pub fn compound_place_clause(target: &str, op: &str, value: &str) -> Option<String> {
    if !crate::block::place(target) {
        return None;
    }
    let (target, value) = (crate::prose::fence(target), crate::prose::fence(value));
    Some(match op {
        "+=" => format!("adds {value} to {target}"),
        "-=" => format!("subtracts {value} from {target}"),
        "*=" => format!("multiplies {target} by {value}"),
        "/=" => format!("divides {target} by {value}"),
        _ => return None,
    })
}
