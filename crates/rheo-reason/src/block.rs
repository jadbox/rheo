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
use crate::synth_body::{Body, FoldBy, Reduction, StateGuard, StateRelation, StateStep, Transform};

/// One function body: statements, then an optional value tail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub stmts: Vec<Stmt>,
    pub tail: Option<Tail>,
}

/// Whether the source ended a statement with its terminator. A terminated
/// expression is a step; an open one is the body's value. The fact is the
/// source's, never the writer's guess: a semicolon-free JavaScript statement
/// keeps no `;`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terminator {
    Terminated,
    Open,
}

/// The clause suffix a reader appends when the source wrote no terminator.
/// It is a spelling, not a mechanism: the engine sets the effect's form to
/// `open` and the writer omits the `;`.
pub const UNTERMINATED: &str = " (unterminated)";

impl Terminator {
    /// Read the spelling the sentence carried: an open statement states
    /// `open`; every other form is terminated.
    pub fn of_form(form: &str) -> Self {
        if form == "open" {
            Terminator::Open
        } else {
            Terminator::Terminated
        }
    }

    pub fn is_open(self) -> bool {
        matches!(self, Terminator::Open)
    }
}

/// A non-terminal statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    /// `let <decl> = <value>;` — the declaration is quoted whole.
    Let {
        decl: String,
        value: Expr,
        terminator: Terminator,
    },
    /// One element mutation of a collection, optionally guarded.
    Mutate {
        collection: String,
        op: StateRelation,
        value: Option<Expr>,
        guard: Option<Cond>,
        terminator: Terminator,
    },
    /// A loop over a range or collection whose body is a block of
    /// statements (guarded pushes, local bindings).
    Loop {
        /// The source's spelling of the loop keyword: `for`, or `async for`
        /// where the language has one. The writer emits it verbatim.
        keyword: String,
        pattern: String,
        iter: String,
        body: Vec<Stmt>,
        /// The arm that runs when the loop finished without `break`. A writer
        /// whose language has no such arm refuses it by name.
        completion: Option<Vec<Stmt>>,
    },
    /// A conditional loop: `while cond { … }`. The condition is a span; the
    /// body is a block of statements.
    While {
        cond: String,
        body: Vec<Stmt>,
        /// The arm that runs when the loop ended without `break`.
        completion: Option<Vec<Stmt>>,
    },
    /// A scope: `with <resource> as <binder>, … { … }`. One block opens every
    /// binding, so the lifetime is shared; the resources and binders are the
    /// source's own spans, so the adapter emits the header verbatim and
    /// re-indents the body.
    With {
        /// The source's spelling of the scope keyword: `with`, or `async with`
        /// where the language has one. The writer emits it verbatim, so a
        /// coroutine scope is never written as a plain one.
        keyword: String,
        bindings: Vec<(String, String)>,
        body: Vec<Stmt>,
    },
    /// A recovery region whose bodies are statements: `try … except E …
    /// finally …`. Each caught type is a code span and each body a statement
    /// list that may be empty; a handler list states one per type. `finally` is
    /// `Some` when the source guaranteed the closing block, `None` when not.
    Try {
        attempt: Vec<Stmt>,
        /// The handlers, in source order: a caught type and the block it runs.
        /// Empty only for a `try`/`finally` with no handler.
        handlers: Vec<(String, Vec<Stmt>)>,
        /// The block that runs when the attempt raised nothing (Python's
        /// `else:`). A writer whose language has no such arm refuses it.
        success: Option<Vec<Stmt>>,
        finally: Option<Vec<Stmt>>,
    },
    /// An effectful conditional: a guarded statement block, with an optional
    /// else block.
    When {
        cond: String,
        then: Vec<Stmt>,
        otherwise: Vec<Stmt>,
        /// The clause form the source stated: a bracketed arm is a block, a
        /// flat `when c, then X` is one statement.
        braced: bool,
        /// The `else` arm's own form: a bracketed arm is a block, a flat
        /// `otherwise X` is one statement. The two arms need not match.
        else_braced: bool,
        /// The source wrote a conditional chain (`when …; when …; otherwise …`),
        /// so a sole chained else arm is emitted as `else if`.
        chained: bool,
    },
    /// A statement restated from its span (`lines.extend(…)`).
    Store {
        value: String,
        terminator: Terminator,
    },
    /// An early return: `if c { return v; }`.
    ReturnIf {
        cond: String,
        value: String,
        terminator: Terminator,
    },
    /// A bare return inside a block: `return v;`. An empty value is `return;`.
    Return {
        value: String,
        terminator: Terminator,
    },
    /// A dispatch on one scrutinee: `match s { pat => { … } }`. Arms are
    /// pattern and body, in source order.
    Match {
        scrutinee: String,
        /// `(pattern, body, tail, inline)`: `tail` is a marked arm value (the
        /// source block ended in an expression), `inline` the source's
        /// unbraced arm.
        arms: Vec<(String, Vec<Stmt>, Option<String>, bool)>,
    },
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

