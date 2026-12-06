//! The IR as a sentence: a projection, not a parse.
//!
//! `explain` produces a sentence and the projector parses it. This module renders
//! a `Block` back to the sentence the reader would have written, so the two can be
//! compared. A difference is a token the sentence carried and the IR did not.

use crate::block::{Block, Cond, Expr, Stmt, Tail};

fn fenced(text: &str) -> String {
    crate::prose::fence(text)
}

fn relation_name(op: &crate::synth_body::StateRelation) -> &'static str {
    use crate::synth_body::StateRelation::*;
    match op {
        Set => "set",
        Add => "add",
        Subtract => "subtract",
        Multiply => "multiply",
        Divide => "divide",
        Append => "append",
        InsertFront => "insert_front",
        DropLast => "drop_last",
        DropFirst => "drop_first",
        AppendText => "append_text",
    }
}

fn expr(value: &Expr) -> Option<String> {
    match value {
        Expr::Text(text) | Expr::Code(text) => Some(text.clone()),
        Expr::Binary { left, op, right } => Some(format!("{left} {op} {right}")),
        Expr::Pipeline { .. } | Expr::FoldBy(_) => None,
    }
}

/// A statement inside a block. A `return` is a step inside a recovery arm
/// (`then `return v``) and the value tail everywhere else (`returns v`), the
/// spelling the Python reader uses.
fn clause(stmt: &Stmt, nested_return: bool) -> Option<String> {
    Some(match stmt {
        Stmt::Let { decl, value, .. } => {
            format!("binds {} to {}", fenced(decl), fenced(&expr(value)?))
        }
        Stmt::Return { value, .. } => {
            if nested_return {
                if value.trim().is_empty() {
                    // A guard on a bare return spells its nil: `then `return`` is
                    // a trailing space the reader reads as a statement named
                    // `return`, not as the return.
                    format!("then {}", fenced("return nothing"))
                } else {
                    format!("then {}", fenced(&format!("return {value}")))
                }
            } else if value.trim().is_empty() {
                "returns nothing".to_string()
            } else {
                format!("returns {}", fenced(value))
            }
        }
        Stmt::ReturnIf { cond, value, .. } => {
            let returned = if value.trim().is_empty() {
                "return nothing".to_string()
            } else {
                format!("return {value}")
            };
            format!("when {}, then {}", fenced(cond), fenced(&returned))
        }
        Stmt::Store { value, .. } => format!("then {}", fenced(value)),
        Stmt::Mutate {
            collection,
            op,
            value,
            guard,
            ..
        } => {
            let name = relation_name(op);
            let mut text = match (name, value) {
                ("set", Some(value)) => {
                    format!("sets {} to {}", fenced(collection), fenced(&expr(value)?))
                }
                ("add", Some(value)) => {
                    format!("adds {} to {}", fenced(&expr(value)?), fenced(collection))
                }
                ("subtract", Some(value)) => {
                    format!(
                        "subtracts {} from {}",
                        fenced(&expr(value)?),
                        fenced(collection)
                    )
                }
                ("multiply", Some(value)) => {
                    format!(
                        "multiplies {} by {}",
                        fenced(collection),
                        fenced(&expr(value)?)
                    )
                }
                ("divide", Some(value)) => {
                    format!(
                        "divides {} by {}",
                        fenced(collection),
                        fenced(&expr(value)?)
                    )
                }
                ("append", Some(value)) => {
                    format!(
                        "appends {} to {}",
                        fenced(&expr(value)?),
                        fenced(collection)
                    )
                }
                ("insert_front", Some(value)) => {
                    format!(
                        "inserts {} at the front of {}",
                        fenced(&expr(value)?),
                        fenced(collection)
                    )
                }
                ("drop_last", _) => format!("drops the last {} element", fenced(collection)),
                ("drop_first", _) => format!("drops the first {} element", fenced(collection)),
                _ => return None,
            };
            if let Some(guard) = guard {
                text.push_str(&format!(" when {}", fenced(&guard.text)));
            }
            text
        }
        Stmt::When {
            cond,
            then,
            otherwise,
            braced,
            else_braced,
            chained,
        } => {
            if *braced {
                let mut text = format!("when {} [{}]", fenced(cond), clauses(then, nested_return)?);
                if !otherwise.is_empty() {
                    // A chained else is the reader's `else when` cue; only an
                    // unchained else is `otherwise`. The flag cannot be
                    // recovered from the clause text.
                    if *chained {
                        text.push_str(&format!("; else {}", clauses(otherwise, nested_return)?));
                    } else if !*else_braced && otherwise.len() == 1 {
                        text.push_str(&format!(
                            "; otherwise {}",
                            clause(&otherwise[0], nested_return)?
                        ));
                    } else {
                        text.push_str(&format!(
                            "; otherwise [{}]",
                            clauses(otherwise, nested_return)?
                        ));
                    }
                }
                text
            } else {
                let [only] = then.as_slice() else {
                    return None;
                };
                // A flat arm is a statement, and the grammar states a statement
                // with `then`: `when c, sets x to v` names no mechanism, while
                // `when c, then sets x to v` reads as the guard's body. The
                // clause law already prefixes its own `then` for a verbatim
                // step, so add one only when the clause does not carry it.
                let body = clause(only, nested_return)?;
                let mut text = if body.starts_with("then ") {
                    format!("when {}, {}", fenced(cond), body)
                } else {
                    format!("when {}, then {}", fenced(cond), body)
                };
                if !otherwise.is_empty() {
                    let tail = if !*else_braced && otherwise.len() == 1 {
                        format!("; otherwise {}", clause(&otherwise[0], nested_return)?)
                    } else {
                        format!("; otherwise [{}]", clauses(otherwise, nested_return)?)
                    };
                    text.push_str(&tail);
                }
                text
            }
        }
        Stmt::Loop {
            keyword,
            pattern,
            iter,
            body,
            completion,
        } => {
            let mut text = if pattern.trim().is_empty() && iter.trim().is_empty() {
                format!("loop [{}]", clauses(body, nested_return)?)
            } else {
                format!(
                    "{keyword} each {} in {} [{}]",
                    fenced(pattern),
                    fenced(iter),
                    clauses(body, nested_return)?
                )
            };
            if let Some(completion) = completion {
                text.push_str(&format!(" else [{}]", clauses(completion, nested_return)?));
            }
            text
        }
        Stmt::While {
            cond,
            body,
            completion,
        } => {
            let mut text = format!("while {} [{}]", fenced(cond), clauses(body, nested_return)?);
            if let Some(arm) = completion {
                text.push_str(&format!(" else [{}]", clauses(arm, nested_return)?));
            }
            text
        }
        Stmt::With {
            keyword,
            bindings,
            body,
        } => {
            let managers = bindings
                .iter()
                .map(|(resource, binder)| {
                    if binder.is_empty() {
                        fenced(resource)
                    } else {
                        format!("{} as {}", fenced(resource), fenced(binder))
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!("{keyword} {managers} [{}]", clauses(body, nested_return)?)
        }
        Stmt::Try {
            attempt,
            handlers,
            success,
            finally,
        } => {
            let mut text = format!("try [{}]", clauses(attempt, true)?);
            for (error, fallback) in handlers {
                text.push_str(&format!(
                    " except {} [{}]",
                    fenced(error),
                    clauses(fallback, true)?
                ));
            }
            if let Some(success) = success {
                text.push_str(&format!(" else [{}]", clauses(success, true)?));
            }
            if let Some(finally) = finally {
                text.push_str(&format!(" finally [{}]", clauses(finally, true)?));
            }
            text
        }
        Stmt::Match { scrutinee, arms } => {
            let mut rendered = Vec::new();
            for (pattern, body, tail, _) in arms {
                let mut arm = format!("case {} [{}]", fenced(pattern), clauses(body, false)?);
                if let Some(tail) = tail {
                    // The arm's value is a channel of the arm relation; the
                    // `case` spelling states it as `tail`, the same marker the
                    // `=>` spelling uses. `returns` there is a statement and
                    // loses the value (0176).
                    arm = format!(
                        "case {} [{}{}tail {}]",
                        fenced(pattern),
                        clauses(body, false)?,
                        if body.is_empty() { "" } else { "; " },
                        fenced(tail)
                    );
                }
                rendered.push(arm);
            }
            format!("match {} [{}]", fenced(scrutinee), rendered.join("; "))
        }
        Stmt::Fold { .. } => return None,
    })
}

fn clauses(stmts: &[Stmt], nested_return: bool) -> Option<String> {
    let mut out = Vec::new();
    for stmt in stmts {
        out.push(clause(stmt, nested_return)?);
    }
    Some(out.join("; "))
}

/// Whether two blocks state the same order. Source layout is not structure
/// (0176): an arm's unbraced spelling is canonicalized, so closure compares the
/// block with its layout flags cleared.
pub fn same_order(left: &Block, right: &Block) -> bool {
    left.without_layout() == right.without_layout()
}

/// The sentence a `Block` states, without the leading name. The display
/// policy is the reader's: `harmonize` un-fences a one-letter span (`_`, `x`),
/// so the two sides of the comparison spell the same span the same way.
pub fn of_block(block: &Block) -> Option<String> {
    of_block_plain(block).map(|text| crate::prose::harmonize(&text))
}

fn of_block_plain(block: &Block) -> Option<String> {
    let mut text = clauses(&block.stmts, false)?;
    // A body with nothing to do is the reader's own unit spelling; an empty
    // sentence is not a sentence.
    if text.is_empty() && block.tail.is_none() {
        text = "does nothing".to_string();
    }
    match &block.tail {
        None => Some(text),
        Some(Tail::Value(value)) => {
            let value = fenced(&expr(value)?);
            if text.is_empty() {
                text = format!("returns {value}");
            } else {
                text.push_str(&format!("; returns {value}"));
            }
            Some(text)
        }
        Some(Tail::Branch { arms, otherwise }) => {
            let mut parts = Vec::new();
            for (cond, arm) in arms {
                let value = fenced(&expr(tail_value(arm)?)?);
                parts.push(format!("returns {value} when {}", fenced(&cond.text)));
            }
            let default = fenced(&expr(tail_value(otherwise)?)?);
            parts.push(format!("otherwise {default}"));
            if !text.is_empty() {
                text.push_str("; ");
            }
            Some(format!("{text}{}", parts.join("; ")))
        }
    }
}

fn tail_value(block: &Block) -> Option<&Expr> {
    match &block.tail {
        Some(Tail::Value(value)) if block.stmts.is_empty() => Some(value),
        _ => None,
    }
}

#[allow(dead_code)]
fn negated(cond: &Cond) -> String {
    if cond.negated {
        format!("{} is false", fenced(&cond.text))
    } else {
        fenced(&cond.text)
    }
}

#[cfg(test)]
mod conjunction_tests {
    use super::{of_block, same_order};

    fn block_of(sentence: &str) -> crate::block::Block {
        let spec = crate::spec::project_prose("body", sentence).expect("spec");
        crate::block::Block::from_spec(&spec).expect("block")
    }

    #[test]
    fn an_arm_tail_and_layout_round_trip() {
        // The arm relation owns a tail channel in both spellings, and an
        // unbraced arm is layout: closure compares the block with layout
        // cleared (0176).
        use crate::block::{Block, Stmt};
        let block = Block {
            stmts: vec![Stmt::Match {
                scrutinee: "x".to_string(),
                arms: vec![(
                    "0".to_string(),
                    vec![Stmt::Store {
                        value: "a()".to_string(),
                        terminator: crate::block::Terminator::Terminated,
                    }],
                    Some("v".to_string()),
                    true,
                )],
            }],
            tail: None,
        };
        let sentence = of_block(&block).expect("projection");
        assert!(sentence.contains("tail "), "{sentence}");
        let spec = crate::spec::project_prose("body", &sentence).expect("re-read");
        let back = Block::from_spec(&spec).expect("block");
        assert!(same_order(&back, &block), "{back:?}");
    }

    #[test]
    fn an_empty_body_states_does_nothing() {
        let block = crate::block::Block {
            stmts: Vec::new(),
            tail: None,
        };
        assert_eq!(of_block(&block).as_deref(), Some("does nothing"));
    }

    #[test]
    fn a_flat_guard_states_its_step_with_then() {
        // A guard's body is a statement, and the grammar selects the statement
        // law with `then`: without it the whole clause names no mechanism.
        // The projection must therefore reproduce the reader's own spelling,
        // or the sentence it emits cannot be read back.
        let block = block_of("`f` binds `x` to `0`; when `x == 0`, then sets `x` to `1`.");
        let sentence = of_block(&block).expect("projection");
        assert!(sentence.contains(", then sets "), "{sentence}");
        let spec = crate::spec::project_prose("body", &sentence).expect("re-read");
        assert_eq!(crate::block::Block::from_spec(&spec).expect("block"), block);
    }

    #[test]
    fn and_returns_and_the_clause_separator_denote_one_block() {
        // A decision needs a proof: the two conjunctions are spellings, not two
        // laws, so the parser may keep `and` for authored requests while the
        // reader emits the canonical `; returns`.
        let and = block_of("`f` binds `x` to `1` and returns `x`.");
        let separator = block_of("`f` binds `x` to `1`; returns `x`.");
        assert_eq!(and, separator);
        assert_eq!(of_block(&and), of_block(&separator));
    }
}
