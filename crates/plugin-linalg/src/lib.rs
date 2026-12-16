//! Exact prompt-level linear algebra.
//!
//! This is the neutral engine behind the CLI, reader, and service `linalg`
//! pre-plugins. It has no document or `Reply` dependency: direct matrix and
//! linear-system questions and a closed set of word-problem templates compile
//! to exact rational equations, solved by `rheo_math::linalg`.

mod word;

use rheo_math::exact::{Exact, format_exact, parse as parse_exact};
use rheo_math::linalg::{self, Matrix, Solve};
use std::collections::BTreeMap;

/// One solved linear-algebra answer, with the prompt clauses it rests on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solved {
    /// `system`, `determinant`, `inverse`, `rank`, `transpose`, `product`, or
    /// a named word-problem family.
    pub kind: &'static str,
    pub expression: String,
    pub result: String,
    pub proof: String,
    pub spans: Vec<String>,
    /// Requested variable assignments, in query order.
    pub values: Vec<(String, String)>,
}

/// The outcome of a linear-algebra prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    NotLinearAlgebra,
    Solved(Solved),
    Unknown(String),
    Refused(String),
}

/// Answer a linear-algebra prompt, or say it is not one.
pub fn answer(question: &str) -> Answer {
    let text = question.trim();
    if text.is_empty() {
        return Answer::NotLinearAlgebra;
    }
    if let Some(outcome) = direct(text) {
        return outcome;
    }
    if let Some(outcome) = word::try_solve(text) {
        return outcome;
    }
    Answer::NotLinearAlgebra
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Number(Exact),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Open,
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct LinearExpr {
    coeffs: BTreeMap<String, Exact>,
    constant: Exact,
}

impl LinearExpr {
    fn constant(value: Exact) -> Self {
        Self {
            coeffs: BTreeMap::new(),
            constant: value,
        }
    }

    fn variable(name: String) -> Self {
        let mut coeffs = BTreeMap::new();
        coeffs.insert(name, Exact::from_integer(1.into()));
        Self {
            coeffs,
            constant: zero(),
        }
    }

    fn add(self, other: Self) -> Self {
        let mut coeffs = self.coeffs;
        for (name, value) in other.coeffs {
            *coeffs.entry(name).or_insert_with(zero) += value;
        }
        coeffs.retain(|_, value| !is_zero(value));
        Self {
            coeffs,
            constant: self.constant + other.constant,
        }
    }

    fn sub(self, other: Self) -> Self {
        self.add(other.negate())
    }

    fn negate(mut self) -> Self {
        for value in self.coeffs.values_mut() {
            *value = -value.clone();
        }
        self.constant = -self.constant;
        self
    }

    fn scale(self, factor: Exact) -> Self {
        let mut coeffs = BTreeMap::new();
        for (name, value) in self.coeffs {
            let scaled = value * factor.clone();
            if !is_zero(&scaled) {
                coeffs.insert(name, scaled);
            }
        }
        Self {
            coeffs,
            constant: self.constant * factor,
        }
    }

    fn is_constant(&self) -> bool {
        self.coeffs.is_empty()
    }
}

fn zero() -> Exact {
    Exact::from_integer(0.into())
}

fn is_zero(value: &Exact) -> bool {
    *value == zero()
}

fn tokenize(text: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut raw = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        if ch.is_whitespace() {
            at += 1;
            continue;
        }
        match ch {
            '+' => {
                raw.push(Tok::Plus);
                at += 1;
            }
            '-' | '−' => {
                raw.push(Tok::Minus);
                at += 1;
            }
            '*' | '×' => {
                raw.push(Tok::Star);
                at += 1;
            }
            '/' | '÷' => {
                raw.push(Tok::Slash);
                at += 1;
            }
            '(' => {
                raw.push(Tok::Open);
                at += 1;
            }
            ')' => {
                raw.push(Tok::Close);
                at += 1;
            }
            '^' => {
                return Err("a power term is not linear".to_string());
            }
            _ if ch.is_ascii_digit() || ch == '.' => {
                let start = at;
                while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
                    at += 1;
                }
                let text: String = chars[start..at].iter().collect();
                let value = parse_exact(&text).map_err(|error| error.to_string())?;
                raw.push(Tok::Number(value));
            }
            _ if ch.is_ascii_alphabetic() || ch == '_' => {
                let start = at;
                while at < chars.len() && (chars[at].is_ascii_alphanumeric() || chars[at] == '_') {
                    at += 1;
                }
                let name: String = chars[start..at].iter().collect();
                raw.push(Tok::Ident(name.to_ascii_lowercase()));
            }
            other => {
                return Err(format!(
                    "unexpected character `{other}` in a linear expression"
                ));
            }
        }
    }
    // Implicit multiplication: `2x`, `2(x + 1)`, `x(y + 1)`.
    let mut tokens = Vec::with_capacity(raw.len());
    for token in raw {
        let multiply = matches!(
            (tokens.last(), &token),
            (Some(Tok::Number(_)), Tok::Ident(_) | Tok::Open)
                | (Some(Tok::Ident(_)), Tok::Open | Tok::Number(_))
        );
        if multiply {
            tokens.push(Tok::Star);
        }
        tokens.push(token);
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Tok>,
    at: usize,
}

