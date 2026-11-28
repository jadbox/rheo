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
    let mut rest = text.trim();
    if let Some(after) = rest.strip_prefix('`') {
        let close = after.find('`')?;
        rest = after[close + 1..].trim_start();
    }
    let clauses = split_clauses(rest);
    if clauses.len() < 2 {
        return None;
    }
    let mut effects = Vec::new();
    for clause in clauses {
        let clause = clause.trim().trim_end_matches('.');
        if let Some(binding) = clause.strip_prefix("binds ") {
            let (decl, rest) = binding.split_once(" to ")?;
            // The reader joins the last binding to the tail with `and returns`.
            if let Some((value, tail)) = rest.split_once(" and returns ") {
                effects.push(effect("bind", &fenced(decl)?, &fenced(value)?, "let", span));
                effects.push(effect("return", "", "then", &fenced(tail)?, span));
            } else {
                effects.push(effect("bind", &fenced(decl)?, &fenced(rest)?, "let", span));
            }
            continue;
        }
        if let Some(statement) = clause.strip_prefix("then ") {
            effects.push(effect("stmt", "", "then", &fenced(statement)?, span));
            continue;
        }
        if let Some(guarded) = clause.strip_prefix("when ") {
            let (condition, then) = guarded.split_once(", then ")?;
            let condition = fenced(condition)?;
            let then = fenced(then)?;
            // A guarded return is an early return, not a restated statement.
            if let Some(value) = then.strip_prefix("return ") {
                effects.push(effect("retif", &condition, "then", value.trim(), span));
            } else {
                effects.push(effect("guard", &condition, "holds", "true", span));
                effects.push(effect("stmt", "", "then", &then, span));
            }
            continue;
        }
        if let Some(returned) = clause.strip_prefix("returns ") {
            effects.push(effect("return", "", "then", &fenced(returned)?, span));
            continue;
        }
        if let Some(loop_text) = clause.strip_prefix("for each ") {
            let (pattern, rest) = loop_text.split_once(" in ")?;
            let (iter, body) = rest.split_once(", ")?;
            effects.push(effect(
                "loop",
                &fenced(pattern)?,
                &fenced(iter)?,
                "body",
                span,
            ));
            if let Some(appended) = body.strip_prefix("appends ") {
                let (value, target) = appended.split_once(" to ")?;
                effects.push(effect(
                    "state",
                    &fenced(target)?,
                    "append",
                    &fenced(value)?,
                    span,
                ));
            } else {
                effects.push(effect("stmt", "", "then", &fenced(body)?, span));
            }
            continue;
        }
        if let Some(appended) = clause.strip_prefix("appends ") {
            let (value, target) = appended.split_once(" to ")?;
            effects.push(effect(
                "state",
                &fenced(target)?,
                "append",
                &fenced(value)?,
                span,
            ));
            continue;
        }
        if clause.starts_with("drops the last ") {
            return None;
        }
        // A clause outside the closed grammar: this law declines.
        return None;
    }
    (!effects.is_empty()).then_some(effects)
}

fn effect(kind: &'static str, subject: &str, relation: &str, object: &str, span: &Span) -> Effect {
    Effect {
        kind,
        subject: subject.to_string(),
        relation: relation.to_string(),
        object: object.to_string(),
        span: span.clone(),
    }
}

/// Split on `; ` outside a fenced span. A value may contain `;` inside its
/// backticks (a template literal, a char literal); the fence protects it.
fn split_clauses(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut fenced = false;
    let mut chars = text.char_indices().peekable();
    while let Some((_, ch)) = chars.next() {
        if ch == '`' {
            fenced = !fenced;
            current.push(ch);
            continue;
        }
        if !fenced && ch == ';' {
            out.push(current.trim().to_string());
            current.clear();
            // Skip the single separating space.
            if chars.peek().is_some_and(|(_, next)| *next == ' ') {
                chars.next();
            }
            continue;
        }
        current.push(ch);
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

/// A fenced span, trimmed of its fence and sentence punctuation.
fn fenced(text: &str) -> Option<String> {
    let text = text.trim();
    let inner = text.strip_prefix('`')?.strip_suffix('`')?;
    let inner = inner.trim_end_matches(['.', ',', ';']).trim();
    (!inner.is_empty()).then(|| inner.to_string())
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
        assert_eq!(effects[0].subject, "mut lines");
        assert!(effects[1].object.contains("lines.extend("));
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
        assert_eq!(kinds, vec!["loop", "state", "return"]);
    }

    #[test]
    fn a_fenced_semicolon_does_not_split() {
        let effects = sequence_spec("`f` binds `x` to `\"a; b\"`; returns `x`.", &span())
            .expect("fenced semicolon");
        assert_eq!(effects.len(), 2);
        assert_eq!(effects[0].relation, "\"a; b\"");
        assert_eq!(effects[0].object, "let");
    }
}
