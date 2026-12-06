//! Exact rational arithmetic for calculation answers.
//!
//! A count, a percentage, a ratio, or a unit conversion is a rational number,
//! not an `f64`. This module parses and evaluates exactly; the display is a
//! terminating decimal when the denominator is 2/5-smooth, otherwise `n/d`.

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};
use std::fmt;
use std::str::FromStr;

pub type Exact = BigRational;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MathError {
    Empty,
    Invalid(String),
    DivisionByZero,
}

impl fmt::Display for MathError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(formatter, "empty expression"),
            Self::Invalid(text) => write!(formatter, "invalid number or expression: {text}"),
            Self::DivisionByZero => write!(formatter, "division by zero"),
        }
    }
}

impl std::error::Error for MathError {}

/// Parse an integer, decimal, fraction, or percentage exactly.
///
/// `3.75` is `15/4`, `12%` is `3/25`, and `3/4` is `3/4`.
pub fn parse(input: &str) -> Result<Exact, MathError> {
    let text = input.trim().replace('_', "");
    if text.is_empty() {
        return Err(MathError::Empty);
    }
    let (text, percent) = match text.strip_suffix('%') {
        Some(text) => (text.trim(), true),
        None => (text.as_str(), false),
    };
    let value = if let Some((numerator, denominator)) = text.split_once('/') {
        let numerator = parse_atom(numerator)?;
        let denominator = parse_atom(denominator)?;
        if denominator.is_zero() {
            return Err(MathError::DivisionByZero);
        }
        numerator / denominator
    } else {
        parse_atom(text)?
    };
    Ok(if percent {
        value / Exact::from_integer(BigInt::from(100))
    } else {
        value
    })
}

fn parse_atom(input: &str) -> Result<Exact, MathError> {
    let text = input.trim();
    if text.is_empty() {
        return Err(MathError::Empty);
    }
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    // Scientific notation is exact when the mantissa is decimal: `1.0e-6` is
    // 1/1,000,000. A huge exponent is refused rather than allocated.
    let (text, exponent) = match text.find(['e', 'E']) {
        Some(at) => {
            let exponent: i32 = text[at + 1..]
                .parse()
                .map_err(|_| MathError::Invalid(input.to_string()))?;
            if exponent.abs() > 1000 {
                return Err(MathError::Invalid(input.to_string()));
            }
            (&text[..at], exponent)
        }
        None => (text, 0),
    };
    let (whole, fraction) = match text.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (text, ""),
    };
    if whole.is_empty() && fraction.is_empty() {
        return Err(MathError::Invalid(input.to_string()));
    }
    if !whole.chars().all(|ch| ch.is_ascii_digit())
        || !fraction.chars().all(|ch| ch.is_ascii_digit())
    {
        return Err(MathError::Invalid(input.to_string()));
    }
    let digits = format!("{whole}{fraction}");
    let mut numerator =
        BigInt::from_str(&digits).map_err(|_| MathError::Invalid(input.to_string()))?;
    let mut denominator = BigInt::from(10u32).pow(fraction.len() as u32);
    if exponent >= 0 {
        numerator *= BigInt::from(10u32).pow(exponent as u32);
    } else {
        denominator *= BigInt::from(10u32).pow((-exponent) as u32);
    }
    let value = Exact::new(numerator, denominator);
    Ok(if negative { -value } else { value })
}

/// Evaluate `+ - * /` and parentheses over exact rationals.
pub fn eval(input: &str) -> Result<Exact, MathError> {
    let tokens = tokenize(input)?;
    if tokens.is_empty() {
        return Err(MathError::Empty);
    }
    let mut position = 0usize;
    let value = expr(&tokens, &mut position)?;
    if position != tokens.len() {
        return Err(MathError::Invalid(input.to_string()));
    }
    Ok(value)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Number(Exact),
    Plus,
    Minus,
    Star,
    Slash,
    Open,
    Close,
}

fn tokenize(input: &str) -> Result<Vec<Token>, MathError> {
    let chars: Vec<char> = input.chars().collect();
    let mut out = Vec::new();
    let mut at = 0usize;
    while at < chars.len() {
        let ch = chars[at];
        if ch.is_whitespace() {
            at += 1;
            continue;
        }
        match ch {
            '+' => {
                out.push(Token::Plus);
                at += 1;
            }
            '-' => {
                out.push(Token::Minus);
                at += 1;
            }
            '*' => {
                out.push(Token::Star);
                at += 1;
            }
            '/' => {
                out.push(Token::Slash);
                at += 1;
            }
            '(' => {
                out.push(Token::Open);
                at += 1;
            }
            ')' => {
                out.push(Token::Close);
                at += 1;
            }
            _ if ch.is_ascii_digit() || ch == '.' => {
                let start = at;
                while at < chars.len()
                    && (chars[at].is_ascii_digit() || chars[at] == '.' || chars[at] == '_')
                {
                    at += 1;
                }
                let mut text: String = chars[start..at].iter().collect();
                if at < chars.len() && chars[at] == '%' {
                    text.push('%');
                    at += 1;
                }
                out.push(Token::Number(parse(&text)?));
            }
            _ => return Err(MathError::Invalid(input.to_string())),
        }
    }
    Ok(out)
}