impl Parser {
    fn parse(mut self) -> Result<LinearExpr, String> {
        let value = self.expr()?;
        if self.at != self.tokens.len() {
            return Err("unexpected trailing term in linear expression".to_string());
        }
        Ok(value)
    }

    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.at)
    }

    fn expr(&mut self) -> Result<LinearExpr, String> {
        let mut value = self.term()?;
        loop {
            match self.peek() {
                Some(Tok::Plus) => {
                    self.at += 1;
                    value = value.add(self.term()?);
                }
                Some(Tok::Minus) => {
                    self.at += 1;
                    value = value.sub(self.term()?);
                }
                _ => return Ok(value),
            }
        }
    }

    fn term(&mut self) -> Result<LinearExpr, String> {
        let mut value = self.factor()?;
        loop {
            match self.peek() {
                Some(Tok::Star) => {
                    self.at += 1;
                    let rhs = self.factor()?;
                    value = multiply_linear(value, rhs)?;
                }
                Some(Tok::Slash) => {
                    self.at += 1;
                    let rhs = self.factor()?;
                    if !rhs.is_constant() {
                        return Err("division by a variable is not linear".to_string());
                    }
                    if is_zero(&rhs.constant) {
                        return Err("division by zero".to_string());
                    }
                    value = value.scale(Exact::from_integer(1.into()) / rhs.constant);
                }
                _ => return Ok(value),
            }
        }
    }

    fn factor(&mut self) -> Result<LinearExpr, String> {
        match self.tokens.get(self.at).cloned() {
            Some(Tok::Plus) => {
                self.at += 1;
                self.factor()
            }
            Some(Tok::Minus) => {
                self.at += 1;
                Ok(self.factor()?.negate())
            }
            Some(Tok::Number(value)) => {
                self.at += 1;
                Ok(LinearExpr::constant(value))
            }
            Some(Tok::Ident(name)) => {
                self.at += 1;
                Ok(LinearExpr::variable(name))
            }
            Some(Tok::Open) => {
                self.at += 1;
                let value = self.expr()?;
                match self.tokens.get(self.at) {
                    Some(Tok::Close) => {
                        self.at += 1;
                        Ok(value)
                    }
                    _ => Err("unclosed parenthesis in linear expression".to_string()),
                }
            }
            _ => Err("expected a number, variable, or parenthesis".to_string()),
        }
    }
}

fn multiply_linear(left: LinearExpr, right: LinearExpr) -> Result<LinearExpr, String> {
    if !left.is_constant() && !right.is_constant() {
        return Err("a product of two variables is not linear".to_string());
    }
    if left.is_constant() {
        Ok(right.scale(left.constant))
    } else {
        Ok(left.scale(right.constant))
    }
}

