//! The body block: the compositional IR a function body is lowered to.
//!
//! A body is statements and an optional value tail. Statements are bindings
//! and element mutations; a tail is a value or an exhaustive branch whose every
//! arm is itself a block with a tail. The shape makes three invalid trees
//! unrepresentable by construction and [`Block::validate`] rejects the rest:
//! a branch arm without a value, an insert without a value, an empty block.
//!
//! This is the type `synth_body::from_spec` routes through; the emitters still
//! consume the older `Body` view, and `to_body` is its exact inverse for the
//! shapes that view carries.

use crate::spec::Spec;
use crate::synth_body::{Body, Reduction, StateGuard, StateRelation, StateStep, Transform};

/// One function body: statements, then an optional value tail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub tail: Option<Tail>,
}

/// A non-terminal statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    /// `let <decl> = <value>;` — the declaration is quoted whole.
    Let { decl: String, value: Expr },
    /// One element mutation of a collection, optionally guarded.
    Mutate {
        collection: String,
        op: StateRelation,
        value: Option<Expr>,
        guard: Option<Cond>,
    },
    /// A loop over a range or collection whose body is a block of
    /// statements (guarded pushes, local bindings).
    Loop {
        pattern: String,
        iter: String,
        body: Vec<Stmt>,
    },
    /// An effectful conditional: a guarded statement block, no value.
    When { cond: String, then: Vec<Stmt> },
    /// A numeric fold over a collection into a seed.
    Fold {
        seed: String,
        init: String,
        pattern: String,
        iter: String,
        sum: bool,
        value: String,
    },
}

/// A terminal, value-producing form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tail {
    /// The block's value.
    Value(Expr),
    /// `if c { a } else if d { b } else { e }`: every arm is a block with a
    /// tail, so a branch can never fall through to nothing.
    Branch {
        arms: Vec<(Cond, Block)>,
        otherwise: Box<Block>,
    },
}

/// An expression: a closed binary term, a collection pipeline, or a quoted
/// span whose code shape was checked at projection time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Binary {
        left: String,
        op: String,
        right: String,
    },
    Pipeline {
        transform: Transform,
        reduction: Option<Reduction>,
    },
    Text(String),
}

/// A guard condition: an identifier for a state guard, a closed comparison
/// for a branch arm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cond {
    pub text: String,
    pub negated: bool,
}

impl Block {
    /// Lower a spec to a block and validate it. The shape parsing is the one
    /// `synth_body` already owns; this module supplies the structure and the
    /// refusal boundary.
    pub fn from_spec(spec: &Spec) -> Result<Block, String> {
        let block = if spec.effects.iter().any(|effect| effect.kind == "loop") {
            Block::from_loop(spec)?
        } else {
            Block::from_body(&crate::synth_body::body_from_spec(spec)?)
        };
        block.validate()?;
        Ok(block)
    }

    /// A loop with a block body: the seed binding, the loop, its guarded
    /// statements, and the returned tail.
    fn from_loop(spec: &Spec) -> Result<Block, String> {
        let mut stmts = Vec::new();
        let mut body = Vec::new();
        let mut tail = None;
        let mut pending_guard: Option<String> = None;
        for effect in &spec.effects {
            match effect.kind {
                "loop" => {}
                "bind" => {
                    let stmt = Stmt::Let {
                        decl: effect.subject.clone(),
                        value: Expr::Text(effect.relation.clone()),
                    };
                    if body.is_empty() && stmts.is_empty() {
                        stmts.push(stmt);
                    } else {
                        body.push(stmt);
                    }
                }
                "guard" => pending_guard = Some(effect.subject.clone()),
                "state" => {
                    let mutate = Stmt::Mutate {
                        collection: effect.subject.clone(),
                        op: match effect.relation.as_str() {
                            "append" => StateRelation::Append,
                            "insert_front" => StateRelation::InsertFront,
                            "drop_last" => StateRelation::DropLast,
                            "drop_first" => StateRelation::DropFirst,
                            other => {
                                return Err(format!("an unsupported loop mutation `{other}`"));
                            }
                        },
                        value: (!effect.object.is_empty())
                            .then(|| Expr::Text(effect.object.clone())),
                        guard: None,
                    };
                    match pending_guard.take() {
                        Some(cond) => body.push(Stmt::When {
                            cond,
                            then: vec![mutate],
                        }),
                        None => body.push(mutate),
                    }
                }
                "return" => tail = Some(effect.relation.clone()),
                other => return Err(format!("a loop block carries no `{other}`")),
            }
        }
        let loop_effect = spec
            .effects
            .iter()
            .find(|effect| effect.kind == "loop")
            .ok_or("a loop block needs its range")?;
        stmts.push(Stmt::Loop {
            pattern: loop_effect.subject.clone(),
            iter: loop_effect.relation.clone(),
            body,
        });
        Ok(Block {
            stmts,
            tail: Some(Tail::Value(Expr::Text(
                tail.ok_or("a loop block needs a returned tail")?,
            ))),
        })
    }

