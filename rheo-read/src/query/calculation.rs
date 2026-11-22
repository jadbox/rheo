//! Explicit calculation questions, evaluated exactly.
//!
//! Only a question that reduces to numbers and `+ - * / %` is a calculation.
//! A document question that happens to contain a percentage falls through to
//! the reader; a malformed arithmetic expression refuses.

use rheo_math::{eval, format_exact};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calc {
    /// The normalized expression, e.g. `12% * 80`.
    pub expression: String,
    /// The exact result, e.g. `9.6` or `3/7`.
    pub exact: String,
    /// The computation, e.g. `12% * 80 = 9.6`.
    pub proof: String,
}

/// `Ok(None)` when the question is not arithmetic; `Err` when it is arithmetic
/// but malformed (division by zero).
pub fn parse(question: &str) -> Result<Option<Calc>, String> {
    let Some(expression) = normalize(question) else {
        return Ok(None);
    };
    if !expression.chars().any(|ch| ch.is_ascii_digit())
        || !expression
            .chars()
            .any(|ch| matches!(ch, '+' | '-' | '*' | '/' | '%'))
    {
        return Ok(None);
    }
    // A letter or a stray word is a document question, not a calculation.
    if !expression.chars().all(|ch| {
        ch.is_ascii_digit() || matches!(ch, '.' | '+' | '-' | '*' | '/' | '%' | '(' | ')' | ' ')
    }) {
        return Ok(None);
    }
    let value = eval(&expression).map_err(|error| error.to_string())?;
    let exact = format_exact(&value);
    Ok(Some(Calc {
        expression: expression.clone(),
        proof: format!("{expression} = {exact}"),
        exact,
    }))
}

fn normalize(question: &str) -> Option<String> {
    let mut text = question.trim().trim_end_matches('?').trim().to_lowercase();
    let prefixes = [
        "what is the value of ",
        "what is ",
        "what's ",
        "how much is ",
        "calculate ",
        "compute ",
        "evaluate ",
    ];
    let mut prefixed = false;
    for prefix in prefixes {
        if let Some(rest) = text.strip_prefix(prefix) {
            text = rest.trim().to_string();
            prefixed = true;
            break;
        }
    }
    // A bare expression is accepted; a bare number is not a calculation.
    if !prefixed
        && !text
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_digit() || ch == '(' || ch == '-')
    {
        return None;
    }
    let mut expression = text;
    for (from, to) in [
        (" percent of ", "% * "),
        (" percent ", "%"),
        ("% of ", "% * "),
        (" multiplied by ", " * "),
        (" divided by ", " / "),
        (" plus ", " + "),
        (" minus ", " - "),
        (" times ", " * "),
        (" of ", " * "),
        (" over ", " / "),
    ] {
        expression = expression.replace(from, to);
    }
    expression = expression.replace(" %", "%");
    let expression = expression.split_whitespace().collect::<Vec<_>>().join(" ");
    if expression.is_empty() {
        None
    } else {
        Some(expression)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_forms() {
        for (question, exact) in [
            ("What is 2 + 3 * 4?", "14"),
            ("What is (2 + 3) * 4?", "20"),
            ("What is 12% of 80?", "9.6"),
            ("What is 3/4 of 200?", "150"),
            ("What is 15 percent of 240?", "36"),
            ("What is 1/3 + 1/6?", "0.5"),
            ("What is 0.1 + 0.2?", "0.3"),
            ("2 + 2", "4"),
        ] {
            let calc = parse(question).expect("parse").expect("calculation");
            assert_eq!(calc.exact, exact, "{question}");
        }
    }

    #[test]
    fn document_questions_fall_through() {
        assert!(parse("What is 12% of the document?").unwrap().is_none());
        assert!(parse("What is the Primordial Basis?").unwrap().is_none());
        assert!(parse("Who saw Alia?").unwrap().is_none());
        assert!(parse("What is 1984?").unwrap().is_none());
    }

    #[test]
    fn division_by_zero_refuses() {
        assert!(parse("What is 1/0?").is_err());
    }
}