fn parse_linear_expr(text: &str) -> Result<LinearExpr, String> {
    let tokens = tokenize(text)?;
    if tokens.is_empty() {
        return Err("empty linear expression".to_string());
    }
    Parser { tokens, at: 0 }.parse()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Equation {
    pub(crate) coeffs: BTreeMap<String, Exact>,
    pub(crate) rhs: Exact,
    pub(crate) text: String,
}

pub(crate) fn parse_equation(text: &str) -> Result<Equation, String> {
    let trimmed = text.trim();
    let Some((left, right)) = trimmed.split_once('=') else {
        return Err(format!("`{trimmed}` has no `=`"));
    };
    if right.contains('=') {
        return Err(format!("`{trimmed}` has more than one `=`"));
    }
    let lhs = parse_linear_expr(left)?;
    let rhs_expr = parse_linear_expr(right)?;
    let mut coeffs = lhs.coeffs;
    for (name, value) in rhs_expr.coeffs {
        *coeffs.entry(name).or_insert_with(zero) -= value;
    }
    coeffs.retain(|_, value| !is_zero(value));
    let rhs = rhs_expr.constant - lhs.constant;
    Ok(Equation {
        coeffs,
        rhs,
        text: trimmed.to_string(),
    })
}

pub(crate) fn solve_system(
    kind: &'static str,
    equations: Vec<Equation>,
    variables: Vec<String>,
    query: Vec<String>,
    spans: Vec<String>,
    expression: String,
) -> Answer {
    if equations.is_empty() || variables.is_empty() {
        return Answer::Unknown("the prompt states no linear equations with variables".to_string());
    }
    let cols = variables.len();
    let mut matrix = Vec::with_capacity(equations.len());
    let mut rhs = Vec::with_capacity(equations.len());
    for equation in &equations {
        let mut row = vec![zero(); cols];
        for (name, value) in &equation.coeffs {
            let Some(index) = variables.iter().position(|variable| variable == name) else {
                return Answer::Refused(format!(
                    "equation `{}` names `{name}`, which is not in the declared variable set",
                    equation.text
                ));
            };
            row[index] = value.clone();
        }
        matrix.push(row);
        rhs.push(equation.rhs.clone());
    }
    let solution = match linalg::solve(&matrix, &rhs, &variables) {
        Ok(solution) => solution,
        Err(error) => return Answer::Refused(error.to_string()),
    };
    let no_query = query.is_empty();
    let requested: Vec<String> = if no_query { variables.clone() } else { query };
    match solution {
        Solve::Inconsistent => Answer::Refused(
            "the equations are inconsistent; no assignment satisfies every equation".to_string(),
        ),
        Solve::Unique(values) => {
            for equation in &equations {
                // Equation stores `sum coeff_i x_i = rhs`; verify by substitution.
                let mut lhs = zero();
                for (name, coeff) in &equation.coeffs {
                    let index = variables
                        .iter()
                        .position(|variable| variable == name)
                        .expect("validated above");
                    lhs += coeff.clone() * values[index].clone();
                }
                if lhs != equation.rhs {
                    return Answer::Refused(
                        "internal exact check failed: a solution does not satisfy the system"
                            .to_string(),
                    );
                }
            }
            let assignments: Vec<(String, Exact)> = variables
                .iter()
                .cloned()
                .zip(values.iter().cloned())
                .collect();
            let chosen: Vec<(String, Exact)> = requested
                .iter()
                .filter_map(|name| {
                    assignments
                        .iter()
                        .find(|(variable, _)| variable == name)
                        .cloned()
                })
                .collect();
            if chosen.len() != requested.len() {
                let missing: Vec<&str> = requested
                    .iter()
                    .filter(|name| !assignments.iter().any(|(variable, _)| variable == *name))
                    .map(String::as_str)
                    .collect();
                return Answer::Unknown(format!(
                    "the system does not contain variable(s) {}",
                    missing.join(", ")
                ));
            }
            let rendered = render_values(&assignments, &requested);
            let chosen_values = chosen
                .iter()
                .map(|(name, value)| (name.clone(), format_exact(value)))
                .collect::<Vec<_>>();
            let result = if no_query {
                rendered.clone()
            } else {
                render_values(&chosen, &requested)
            };
            let expression = if expression.trim().is_empty() {
                equations
                    .iter()
                    .map(|equation| equation.text.clone())
                    .collect::<Vec<_>>()
                    .join("; ")
            } else {
                expression
            };
            Answer::Solved(Solved {
                kind,
                expression: expression.clone(),
                result: result.clone(),
                proof: format!(
                    "exact rational linear system: {expression}; {rendered}; verified by substitution"
                ),
                spans,
                values: chosen_values,
            })
        }
        Solve::Underdetermined { determined, free } => {
            let missing: Vec<&str> = requested
                .iter()
                .filter(|name| !determined.contains_key(*name))
                .map(String::as_str)
                .collect();
            if !missing.is_empty() {
                return Answer::Unknown(format!(
                    "the system is underdetermined: {} is not uniquely determined (free variable(s): {})",
                    missing.join(", "),
                    free.join(", ")
                ));
            }
            let chosen: Vec<(String, Exact)> = requested
                .iter()
                .filter_map(|name| {
                    determined
                        .get(name)
                        .map(|value| (name.clone(), value.clone()))
                })
                .collect();
            let rendered = render_values(&chosen, &requested);
            let expression = if expression.trim().is_empty() {
                equations
                    .iter()
                    .map(|equation| equation.text.clone())
                    .collect::<Vec<_>>()
                    .join("; ")
            } else {
                expression
            };
            Answer::Solved(Solved {
                kind,
                expression: expression.clone(),
                result: rendered.clone(),
                proof: format!(
                    "exact rational elimination: {expression}; {rendered}; free variable(s): {}",
                    free.join(", ")
                ),
                spans,
                values: chosen
                    .into_iter()
                    .map(|(name, value)| (name, format_exact(&value)))
                    .collect(),
            })
        }
    }
}

fn render_values(values: &[(String, Exact)], order: &[String]) -> String {
    let mut rendered = Vec::new();
    for name in order {
        if let Some((_, value)) = values.iter().find(|(variable, _)| variable == name) {
            rendered.push(format!("{name} = {}", format_exact(value)));
        }
    }
    for (name, value) in values {
        if !order.contains(name) {
            rendered.push(format!("{name} = {}", format_exact(value)));
        }
    }
    rendered.join(", ")
}

/// Split a prompt into clauses on punctuation that does not sit inside a number.
fn split_clauses(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        let next_is_digit = chars.get(at + 1).is_some_and(char::is_ascii_digit);
        let split = match ch {
            ';' | '\n' | '?' | ',' => true,
            '.' | '!' => !next_is_digit,
            _ => false,
        };
        if split {
            let part: String = chars[start..at].iter().collect();
            let part = part.trim().to_string();
            if !part.is_empty() {
                out.push(part);
            }
            start = at + 1;
        }
        at += 1;
    }
    if start < chars.len() {
        let part: String = chars[start..].iter().collect();
        let part = part.trim().to_string();
        if !part.is_empty() {
            out.push(part);
        }
    }
    out
}