    /// The structural lowering of the emitter-facing body.
    pub fn from_body(body: &Body) -> Block {
        match body {
            Body::Compute { left, op, right } => Block {
                stmts: Vec::new(),
                tail: Some(Tail::Value(Expr::Binary {
                    left: left.clone(),
                    op: op.clone(),
                    right: right.clone(),
                })),
            },
            Body::Transform(transform) => Block {
                stmts: Vec::new(),
                tail: Some(Tail::Value(Expr::Pipeline {
                    transform: transform.clone(),
                    reduction: None,
                })),
            },
            Body::Reduce {
                collection: _,
                reduction,
                transform,
            } => Block {
                stmts: Vec::new(),
                tail: Some(Tail::Value(Expr::Pipeline {
                    transform: transform.clone(),
                    reduction: Some(*reduction),
                })),
            },
            Body::State(steps) => Block {
                stmts: steps.iter().map(stmt_of_step).collect(),
                tail: None,
            },
            Body::Guards { arms, otherwise } => Block {
                stmts: Vec::new(),
                tail: Some(Tail::Branch {
                    arms: arms
                        .iter()
                        .map(|(condition, outcome)| {
                            (
                                Cond {
                                    text: condition.clone(),
                                    negated: false,
                                },
                                value_block(outcome),
                            )
                        })
                        .collect(),
                    otherwise: Box::new(value_block(otherwise)),
                }),
            },
            Body::LoopThen {
                seed,
                init,
                pattern,
                iter,
                sum,
                value,
                steps,
                tail,
            } => Block {
                stmts: std::iter::once(Stmt::Fold {
                    seed: seed.clone(),
                    init: init.clone(),
                    pattern: pattern.clone(),
                    iter: iter.clone(),
                    sum: *sum,
                    value: value.clone(),
                })
                .chain(steps.iter().map(|(decl, value)| Stmt::Let {
                    decl: decl.clone(),
                    value: Expr::Text(value.clone()),
                }))
                .collect(),
                tail: Some(Tail::Value(Expr::Text(tail.clone()))),
            },
            Body::Quote { value } => Block {
                stmts: Vec::new(),
                tail: Some(Tail::Value(Expr::Text(value.clone()))),
            },
            Body::Restate { steps, tail } => Block {
                stmts: steps
                    .iter()
                    .map(|(decl, value)| Stmt::Let {
                        decl: decl.clone(),
                        value: Expr::Text(value.clone()),
                    })
                    .collect(),
                tail: Some(Tail::Value(Expr::Text(tail.clone()))),
            },
        }
    }

