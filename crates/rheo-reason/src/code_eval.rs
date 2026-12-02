//! A small exact evaluator for contract-corpus function bodies.
//!
//! The subset is deliberately narrow: string, char, list, integer, and boolean
//! values; `let`, `if/else`, `return`, and a tail expression; method chains
//! over a closed set; closures in `map`/`filter`; `matches!` over chars; and a
//! `format!` with named or positional placeholders. Anything else refuses with
//! a named reason. The trace of bindings is the proof the contract cites.
//! The **Rust adapter** of the effect law: a body compiles to an effect
//! trace of values and bindings. The value model (string, char, list, int,
//! bool, option) and the trace are language-neutral; the syntax parsed here is
//! Rust. A second language supplies its own adapter over the same trace.
//!

use std::collections::BTreeMap;

use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Str(String),
    Char(char),
    List(Vec<Value>),
    Int(i64),
    Bool(bool),
    Some(Box<Value>),
    None,
    /// A struct value with fields declared by use; the engine has no schema.
    Struct {
        name: String,
        fields: BTreeMap<String, Value>,
    },
    /// A unit enum variant (`Formality::Thanks`); matched by path, not value.
    Enum(String),
    /// A tuple value `(a, b)`.
    Tuple(Vec<Value>),
}

impl Value {
    pub fn display(&self) -> String {
        match self {
            Value::Str(text) => text.clone(),
            Value::Char(ch) => ch.to_string(),
            Value::Int(value) => value.to_string(),
            Value::Bool(value) => value.to_string(),
            Value::List(items) => items.iter().map(Value::display).collect(),
            Value::Some(value) => value.display(),
            Value::None => String::new(),
            Value::Struct { name, fields } => {
                let body = fields
                    .iter()
                    .map(|(field, value)| format!("{field}: {}", value.display()))
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{name} {{ {body} }}")
            }
            Value::Enum(name) => name.clone(),
            Value::Tuple(values) => format!(
                "({})",
                values
                    .iter()
                    .map(Value::display)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    fn as_str(&self) -> Result<&str, String> {
        match self {
            Value::Str(text) => Ok(text),
            _ => Err("expected a string".to_string()),
        }
    }

    fn as_list(&self) -> Result<&[Value], String> {
        match self {
            Value::List(items) => Ok(items),
            _ => Err("expected a list".to_string()),
        }
    }

    fn as_int(&self) -> Result<i64, String> {
        match self {
            Value::Int(value) => Ok(*value),
            _ => Err("expected an integer".to_string()),
        }
    }
}

/// A callee the evaluator may inline: parameter names and body text.
#[derive(Clone, Debug)]
pub struct FnDef {
    pub params: Vec<String>,
    pub body: String,
}

/// One binding in the trace: the line in the body, the name, the value.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub line: usize,
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub value: Value,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Ident(String),
    Int(i64),
    Str(String),
    Char(char),
    Punct(&'static str),
}

#[derive(Debug, Clone)]
enum Pattern {
    Lit(Value),
    Wildcard,
    Some(String),
    None,
    Tuple(Vec<Pattern>),
}

fn pattern_matches(pattern: &Pattern, value: &Value) -> bool {
    match pattern {
        Pattern::Wildcard => true,
        Pattern::Lit(literal) => literal == value,
        Pattern::None => matches!(value, Value::None),
        Pattern::Tuple(patterns) => match value {
            Value::Tuple(values) => {
                patterns.len() == values.len()
                    && patterns
                        .iter()
                        .zip(values)
                        .all(|(pattern, value)| pattern_matches(pattern, value))
            }
            _ => false,
        },
        Pattern::Some(_) => false,
    }
}

#[derive(Debug)]
enum Expr {
    Lit(Value),
    Match {
        value: Box<Expr>,
        arms: Vec<(Pattern, Expr)>,
    },
    Call {
        name: String,
        args: Vec<Expr>,
    },
    Vec(Vec<Expr>),
    Tuple(Vec<Expr>),
    Range {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
    },
    Index {
        base: Box<Expr>,
        index: Box<Expr>,
    },
    Var(String),
    Method {
        receiver: Box<Expr>,
        name: String,
        args: Vec<Expr>,
    },
    Closure {
        params: Vec<String>,
        body: Box<Expr>,
    },
    Format {
        template: String,
        args: Vec<Expr>,
    },
    Matches {
        value: Box<Expr>,
        chars: Vec<char>,
    },
    Binary {
        op: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Unary {
        op: String,
        value: Box<Expr>,
    },
    If {
        cond: Box<Expr>,
        then: Vec<Stmt>,
        otherwise: Vec<Stmt>,
    },
    Field {
        base: Box<Expr>,
        field: String,
    },
    Struct {
        name: String,
        fields: Vec<(String, Expr)>,
    },
    IfLet {
        value: Box<Expr>,
        binding: Option<String>,
        then: Vec<Stmt>,
        otherwise: Vec<Stmt>,
    },
}

#[derive(Debug)]
enum Stmt {
    Let {
        line: usize,
        name: String,
        value: Expr,
    },
    Assign {
        name: String,
        op: String,
        value: Expr,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    For {
        name: String,
        iter: Expr,
        body: Vec<Stmt>,
    },
    LetSome {
        line: usize,
        name: String,
        value: Expr,
        otherwise: Vec<Stmt>,
    },
    Continue,
    Break,
    Return(Expr),
    Expr(Expr),
    Tail(Expr),
}

struct Parser {
    tokens: Vec<(usize, Token)>,
    pos: usize,
    /// An `if` condition or `match` scrutinee: `Name {` is a block, not a
    /// struct literal, so the literal needs parentheses.
    no_struct: bool,
}

impl Parser {
    fn peek(&self) -> Option<&(usize, Token)> {
        self.tokens.get(self.pos)
    }

    fn line(&self) -> usize {
        self.peek().map(|(line, _)| *line).unwrap_or(0)
    }

    fn eat_punct(&mut self, punct: &str) -> bool {
        if matches!(self.peek(), Some((_, Token::Punct(found))) if *found == punct) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_ident(&mut self, ident: &str) -> bool {
        if matches!(self.peek(), Some((_, Token::Ident(found))) if found == ident) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_punct(&mut self, punct: &str) -> Result<(), String> {
        if self.eat_punct(punct) {
            Ok(())
        } else {
            Err(format!("expected `{punct}`"))
        }
    }

    fn ident(&mut self) -> Result<String, String> {
        match self.tokens.get(self.pos) {
            Some((_, Token::Ident(name))) => {
                let name = name.clone();
                self.pos += 1;
                Ok(name)
            }
            _ => Err("expected an identifier".to_string()),
        }
    }

    fn parse_body(&mut self) -> Result<Vec<Stmt>, String> {
        let mut out = Vec::new();
        while self.peek().is_some() && !matches!(self.peek(), Some((_, Token::Punct("}")))) {
            if self.eat_punct(";") {
                continue;
            }
            let stmt = self.parse_stmt()?;
            let is_tail = matches!(stmt, Stmt::Tail(_));
            out.push(stmt);
            if is_tail {
                break;
            }
        }
        Ok(out)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        let line = self.line();
        if self.eat_ident("let") {
            self.eat_ident("mut");
            // `let Some(name) = <expr> else { … };`
            if matches!(self.peek(), Some((_, Token::Ident(found))) if found == "Some") {
                self.pos += 1;
                self.expect_punct("(")?;
                let name = self.ident()?;
                self.expect_punct(")")?;
                self.expect_punct("=")?;
                let value = self.parse_expr()?;
                if !self.eat_ident("else") {
                    return Err("expected `else` in a let-else".to_string());
                }
                let otherwise = self.parse_block()?;
                self.expect_punct(";")?;
                return Ok(Stmt::LetSome {
                    line,
                    name,
                    value,
                    otherwise,
                });
            }
            let name = self.ident()?;
            if self.eat_punct(":") {
                // Skip a type annotation up to `=`.
                while self.peek().is_some() && !matches!(self.peek(), Some((_, Token::Punct("="))))
                {
                    self.pos += 1;
                }
            }
            self.expect_punct("=")?;
            let value = self.parse_expr()?;
            self.expect_punct(";")?;
            return Ok(Stmt::Let { line, name, value });
        }
        if self.eat_ident("return") {
            let value = self.parse_expr()?;
            self.expect_punct(";")?;
            return Ok(Stmt::Return(value));
        }
        if self.eat_ident("while") {
            let cond = self.condition_expr()?;
            let body = self.parse_block()?;
            return Ok(Stmt::While { cond, body });
        }
        if self.eat_ident("for") {
            let name = self.ident()?;
            if !self.eat_ident("in") {
                return Err("expected `in` after the for binding".to_string());
            }
            let iter = self.condition_expr()?;
            let body = self.parse_block()?;
            return Ok(Stmt::For { name, iter, body });
        }
        if self.eat_ident("continue") {
            self.expect_punct(";")?;
            return Ok(Stmt::Continue);
        }
        if self.eat_ident("break") {
            self.expect_punct(";")?;
            return Ok(Stmt::Break);
        }
        let expr = self.parse_expr()?;
        if let Expr::Var(name) = &expr {
            let op = match self.peek() {
                Some((_, Token::Punct(found))) if matches!(*found, "=" | "+=" | "-=") => {
                    Some((*found).to_string())
                }
                _ => None,
            };
            if let Some(op) = op {
                self.pos += 1;
                let value = self.parse_expr()?;
                self.expect_punct(";")?;
                return Ok(Stmt::Assign {
                    name: name.clone(),
                    op,
                    value,
                });
            }
        }
        if self.eat_punct(";") {
            return Ok(Stmt::Expr(expr));
        }
        // `if … { … }` need not end with `;`; it is the tail only when the
        // block closes next.
        if self.peek().is_none() || matches!(self.peek(), Some((_, Token::Punct("}")))) {
            return Ok(Stmt::Tail(expr));
        }
        Ok(Stmt::Expr(expr))
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_binary(0)
    }

    fn parse_binary(&mut self, level: usize) -> Result<Expr, String> {
        const LEVELS: [&[&str]; 5] = [
            &["||"],
            &["&&"],
            &["==", "!=", "<=", ">=", "<", ">"],
            &["+", "-"],
            &["*", "/", "%"],
        ];
        if level == LEVELS.len() {
            return self.parse_unary();
        }
        let mut left = self.parse_binary(level + 1)?;
        loop {
            let op = match self.peek() {
                Some((_, Token::Punct(found))) if LEVELS[level].contains(found) => {
                    (*found).to_string()
                }
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_binary(level + 1)?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if self.eat_punct("!") {
            let value = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: "!".to_string(),
                value: Box::new(value),
            });
        }
        if self.eat_punct("-") {
            let value = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: "-".to_string(),
                value: Box::new(value),
            });
        }
        // A deref of an owned value is the value: closures in `map`/`filter`
        // receive values, while the Rust source writes `*x`.
        if self.eat_punct("*") {
            let value = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: "*".to_string(),
                value: Box::new(value),
            });
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;
        loop {
            if self.eat_punct(".") {
                let name = self.ident()?;
                if !self.eat_punct("(") {
                    expr = Expr::Field {
                        base: Box::new(expr),
                        field: name,
                    };
                    continue;
                }
                let mut args = Vec::new();
                while !self.eat_punct(")") {
                    args.push(self.parse_expr()?);
                    if !self.eat_punct(",") {
                        self.expect_punct(")")?;
                        break;
                    }
                }
                expr = Expr::Method {
                    receiver: Box::new(expr),
                    name,
                    args,
                };
                continue;
            }
            if self.eat_punct("[") {
                let index = self.parse_index()?;
                self.expect_punct("]")?;
                expr = Expr::Index {
                    base: Box::new(expr),
                    index: Box::new(index),
                };
                continue;
            }
            break;
        }
        Ok(expr)
    }

    /// An index or a half-open range `[..b]`, `[a..]`, `[a..b]`.
    fn parse_index(&mut self) -> Result<Expr, String> {
        if self.eat_punct("..") {
            let end = self.index_bound()?;
            return Ok(Expr::Range { start: None, end });
        }
        let start = self.parse_expr()?;
        if self.eat_punct("..") {
            let end = self.index_bound()?;
            return Ok(Expr::Range {
                start: Some(Box::new(start)),
                end,
            });
        }
        Ok(start)
    }

    fn index_bound(&mut self) -> Result<Option<Box<Expr>>, String> {
        if matches!(self.peek(), Some((_, Token::Punct("]")))) {
            return Ok(None);
        }
        Ok(Some(Box::new(self.parse_expr()?)))
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        match self.tokens.get(self.pos).cloned() {
            Some((_, Token::Int(value))) => {
                self.pos += 1;
                Ok(Expr::Lit(Value::Int(value)))
            }
            Some((_, Token::Str(text))) => {
                self.pos += 1;
                Ok(Expr::Lit(Value::Str(text)))
            }
            Some((_, Token::Char(ch))) => {
                self.pos += 1;
                Ok(Expr::Lit(Value::Char(ch)))
            }
            Some((_, Token::Ident(name))) => {
                self.pos += 1;
                match name.as_str() {
                    "true" => Ok(Expr::Lit(Value::Bool(true))),
                    "false" => Ok(Expr::Lit(Value::Bool(false))),
                    "None" => Ok(Expr::Lit(Value::None)),
                    "if" => self.parse_if(),
                    "match" => self.parse_match(),
                    "format" => self.parse_format(),
                    "matches" => self.parse_matches(),
                    "vec" => self.parse_vec(),
                    _ => {
                        if self.eat_punct("::") {
                            let method = self.ident()?;
                            self.expect_punct("(")?;
                            let mut args = Vec::new();
                            while !self.eat_punct(")") {
                                args.push(self.parse_expr()?);
                                if !self.eat_punct(",") {
                                    self.expect_punct(")")?;
                                    break;
                                }
                            }
                            return Ok(Expr::Call {
                                name: format!("{name}::{method}"),
                                args,
                            });
                        }
                        if self.eat_punct("(") {
                            let mut args = Vec::new();
                            while !self.eat_punct(")") {
                                args.push(self.parse_expr()?);
                                if !self.eat_punct(",") {
                                    self.expect_punct(")")?;
                                    break;
                                }
                            }
                            Ok(Expr::Call { name, args })
                        } else if !self.no_struct
                            && matches!(self.peek(), Some((_, Token::Punct("{"))))
                        {
                            self.parse_struct_literal(name)
                        } else {
                            Ok(Expr::Var(name))
                        }
                    }
                }
            }
            Some((_, Token::Punct("("))) => {
                self.pos += 1;
                if self.eat_punct(")") {
                    return Ok(Expr::Tuple(Vec::new()));
                }
                let mut items = vec![self.parse_expr()?];
                while self.eat_punct(",") {
                    if self.eat_punct(")") {
                        return Ok(Expr::Tuple(items));
                    }
                    items.push(self.parse_expr()?);
                }
                self.expect_punct(")")?;
                if items.len() == 1 {
                    Ok(items.pop().expect("one item"))
                } else {
                    Ok(Expr::Tuple(items))
                }
            }
            Some((_, Token::Punct("["))) => {
                self.pos += 1;
                let mut items = Vec::new();
                while !self.eat_punct("]") {
                    items.push(self.parse_expr()?);
                    if !self.eat_punct(",") {
                        self.expect_punct("]")?;
                        break;
                    }
                }
                Ok(Expr::Vec(items))
            }
            Some((_, Token::Punct("|"))) => self.parse_closure(),
            Some((_, Token::Punct("{"))) => {
                self.pos += 1;
                let body = self.parse_body()?;
                self.expect_punct("}")?;
                Ok(Expr::If {
                    cond: Box::new(Expr::Lit(Value::Bool(true))),
                    then: body,
                    otherwise: Vec::new(),
                })
            }
            other => Err(format!("unsupported expression: {other:?}")),
        }
    }

    fn parse_closure(&mut self) -> Result<Expr, String> {
        self.expect_punct("|")?;
        let mut params = Vec::new();
        while !self.eat_punct("|") {
            params.push(self.ident()?);
            if !self.eat_punct(",") {
                self.expect_punct("|")?;
                break;
            }
        }
        let body = if self.eat_punct("{") {
            let body = self.parse_body()?;
            self.expect_punct("}")?;
            Expr::If {
                cond: Box::new(Expr::Lit(Value::Bool(true))),
                then: body,
                otherwise: Vec::new(),
            }
        } else {
            self.parse_expr()?
        };
        Ok(Expr::Closure {
            params,
            body: Box::new(body),
        })
    }

    fn parse_if(&mut self) -> Result<Expr, String> {
        if self.eat_ident("let") {
            let binding = self.option_pattern()?;
            self.expect_punct("=")?;
            let value = self.condition_expr()?;
            let then = self.parse_block()?;
            let otherwise = if self.eat_ident("else") {
                self.parse_block()?
            } else {
                Vec::new()
            };
            return Ok(Expr::IfLet {
                value: Box::new(value),
                binding,
                then,
                otherwise,
            });
        }
        let cond = self.condition_expr()?;
        let then = self.parse_block()?;
        let otherwise = if self.eat_ident("else") {
            self.parse_block()?
        } else {
            Vec::new()
        };
        Ok(Expr::If {
            cond: Box::new(cond),
            then,
            otherwise,
        })
    }

    /// A condition or scrutinee: `Name {` starts a block, not a struct literal.
    fn condition_expr(&mut self) -> Result<Expr, String> {
        let no_struct = std::mem::replace(&mut self.no_struct, true);
        let expr = self.parse_expr();
        self.no_struct = no_struct;
        expr
    }

    /// `Some(x)` or `None`.
    fn option_pattern(&mut self) -> Result<Option<String>, String> {
        let name = self.ident()?;
        match name.as_str() {
            "Some" => {
                self.expect_punct("(")?;
                let binding = self.ident()?;
                self.expect_punct(")")?;
                Ok(Some(binding))
            }
            "None" => Ok(None),
            other => Err(format!("if let pattern `{other}` is not Some/None")),
        }
    }

    fn parse_struct_literal(&mut self, name: String) -> Result<Expr, String> {
        self.expect_punct("{")?;
        let mut fields = Vec::new();
        while !self.eat_punct("}") {
            let field = self.ident()?;
            self.expect_punct(":")?;
            let value = self.parse_expr()?;
            fields.push((field, value));
            if !self.eat_punct(",") {
                self.expect_punct("}")?;
                break;
            }
        }
        Ok(Expr::Struct { name, fields })
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect_punct("{")?;
        let body = self.parse_body()?;
        self.expect_punct("}")?;
        Ok(body)
    }

    fn parse_match(&mut self) -> Result<Expr, String> {
        let value = self.condition_expr()?;
        self.expect_punct("{")?;
        let mut arms = Vec::new();
        loop {
            if self.eat_punct("}") {
                break;
            }
            let pattern = self.parse_pattern()?;
            self.expect_punct("=>")?;
            let body = self.parse_expr()?;
            arms.push((pattern, body));
            if !self.eat_punct(",") && !matches!(self.peek(), Some((_, Token::Punct("}")))) {
                return Err("expected `,` or `}` in match".to_string());
            }
        }
        Ok(Expr::Match {
            value: Box::new(value),
            arms,
        })
    }

    fn parse_pattern(&mut self) -> Result<Pattern, String> {
        match self.tokens.get(self.pos).cloned() {
            Some((_, Token::Int(number))) => {
                self.pos += 1;
                Ok(Pattern::Lit(Value::Int(number)))
            }
            Some((_, Token::Char(ch))) => {
                self.pos += 1;
                Ok(Pattern::Lit(Value::Char(ch)))
            }
            Some((_, Token::Str(text))) => {
                self.pos += 1;
                Ok(Pattern::Lit(Value::Str(text)))
            }
            Some((_, Token::Ident(name))) if name == "_" => {
                self.pos += 1;
                Ok(Pattern::Wildcard)
            }
            Some((_, Token::Ident(name))) if name == "Some" => {
                self.pos += 1;
                self.expect_punct("(")?;
                let binding = self.ident()?;
                self.expect_punct(")")?;
                Ok(Pattern::Some(binding))
            }
            Some((_, Token::Ident(name))) if name == "None" => {
                self.pos += 1;
                Ok(Pattern::None)
            }
            Some((_, Token::Ident(name))) if name == "true" || name == "false" => {
                self.pos += 1;
                Ok(Pattern::Lit(Value::Bool(name == "true")))
            }
            Some((_, Token::Ident(name))) => {
                self.pos += 1;
                self.expect_punct("::")?;
                let variant = self.ident()?;
                Ok(Pattern::Lit(Value::Enum(format!("{name}::{variant}"))))
            }
            Some((_, Token::Punct("("))) => {
                self.pos += 1;
                let mut items = Vec::new();
                while !self.eat_punct(")") {
                    items.push(self.parse_pattern()?);
                    if !self.eat_punct(",") {
                        self.expect_punct(")")?;
                        break;
                    }
                }
                Ok(Pattern::Tuple(items))
            }
            other => Err(format!("unsupported match pattern: {other:?}")),
        }
    }

    fn parse_vec(&mut self) -> Result<Expr, String> {
        self.expect_punct("!")?;
        self.expect_punct("[")?;
        let mut items = Vec::new();
        while !self.eat_punct("]") {
            items.push(self.parse_expr()?);
            if !self.eat_punct(",") {
                self.expect_punct("]")?;
                break;
            }
        }
        Ok(Expr::Vec(items))
    }

    fn parse_format(&mut self) -> Result<Expr, String> {
        self.expect_punct("!")?;
        self.expect_punct("(")?;
        let template = match self.tokens.get(self.pos).cloned() {
            Some((_, Token::Str(text))) => {
                self.pos += 1;
                text
            }
            _ => return Err("format! needs a literal template".to_string()),
        };
        let mut args = Vec::new();
        while self.eat_punct(",") {
            args.push(self.parse_expr()?);
        }
        self.expect_punct(")")?;
        Ok(Expr::Format { template, args })
    }

    fn parse_matches(&mut self) -> Result<Expr, String> {
        self.expect_punct("!")?;
        self.expect_punct("(")?;
        let value = self.parse_expr()?;
        self.expect_punct(",")?;
        let mut chars = Vec::new();
        loop {
            match self.tokens.get(self.pos).cloned() {
                Some((_, Token::Char(ch))) => {
                    self.pos += 1;
                    chars.push(ch);
                }
                _ => return Err("matches! only supports char alternatives".to_string()),
            }
            if !(self.eat_punct("|") || self.eat_punct(",")) {
                break;
            }
        }
        self.expect_punct(")")?;
        Ok(Expr::Matches {
            value: Box::new(value),
            chars,
        })
    }
}

fn lex(body: &str) -> Result<Vec<(usize, Token)>, String> {
    let chars: Vec<char> = body.chars().collect();
    let mut out = Vec::new();
    let mut index = 0usize;
    let mut line = 1usize;
    while index < chars.len() {
        let ch = chars[index];
        if ch == '\n' {
            line += 1;
            index += 1;
            continue;
        }
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        if ch == '/' && chars.get(index + 1) == Some(&'/') {
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            continue;
        }
        if ch == '"' {
            let (text, next) = lex_string(&chars, index + 1)?;
            out.push((line, Token::Str(text)));
            index = next;
            continue;
        }
        if ch == '\'' {
            let (ch, next) = lex_char(&chars, index)?;
            out.push((line, Token::Char(ch)));
            index = next;
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = index;
            while index < chars.len()
                && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
            {
                index += 1;
            }
            let name: String = chars[start..index].iter().collect();
            out.push((line, Token::Ident(name)));
            continue;
        }
        if ch.is_ascii_digit() {
            let start = index;
            while index < chars.len() && chars[index].is_ascii_digit() {
                index += 1;
            }
            if chars.get(index) == Some(&'.') {
                return Err("float literals refuse".to_string());
            }
            let digits: String = chars[start..index].iter().collect();
            let value: i64 = digits.parse().map_err(|_| "bad integer".to_string())?;
            out.push((line, Token::Int(value)));
            continue;
        }
        let two: String = chars[index..(index + 2).min(chars.len())].iter().collect();
        if let Some(punct) = match two.as_str() {
            "::" => Some("::"),
            "==" => Some("=="),
            "!=" => Some("!="),
            "<=" => Some("<="),
            ">=" => Some(">="),
            "&&" => Some("&&"),
            "+=" => Some("+="),
            "-=" => Some("-="),
            "||" => Some("||"),
            "->" => Some("->"),
            "=>" => Some("=>"),
            ".." => Some(".."),
            _ => None,
        } {
            if punct == "::" && chars.get(index + 2) == Some(&'<') {
                index = skip_generics(&chars, index + 2)?;
                continue;
            }
            out.push((line, Token::Punct(punct)));
            index += 2;
            continue;
        }
        let punct = match ch {
            '(' => "(",
            ')' => ")",
            '{' => "{",
            '}' => "}",
            '[' => "[",
            ']' => "]",
            ',' => ",",
            ';' => ";",
            '.' => ".",
            '=' => "=",
            '<' => "<",
            '>' => ">",
            '!' => "!",
            '+' => "+",
            '-' => "-",
            '*' => "*",
            '/' => "/",
            '%' => "%",
            '|' => "|",
            '&' => "&",
            ':' => ":",
            _ => return Err(format!("unsupported character `{ch}`")),
        };
        out.push((line, Token::Punct(punct)));
        index += 1;
    }
    Ok(out)
}

fn skip_generics(chars: &[char], open: usize) -> Result<usize, String> {
    let mut depth = 0usize;
    let mut index = open;
    while index < chars.len() {
        match chars[index] {
            '<' => depth += 1,
            '>' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(index + 1);
                }
            }
            _ => {}
        }
        index += 1;
    }
    Err("unclosed turbofish".to_string())
}

fn lex_string(chars: &[char], mut index: usize) -> Result<(String, usize), String> {
    let mut out = String::new();
    while index < chars.len() {
        match chars[index] {
            '"' => return Ok((out, index + 1)),
            '\\' => {
                index += 1;
                let escaped = *chars.get(index).ok_or("unterminated string")?;
                match escaped {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '\\' => out.push('\\'),
                    '"' => out.push('"'),
                    '\'' => out.push('\''),
                    '0' => out.push('\0'),
                    'u' => {
                        // \u{c}
                        let mut cursor = index + 1;
                        if chars.get(cursor) != Some(&'{') {
                            return Err("expected `{` after \\u".to_string());
                        }
                        cursor += 1;
                        let start = cursor;
                        while chars.get(cursor) != Some(&'}') {
                            cursor += 1;
                        }
                        let digits: String = chars[start..cursor].iter().collect();
                        let value = u32::from_str_radix(digits.trim_start_matches("0x"), 16)
                            .map_err(|_| "bad unicode escape".to_string())?;
                        out.push(char::from_u32(value).ok_or("bad unicode scalar")?);
                        index = cursor + 1;
                        continue;
                    }
                    other => out.push(other),
                }
                index += 1;
            }
            other => {
                out.push(other);
                index += 1;
            }
        }
    }
    Err("unterminated string".to_string())
}

fn lex_char(chars: &[char], start: usize) -> Result<(char, usize), String> {
    let mut index = start + 1;
    if chars.get(index) == Some(&'\\') {
        index += 1;
        let escaped = *chars.get(index).ok_or("unterminated char")?;
        let value = match escaped {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            '\\' => '\\',
            '\'' => '\'',
            '0' => '\0',
            'u' => {
                let mut cursor = index + 1;
                if chars.get(cursor) != Some(&'{') {
                    return Err("expected `{` after \\u".to_string());
                }
                cursor += 1;
                let digits_start = cursor;
                while chars.get(cursor) != Some(&'}') {
                    cursor += 1;
                }
                let digits: String = chars[digits_start..cursor].iter().collect();
                let value = u32::from_str_radix(&digits, 16)
                    .map_err(|_| "bad unicode escape".to_string())?;
                let value = char::from_u32(value).ok_or("bad unicode scalar")?;
                index = cursor + 1;
                if chars.get(index) != Some(&'\'') {
                    return Err("unterminated char".to_string());
                }
                return Ok((value, index + 1));
            }
            other => other,
        };
        index += 1;
        if chars.get(index) != Some(&'\'') {
            return Err("unterminated char".to_string());
        }
        return Ok((value, index + 1));
    }
    let value = *chars.get(index).ok_or("unterminated char")?;
    if chars.get(index + 1) != Some(&'\'') {
        return Err("unterminated char".to_string());
    }
    Ok((value, index + 2))
}

#[derive(Clone, Debug)]
enum Flow {
    Return(Value),
    Continue,
    Break,
}

struct Evaluator<'a> {
    env: BTreeMap<String, Value>,
    steps: Vec<Step>,
    consts: &'a BTreeMap<String, Value>,
    functions: &'a BTreeMap<String, FnDef>,
    depth: usize,
    flow: Option<Flow>,
}

impl Evaluator<'_> {
    fn eval_stmts(&mut self, stmts: &[Stmt]) -> Result<Value, String> {
        let mut last = Value::List(Vec::new());
        for stmt in stmts {
            match stmt {
                Stmt::Let { line, name, value } => {
                    let value = self.eval(value)?;
                    self.steps.push(Step {
                        line: *line,
                        name: name.clone(),
                        value: value.display(),
                    });
                    self.env.insert(name.clone(), value);
                }
                Stmt::Assign { name, op, value } => {
                    let value = self.eval(value)?;
                    let Some(slot) = self.env.get_mut(name) else {
                        return Err(format!("assignment to unbound `{name}`"));
                    };
                    match op.as_str() {
                        "=" => *slot = value,
                        "+=" => *slot = Value::Int(slot.as_int()? + value.as_int()?),
                        "-=" => *slot = Value::Int(slot.as_int()? - value.as_int()?),
                        _ => return Err(format!("unsupported assignment `{op}`")),
                    }
                }
                Stmt::For {
                    name, iter, body, ..
                } => {
                    let values = match self.eval(iter)? {
                        Value::List(items) => items,
                        Value::Str(text) => text.chars().map(Value::Char).collect(),
                        _ => return Err("for needs a list or a string".to_string()),
                    };
                    // A `for` over a large range is bounded like `while`: an
                    // interpreter without a budget can hang on its own input.
                    let mut budget = 0usize;
                    for value in values {
                        budget += 1;
                        if budget > 100_000 {
                            return Err("loop budget exceeded".to_string());
                        }
                        self.env.insert(name.clone(), value);
                        self.eval_stmts(body)?;
                        match self.flow.take() {
                            Some(Flow::Continue) => continue,
                            Some(Flow::Break) => break,
                            Some(flow @ Flow::Return(_)) => {
                                self.flow = Some(flow);
                                return Ok(last);
                            }
                            None => {}
                        }
                    }
                }
                Stmt::LetSome {
                    line,
                    name,
                    value,
                    otherwise,
                } => {
                    let value = self.eval(value)?;
                    match value {
                        Value::Some(inner) => {
                            self.steps.push(Step {
                                line: *line,
                                name: name.clone(),
                                value: inner.display(),
                            });
                            self.env.insert(name.clone(), *inner);
                        }
                        Value::None => {
                            self.eval_stmts(otherwise)?;
                        }
                        _ => return Err("let-else needs an Option".to_string()),
                    }
                }
                Stmt::While { cond, body, .. } => {
                    let mut budget = 0usize;
                    loop {
                        budget += 1;
                        if budget > 100_000 {
                            return Err("loop budget exceeded".to_string());
                        }
                        match self.eval(cond)? {
                            Value::Bool(true) => {}
                            Value::Bool(false) => break,
                            _ => return Err("while condition is not boolean".to_string()),
                        }
                        self.eval_stmts(body)?;
                        match self.flow.take() {
                            Some(Flow::Continue) => continue,
                            Some(Flow::Break) => break,
                            Some(flow @ Flow::Return(_)) => {
                                self.flow = Some(flow);
                                return Ok(last);
                            }
                            None => {}
                        }
                    }
                }
                Stmt::Continue => {
                    self.flow = Some(Flow::Continue);
                    return Ok(last);
                }
                Stmt::Break => {
                    self.flow = Some(Flow::Break);
                    return Ok(last);
                }
                Stmt::Return(expr) => {
                    let value = self.eval(expr)?;
                    self.flow = Some(Flow::Return(value));
                    return Ok(last);
                }
                Stmt::Expr(expr) => {
                    if self.push_statement(expr)? {
                        continue;
                    }
                    last = self.eval(expr)?;
                }
                Stmt::Tail(expr) => {
                    last = self.eval(expr)?;
                    return Ok(last);
                }
            }
            if self.flow.is_some() {
                return Ok(last);
            }
        }
        Ok(last)
    }