fn find_matrices(text: &str) -> Result<Vec<(Matrix, String, usize, usize)>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut at = 0usize;
    while at + 1 < chars.len() {
        if chars[at] == '[' && chars[at + 1] == '[' {
            let start = at;
            let mut depth = 0isize;
            let mut end = None;
            for (index, ch) in chars.iter().enumerate().skip(at) {
                match ch {
                    '[' => depth += 1,
                    ']' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(index);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(end) = end else {
                return Err("unclosed matrix literal".to_string());
            };
            let literal: String = chars[start..=end].iter().collect();
            let matrix = linalg::parse_matrix(&literal).map_err(|error| error.to_string())?;
            out.push((matrix, literal, start, end));
            at = end + 1;
        } else {
            at += 1;
        }
    }
    Ok(out)
}

fn direct(question: &str) -> Option<Answer> {
    let lower = question.to_ascii_lowercase();
    let matrices = match find_matrices(question) {
        Ok(matrices) => matrices,
        Err(error) => {
            if lower.contains("matrix")
                || lower.contains("determinant")
                || lower.contains("inverse")
            {
                return Some(Answer::Refused(error));
            }
            return None;
        }
    };
    if !matrices.is_empty() {
        let spans: Vec<String> = matrices
            .iter()
            .enumerate()
            .map(|(index, (_, literal, _, _))| format!("prompt:matrix:{}:{literal}", index + 1))
            .collect();
        if lower.contains("determinant") || lower.contains("det(") || lower.contains("det ") {
            if matrices.len() != 1 {
                return Some(Answer::Refused(
                    "the determinant takes exactly one matrix".to_string(),
                ));
            }
            let (matrix, literal, _, _) = &matrices[0];
            return Some(match linalg::determinant(matrix) {
                Ok(value) => Answer::Solved(Solved {
                    kind: "determinant",
                    expression: format!("det({literal})"),
                    result: format_exact(&value),
                    proof: format!("exact determinant of {literal} = {}", format_exact(&value)),
                    spans,
                    values: vec![("determinant".to_string(), format_exact(&value))],
                }),
                Err(error) => Answer::Refused(error.to_string()),
            });
        }
        if lower.contains("rank") {
            if matrices.len() != 1 {
                return Some(Answer::Refused(
                    "the rank takes exactly one matrix".to_string(),
                ));
            }
            let (matrix, literal, _, _) = &matrices[0];
            return Some(match linalg::rank(matrix) {
                Ok(rank) => Answer::Solved(Solved {
                    kind: "rank",
                    expression: format!("rank({literal})"),
                    result: rank.to_string(),
                    proof: format!("exact row rank of {literal} = {rank}"),
                    spans,
                    values: vec![("rank".to_string(), rank.to_string())],
                }),
                Err(error) => Answer::Refused(error.to_string()),
            });
        }
        if lower.contains("inverse") {
            if matrices.len() != 1 {
                return Some(Answer::Refused(
                    "the inverse takes exactly one matrix".to_string(),
                ));
            }
            let (matrix, literal, _, _) = &matrices[0];
            return Some(match linalg::inverse(matrix) {
                Ok(inv) => Answer::Solved(Solved {
                    kind: "inverse",
                    expression: format!("inverse({literal})"),
                    result: linalg::format_matrix(&inv),
                    proof: format!(
                        "exact inverse of {literal} = {}",
                        linalg::format_matrix(&inv)
                    ),
                    spans,
                    values: vec![("inverse".to_string(), linalg::format_matrix(&inv))],
                }),
                Err(error) => Answer::Refused(error.to_string()),
            });
        }
        if lower.contains("transpose") {
            if matrices.len() != 1 {
                return Some(Answer::Refused(
                    "the transpose takes exactly one matrix".to_string(),
                ));
            }
            let (matrix, literal, _, _) = &matrices[0];
            return Some(match linalg::transpose(matrix) {
                Ok(transposed) => Answer::Solved(Solved {
                    kind: "transpose",
                    expression: format!("transpose({literal})"),
                    result: linalg::format_matrix(&transposed),
                    proof: format!(
                        "exact transpose of {literal} = {}",
                        linalg::format_matrix(&transposed)
                    ),
                    spans,
                    values: vec![("transpose".to_string(), linalg::format_matrix(&transposed))],
                }),
                Err(error) => Answer::Refused(error.to_string()),
            });
        }
        if matrices.len() == 2
            && (lower.contains("multiply")
                || lower.contains("product")
                || lower.contains(" times ")
                || question.contains('*'))
        {
            let (left, left_lit, _, _) = &matrices[0];
            let (right, right_lit, _, _) = &matrices[1];
            return Some(match linalg::multiply(left, right) {
                Ok(product) => Answer::Solved(Solved {
                    kind: "product",
                    expression: format!("{left_lit} * {right_lit}"),
                    result: linalg::format_matrix(&product),
                    proof: format!(
                        "exact matrix product {left_lit} * {right_lit} = {}",
                        linalg::format_matrix(&product)
                    ),
                    spans,
                    values: vec![("product".to_string(), linalg::format_matrix(&product))],
                }),
                Err(error) => Answer::Refused(error.to_string()),
            });
        }
        if matrices.len() == 1 && (lower.contains("multiply") || lower.contains("product")) {
            return Some(Answer::Refused(
                "a matrix product needs two matrices".to_string(),
            ));
        }
        return None;
    }
    equation_prompt(question)
}

fn strip_prefix_before_colon(segment: &str) -> &str {
    if let Some((lhs, rhs)) = segment.split_once(':') {
        if lhs.contains('=') {
            segment.strip_prefix(lhs).unwrap_or(segment)
        } else {
            rhs
        }
    } else {
        segment
    }
}

fn query_variables(text: &str, variables: &[String]) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let mut out = Vec::new();
    // `Solve for x and y: ...` names the query before the system.
    if let Some(at) = lower.find("solve for ") {
        let tail = &lower[at + "solve for ".len()..];
        let tail = tail.split([':', '?', ';']).next().unwrap_or(tail);
        for token in tail.split_whitespace() {
            let token = token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
            if variables.iter().any(|variable| variable == token)
                && !out.iter().any(|existing| existing == token)
            {
                out.push(token.to_string());
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    // The final question segment (`What is x?`, `Find x.`).
    let clauses = split_clauses(text);
    let query_segment = clauses
        .iter()
        .rev()
        .find(|segment| !segment.contains('='))
        .map(String::as_str)
        .unwrap_or("");
    let lower_query = query_segment.to_ascii_lowercase();
    let query_tail = lower_query
        .strip_prefix("what is ")
        .or_else(|| lower_query.strip_prefix("what are "))
        .or_else(|| lower_query.strip_prefix("what is the value of "))
        .or_else(|| lower_query.strip_prefix("find "))
        .or_else(|| lower_query.strip_prefix("compute "))
        .or_else(|| lower_query.strip_prefix("give "))
        .unwrap_or(&lower_query);
    for token in query_tail.split_whitespace() {
        let token = token.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
        if variables.iter().any(|variable| variable == token)
            && !out.iter().any(|existing| existing == token)
        {
            out.push(token.to_string());
        }
    }
    out
}

fn equation_prompt(question: &str) -> Option<Answer> {
    let lower = question.to_ascii_lowercase();
    let clauses = split_clauses(question);
    let eq_clauses: Vec<&String> = clauses
        .iter()
        .filter(|clause| clause.contains('='))
        .collect();
    if eq_clauses.is_empty() {
        return None;
    }
    let cue = lower.contains("solve")
        || lower.contains("system")
        || lower.contains("equation")
        || eq_clauses.len() >= 2;
    if !cue {
        return None;
    }
    let mut equations = Vec::new();
    let mut variables: Vec<String> = Vec::new();
    let mut spans = Vec::new();
    let mut equation_texts = Vec::new();
    for (index, clause) in eq_clauses.iter().enumerate() {
        let cleaned = strip_prefix_before_colon(clause).trim().to_string();
        if cleaned.is_empty() {
            continue;
        }
        let equation = match parse_equation(&cleaned) {
            Ok(equation) => equation,
            Err(error) => return Some(Answer::Refused(error)),
        };
        let text = equation.text.clone();
        for name in equation.coeffs.keys() {
            if !variables.contains(name) {
                variables.push(name.clone());
            }
        }
        equation_texts.push(text.clone());
        spans.push(format!("prompt:clause:{}:{text}", index + 1));
        equations.push(equation);
    }
    if equations.is_empty() || variables.is_empty() {
        return None;
    }
    let query = query_variables(question, &variables);
    Some(solve_system(
        "system",
        equations,
        variables,
        query,
        spans,
        equation_texts.join("; "),
    ))
}

/// Split a prompt into sentences, keeping decimal points inside numbers.
pub(crate) fn sentences(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        let next_is_digit = chars.get(at + 1).is_some_and(char::is_ascii_digit);
        let split = match ch {
            '?' | '!' | '\n' => true,
            '.' | ';' => !next_is_digit,
            _ => false,
        };
        if split {
            let part: String = chars[start..at].iter().collect();
            let part = part.trim().to_string();
            if !part.is_empty() {
                out.push(part);
            }
            start = at + 1;
        }
        at += 1;
    }
    if start < chars.len() {
        let part: String = chars[start..].iter().collect();
        let part = part.trim().to_string();
        if !part.is_empty() {
            out.push(part);
        }
    }
    out
}

/// Extract exact numbers from a phrase, in order of appearance.
pub(crate) fn numbers(text: &str) -> Vec<(Exact, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        let previous_is_alnum =
            at > 0 && (chars[at - 1].is_ascii_alphanumeric() || chars[at - 1] == '.');
        if (ch.is_ascii_digit()
            || (ch == '.' && chars.get(at + 1).is_some_and(char::is_ascii_digit)))
            && !previous_is_alnum
        {
            let start = at;
            while at < chars.len() && (chars[at].is_ascii_digit() || chars[at] == '.') {
                at += 1;
            }
            // A trailing dot is punctuation, not a decimal point.
            while at > start && chars[at - 1] == '.' {
                at -= 1;
            }
            let token: String = chars[start..at].iter().collect();
            if let Ok(value) = parse_exact(&token) {
                out.push((value, token));
            }
        } else {
            at += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solved(question: &str) -> Solved {
        match answer(question) {
            Answer::Solved(solved) => solved,
            other => panic!("expected solved for `{question}`, got {other:?}"),
        }
    }

    #[test]
    fn direct_system_solves_exactly_and_cites_equations() {
        let out = solved("Solve the system: x + y = 5, x - y = 1. What is x?");
        assert_eq!(out.kind, "system");
        assert_eq!(out.result, "x = 3");
        assert_eq!(out.values, vec![("x".to_string(), "3".to_string())]);
        assert_eq!(out.spans.len(), 2);
        assert!(out.proof.contains("verified by substitution"));
        let solved_for = solved("Solve for y: x + y = 5, x - y = 1");
        assert_eq!(solved_for.result, "y = 2");
    }

    #[test]
    fn direct_system_underdetermined_and_inconsistent_are_named() {
        assert!(matches!(
            answer("Solve the system: x + y = 5"),
            Answer::Unknown(reason) if reason.contains("underdetermined")
        ));
        assert!(matches!(
            answer("Solve the system: x + y = 5, x + y = 6"),
            Answer::Refused(reason) if reason.contains("inconsistent")
        ));
        assert!(matches!(
            answer("Solve the system: x * y = 6, x + y = 5"),
            Answer::Refused(reason) if reason.contains("not linear")
        ));
    }

    #[test]
    fn direct_matrix_operations_are_exact() {
        assert_eq!(
            solved("What is the determinant of [[1, 2], [3, 4]]?").result,
            "-2"
        );
        assert_eq!(solved("What is the rank of [[1, 2], [2, 4]]?").result, "1");
        assert_eq!(
            solved("What is the inverse of [[2, 0], [0, 4]]?").result,
            "[[0.5, 0], [0, 0.25]]"
        );
        assert_eq!(
            solved("Multiply [[1, 2], [3, 4]] by [[5, 6], [7, 8]]").result,
            "[[19, 22], [43, 50]]"
        );
        assert_eq!(
            solved("What is the transpose of [[1, 2], [3, 4]]?").result,
            "[[1, 3], [2, 4]]"
        );
        assert!(matches!(
            answer("What is the inverse of [[1, 2], [2, 4]]?"),
            Answer::Refused(reason) if reason.contains("singular")
        ));
    }

    #[test]
    fn word_problems_reduce_to_exact_linear_systems() {
        let bat = solved(
            "A bat and a ball cost 1.10 in total. The bat costs 1.00 more than the ball. How much does the ball cost?",
        );
        assert_eq!(bat.result, "ball = 0.05");
        assert!(bat.spans.len() >= 2);
        let numbers = solved(
            "The sum of two numbers is 20 and their difference is 4. What is the larger number?",
        );
        assert_eq!(numbers.result, "larger = 12");
        let consecutive = solved("Three consecutive integers sum to 24. What is the largest?");
        assert_eq!(consecutive.result, "largest = 9");
        let ages =
            solved("Alice is 3 years older than Bob. Together they are 21. How old is Alice?");
        assert_eq!(ages.result, "alice = 12");
    }

    #[test]
    fn non_math_prompts_fall_through() {
        assert_eq!(answer("Who wrote Hamlet?"), Answer::NotLinearAlgebra);
        assert_eq!(answer("What is 12% of 80?"), Answer::NotLinearAlgebra);
    }
}