    /// The exact inverse of [`Block::from_body`] for the shapes it carries.
    pub fn to_body(&self) -> Result<Body, String> {
        if self
            .stmts
            .iter()
            .any(|stmt| matches!(stmt, Stmt::Loop { .. } | Stmt::When { .. }))
        {
            return Err("a loop body block is read; no emitter is declared".to_string());
        }
        if self.tail.is_none() {
            let steps = self
                .stmts
                .iter()
                .map(step_of_stmt)
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(Body::State(steps));
        }
        // A fold first: the loop continuation's inverse.
        if let Some(Stmt::Fold {
            seed,
            init,
            pattern,
            iter,
            sum,
            value,
        }) = self.stmts.first()
        {
            let tail = match self.tail.as_ref() {
                Some(Tail::Value(Expr::Text(text))) => text.clone(),
                _ => return Err("a loop continuation returns a quoted tail".to_string()),
            };
            let steps = self.stmts[1..]
                .iter()
                .map(|stmt| match stmt {
                    Stmt::Let {
                        decl,
                        value: Expr::Text(value),
                    } => Ok((decl.clone(), value.clone())),
                    _ => Err("a loop continuation carries bindings".to_string()),
                })
                .collect::<Result<Vec<_>, String>>()?;
            return Ok(Body::LoopThen {
                seed: seed.clone(),
                init: init.clone(),
                pattern: pattern.clone(),
                iter: iter.clone(),
                sum: *sum,
                value: value.clone(),
                steps,
                tail,
            });
        }
        if !self.stmts.is_empty() {
            let steps = self
                .stmts
                .iter()
                .map(|stmt| match stmt {
                    Stmt::Let { decl, value } => match value {
                        Expr::Text(text) => Ok((decl.clone(), text.clone())),
                        other => Err(format!(
                            "a binding body carries quoted values, not {other:?}"
                        )),
                    },
                    _ => Err("a binding body carries bindings only".to_string()),
                })
                .collect::<Result<Vec<_>, String>>()?;
            let tail = match self.tail.as_ref().expect("checked above") {
                Tail::Value(Expr::Text(text)) => text.clone(),
                other => {
                    return Err(format!(
                        "a binding body returns a quoted tail, not {other:?}"
                    ));
                }
            };
            return Ok(Body::Restate { steps, tail });
        }
        match self.tail.as_ref().expect("checked above") {
            Tail::Value(Expr::Binary { left, op, right }) => Ok(Body::Compute {
                left: left.clone(),
                op: op.clone(),
                right: right.clone(),
            }),
            Tail::Value(Expr::Pipeline {
                transform,
                reduction,
            }) => match reduction {
                Some(reduction) => Ok(Body::Reduce {
                    collection: transform.collection.clone(),
                    reduction: *reduction,
                    transform: transform.clone(),
                }),
                None => Ok(Body::Transform(transform.clone())),
            },
            Tail::Value(Expr::Text(text)) => Ok(Body::Quote {
                value: text.clone(),
            }),
            Tail::Branch { arms, otherwise } => {
                let mut pairs = Vec::new();
                for (cond, block) in arms {
                    pairs.push((cond.text.clone(), block_text(block)?));
                }
                Ok(Body::Guards {
                    arms: pairs,
                    otherwise: block_text(otherwise)?,
                })
            }
        }
    }