    /// `out.push(x)` mutates a string binding; a value-returning call cannot
    /// express that, so the statement is handled directly.
    fn push_statement(&mut self, expr: &Expr) -> Result<bool, String> {
        let Expr::Method {
            receiver,
            name,
            args,
        } = expr
        else {
            return Ok(false);
        };
        if name != "push" {
            return Ok(false);
        }
        let Expr::Var(var) = receiver.as_ref() else {
            return Ok(false);
        };
        let value = self.eval(args.first().ok_or("push needs an argument")?)?;
        let Some(Value::Str(text)) = self.env.get_mut(var) else {
            return Err(format!("push needs a string variable `{var}`"));
        };
        text.push_str(&value.display());
        Ok(true)
    }

    fn eval(&mut self, expr: &Expr) -> Result<Value, String> {
        match expr {
            Expr::Lit(value) => Ok(value.clone()),
            Expr::Var(name) => self
                .env
                .get(name)
                .cloned()
                .or_else(|| self.consts.get(name).cloned())
                .ok_or_else(|| format!("unbound name `{name}`")),
            Expr::Method {
                receiver,
                name,
                args,
            } => {
                let receiver = self.eval(receiver)?;
                self.eval_method(receiver, name, args)
            }
            Expr::Closure { .. } => Err("a closure is only valid in map/filter".to_string()),
            Expr::Vec(items) => {
                let mut out = Vec::new();
                for item in items {
                    out.push(self.eval(item)?);
                }
                Ok(Value::List(out))
            }
            Expr::Index { base, index } => {
                let base = self.eval(base)?;
                if let Expr::Range { start, end } = &**index {
                    let len = match &base {
                        Value::Str(text) => text.chars().count(),
                        Value::List(items) => items.len(),
                        _ => return Err("a range index needs a list or a string".to_string()),
                    };
                    let from = match start {
                        Some(expr) => self.eval(expr)?.as_int()?.max(0) as usize,
                        None => 0,
                    }
                    .min(len);
                    let to = match end {
                        Some(expr) => self.eval(expr)?.as_int()?.max(0) as usize,
                        None => len,
                    }
                    .min(len)
                    .max(from);
                    return match base {
                        Value::Str(text) => Ok(Value::Str(
                            text.chars().skip(from).take(to - from).collect(),
                        )),
                        Value::List(items) => Ok(Value::List(items[from..to].to_vec())),
                        _ => Err("a range index needs a list or a string".to_string()),
                    };
                }
                let index = self.eval(index)?.as_int()?;
                if index < 0 {
                    return Err("negative index".to_string());
                }
                let index = index as usize;
                match base {
                    Value::List(items) => items
                        .get(index)
                        .cloned()
                        .ok_or_else(|| "index out of bounds".to_string()),
                    Value::Str(text) => text
                        .chars()
                        .nth(index)
                        .map(Value::Char)
                        .ok_or_else(|| "index out of bounds".to_string()),
                    _ => Err("index needs a list or string".to_string()),
                }
            }
            Expr::Tuple(items) => {
                let mut values = Vec::new();
                for item in items {
                    values.push(self.eval(item)?);
                }
                Ok(Value::Tuple(values))
            }
            Expr::Range { .. } => Err("a range is only an index".to_string()),
            Expr::Call { name, args } if name == "Box::new" && args.len() == 1 => {
                self.eval(&args[0])
            }
            Expr::Call { name, args } if name == "Some" && args.len() == 1 => {
                Ok(Value::Some(Box::new(self.eval(&args[0])?)))
            }
            Expr::Call { name, .. } if name == "String::with_capacity" || name == "String::new" => {
                Ok(Value::Str(String::new()))
            }
            Expr::Call { name, .. } if name == "Vec::new" || name == "Vec::with_capacity" => {
                Ok(Value::List(Vec::new()))
            }
            Expr::Call { name, args } => {
                let Some(def) = self.functions.get(name).cloned() else {
                    return Err(format!("unknown call `{name}`"));
                };
                if self.depth >= 8 {
                    return Err("call depth exceeded".to_string());
                }
                let mut values = Vec::new();
                for arg in args {
                    values.push(self.eval(arg)?);
                }
                if def.params.len() != values.len() {
                    return Err(format!("call `{name}` arity mismatch"));
                }
                let mut env = self.env.clone();
                for (param, value) in def.params.iter().zip(values) {
                    env.insert(param.clone(), value);
                }
                let tokens = lex(&def.body)?;
                let mut parser = Parser {
                    tokens,
                    pos: 0,
                    no_struct: false,
                };
                let stmts = parser.parse_body()?;
                if parser.pos < parser.tokens.len() {
                    return Err(format!("trailing tokens in `{name}`"));
                }
                let mut sub = Evaluator {
                    env,
                    steps: Vec::new(),
                    consts: self.consts,
                    functions: self.functions,
                    depth: self.depth + 1,
                    flow: None,
                };
                let value = sub.eval_stmts(&stmts)?;
                let value = match sub.flow.take() {
                    Some(Flow::Return(value)) => value,
                    Some(_) => return Err("loop control escaped a call".to_string()),
                    None => value,
                };
                self.steps.extend(sub.steps);
                Ok(value)
            }
            Expr::Match { value, arms } => {
                let value = self.eval(value)?;
                for (pattern, body) in arms {
                    match pattern {
                        Pattern::Wildcard => return self.eval(body),
                        Pattern::Lit(literal) if *literal == value => {
                            return self.eval(body);
                        }
                        Pattern::Some(name) => {
                            if let Value::Some(inner) = &value {
                                self.env.insert(name.clone(), (**inner).clone());
                                return self.eval(body);
                            }
                        }
                        Pattern::None => {
                            if matches!(value, Value::None) {
                                return self.eval(body);
                            }
                        }
                        Pattern::Tuple(patterns) => {
                            if let Value::Tuple(values) = &value
                                && patterns.len() == values.len()
                                && patterns
                                    .iter()
                                    .zip(values)
                                    .all(|(pattern, value)| pattern_matches(pattern, value))
                            {
                                return self.eval(body);
                            }
                        }
                        Pattern::Lit(_) => {}
                    }
                }
                Err("no match arm matched".to_string())
            }
            Expr::Format { template, args } => {
                let mut values = Vec::new();
                for arg in args {
                    values.push(self.eval(arg)?);
                }
                self.render_format(template, &values)
            }
            Expr::Matches { value, chars } => {
                let value = self.eval(value)?;
                match value {
                    Value::Char(ch) => Ok(Value::Bool(chars.contains(&ch))),
                    _ => Err("matches! only supports chars".to_string()),
                }
            }
            Expr::Binary { op, left, right } if op == "&&" => match self.eval(left)? {
                Value::Bool(false) => Ok(Value::Bool(false)),
                Value::Bool(true) => match self.eval(right)? {
                    Value::Bool(flag) => Ok(Value::Bool(flag)),
                    _ => Err("&& needs booleans".to_string()),
                },
                _ => Err("&& needs booleans".to_string()),
            },
            Expr::Binary { op, left, right } if op == "||" => match self.eval(left)? {
                Value::Bool(true) => Ok(Value::Bool(true)),
                Value::Bool(false) => match self.eval(right)? {
                    Value::Bool(flag) => Ok(Value::Bool(flag)),
                    _ => Err("|| needs booleans".to_string()),
                },
                _ => Err("|| needs booleans".to_string()),
            },
            Expr::Binary { op, left, right } => {
                let left = self.eval(left)?;
                let right = self.eval(right)?;
                binary(op, left, right)
            }
            Expr::Unary { op, value } => {
                let value = self.eval(value)?;
                match (op.as_str(), value) {
                    ("!", Value::Bool(flag)) => Ok(Value::Bool(!flag)),
                    ("-", Value::Int(number)) => Ok(Value::Int(-number)),
                    ("*", value) => Ok(value),
                    _ => Err("unsupported unary operation".to_string()),
                }
            }
            Expr::Field { base, field } => match self.eval(base)? {
                Value::Struct { name, fields } => fields
                    .get(field)
                    .cloned()
                    .ok_or_else(|| format!("no field `{field}` in `{name}`")),
                _ => Err(format!("field `{field}` needs a struct")),
            },
            Expr::Struct { name, fields } => {
                let mut values = BTreeMap::new();
                for (field, expr) in fields {
                    values.insert(field.clone(), self.eval(expr)?);
                }
                Ok(Value::Struct {
                    name: name.clone(),
                    fields: values,
                })
            }
            Expr::IfLet {
                value,
                binding,
                then,
                otherwise,
            } => {
                let value = self.eval(value)?;
                match (&value, binding) {
                    (Value::Some(inner), Some(name)) => {
                        self.env.insert(name.clone(), (**inner).clone());
                        self.eval_stmts(then)
                    }
                    (Value::None, None) => self.eval_stmts(then),
                    _ => self.eval_stmts(otherwise),
                }
            }
            Expr::If {
                cond,
                then,
                otherwise,
            } => {
                let cond = self.eval(cond)?;
                match cond {
                    Value::Bool(true) => self.eval_stmts(then),
                    Value::Bool(false) => self.eval_stmts(otherwise),
                    _ => Err("if condition is not boolean".to_string()),
                }
            }
        }
    }