fn expr(tokens: &[Token], at: &mut usize) -> Result<Exact, MathError> {
    let mut value = term(tokens, at)?;
    loop {
        match tokens.get(*at) {
            Some(Token::Plus) => {
                *at += 1;
                value += term(tokens, at)?;
            }
            Some(Token::Minus) => {
                *at += 1;
                value -= term(tokens, at)?;
            }
            _ => return Ok(value),
        }
    }
}

fn term(tokens: &[Token], at: &mut usize) -> Result<Exact, MathError> {
    let mut value = factor(tokens, at)?;
    loop {
        match tokens.get(*at) {
            Some(Token::Star) => {
                *at += 1;
                value *= factor(tokens, at)?;
            }
            Some(Token::Slash) => {
                *at += 1;
                let divisor = factor(tokens, at)?;
                if divisor.is_zero() {
                    return Err(MathError::DivisionByZero);
                }
                value /= divisor;
            }
            _ => return Ok(value),
        }
    }
}

fn factor(tokens: &[Token], at: &mut usize) -> Result<Exact, MathError> {
    match tokens.get(*at) {
        Some(Token::Minus) => {
            *at += 1;
            Ok(-factor(tokens, at)?)
        }
        Some(Token::Plus) => {
            *at += 1;
            factor(tokens, at)
        }
        Some(Token::Open) => {
            *at += 1;
            let value = expr(tokens, at)?;
            match tokens.get(*at) {
                Some(Token::Close) => {
                    *at += 1;
                    Ok(value)
                }
                _ => Err(MathError::Invalid("unclosed parenthesis".to_string())),
            }
        }
        Some(Token::Number(value)) => {
            *at += 1;
            Ok(value.clone())
        }
        _ => Err(MathError::Invalid("expected a number".to_string())),
    }
}

/// An exact display: an integer, a terminating decimal, or `n/d`.
pub fn format_exact(value: &Exact) -> String {
    if value.is_integer() {
        return value.to_integer().to_string();
    }
    let negative = value.is_negative();
    let mut denominator = value.denom().clone();
    let two = BigInt::from(2u32);
    let five = BigInt::from(5u32);
    let mut twos = 0u32;
    let mut fives = 0u32;
    while (&denominator % &two).is_zero() {
        denominator /= &two;
        twos += 1;
    }
    while (&denominator % &five).is_zero() {
        denominator /= &five;
        fives += 1;
    }
    if denominator.is_one() {
        let places = twos.max(fives);
        let scale = BigInt::from(10u32).pow(places);
        let scaled = (value.numer() * &scale) / value.denom();
        let digits = scaled.abs().to_string();
        let places = places as usize;
        let mut body = if digits.len() <= places {
            format!("0.{}{}", "0".repeat(places - digits.len()), digits)
        } else {
            let split = digits.len() - places;
            format!("{}.{}", &digits[..split], &digits[split..])
        };
        while body.ends_with('0') {
            body.pop();
        }
        if body.ends_with('.') {
            body.pop();
        }
        return if negative { format!("-{body}") } else { body };
    }
    format!("{}/{}", value.numer(), value.denom())
}

/// The nearest `f64`; use only at a presentation boundary, never for a proof.
pub fn to_f64(value: &Exact) -> f64 {
    value.to_f64().unwrap_or(f64::NAN)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact(text: &str) -> Exact {
        parse(text).expect("exact")
    }

    #[test]
    fn parses_exact_forms() {
        assert_eq!(exact("3.75"), Exact::new(15.into(), 4.into()));
        assert_eq!(exact("12%"), Exact::new(3.into(), 25.into()));
        assert_eq!(exact("3/4"), Exact::new(3.into(), 4.into()));
        assert_eq!(exact("-0.5"), Exact::new((-1).into(), 2.into()));
    }

    #[test]
    fn parses_scientific_notation_exactly() {
        assert_eq!(exact("1.0e-6"), Exact::new(1.into(), 1_000_000.into()));
        assert_eq!(exact("1E3"), Exact::from_integer(1000.into()));
        assert_eq!(exact("1.5e2"), Exact::from_integer(150.into()));
        assert_eq!(exact("-2.5e-1"), Exact::new((-1).into(), 4.into()));
        assert!(parse("1e1001").is_err(), "a huge exponent is not allocated");
    }

    #[test]
    fn evaluates_with_precedence() {
        assert_eq!(eval("2 + 3 * 4").unwrap(), Exact::from_integer(14.into()));
        assert_eq!(eval("(2 + 3) * 4").unwrap(), Exact::from_integer(20.into()));
        assert_eq!(eval("1/3 + 1/6").unwrap(), Exact::new(1.into(), 2.into()));
        assert_eq!(eval("12.5% * 80").unwrap(), Exact::from_integer(10.into()));
        assert_eq!(eval("-2 * (3 - 5)").unwrap(), Exact::from_integer(4.into()));
    }

    #[test]
    fn formats_terminating_and_repeating_values() {
        assert_eq!(format_exact(&exact("1/8")), "0.125");
        assert_eq!(format_exact(&exact("-1/2")), "-0.5");
        assert_eq!(format_exact(&exact("1/3")), "1/3");
        assert_eq!(format_exact(&exact("10/4")), "2.5");
        assert_eq!(format_exact(&exact("5")), "5");
    }

    #[test]
    fn division_by_zero_refuses() {
        assert_eq!(eval("1 / 0"), Err(MathError::DivisionByZero));
        assert_eq!(parse("1/0"), Err(MathError::DivisionByZero));
    }
}