impl Stmt {
    /// Clear the source-layout flags this statement carries, recursing into
    /// every body. Only layout is cleared: an arm's extent, a guard's form, and
    /// a chain membership are structure.
    fn clear_layout(&mut self) {
        match self {
            Stmt::Loop {
                body, completion, ..
            } => {
                for stmt in body {
                    stmt.clear_layout();
                }
                if let Some(arm) = completion {
                    for stmt in arm {
                        stmt.clear_layout();
                    }
                }
            }
            Stmt::While {
                body, completion, ..
            } => {
                for stmt in body {
                    stmt.clear_layout();
                }
                if let Some(arm) = completion {
                    for stmt in arm {
                        stmt.clear_layout();
                    }
                }
            }
            Stmt::With { body, .. } => {
                for stmt in body {
                    stmt.clear_layout();
                }
            }
            Stmt::Try {
                attempt,
                handlers,
                success,
                finally,
            } => {
                for stmt in attempt {
                    stmt.clear_layout();
                }
                for (_, body) in handlers {
                    for stmt in body {
                        stmt.clear_layout();
                    }
                }
                if let Some(arm) = success {
                    for stmt in arm {
                        stmt.clear_layout();
                    }
                }
                if let Some(arm) = finally {
                    for stmt in arm {
                        stmt.clear_layout();
                    }
                }
            }
            Stmt::When {
                then, otherwise, ..
            } => {
                for stmt in then {
                    stmt.clear_layout();
                }
                for stmt in otherwise {
                    stmt.clear_layout();
                }
            }
            Stmt::Match { arms, .. } => {
                for (_, body, _, inline) in arms {
                    *inline = false;
                    for stmt in body {
                        stmt.clear_layout();
                    }
                }
            }
            _ => {}
        }
    }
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
        /// Boxed: a transform is much larger than any other expression, and a
        /// tail carries one by value in every block.
        transform: Box<Transform>,
        reduction: Option<Reduction>,
        /// The reduction's identity as the sentence states it.
        identity: Option<String>,
    },
    Text(String),
    /// A value the sentence stated as a code span. The provenance is carried,
    /// not guessed (decision 0180): the writer emits it verbatim, and the
    /// block accepts it when its syntax is one expression, without asking the
    /// prose/code marker an unquoted phrase must pass.
    Code(String),
    /// A fold with the source's own operator and identity.
    FoldBy(Box<FoldBy>),
}

impl Expr {
    /// The value's text, when it has one: a quoted or plain span. A
    /// structured expression has no single text.
    pub fn text(&self) -> &str {
        match self {
            Expr::Text(text) | Expr::Code(text) => text,
            _ => "",
        }
    }

    /// Whether the value is one expression. A quoted span is code by
    /// provenance and asks only the structural scan; an unquoted span must
    /// also pass the prose/code marker, and an implicit tuple is one value.
    fn is_value(&self) -> bool {
        match self {
            Expr::Text(text) => {
                crate::code_source::is_expression(text) || crate::spec::is_value_product(text)
            }
            Expr::Code(text) => {
                crate::code_source::is_code_expression(text) || crate::spec::is_value_product(text)
            }
            _ => true,
        }
    }
}

/// A guard condition: an identifier for a state guard, a closed comparison
/// for a branch arm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cond {
    pub text: String,
    pub negated: bool,
    /// The guard's source form: a flat `when c, then x` is unbraced.
    pub braced: bool,
}

impl Block {
    /// The block with every source-layout flag cleared. Closure is structural
    /// (0176): `p => expr` and `p => { expr }` are one arm, so the sentence may
    /// state either and the round trip stays exact in the canonical tier.
    pub fn without_layout(&self) -> Self {
        let mut out = self.clone();
        for stmt in &mut out.stmts {
            stmt.clear_layout();
        }
        if let Some(Tail::Branch { arms, otherwise }) = &mut out.tail {
            for (_, block) in arms {
                for stmt in &mut block.stmts {
                    stmt.clear_layout();
                }
            }
            for stmt in &mut otherwise.stmts {
                stmt.clear_layout();
            }
        }
        out
    }

    /// Lower a spec to a block and validate it. The shape parsing is the one
    /// `synth_body` already owns; this module supplies the structure and the
    /// refusal boundary.
    pub fn from_spec(spec: &Spec) -> Result<Block, String> {
        let block = Block::from_body(&crate::synth_body::body_from_spec(spec)?)?;
        block.validate()?;
        Ok(block)
    }