    fn eval_method(&mut self, receiver: Value, name: &str, args: &[Expr]) -> Result<Value, String> {
        match name {
            "map" | "filter" => {
                let items = receiver.as_list()?.to_vec();
                let Some(Expr::Closure { params, body }) = args.first() else {
                    return Err(format!("{name} needs a closure"));
                };
                let Some(param) = params.first() else {
                    return Err("empty closure".to_string());
                };
                let mut out = Vec::new();
                for item in items {
                    self.env.insert(param.clone(), item.clone());
                    let value = self.eval(body)?;
                    if name == "map" {
                        out.push(value);
                    } else {
                        match value {
                            Value::Bool(true) => out.push(item),
                            Value::Bool(false) => {}
                            _ => return Err("filter closure is not boolean".to_string()),
                        }
                    }
                }
                self.env.remove(param);
                Ok(Value::List(out))
            }
            "is_none_or" => match receiver {
                Value::None => Ok(Value::Bool(true)),
                Value::Some(value) => {
                    let Some(Expr::Closure { params, body }) = args.first() else {
                        return Err("is_none_or needs a closure".to_string());
                    };
                    let Some(param) = params.first() else {
                        return Err("empty closure".to_string());
                    };
                    self.env.insert(param.clone(), *value);
                    let out = self.eval(body)?;
                    self.env.remove(param);
                    match out {
                        Value::Bool(flag) => Ok(Value::Bool(flag)),
                        _ => Err("is_none_or closure is not boolean".to_string()),
                    }
                }
                _ => Err("is_none_or needs an option".to_string()),
            },
            _ => {
                let mut values = Vec::new();
                for arg in args {
                    values.push(self.eval(arg)?);
                }
                method(receiver, name, &values)
            }
        }
    }