    /// Every invariant the shape cannot express on its own.
    pub fn validate(&self) -> Result<(), String> {
        if self.stmts.is_empty() && self.tail.is_none() {
            return Err("an empty body".to_string());
        }
        for stmt in &self.stmts {
            match stmt {
                Stmt::Let { decl, value } => {
                    if decl.trim().is_empty() {
                        return Err("a binding needs a declaration".to_string());
                    }
                    if let Expr::Text(text) = value
                        && !crate::code_source::is_expression(text)
                    {
                        return Err(format!("`{text}` is not an expression"));
                    }
                }
                Stmt::Loop {
                    pattern,
                    iter,
                    body,
                } => {
                    if !identifier(pattern) || iter.trim().is_empty() || body.is_empty() {
                        return Err("a loop needs a name, a range, and a body".to_string());
                    }
                    for stmt in body {
                        Block {
                            stmts: vec![stmt.clone()],
                            tail: None,
                        }
                        .validate()?;
                    }
                }
                Stmt::Fold {
                    seed,
                    init,
                    pattern,
                    iter,
                    sum: _,
                    value,
                } => {
                    if !identifier(seed)
                        || !identifier(pattern)
                        || iter.trim().is_empty()
                        || !crate::code_source::is_expression(init)
                        || !crate::code_source::is_expression(value)
                    {
                        return Err("a fold needs a seed, a range, and a value".to_string());
                    }
                }
                Stmt::When { cond, then } => {
                    if cond.trim().is_empty() || then.is_empty() {
                        return Err("a guarded block needs a condition and a statement".to_string());
                    }
                    for stmt in then {
                        Block {
                            stmts: vec![stmt.clone()],
                            tail: None,
                        }
                        .validate()?;
                    }
                }
                Stmt::Mutate {
                    collection,
                    op,
                    value,
                    guard,
                } => {
                    if !identifier(collection) {
                        return Err("a mutation needs a collection name".to_string());
                    }
                    match (op, value) {
                        (
                            StateRelation::InsertFront | StateRelation::Append,
                            Some(Expr::Text(text)),
                        ) if !crate::code_source::is_expression(text) => {
                            return Err(format!("`{text}` is not one inserted value"));
                        }
                        (StateRelation::InsertFront | StateRelation::Append, Some(_)) => {}
                        (StateRelation::InsertFront | StateRelation::Append, None) => {
                            return Err("an insert needs one value".to_string());
                        }
                        (StateRelation::DropLast | StateRelation::DropFirst, Some(_)) => {
                            return Err("a drop takes no value".to_string());
                        }
                        (StateRelation::DropLast | StateRelation::DropFirst, None) => {}
                    }
                    if let Some(guard) = guard
                        && !identifier(&guard.text)
                    {
                        return Err("a state guard needs a condition name".to_string());
                    }
                }
            }
        }
        if let Some(Tail::Branch { arms, otherwise }) = &self.tail {
            if arms.is_empty() {
                return Err("a branch needs at least one arm".to_string());
            }
            for (cond, block) in arms {
                if cond.text.trim().is_empty() {
                    return Err("a branch needs a condition".to_string());
                }
                if block.tail.is_none() {
                    return Err("a branch arm has no value".to_string());
                }
                block.validate()?;
            }
            if otherwise.tail.is_none() {
                return Err("a branch needs an otherwise value".to_string());
            }
            otherwise.validate()?;
        }
        Ok(())
    }
}

fn value_block(outcome: &str) -> Block {
    Block {
        stmts: Vec::new(),
        tail: Some(Tail::Value(Expr::Text(outcome.to_string()))),
    }
}

fn block_text(block: &Block) -> Result<String, String> {
    match &block.tail {
        Some(Tail::Value(Expr::Text(text))) => Ok(text.clone()),
        _ => Err("a branch arm is a quoted value".to_string()),
    }
}

fn stmt_of_step(step: &StateStep) -> Stmt {
    Stmt::Mutate {
        collection: step.collection.clone(),
        op: step.relation,
        value: (!step.value.is_empty()).then(|| Expr::Text(step.value.clone())),
        guard: step.guard.as_ref().map(|guard| Cond {
            text: guard.subject.clone(),
            negated: guard.negated,
        }),
    }
}

fn step_of_stmt(stmt: &Stmt) -> Result<StateStep, String> {
    match stmt {
        Stmt::Mutate {
            collection,
            op,
            value,
            guard,
        } => Ok(StateStep {
            collection: collection.clone(),
            relation: *op,
            value: match value {
                Some(Expr::Text(text)) => text.clone(),
                _ => String::new(),
            },
            guard: guard.as_ref().map(|guard| StateGuard {
                subject: guard.text.clone(),
                negated: guard.negated,
            }),
        }),
        Stmt::Let { .. } => Err("a state body carries mutations only".to_string()),
        Stmt::Loop { .. } | Stmt::When { .. } | Stmt::Fold { .. } => {
            Err("a loop body block has no state-step inverse".to_string())
        }
    }
}