    /// The structural lowering of the emitter-facing body.
    pub fn from_body(body: &Body) -> Result<Block, String> {
        Ok(match body {
            // A render is emitted from the `Body` by its language: there is no
            // statement form to lower it to, and inventing one would put one
            // language's spelling in the shared IR.
            Body::Render { .. }
            | Body::Join { .. }
            | Body::ListJoin { .. }
            | Body::GroupBy { .. }
            | Body::Dedup { .. }
            | Body::Leaf(_)
            | Body::Fallback { .. }
            | Body::FilterJoin { .. }
            | Body::ArgMin { .. } => {
                return Err("a render is emitted by its language, not lowered".to_string());
            }
            Body::ValueDispatch { .. } => {
                return Err("a value dispatch is emitted by its language".to_string());
            }
            Body::Recover { .. } => {
                return Err("a recovery is emitted by its language".to_string());
            }
            Body::ValueReturn { .. } => {
                return Err("a value return is emitted by its language".to_string());
            }
            // A fold is an expression its language spells; lowering it to a
            // loop would replace the reduction before the emitter can see it.
            Body::Fold { .. } => {
                return Err("a fold is emitted by its language".to_string());
            }
            Body::FilterMap { .. } => {
                return Err("a filter_map is emitted by its language".to_string());
            }
            Body::First { .. } => {
                return Err("a first-match is emitted by its language".to_string());
            }
            Body::FirstIndex { .. } => {
                return Err("a first-index is emitted by its language".to_string());
            }
            Body::Quantify {
                any,
                pattern,
                iter,
                condition,
            } => {
                let verb = if *any { "any" } else { "all" };
                Block {
                    stmts: Vec::new(),
                    tail: Some(Tail::Value(Expr::Text(format!(
                        "{iter}.iter().{verb}(|{pattern}| {condition})"
                    )))),
                }
            }
            Body::Compute { left, op, right } => Block {
                stmts: Vec::new(),
                tail: Some(Tail::Value(Expr::Binary {
                    left: left.clone(),
                    op: op.clone(),
                    right: right.clone(),
                })),
            },
            Body::Transform(transform) => Block {
                // The clauses before the mechanism are its prefix, exactly as
                // a reduction's are: the mechanism is the block's value.
                stmts: transform.prefix.clone(),
                tail: Some(Tail::Value(Expr::Pipeline {
                    transform: Box::new(transform.clone()),
                    reduction: None,
                    identity: None,
                })),
            },
            Body::FoldBy(fold) => Block {
                stmts: Vec::new(),
                tail: Some(Tail::Value(Expr::FoldBy(Box::new(fold.clone())))),
            },
            Body::Reduce {
                collection: _,
                reduction,
                transform,
                identity,
            } => Block {
                // The clauses before the reduction are the block's statements;
                // the reduction is its value tail.
                stmts: transform.prefix.clone(),
                tail: Some(Tail::Value(Expr::Pipeline {
                    transform: Box::new(transform.clone()),
                    reduction: Some(*reduction),
                    identity: identity.clone(),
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
                                    braced: true,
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
                    terminator: Terminator::Terminated,
                }))
                .collect(),
                tail: Some(Tail::Value(Expr::Text(tail.clone()))),
            },
            Body::Sequence { stmts, tail, .. } => Block {
                stmts: stmts.clone(),
                tail: tail
                    .as_ref()
                    .map(|value| Tail::Value(Expr::Text(value.clone()))),
            },
            Body::SequenceBody { stmts, tail } => {
                let inner = Block::from_body(tail)?;
                Block {
                    stmts: stmts.iter().cloned().chain(inner.stmts).collect(),
                    tail: inner.tail,
                }
            }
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
                        terminator: Terminator::Terminated,
                    })
                    .collect(),
                tail: Some(Tail::Value(Expr::Text(tail.clone()))),
            },
        })
    }

    /// The exact inverse of [`Block::from_body`] for the shapes it carries.
    pub fn to_body(&self) -> Result<Body, String> {
        if self.tail.is_none() {
            // A pure mutation list is the state law; anything else (a
            // guarded push, an early return, a restated statement) is a
            // sequence with no value.
            if self
                .stmts
                .iter()
                .all(|stmt| matches!(stmt, Stmt::Mutate { .. }))
            {
                let steps = self
                    .stmts
                    .iter()
                    .map(step_of_stmt)
                    .collect::<Result<Vec<_>, _>>()?;
                return Ok(Body::State(steps));
            }
            return Ok(Body::Sequence {
                stmts: self.stmts.clone(),
                tail: None,
                tail_terminator: Terminator::Terminated,
            });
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
                Some(Tail::Value(Expr::Text(text) | Expr::Code(text))) => text.clone(),
                _ => return Err("a loop continuation returns a quoted tail".to_string()),
            };
            let steps = self.stmts[1..]
                .iter()
                .map(|stmt| match stmt {
                    Stmt::Let {
                        decl,
                        value: Expr::Text(value) | Expr::Code(value),
                        ..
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
        if !self.stmts.is_empty()
            && let Some(Tail::Value(Expr::Pipeline {
                transform,
                reduction: None,
                ..
            })) = self.tail.as_ref()
        {
            // Statements and a plain pipeline tail: the clauses before the
            // mechanism. The inverse of `Body::Transform` with a prefix.
            let mut transform = transform.as_ref().clone();
            transform.prefix = self.stmts.clone();
            return Ok(Body::Transform(transform));
        }
        if !self.stmts.is_empty() {
            // Statements and a collection pipeline tail: the clauses before a
            // reduction. The statements are its prefix, not a restatement.
            if let Some(Tail::Value(Expr::Pipeline {
                transform,
                reduction: Some(reduction),
                identity,
            })) = self.tail.as_ref()
            {
                let mut transform = transform.as_ref().clone();
                transform.prefix = self.stmts.clone();
                return Ok(Body::Reduce {
                    collection: transform.collection.clone(),
                    reduction: *reduction,
                    transform,
                    identity: identity.clone(),
                });
            }
            let plain = self
                .stmts
                .iter()
                .all(|stmt| matches!(stmt, Stmt::Let { .. }));
            if plain {
                let steps = self
                    .stmts
                    .iter()
                    .map(|stmt| match stmt {
                        Stmt::Let {
                            decl,
                            value: Expr::Text(text) | Expr::Code(text),
                            ..
                        } => Ok((decl.clone(), text.clone())),
                        _ => Err("a binding body carries quoted values".to_string()),
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                let tail = match self.tail.as_ref().expect("checked above") {
                    Tail::Value(Expr::Text(text) | Expr::Code(text)) => text.clone(),
                    other => {
                        return Err(format!(
                            "a binding body returns a quoted tail, not {other:?}"
                        ));
                    }
                };
                return Ok(Body::Restate { steps, tail });
            }
            let tail = match self.tail.as_ref() {
                Some(Tail::Value(Expr::Text(text) | Expr::Code(text))) => Some(text.clone()),
                None => None,
                Some(other) => {
                    return Err(format!("a sequence returns a quoted tail, not {other:?}"));
                }
            };
            return Ok(Body::Sequence {
                stmts: self.stmts.clone(),
                tail,
                tail_terminator: Terminator::Terminated,
            });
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
                identity,
            }) => match reduction {
                Some(reduction) => Ok(Body::Reduce {
                    collection: transform.collection.clone(),
                    reduction: *reduction,
                    transform: transform.as_ref().clone(),
                    identity: identity.clone(),
                }),
                None => Ok(Body::Transform(transform.as_ref().clone())),
            },
            Tail::Value(Expr::Text(text) | Expr::Code(text)) => Ok(Body::Quote {
                value: text.clone(),
            }),
            Tail::Value(Expr::FoldBy(fold)) => Ok(Body::FoldBy(*fold.clone())),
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
        // An empty body is legal when the sentence says so (`does nothing`):
        // the shape carries no marker, and the projection admits it only
        // through the unit clause.
        for stmt in &self.stmts {
            match stmt {
                Stmt::Let { decl, value, .. } => {
                    if decl.trim().is_empty() {
                        return Err("a binding needs a declaration".to_string());
                    }
                    if !value.is_value() {
                        return Err(format!("`{}` is not an expression", value.text()));
                    }
                }
                Stmt::Loop {
                    keyword,
                    pattern,
                    iter,
                    body,
                    completion,
                } => {
                    if keyword.trim().is_empty() {
                        return Err("a loop needs its keyword".to_string());
                    }
                    // An empty header is the eternal loop (`loop { … }`).
                    // The pattern is quoted, not required to be a name: a
                    // loop may destructure (`&byte`) or discard (`_`).
                    let eternal = pattern.trim().is_empty() && iter.trim().is_empty();
                    let patterned = !pattern.trim().is_empty() && !pattern.contains(';');
                    // An empty body is a loop that states nothing: it still
                    // iterates, and the writer spells `for x in xs {}`.
                    if !eternal && (!patterned || iter.trim().is_empty()) {
                        return Err("a loop needs a pattern and a range".to_string());
                    }
                    if completion.as_ref().is_some_and(Vec::is_empty) {
                        return Err("a loop's completion arm needs a statement".to_string());
                    }
                    for stmt in body.iter().chain(completion.iter().flatten()) {
                        Block {
                            stmts: vec![stmt.clone()],
                            tail: None,
                        }
                        .validate()?;
                    }
                }
                Stmt::Store { value, .. } => {
                    // A restated statement is an expression, a loop control, a
                    // block statement, or a declaration (`const { a, b } = x`).
                    let declaration = [
                        "let ",
                        "const ",
                        "var ",
                        "struct ",
                        "enum ",
                        "impl ",
                        "fn ",
                        // A local definition is a declaration in every language,
                        // and its span may hold `/` (a positional-only marker)
                        // or a backtick in a note, which an expression scan
                        // misreads. The sentence carries the keyword; the
                        // adapter emits it.
                        "def ",
                        "async def ",
                        "class ",
                        "function ",
                        "async function ",
                        "trait ",
                        "type ",
                        "use ",
                        "static ",
                        "interface ",
                        "import ",
                        "from ",
                        "global ",
                        "nonlocal ",
                        "export ",
                    ]
                    .iter()
                    .any(|cue| value.trim_start().starts_with(cue));
                    // A restated span carries no terminator; the emitter adds
                    // one. So a statement is a statement by its head, braced or
                    // flat: an if/else chain is never a value, and neither is
                    // `throw`, which no language spells as an expression.
                    // A statement head is any adapter's spelling of one: the
                    // sentence carries the source's keyword and the writer
                    // emits it (an adapter that has no such statement refuses
                    // it where its own reader would never produce it).
                    // A comment is documentation a statement may carry; the
                    // writer emits it at the statement's pad.
                    let control = value.trim_start().starts_with('#')
                        || matches!(value.trim(), "break" | "continue")
                        || ["throw ", "raise ", "assert ", "yield ", "del "]
                            .iter()
                            .any(|cue| value.trim_start().starts_with(cue))
                        || control_head(value)
                        || declaration;
                    if !control && !crate::code_source::is_expression(value) {
                        return Err(format!("`{value}` is not a statement expression"));
                    }
                }
                Stmt::ReturnIf { cond, value, .. } => {
                    // An empty value is a unit early return: `return;`.
                    if cond.trim().is_empty()
                        || (!value.trim().is_empty()
                            && !crate::code_source::is_expression(value)
                            && !crate::spec::is_value_product(value))
                    {
                        return Err("an early return needs a condition and a value".to_string());
                    }
                }
                Stmt::Return { value, .. } => {
                    // A returned value may be a product: `return a, b` is one
                    // return of a tuple, the mirror of a product binding.
                    if !value.trim().is_empty()
                        && !crate::code_source::is_expression(value)
                        && !crate::spec::is_value_product(value)
                    {
                        return Err(format!("`{value}` is not one returned value"));
                    }
                }
                Stmt::Match { scrutinee, arms } => {
                    if !crate::code_source::is_expression(scrutinee) || arms.is_empty() {
                        return Err("a dispatch needs a scrutinee and an arm".to_string());
                    }
                    for (pattern, body, tail, _) in arms {
                        if pattern.trim().is_empty() || (body.is_empty() && tail.is_none()) {
                            return Err("an arm needs a pattern and a body".to_string());
                        }
                        if let Some(tail) = tail
                            && !crate::code_source::is_expression(tail)
                        {
                            return Err(format!("`{tail}` is not one arm value"));
                        }
                        for stmt in body {
                            Block {
                                stmts: vec![stmt.clone()],
                                tail: None,
                            }
                            .validate()?;
                        }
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
                    // A loop pattern is a surface: a destructuring binder
                    // (`[, value]`) is legal; only the seed is a name.
                    if !identifier(seed)
                        || pattern.trim().is_empty()
                        || iter.trim().is_empty()
                        || !crate::code_source::is_expression(init)
                        || !crate::code_source::is_expression(value)
                    {
                        return Err("a fold needs a seed, a range, and a value".to_string());
                    }
                }
                Stmt::While { cond, body, .. } => {
                    if cond.trim().is_empty()
                        || !crate::code_source::is_expression(cond)
                        || body.is_empty()
                    {
                        return Err("a while loop needs a condition and a body".to_string());
                    }
                }
                Stmt::With {
                    keyword,
                    bindings,
                    body,
                } => {
                    // A scope's operands are code spans: each resource opens a
                    // lifetime and each binder names it. One scope opens a
                    // list; the body is a statement list, possibly empty.
                    if keyword.trim().is_empty() {
                        return Err("a scope needs its keyword".to_string());
                    }
                    if bindings.is_empty() {
                        return Err("a scope needs a resource".to_string());
                    }
                    for (resource, binder) in bindings {
                        if !crate::code_source::is_expression(resource) {
                            return Err(format!("`{resource}` is not a scoped resource"));
                        }
                        // A scope may name its lifetime or only open it. A
                        // binder is a binding pattern (tuple/list) or a place
                        // (field/index), not only a plain name: Python unpacks
                        // a manager into either.
                        if !binder.is_empty()
                            && !crate::spec::is_binder_pattern(binder)
                            && !crate::spec::is_target_pattern(binder)
                            && !place(binder)
                        {
                            return Err(format!("`{binder}` is not a scoped binding"));
                        }
                    }
                    for stmt in body {
                        Block {
                            stmts: vec![stmt.clone()],
                            tail: None,
                        }
                        .validate()?;
                    }
                }
                Stmt::Try {
                    attempt,
                    handlers,
                    success,
                    finally,
                } => {
                    // A recovery needs a handler or a closing block; each
                    // caught type is a code span, and every body is a
                    // statement list that may be empty.
                    if handlers.is_empty() && finally.is_none() {
                        return Err("a `try` needs a handler or a `finally`".to_string());
                    }
                    for (error, _) in handlers {
                        if !crate::code_source::is_expression(error) {
                            return Err(format!("`{error}` is not a caught error type"));
                        }
                    }
                    // A success arm runs when the attempt raised nothing: it
                    // needs the handler that decides what raising means.
                    if success.is_some() && handlers.is_empty() {
                        return Err("a `try` success arm needs a caught error type".to_string());
                    }
                    for stmt in attempt
                        .iter()
                        .chain(handlers.iter().flat_map(|(_, body)| body))
                        .chain(success.iter().flatten())
                        .chain(finally.iter().flatten())
                    {
                        Block {
                            stmts: vec![stmt.clone()],
                            tail: None,
                        }
                        .validate()?;
                    }
                }
                Stmt::When {
                    cond,
                    then,
                    otherwise,
                    ..
                } => {
                    // An arm with no statements is a reachable no-op: the
                    // condition runs and the block does nothing. The source may
                    // keep a comment inside it, so it is a step, not a
                    // malformed block. Only the condition is required.
                    if cond.trim().is_empty() {
                        return Err("a guarded block needs a condition".to_string());
                    }
                    for stmt in then.iter().chain(otherwise) {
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
                    ..
                } => {
                    if matches!(
                        *op,
                        StateRelation::Set
                            | StateRelation::Add
                            | StateRelation::Subtract
                            | StateRelation::Multiply
                            | StateRelation::Divide
                            | StateRelation::AppendText
                    ) {
                        // `x = v` and `x += v` both write a place; `obj.field`
                        // and `xs[i]` are places just as a name is.
                        if !place(collection) {
                            return Err("an assignment needs a place".to_string());
                        }
                    } else if !place(collection) {
                        // A collection may be a field path (`this.items`).
                        // The refusal names the target it could not place.
                        return Err(format!(
                            "a mutation needs a collection place: `{collection}`"
                        ));
                    }
                    match (op, value) {
                        (StateRelation::InsertFront | StateRelation::Append, Some(value))
                            if !value.is_value() =>
                        {
                            return Err(format!("`{}` is not one inserted value", value.text()));
                        }
                        (StateRelation::InsertFront | StateRelation::Append, Some(_)) => {}
                        (StateRelation::InsertFront | StateRelation::Append, None) => {
                            return Err("an insert needs one value".to_string());
                        }
                        (StateRelation::DropLast | StateRelation::DropFirst, Some(_)) => {
                            return Err("a drop takes no value".to_string());
                        }
                        (StateRelation::DropLast | StateRelation::DropFirst, None) => {}
                        (
                            StateRelation::Set
                            | StateRelation::Add
                            | StateRelation::Subtract
                            | StateRelation::Multiply
                            | StateRelation::Divide,
                            Some(value),
                        ) if !value.is_value() => {
                            // An implicit tuple is one value: `a = b, c` is the
                            // assignment twin of `return b, c`, which the return
                            // law already accepts.
                            return Err(format!("`{}` is not one assigned value", value.text()));
                        }
                        (
                            StateRelation::Set
                            | StateRelation::Add
                            | StateRelation::Subtract
                            | StateRelation::Multiply
                            | StateRelation::Divide,
                            Some(_),
                        ) => {}
                        (
                            StateRelation::Set
                            | StateRelation::Add
                            | StateRelation::Subtract
                            | StateRelation::Multiply
                            | StateRelation::Divide,
                            None,
                        ) => {
                            return Err("an assignment needs a value".to_string());
                        }
                        (StateRelation::AppendText, Some(value)) if !value.is_value() => {
                            return Err(format!("`{}` is not one appended value", value.text()));
                        }
                        (StateRelation::AppendText, Some(_)) => {}
                        (StateRelation::AppendText, None) => {
                            return Err("a text append needs a value".to_string());
                        }
                    }
                    if let Some(guard) = guard
                        && !identifier(&guard.text)
                        && !crate::code_source::is_expression(&guard.text)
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
        Some(Tail::Value(Expr::Text(text) | Expr::Code(text))) => Ok(text.clone()),
        _ => Err("a branch arm is a quoted value".to_string()),
    }
}

fn stmt_of_step(step: &StateStep) -> Stmt {
    Stmt::Mutate {
        collection: step.collection.clone(),
        op: step.relation,
        terminator: Terminator::Terminated,
        value: (!step.value.is_empty()).then(|| {
            if step.code {
                Expr::Code(step.value.clone())
            } else {
                Expr::Text(step.value.clone())
            }
        }),
        guard: step.guard.as_ref().map(|guard| Cond {
            text: guard.subject.clone(),
            negated: guard.negated,
            braced: guard.braced,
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
            ..
        } => Ok(StateStep {
            collection: collection.clone(),
            relation: *op,
            value: match value {
                Some(Expr::Text(text) | Expr::Code(text)) => text.clone(),
                _ => String::new(),
            },
            code: matches!(value, Some(Expr::Code(_))),
            guard: guard.as_ref().map(|guard| StateGuard {
                subject: guard.text.clone(),
                negated: guard.negated,
                braced: guard.braced,
            }),
        }),
        Stmt::Let { .. } => Err("a state body carries mutations only".to_string()),
        Stmt::Loop { .. }
        | Stmt::While { .. }
        | Stmt::With { .. }
        | Stmt::Try { .. }
        | Stmt::When { .. }
        | Stmt::Fold { .. }
        | Stmt::Store { .. }
        | Stmt::ReturnIf { .. }
        | Stmt::Return { .. }
        | Stmt::Match { .. } => Err("a statement block has no state-step inverse".to_string()),
    }
}

/// A place: a name, a deref, a field path, or an index chain — the target of
/// an assignment. A call or a binary expression is not a place.
pub fn place(text: &str) -> bool {
    let text = text.trim();
    if text.is_empty() || !crate::code_source::is_expression(text) {
        return false;
    }
    let rest = text.strip_prefix('*').map(str::trim_start).unwrap_or(text);
    let head_end = rest.find(['.', '[']).unwrap_or(rest.len());
    if !identifier(rest[..head_end].trim()) {
        return false;
    }
    let mut depth = 0i32;
    for ch in rest[head_end..].chars() {
        match ch {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ if depth > 0 => {}
            '.' | '_' => {}
            ch if ch.is_ascii_alphanumeric() => {}
            _ => return false,
        }
    }
    depth == 0
}

pub fn identifier(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && text
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// The Rust spelling of the shared block statements, one level per `indent`.
/// A statement whose body is a block: no trailing `;` is required.
/// `a = a + b` → `a += b`. This is the older spelling normaliser; it is no
/// longer the writer's law, because a compound update has its own relation and
/// the sentence carries the operator. It stays for callers that ask what a
/// source's equivalent compound spelling would be.
/// Returns the value when `value.split_once(" = ").is_some() && rest.split_once(' ').is_some() && !(left.is_empty() || !crate::block::place(left)) && !(tail.is_empty())`, or `None` otherwise.
pub fn compound_update(value: &str) -> Option<String> {
    let value = value.trim_end_matches(';').trim();
    let (left, right) = value.split_once(" = ")?;
    let left = left.trim();
    if left.is_empty() || !crate::block::place(left) {
        return None;
    }
    let rest = right.trim().strip_prefix(left)?.trim_start();
    let (op, tail) = rest.split_once(' ')?;
    let op = match op {
        "+" => "+=",
        "-" => "-=",
        "*" => "*=",
        "/" => "/=",
        "%" => "%=",
        "^" => "^=",
        "&" => "&=",
        "|" => "|=",
        "<<" => "<<=",
        ">>" => ">>=",
        _ => return None,
    };
    let tail = tail.trim();
    if tail.is_empty() {
        return None;
    }
    Some(format!("{left} {op} {tail}"))
}

/// Whether a statement opens with a control keyword: if, for, while, switch
/// and try name statements, never values.
pub(crate) fn control_head(text: &str) -> bool {
    let text = text.trim_start();
    if text.starts_with('\'')
        && let Some((_, after)) = text.split_once(": ")
        && ["for ", "while ", "loop"]
            .iter()
            .any(|cue| after.starts_with(cue))
    {
        return true;
    }
    [
        "if ", "if(", "match ", "match(", "while ", "while(", "loop", "for ", "for(", "unsafe",
        "switch ", "switch(", "try ", "try{", "else ", "do ",
    ]
    .iter()
    .any(|cue| text.starts_with(cue))
}

/// A statement whose body is a block: it needs no semicolon of its own.
pub fn block_statement(text: &str) -> bool {
    let text = text.trim();
    (control_head(text) || text.starts_with('{')) && text.ends_with('}')
}

/// An expression block used as a statement: `unsafe { … };`, `const { … };`,
/// `async { … };`, `async move { … };`. A control block (`if`, `for`, …) needs
/// no terminator and the source usually omits it; an expression block's `;` is
/// part of its spelling and is kept.
pub fn expression_block(text: &str) -> bool {
    let text = text.trim();
    if !text.ends_with('}') {
        return false;
    }
    let head = text.trim_start();
    ["unsafe", "const", "async"].iter().any(|cue| {
        head.strip_prefix(cue).is_some_and(|rest| {
            let rest = rest.trim_start();
            rest.starts_with('{')
                || rest
                    .strip_prefix("move")
                    .is_some_and(|tail| tail.trim_start().starts_with('{'))
        })
    })
}

/// A byte that continues an identifier: alphanumeric or underscore.
pub(crate) fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Whether name occurs in text as a whole identifier word.
pub(crate) fn mentions_word(text: &str, name: &str) -> bool {
    text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .any(|word| word == name)
}

/// Collapse every run of whitespace to one space. The one definition
/// lives in `plugin-api` (decision 0204); this re-export keeps the
/// engine-internal callers unchanged.
pub(crate) use plugin_api::collapse_whitespace;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::project_prose;

    fn block_of(prose: &str) -> Block {
        let spec = project_prose("t", prose).expect("spec");
        Block::from_spec(&spec).expect("block")
    }

    /// Differential witness (mutation m09): a leading underscore is a valid
    /// identifier start; `alphabetic && != '_'` rejects these while accepting
    /// ordinary names, so a scope without this case cannot tell them apart.
    #[test]
    fn identifier_accepts_a_leading_underscore() {
        assert!(super::identifier("_x"));
        assert!(super::identifier("_"));
        assert!(super::identifier("x_1"));
        assert!(!super::identifier("9x"));
        assert!(!super::identifier(""));
        assert!(!super::identifier("x-y"));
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
    fn a_quoted_word_operator_is_one_value() {
        // A value the sentence quoted is code by provenance: the marker rule
        // (`and`/`or` need a code marker on an operand) is not asked of it.
        let prose = "`f` sets `cls_` to `cls or model`; returns `cls_`.";
        let spec = project_prose("t", prose).expect("spec");
        let block = Block::from_spec(&spec).expect("quoted value");
        let value = block
            .stmts
            .iter()
            .find_map(|stmt| match stmt {
                Stmt::Mutate {
                    op: StateRelation::Set,
                    value,
                    ..
                } => Some(value.clone().expect("one value")),
                _ => None,
            })
            .expect("a set");
        assert_eq!(value, Expr::Code("cls or model".to_string()));
        block.to_body().expect("body");
        // A prose phrase an author left unquoted is still not a value.
        let prose = project_prose("t", "`f` binds `x` to a binding and tail.").expect("spec");
        let err = Block::from_spec(&prose).unwrap_err();
        assert!(err.contains("not an expression"), "{err}");
        // A quoted span is one expression, not a licence: a statement refuses.
        let prose = project_prose("t", "`f` binds `x` to `a; b`; returns `x`.").expect("spec");
        let err = Block::from_spec(&prose).unwrap_err();
        assert!(err.contains("not an expression"), "{err}");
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
        // The loop is a block statement; its guarded push is inside it.
        let (pattern, iter, body) = block
            .stmts
            .iter()
            .find_map(|stmt| match stmt {
                Stmt::Loop {
                    pattern,
                    iter,
                    body,
                    completion: None,
                    ..
                } => Some((pattern, iter, body)),
                _ => None,
            })
            .expect("a loop statement");
        assert_eq!(pattern, "i");
        assert_eq!(iter, "1..=3");
        assert!(matches!(body[0], Stmt::When { .. }));
        // It lowers to a statement sequence: the loop is a block statement.
        let body = block.to_body().expect("sequence");
        assert!(matches!(body, Body::Sequence { .. }), "{body:?}");
    }

    #[test]
    fn an_invalid_block_refuses_by_name() {
        // An empty body is legal (`does nothing`); a binding without a
        // declaration is not.
        let unbound = Block {
            stmts: vec![Stmt::Let {
                decl: String::new(),
                value: Expr::Text("0".to_string()),
                terminator: Terminator::Terminated,
            }],
            tail: None,
        };
        assert!(unbound.validate().unwrap_err().contains("declaration"));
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
                terminator: Terminator::Terminated,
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
                        braced: true,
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
    fn a_try_recovery_round_trips_its_statement_bodies() {
        let prose = "`parse_int` try [sets `value` to `int(text)`] except `ValueError` [sets `value` to `0`]; returns `value`.";
        let spec = project_prose("t", prose).expect("spec");
        let old = crate::synth_body::body_from_spec(&spec).expect("body");
        let block = Block::from_spec(&spec).expect("block");
        block.validate().expect("valid");
        match block.stmts.as_slice() {
            [
                Stmt::Try {
                    attempt,
                    handlers,
                    success,
                    finally,
                },
            ] => {
                assert_eq!(handlers.len(), 1);
                assert_eq!(handlers[0].0, "ValueError");
                assert!(success.is_none());
                assert_eq!(attempt.len(), 1);
                assert_eq!(handlers[0].1.len(), 1);
                assert!(finally.is_none());
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(block.to_body().expect("inverse"), old);
    }

    #[test]
    fn a_try_without_a_code_error_refuses_by_name() {
        let broken = Block {
            stmts: vec![Stmt::Try {
                attempt: Vec::new(),
                handlers: vec![("ValueError(".to_string(), Vec::new())],
                success: None,
                finally: None,
            }],
            tail: None,
        };
        assert!(broken.validate().unwrap_err().contains("caught error type"));
    }

    #[test]
    fn a_scope_carries_one_binding_list() {
        // One scope opens several managers; each resource is code and each
        // binder a name. The body may be empty.
        let block = Block {
            stmts: vec![Stmt::With {
                keyword: "with".to_string(),
                bindings: vec![
                    ("open(a)".to_string(), "left".to_string()),
                    ("open(b)".to_string(), "right".to_string()),
                ],
                body: Vec::new(),
            }],
            tail: None,
        };
        block.validate().expect("a scope with two bindings");
        let body = block.to_body().expect("sequence");
        assert!(matches!(body, Body::Sequence { .. }), "{body:?}");
        // A binder is a binding pattern or a place, not only a name: Python
        // unpacks a manager into a tuple and binds a field.
        for binder in ["(left, right)", "[left, right]", "self.slot", "items[0]"] {
            Block {
                stmts: vec![Stmt::With {
                    keyword: "with".to_string(),
                    bindings: vec![("open(a)".to_string(), binder.to_string())],
                    body: Vec::new(),
                }],
                tail: None,
            }
            .validate()
            .unwrap_or_else(|error| panic!("`{binder}` should bind: {error}"));
        }
        let broken = Block {
            stmts: vec![Stmt::With {
                keyword: "with".to_string(),
                bindings: vec![("open(a)".to_string(), "left right".to_string())],
                body: Vec::new(),
            }],
            tail: None,
        };
        assert!(broken.validate().unwrap_err().contains("scoped binding"));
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

#[cfg(test)]
mod generated_witness_is_ident_byte {
    use super::is_ident_byte;

    // Generated by scripts/witness_gen.py — do not edit; regenerate.
    #[test]
    fn is_ident_byte_matches_the_grid() {
        for (byte, want) in [
            (b'a', true),
            (b'Z', true),
            (b'0', true),
            (b'_', true),
            (b'-', false),
            (b' ', false),
            (b'.', false),
            (0xFF, false),
            (b'\n', false),
            (b'x', true),
        ] {
            assert_eq!(is_ident_byte(byte), want, "{byte:?}");
        }
    }
}