    fn render_format(&self, template: &str, args: &[Value]) -> Result<Value, String> {
        let mut out = String::new();
        let chars: Vec<char> = template.chars().collect();
        let mut index = 0usize;
        let mut positional = 0usize;
        while index < chars.len() {
            match chars[index] {
                '{' => {
                    if chars.get(index + 1) == Some(&'{') {
                        out.push('{');
                        index += 2;
                        continue;
                    }
                    let mut end = index + 1;
                    while chars.get(end) != Some(&'}') {
                        end += 1;
                        if end >= chars.len() {
                            return Err("unterminated format placeholder".to_string());
                        }
                    }
                    let name: String = chars[index + 1..end].iter().collect();
                    let value = if name.is_empty() {
                        let value = args.get(positional).ok_or("missing format argument")?;
                        positional += 1;
                        value
                    } else {
                        self.env.get(&name).ok_or("unbound format name")?
                    };
                    out.push_str(&value.display());
                    index = end + 1;
                }
                '}' => {
                    if chars.get(index + 1) == Some(&'}') {
                        out.push('}');
                        index += 2;
                    } else {
                        return Err("stray `}` in format".to_string());
                    }
                }
                other => {
                    out.push(other);
                    index += 1;
                }
            }
        }
        Ok(Value::Str(out))
    }
}

