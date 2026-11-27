//! A small exact evaluator for contract-corpus function bodies.
//!
//! The subset is deliberately narrow: string, char, list, integer, and boolean
//! values; `let`, `if/else`, `return`, and a tail expression; method chains
//! over a closed set; closures in `map`/`filter`; `matches!` over chars; and a
//! `format!` with named or positional placeholders. Anything else refuses with
//! a named reason. The trace of bindings is the proof the contract cites.

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Str(String),
    Char(char),
    List(Vec<Value>),
    Int(i64),
    Bool(bool),
}

impl Value {
    pub fn display(&self) -> String {
        match self {
            Value::Str(text) => text.clone(),
            Value::Char(ch) => ch.to_string(),
            Value::Int(value) => value.to_string(),
            Value::Bool(value) => value.to_string(),
            Value::List(items) => items.iter().map(Value::display).collect(),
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
}

#[derive(Debug)]
enum Expr {
    Lit(Value),
    Match {
        value: Box<Expr>,
        arms: Vec<(Pattern, Expr)>,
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
}

#[derive(Debug)]
enum Stmt {
    Let {
        line: usize,
        name: String,
        value: Expr,
    },
    Return(Expr),
    Expr(Expr),
    Tail(Expr),
}

struct Parser {
    tokens: Vec<(usize, Token)>,
    pos: usize,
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
        while self.peek().is_some() {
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
        let expr = self.parse_expr()?;
        if self.eat_punct(";") {
            return Ok(Stmt::Expr(expr));
        }
        Ok(Stmt::Tail(expr))
    }

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_binary(0)
    }

    fn parse_binary(&mut self, level: usize) -> Result<Expr, String> {
        const LEVELS: [&[&str]; 4] = [
            &["||"],
            &["&&"],
            &["==", "!=", "<=", ">=", "<", ">"],
            &["+", "-"],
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
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, String> {
        let mut expr = self.parse_primary()?;
        while self.eat_punct(".") {
            let name = self.ident()?;
            let mut args = Vec::new();
            if self.eat_punct("(") {
                while !self.eat_punct(")") {
                    args.push(self.parse_expr()?);
                    if !self.eat_punct(",") {
                        self.expect_punct(")")?;
                        break;
                    }
                }
            }
            expr = Expr::Method {
                receiver: Box::new(expr),
                name,
                args,
            };
        }
        Ok(expr)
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
                    "if" => self.parse_if(),
                    "match" => self.parse_match(),
                    "format" => self.parse_format(),
                    "matches" => self.parse_matches(),
                    "|" => Err("a closure is only valid as a call argument".to_string()),
                    _ => Ok(Expr::Var(name)),
                }
            }
            Some((_, Token::Punct("("))) => {
                self.pos += 1;
                let expr = self.parse_expr()?;
                self.expect_punct(")")?;
                Ok(expr)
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
        let cond = self.parse_expr()?;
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

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect_punct("{")?;
        let body = self.parse_body()?;
        self.expect_punct("}")?;
        Ok(body)
    }

    fn parse_match(&mut self) -> Result<Expr, String> {
        let value = self.parse_expr()?;
        self.expect_punct("{")?;
        let mut arms = Vec::new();
        loop {
            if self.eat_punct("}") {
                break;
            }
            let pattern = match self.tokens.get(self.pos).cloned() {
                Some((_, Token::Int(number))) => {
                    self.pos += 1;
                    Pattern::Lit(Value::Int(number))
                }
                Some((_, Token::Char(ch))) => {
                    self.pos += 1;
                    Pattern::Lit(Value::Char(ch))
                }
                Some((_, Token::Str(text))) => {
                    self.pos += 1;
                    Pattern::Lit(Value::Str(text))
                }
                Some((_, Token::Ident(name))) if name == "_" => {
                    self.pos += 1;
                    Pattern::Wildcard
                }
                other => return Err(format!("unsupported match pattern: {other:?}")),
            };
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
            "||" => Some("||"),
            "->" => Some("->"),
            "=>" => Some("=>"),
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

struct Evaluator<'a> {
    env: BTreeMap<String, Value>,
    steps: Vec<Step>,
    consts: &'a BTreeMap<String, Value>,
}

impl Evaluator<'_> {
    fn eval_stmts(&mut self, stmts: &[Stmt]) -> Result<(Value, bool), String> {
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
                Stmt::Return(expr) => return Ok((self.eval(expr)?, true)),
                Stmt::Expr(expr) => {
                    last = self.eval(expr)?;
                }
                Stmt::Tail(expr) => {
                    last = self.eval(expr)?;
                    return Ok((last, false));
                }
            }
        }
        Ok((last, false))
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
            Expr::Match { value, arms } => {
                let value = self.eval(value)?;
                for (pattern, body) in arms {
                    match pattern {
                        Pattern::Wildcard => return self.eval(body),
                        Pattern::Lit(literal) if *literal == value => {
                            return self.eval(body);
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
                    _ => Err("unsupported unary operation".to_string()),
                }
            }
            Expr::If {
                cond,
                then,
                otherwise,
            } => {
                let cond = self.eval(cond)?;
                match cond {
                    Value::Bool(true) => Ok(self.eval_stmts(then)?.0),
                    Value::Bool(false) => Ok(self.eval_stmts(otherwise)?.0),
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
        "collect" => Ok(receiver),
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
        "len" => match receiver {
            Value::Str(text) => Ok(Value::Int(text.chars().count() as i64)),
            Value::List(items) => Ok(Value::Int(items.len() as i64)),
            _ => Err("len needs a string or list".to_string()),
        },
        "starts_with" | "ends_with" | "contains" => {
            let text = text_of(&receiver).ok_or("needs a string")?;
            let needle = args.first().ok_or("needs an argument")?.display();
            let value = match name {
                "starts_with" => text.starts_with(&needle),
                "ends_with" => text.ends_with(&needle),
                _ => text.contains(&needle),
            };
            Ok(Value::Bool(value))
        }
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
    let tokens = lex(body)?;
    let mut parser = Parser { tokens, pos: 0 };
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
    };
    let (mut value, _) = evaluator.eval_stmts(&stmts)?;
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
}