fn identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::project_prose;

    fn block_of(prose: &str) -> Block {
        let spec = project_prose("t", prose).expect("spec");
        Block::from_spec(&spec).expect("block")
    }

    #[test]
    fn every_shape_lowers_and_inverts() {
        for prose in [
            "`f` returns `a + b`.",
            "`f` returns the sum of `xs`.",
            "`f` keeps the `xs` when `x > 0`.",
            "`f` inserts `head` at the front of `snake`; drops the last `snake` element when `grow` is false.",
            "`f` returns `limit - 1` when `value < 0`; otherwise `value`.",
            "`f` binds `x` to `a + b` and returns `x * 2`.",
        ] {
            let spec = project_prose("t", prose).expect("spec");
            let old = crate::synth_body::body_from_spec(&spec).expect("body");
            let block = Block::from_spec(&spec).expect("block");
            block.validate().expect("valid");
            assert_eq!(block.to_body().expect("inverse"), old, "{prose}");
        }
    }

    #[test]
    fn a_loop_block_lowers_from_its_effects() {
        let spec = project_prose(
            "t",
            "`rules` binds `out` to `[]`; for each `i` in `1..=3` [appends `'odd'` to `out` when `i & 1`; appends `'row'` to `out`]; returns `out.join('')`.",
        )
        .expect("loop spec");
        let block = Block::from_spec(&spec).expect("loop block");
        block.validate().expect("valid");
        assert!(matches!(block.stmts[0], Stmt::Let { .. }));
        match &block.stmts[1] {
            Stmt::Loop {
                pattern,
                iter,
                body,
            } => {
                assert_eq!(pattern, "i");
                assert_eq!(iter, "1..=3");
                assert!(matches!(body[0], Stmt::When { .. }));
                assert!(matches!(body[1], Stmt::Mutate { .. }));
            }
            other => panic!("{other:?}"),
        }
        // The reader holds it; the emitter is the declared gap.
        let reason = block.to_body().expect_err("no emitter");
        assert!(reason.contains("no emitter"), "{reason}");
    }

    #[test]
    fn an_invalid_block_refuses_by_name() {
        let empty = Block {
            stmts: Vec::new(),
            tail: None,
        };
        assert!(empty.validate().unwrap_err().contains("empty"));
        let armless = Block {
            stmts: Vec::new(),
            tail: Some(Tail::Branch {
                arms: Vec::new(),
                otherwise: Box::new(value_block("0")),
            }),
        };
        assert!(armless.validate().unwrap_err().contains("one arm"));
        let insertless = Block {
            stmts: vec![Stmt::Mutate {
                collection: "xs".to_string(),
                op: StateRelation::Append,
                value: None,
                guard: None,
            }],
            tail: None,
        };
        assert!(insertless.validate().unwrap_err().contains("insert"));
        let tail_less_arm = Block {
            stmts: Vec::new(),
            tail: Some(Tail::Branch {
                arms: vec![(
                    Cond {
                        text: "x".to_string(),
                        negated: false,
                    },
                    Block {
                        stmts: Vec::new(),
                        tail: None,
                    },
                )],
                otherwise: Box::new(value_block("0")),
            }),
        };
        assert!(tail_less_arm.validate().unwrap_err().contains("no value"));
    }

    #[test]
    fn a_guarded_mutation_keeps_its_guard() {
        let block = block_of(
            "`f` inserts `head` at the front of `snake`; drops the last `snake` element when `grow` is false.",
        );
        assert_eq!(block.stmts.len(), 2);
        match &block.stmts[1] {
            Stmt::Mutate {
                op: StateRelation::DropLast,
                guard: Some(guard),
                ..
            } => {
                assert_eq!(guard.text, "grow");
                assert!(guard.negated);
            }
            other => panic!("{other:?}"),
        }
        assert!(block.tail.is_none());
    }
}