/// A value as text: a string, or a list of chars produced by `collect`.
fn text_of(value: &Value) -> Option<String> {
    match value {
        Value::Str(text) => Some(text.clone()),
        Value::List(items) if items.iter().all(|item| matches!(item, Value::Char(_))) => {
            Some(items.iter().map(Value::display).collect())
        }
        _ => None,
    }
}

fn receiver_text(value: &Value, method: &str) -> Result<String, String> {
    text_of(value).ok_or_else(|| format!("{method} needs a string"))
}

fn method(receiver: Value, name: &str, args: &[Value]) -> Result<Value, String> {
    match name {
        "split" => {
            let text = text_of(&receiver).ok_or("split needs a string")?;
            let separator = args.first().ok_or("split needs a separator")?.display();
            let parts: Vec<Value> = if separator.is_empty() {
                return Err("empty split separator".to_string());
            } else {
                text.split(&separator)
                    .map(|part| Value::Str(part.to_string()))
                    .collect()
            };
            Ok(Value::List(parts))
        }
        "split_whitespace" => {
            let text = receiver.as_str()?;
            Ok(Value::List(
                text.split_whitespace()
                    .map(|part| Value::Str(part.to_string()))
                    .collect(),
            ))
        }
        "chars" => match receiver {
            Value::Str(text) => Ok(Value::List(text.chars().map(Value::Char).collect())),
            _ => Err("chars needs a string".to_string()),
        },
        "collect" | "into_iter" | "iter" | "copied" | "cloned" => Ok(receiver),
        "product" => match receiver {
            Value::List(items) => {
                let mut total = 1i64;
                for item in items {
                    total *= item.as_int()?;
                }
                Ok(Value::Int(total))
            }
            _ => Err("product needs a list of integers".to_string()),
        },
        "unwrap_or" => {
            let fallback = args.first().cloned().ok_or("unwrap_or needs a fallback")?;
            match receiver {
                Value::Some(value) => Ok(*value),
                Value::None => Ok(fallback),
                _ => Err("unwrap_or needs an Option".to_string()),
            }
        }
        "sum" => match receiver {
            Value::List(items) => {
                let mut total = 0i64;
                for item in items {
                    total += item.as_int()?;
                }
                Ok(Value::Int(total))
            }
            _ => Err("sum needs a list of integers".to_string()),
        },
        "get" => {
            let index = args.first().ok_or("get needs an index")?.as_int()?;
            if index < 0 {
                return Ok(Value::None);
            }
            let index = index as usize;
            match receiver {
                Value::List(items) => Ok(items
                    .get(index)
                    .cloned()
                    .map(|item| Value::Some(Box::new(item)))
                    .unwrap_or(Value::None)),
                Value::Str(text) => Ok(text
                    .chars()
                    .nth(index)
                    .map(|ch| Value::Some(Box::new(Value::Char(ch))))
                    .unwrap_or(Value::None)),
                _ => Err("get needs a list or string".to_string()),
            }
        }
        "unicode_words" => {
            let text = text_of(&receiver).ok_or("unicode_words needs a string")?;
            Ok(Value::List(
                text.unicode_words()
                    .map(|word| Value::Str(word.to_string()))
                    .collect(),
            ))
        }
        "replace" => {
            let from = args.first().ok_or("replace needs a pattern")?.display();
            let to = args.get(1).ok_or("replace needs a replacement")?.display();
            Ok(Value::Str(
                receiver_text(&receiver, "replace")?.replace(&from, &to),
            ))
        }
        "join" => {
            let separator = args.first().map(Value::display).unwrap_or_default();
            let items = receiver.as_list()?;
            Ok(Value::Str(
                items
                    .iter()
                    .map(Value::display)
                    .collect::<Vec<_>>()
                    .join(&separator),
            ))
        }
        "count" => Ok(Value::Int(receiver.as_list()?.len() as i64)),
        "max" => {
            let other = args.first().ok_or("max needs an argument")?.as_int()?;
            Ok(Value::Int(receiver.as_int()?.max(other)))
        }
        "take" => {
            let count = args.first().ok_or("take needs a count")?.as_int()?;
            let count = count.max(0) as usize;
            Ok(Value::List(
                receiver.as_list()?.iter().take(count).cloned().collect(),
            ))
        }
        "trim" => Ok(Value::Str(
            text_of(&receiver)
                .ok_or("trim needs a string")?
                .trim()
                .to_string(),
        )),
        "trim_matches" => {
            let ch = match args.first() {
                Some(Value::Char(ch)) => *ch,
                _ => return Err("trim_matches needs a char".to_string()),
            };
            Ok(Value::Str(
                text_of(&receiver)
                    .ok_or("trim_matches needs a string")?
                    .trim_matches(ch)
                    .to_string(),
            ))
        }
        "to_lowercase" => Ok(Value::Str(
            text_of(&receiver)
                .ok_or("to_lowercase needs a string")?
                .to_lowercase(),
        )),
        "to_string" => Ok(Value::Str(receiver.display())),
        "is_empty" => match receiver {
            Value::Str(text) => Ok(Value::Bool(text.is_empty())),
            Value::List(items) => Ok(Value::Bool(items.is_empty())),
            _ => Err("is_empty needs a string or list".to_string()),
        },
        "is_ascii_alphanumeric" => match receiver {
            Value::Char(ch) => Ok(Value::Bool(ch.is_ascii_alphanumeric())),
            _ => Err("is_ascii_alphanumeric needs a char".to_string()),
        },
        "is_ascii_digit" => match receiver {
            Value::Char(ch) => Ok(Value::Bool(ch.is_ascii_digit())),
            _ => Err("is_ascii_digit needs a char".to_string()),
        },
        "len" => match receiver {
            Value::Str(text) => Ok(Value::Int(text.chars().count() as i64)),
            Value::List(items) => Ok(Value::Int(items.len() as i64)),
            _ => Err("len needs a string or list".to_string()),
        },
        "starts_with" | "ends_with" | "contains" => {
            let text = text_of(&receiver).ok_or("needs a string")?;
            let argument = args.first().ok_or("needs an argument")?;
            // `starts_with(['?', '.'])` is "any of": a list argument.
            let needles: Vec<String> = match argument {
                Value::List(items) => items.iter().map(Value::display).collect(),
                _ => vec![argument.display()],
            };
            let value = needles.iter().any(|needle| match name {
                "starts_with" => text.starts_with(needle),
                "ends_with" => text.ends_with(needle),
                _ => text.contains(needle),
            });
            Ok(Value::Bool(value))
        }
        "find" => {
            let text = text_of(&receiver).ok_or("find needs a string")?;
            let needle = args.first().ok_or("find needs a needle")?.display();
            Ok(match text.find(&needle) {
                Some(byte) => {
                    Value::Some(Box::new(Value::Int(text[..byte].chars().count() as i64)))
                }
                None => Value::None,
            })
        }
        "trim_end" => Ok(Value::Str(
            text_of(&receiver)
                .ok_or("trim_end needs a string")?
                .trim_end()
                .to_string(),
        )),
        "trim_start" => Ok(Value::Str(
            text_of(&receiver)
                .ok_or("trim_start needs a string")?
                .trim_start()
                .to_string(),
        )),
        "trim_end_matches" | "trim_start_matches" => {
            let text = text_of(&receiver).ok_or("trim_matches needs a string")?;
            let chars: Vec<char> = match args.first() {
                Some(Value::Char(ch)) => vec![*ch],
                Some(Value::List(items)) => items
                    .iter()
                    .filter_map(|item| match item {
                        Value::Char(ch) => Some(*ch),
                        _ => None,
                    })
                    .collect(),
                _ => return Err("trim_matches needs a char or a char list".to_string()),
            };
            let trimmed = if name == "trim_end_matches" {
                text.trim_end_matches(|ch| chars.contains(&ch))
            } else {
                text.trim_start_matches(|ch| chars.contains(&ch))
            };
            Ok(Value::Str(trimmed.to_string()))
        }
        "repeat" => {
            let count = args.first().ok_or("repeat needs a count")?.as_int()?;
            let text = receiver.as_str()?;
            Ok(Value::Str(text.repeat(count.max(0) as usize)))
        }
        "unwrap" => match receiver {
            Value::Some(value) => Ok(*value),
            Value::None => Err("unwrap on None".to_string()),
            _ => Err("unwrap needs an Option".to_string()),
        },
        _ => Err(format!("unsupported method `{name}`")),
    }
}

fn binary(op: &str, left: Value, right: Value) -> Result<Value, String> {
    match op {
        "==" => Ok(Value::Bool(left == right)),
        "!=" => Ok(Value::Bool(left != right)),
        "&&" => match (left, right) {
            (Value::Bool(a), Value::Bool(b)) => Ok(Value::Bool(a && b)),
            _ => Err("&& needs booleans".to_string()),
        },
        "||" => match (left, right) {
            (Value::Bool(a), Value::Bool(b)) => Ok(Value::Bool(a || b)),
            _ => Err("|| needs booleans".to_string()),
        },
        "+" => match (left, right) {
            (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a + b)),
            (Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{a}{b}"))),
            _ => Err("+ needs two integers or two strings".to_string()),
        },
        "-" | "*" | "/" | "%" => {
            let a = left.as_int()?;
            let b = right.as_int()?;
            let value = match op {
                "-" => a - b,
                "*" => a * b,
                "/" if b != 0 => a / b,
                "%" if b != 0 => a % b,
                _ => return Err("division by zero".to_string()),
            };
            Ok(Value::Int(value))
        }
        "<" | "<=" | ">" | ">=" => {
            let ordering = match (left, right) {
                (Value::Int(a), Value::Int(b)) => a.cmp(&b),
                (Value::Char(a), Value::Char(b)) => a.cmp(&b),
                (Value::Str(a), Value::Str(b)) => a.cmp(&b),
                _ => return Err("comparison needs two integers, chars, or strings".to_string()),
            };
            let value = match op {
                "<" => ordering.is_lt(),
                "<=" => ordering.is_le(),
                ">" => ordering.is_gt(),
                _ => ordering.is_ge(),
            };
            Ok(Value::Bool(value))
        }
        _ => Err(format!("unsupported operator `{op}`")),
    }
}

/// Evaluate a function body with the given argument and constant bindings.
/// A list of chars at the top level coerces to a string, matching `collect`.
pub fn evaluate(
    body: &str,
    args: &[(&str, Value)],
    consts: &BTreeMap<String, Value>,
) -> Result<Outcome, String> {
    evaluate_with(body, args, consts, &BTreeMap::new())
}

/// Evaluate a body, inlining calls to the given callees.
pub fn evaluate_with(
    body: &str,
    args: &[(&str, Value)],
    consts: &BTreeMap<String, Value>,
    functions: &BTreeMap<String, FnDef>,
) -> Result<Outcome, String> {
    let tokens = lex(body)?;
    let mut parser = Parser {
        tokens,
        pos: 0,
        no_struct: false,
    };
    let stmts = parser.parse_body()?;
    if parser.pos < parser.tokens.len() {
        return Err("trailing tokens in body".to_string());
    }
    let mut env = BTreeMap::new();
    for (name, value) in args {
        env.insert((*name).to_string(), value.clone());
    }
    let mut evaluator = Evaluator {
        env,
        steps: Vec::new(),
        consts,
        functions,
        depth: 0,
        flow: None,
    };
    let mut value = evaluator.eval_stmts(&stmts)?;
    if let Some(Flow::Return(returned)) = evaluator.flow.take() {
        value = returned;
    }
    if let Value::List(items) = &value
        && items.iter().all(|item| matches!(item, Value::Char(_)))
    {
        value = Value::Str(items.iter().map(Value::display).collect());
    }
    Ok(Outcome {
        value,
        steps: evaluator.steps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn consts() -> BTreeMap<String, Value> {
        let mut consts = BTreeMap::new();
        consts.insert("PAGE_MARKER".to_string(), Value::Char('\u{c}'));
        consts
    }

    #[test]
    fn pages_of_is_a_split_count_max_chain() {
        let body = "text.split(PAGE_MARKER).count().max(1)";
        let outcome = evaluate(
            body,
            &[("text", Value::Str("no marker".to_string()))],
            &consts(),
        )
        .expect("evaluate");
        assert_eq!(outcome.value, Value::Int(1));
        let outcome = evaluate(
            body,
            &[("text", Value::Str("a\u{c}b\u{c}c".to_string()))],
            &consts(),
        )
        .expect("evaluate");
        assert_eq!(outcome.value, Value::Int(3));
    }

    #[test]
    fn a_scan_evaluates_for_arrays_ranges_and_tuple_patterns() {
        let body = r#"
            let mut out = text.to_string();
            for cue in ["in this document", "in the book"] {
                let lower = out.to_lowercase();
                if let Some(at) = lower.find(cue) {
                    let before = out[..at].trim_end();
                    let after = out[at + cue.len()..].trim_start();
                    out = match (before.is_empty(), after.is_empty()) {
                        (true, true) => String::new(),
                        (true, false) => after.to_string(),
                        (false, true) => before.to_string(),
                        (false, false) => {
                            if after.starts_with(['?', '.', '!', ',', ';']) {
                                format!("{before}{after}")
                            } else {
                                format!("{before} {after}")
                            }
                        }
                    };
                }
            }
            out
        "#;
        let run = |text: &str| {
            evaluate_with(
                body,
                &[("text", Value::Str(text.to_string()))],
                &consts(),
                &BTreeMap::new(),
            )
            .expect("evaluate")
            .value
        };
        assert_eq!(
            run("Who died in this document?"),
            Value::Str("Who died?".to_string())
        );
        assert_eq!(
            run("How many people died in the book?"),
            Value::Str("How many people died?".to_string())
        );
        assert_eq!(
            run("Who wrote this book?"),
            Value::Str("Who wrote this book?".to_string())
        );
    }

    #[test]
    fn compact_quote_is_a_split_join_and_a_length_guard() {
        let body = r#"
            let trimmed = quote.split_whitespace().collect::<Vec<_>>().join(" ");
            if trimmed.chars().count() <= 80 {
                trimmed
            } else {
                let prefix: String = trimmed.chars().take(3).collect();
                format!("{prefix}…")
            }
        "#;
        let short = evaluate(
            body,
            &[("quote", Value::Str("  a \n b ".to_string()))],
            &consts(),
        )
        .expect("evaluate");
        assert_eq!(short.value, Value::Str("a b".to_string()));
        let long =
            evaluate(body, &[("quote", Value::Str("a".repeat(100)))], &consts()).expect("evaluate");
        assert_eq!(long.value, Value::Str("aaa…".to_string()));
    }

    #[test]
    fn sanitize_name_maps_chars_and_trims() {
        let body = r#"
            let sanitized: String = raw
                .chars()
                .map(|character| {
                    if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                        character
                    } else {
                        '_'
                    }
                })
                .collect();
            let trimmed = sanitized.trim_matches('_');
            if trimmed.is_empty() {
                "document".to_string()
            } else {
                trimmed.to_string()
            }
        "#;
        let named = evaluate(
            body,
            &[("raw", Value::Str("Learning the bash Shell".to_string()))],
            &consts(),
        )
        .expect("evaluate");
        assert_eq!(
            named.value,
            Value::Str("Learning_the_bash_Shell".to_string())
        );
        let empty =
            evaluate(body, &[("raw", Value::Str("...".to_string()))], &consts()).expect("evaluate");
        assert_eq!(empty.value, Value::Str("document".to_string()));
    }

    #[test]
    fn a_broken_body_does_not_reproduce_the_expected_value() {
        let one = [("text", Value::Str("no marker".to_string()))];
        let two = [("text", Value::Str("a\u{c}b".to_string()))];
        let quote_ab = [("quote", Value::Str("a b".to_string()))];
        let quote_words = [("quote", Value::Str("aaa bbb".to_string()))];
        let raw_dots = [("raw", Value::Str("...".to_string()))];
        let raw_dash = [("raw", Value::Str("a-b".to_string()))];
        let quote = r#"
            let trimmed = quote.split_whitespace().collect::<Vec<_>>().join(" ");
            if trimmed.chars().count() <= 80 {
                trimmed
            } else {
                let prefix: String = trimmed.chars().take(3).collect();
                format!("{prefix}…")
            }
        "#;
        let sanitize = r#"
            let sanitized: String = raw
                .chars()
                .map(|character| {
                    if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                        character
                    } else {
                        '_'
                    }
                })
                .collect();
            let trimmed = sanitized.trim_matches('_');
            if trimmed.is_empty() {
                "document".to_string()
            } else {
                trimmed.to_string()
            }
        "#;
        // The third value is the contract's expected value: a mutated body, or
        // the true body against a wrong expectation, must not reproduce it.
        type Case<'a> = (&'a str, &'a [(&'a str, Value)], Value);
        let cases: Vec<Case> = vec![
            (
                "text.split(PAGE_MARKER).count().max(3)",
                &one,
                Value::Int(1),
            ),
            (
                "text.split(PAGE_MARKER).count().max(3)",
                &two,
                Value::Int(2),
            ),
            (
                r#"quote.split_whitespace().collect::<Vec<_>>().join("-")"#,
                &quote_ab,
                Value::Str("a b".to_string()),
            ),
            (quote, &quote_words, Value::Str("aaa".to_string())),
            (
                r#"quote.split_whitespace().collect::<Vec<_>>().join("")"#,
                &quote_ab,
                Value::Str("a b".to_string()),
            ),
            (
                "text.split(PAGE_MARKER).count().max(2)",
                &one,
                Value::Int(1),
            ),
            (sanitize, &raw_dots, Value::Str("---".to_string())),
            (sanitize, &raw_dash, Value::Str("a_b".to_string())),
        ];
        let mut checked = 0usize;
        for (body, args, expected) in cases {
            let outcome = evaluate(body, args, &consts()).expect("evaluate");
            assert_ne!(
                outcome.value, expected,
                "mutant reproduced the contract value"
            );
            checked += 1;
        }
        assert_eq!(checked, 8);

        // Loop-body mutants: the grouping rule and the replacement character.
        let normalize_body = r#"
            let chars: Vec<char> = text.chars().collect();
            let mut out = String::with_capacity(text.len());
            let mut index = 0;
            while index < chars.len() {
                let ch = chars[index];
                if ch == ',' && index > 0 && chars[index - 1].is_ascii_digit() {
                    let mut run = 0;
                    while index + 1 + run < chars.len()
                        && chars[index + 1 + run].is_ascii_digit()
                    {
                        run += 1;
                    }
                    let next = chars.get(index + 1 + run);
                    if run == 3 && next.is_none_or(|next| !next.is_ascii_digit()) {
                    } else {
                        out.push('.');
                    }
                    index += 1;
                    continue;
                }
                out.push(ch);
                index += 1;
            }
            out
        "#;
        let decimal = [("text", Value::Str("1,5 million".to_string()))];
        let grouped = [("text", Value::Str("1,735 copies".to_string()))];
        for (mutant, args, expected) in [
            (
                normalize_body.replace("out.push('.')", "out.push(',')"),
                &decimal,
                Value::Str("1.5 million".to_string()),
            ),
            (
                normalize_body.replace("run == 3", "run == 2"),
                &grouped,
                Value::Str("1735 copies".to_string()),
            ),
        ] {
            let outcome = evaluate(&mutant, args, &consts()).expect("evaluate loop mutant");
            assert_ne!(outcome.value, expected, "loop mutant reproduced the value");
        }
    }

    #[test]
    fn a_local_call_is_inlined_and_a_vector_literal_compares() {
        let mut functions = BTreeMap::new();
        functions.insert(
            "split_words".to_string(),
            FnDef {
                params: vec!["text".to_string()],
                body: "text.unicode_words().map(|word| word.replace('’', \"'\")).collect()"
                    .to_string(),
            },
        );
        let tokenize = "split_words(text).into_iter().map(|word| word.to_lowercase()).collect()";
        let expected = Value::List(vec![
            Value::Str("don't".to_string()),
            Value::Str("stop".to_string()),
        ]);
        let outcome = evaluate_with(
            tokenize,
            &[("text", Value::Str("Don't STOP".to_string()))],
            &consts(),
            &functions,
        )
        .expect("evaluate");
        assert_eq!(outcome.value, expected);

        let vector = evaluate("vec![\"a\", \"b\"]", &[], &consts()).expect("evaluate");
        assert_eq!(
            vector.value,
            Value::List(vec![
                Value::Str("a".to_string()),
                Value::Str("b".to_string())
            ])
        );

        let mutant = "split_words(text).into_iter().map(|word| word.to_string()).collect()";
        let outcome = evaluate_with(
            mutant,
            &[("text", Value::Str("Don't STOP".to_string()))],
            &consts(),
            &functions,
        )
        .expect("evaluate");
        assert_ne!(outcome.value, expected);
    }

    #[test]
    fn a_while_loop_with_indexing_and_push_normalizes_numbers() {
        let body = r#"
            let chars: Vec<char> = text.chars().collect();
            let mut out = String::with_capacity(text.len());
            let mut index = 0;
            while index < chars.len() {
                let ch = chars[index];
                if ch == ',' && index > 0 && chars[index - 1].is_ascii_digit() {
                    let mut run = 0;
                    while index + 1 + run < chars.len()
                        && chars[index + 1 + run].is_ascii_digit()
                    {
                        run += 1;
                    }
                    let next = chars.get(index + 1 + run);
                    if run == 3 && next.is_none_or(|next| !next.is_ascii_digit()) {
                    } else {
                        out.push('.');
                    }
                    index += 1;
                    continue;
                }
                out.push(ch);
                index += 1;
            }
            out
        "#;
        let normalize = |text: &str| {
            evaluate(body, &[("text", Value::Str(text.to_string()))], &consts())
                .expect("evaluate")
                .value
        };
        assert_eq!(
            normalize("1,735,880 copies"),
            Value::Str("1735880 copies".to_string())
        );
        assert_eq!(
            normalize("1,5 million"),
            Value::Str("1.5 million".to_string())
        );
        assert_eq!(normalize("1,000,000"), Value::Str("1000000".to_string()));
    }

    #[test]
    fn a_match_maps_literal_arms() {
        let body = r#"
            match kind {
                1 => "file",
                12 => "function",
                23 => "struct",
                _ => "symbol",
            }
        "#;
        let name = |kind: i64| {
            evaluate(body, &[("kind", Value::Int(kind))], &consts())
                .expect("evaluate")
                .value
        };
        assert_eq!(name(1), Value::Str("file".to_string()));
        assert_eq!(name(12), Value::Str("function".to_string()));
        assert_eq!(name(23), Value::Str("struct".to_string()));
        assert_eq!(name(999), Value::Str("symbol".to_string()));
    }

    #[test]
    fn the_trace_names_each_binding() {
        let body = "let a = text.split(PAGE_MARKER).count(); let b = a.max(1); b";
        let outcome = evaluate(
            body,
            &[("text", Value::Str("a\u{c}b".to_string()))],
            &consts(),
        )
        .expect("evaluate");
        assert_eq!(outcome.value, Value::Int(2));
        assert_eq!(outcome.steps.len(), 2);
        assert_eq!(outcome.steps[0].name, "a");
        assert_eq!(outcome.steps[1].name, "b");
    }

    #[test]
    fn a_unit_enum_variant_matches_by_path() {
        let body = "match formality { Formality::Thanks => \"You are welcome.\", _ => \"no\" }";
        let outcome = evaluate(
            body,
            &[("formality", Value::Enum("Formality::Thanks".to_string()))],
            &consts(),
        )
        .expect("enum match");
        assert_eq!(outcome.value, Value::Str("You are welcome.".to_string()));
    }
}
