//! Explicit calculation and unit-conversion questions, evaluated exactly.
//!
//! Only a question that reduces to numbers, physical units, and `+ - * / %` is
//! a calculation. A document question falls through to the reader; division by
//! zero or an incompatible unit dimension refuses.

use rheo_math::{eval, format_exact, units};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calc {
    /// The normalized expression, e.g. `12% * 80` or `2 feet + 6 inches`.
    pub expression: String,
    /// The exact result, e.g. `9.6`, `3/7`, or `30 inches`.
    pub exact: String,
    /// The computation, including any exact unit conversion.
    pub proof: String,
}

/// `Ok(None)` when the question is not arithmetic or unit conversion; `Err`
/// when it is arithmetic/unit-typed but invalid (division by zero or
/// incompatible dimensions).
pub fn parse(question: &str) -> Result<Option<Calc>, String> {
    if let Some(calc) = parse_conversion(question)? {
        return Ok(Some(calc));
    }
    if let Some(calc) = parse_word_arithmetic(question)? {
        return Ok(Some(calc));
    }
    let Some(expression) = normalize(question) else {
        return Ok(None);
    };
    if let Some(calc) = parse_unit_sum(&expression)? {
        return Ok(Some(calc));
    }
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

/// `What is the sum of 2 and 3?`, `What is the product of 6 and 7?`,
/// `What is the difference between 10 and 4?`, `What is the quotient of 10
/// and 2?`. Both operands must be numeric; a document question falls through.
fn parse_word_arithmetic(question: &str) -> Result<Option<Calc>, String> {
    let text = question.trim().trim_end_matches('?').trim().to_lowercase();
    let text = text
        .strip_prefix("what is ")
        .or_else(|| text.strip_prefix("what's "))
        .or_else(|| text.strip_prefix("calculate "))
        .or_else(|| text.strip_prefix("compute "))
        .unwrap_or(&text)
        .trim();
    let rest = text.strip_prefix("the ").unwrap_or(text).trim();
    for (prefix, op) in [
        ("sum of ", "+"),
        ("product of ", "*"),
        ("difference between ", "-"),
        ("difference of ", "-"),
        ("quotient of ", "/"),
    ] {
        let Some(after) = rest.strip_prefix(prefix) else {
            continue;
        };
        let Some((left, right)) = after.split_once(" and ") else {
            return Ok(None);
        };
        let (left, right) = (left.trim(), right.trim());
        if !numeric_operand(left) || !numeric_operand(right) {
            return Ok(None);
        }
        let expression = format!("{left} {op} {right}");
        let value = eval(&expression).map_err(|error| error.to_string())?;
        let exact = format_exact(&value);
        return Ok(Some(Calc {
            proof: format!("{expression} = {exact}"),
            expression,
            exact,
        }));
    }
    Ok(None)
}

fn numeric_operand(text: &str) -> bool {
    !text.is_empty()
        && text.chars().any(|ch| ch.is_ascii_digit())
        && text
            .chars()
            .all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | '-' | '+'))
}

/// `Convert 12 feet to inches` or `How many inches are in 12 feet?`.
fn parse_conversion(question: &str) -> Result<Option<Calc>, String> {
    let text = question.trim().trim_end_matches('?').trim().to_lowercase();
    if let Some(rest) = text.strip_prefix("convert ") {
        let Some((lhs, rhs)) = rest.split_once(" to ").or_else(|| rest.split_once(" in ")) else {
            return Ok(None);
        };
        let Ok(qty) = units::parse_quantity(lhs.trim()) else {
            return Ok(None);
        };
        let Some(target) = units::lookup_physical(rhs.trim()) else {
            return Ok(None);
        };
        if units::lookup_physical(&qty.unit.name).is_none() {
            return Ok(None);
        }
        let (converted, _) =
            units::convert(&qty.value, &qty.unit, &target).map_err(|e| e.to_string())?;
        let exact = format!("{} {}", format_exact(&converted), target.name);
        let expression = format!(
            "{} {} -> {}",
            format_exact(&qty.value),
            qty.unit.name,
            target.name
        );
        return Ok(Some(Calc {
            proof: format!("{} {} = {exact}", format_exact(&qty.value), qty.unit.name),
            expression,
            exact,
        }));
    }
    if let Some(rest) = text.strip_prefix("how many ") {
        let Some((unit_part, qty_part)) = rest
            .split_once(" are in ")
            .or_else(|| rest.split_once(" in "))
        else {
            return Ok(None);
        };
        let Some(target) = units::lookup_physical(unit_part.trim()) else {
            return Ok(None);
        };
        let Ok(qty) = units::parse_quantity(qty_part.trim()) else {
            return Ok(None);
        };
        if units::lookup_physical(&qty.unit.name).is_none() {
            return Ok(None);
        }
        let (converted, _) =
            units::convert(&qty.value, &qty.unit, &target).map_err(|e| e.to_string())?;
        let exact = format!("{} {}", format_exact(&converted), target.name);
        let expression = format!(
            "{} {} -> {}",
            format_exact(&qty.value),
            qty.unit.name,
            target.name
        );
        return Ok(Some(Calc {
            proof: format!("{} {} = {exact}", format_exact(&qty.value), qty.unit.name),
            expression,
            exact,
        }));
    }
    Ok(None)
}

/// `2 feet + 6 inches`, `3 hours - 45 minutes`, `2 kg + 500 g`.
/// Only triggers when BOTH sides parse as known physical/currency quantities.
fn parse_unit_sum(expression: &str) -> Result<Option<Calc>, String> {
    let (lhs, rhs, add) = if let Some((l, r)) = expression.split_once(" + ") {
        (l.trim(), r.trim(), true)
    } else if let Some((l, r)) = expression.split_once(" - ") {
        (l.trim(), r.trim(), false)
    } else {
        return Ok(None);
    };
    let (Ok(left), Ok(right)) = (units::parse_quantity(lhs), units::parse_quantity(rhs)) else {
        return Ok(None);
    };
    if units::lookup_physical(&left.unit.name).is_none()
        || units::lookup_physical(&right.unit.name).is_none()
    {
        return Ok(None);
    }
    let (result, conversion) =
        units::combine(&left, &right, add).map_err(|error| error.to_string())?;
    let exact = format!("{} {}", format_exact(&result.value), result.unit.name);
    let op = if add { "+" } else { "-" };
    let proof = match conversion {
        Some(conv) => format!("{lhs} {op} {rhs} = {exact} ({conv})"),
        None => format!("{lhs} {op} {rhs} = {exact}"),
    };
    Ok(Some(Calc {
        expression: format!("{lhs} {op} {rhs}"),
        exact,
        proof,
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
            .is_some_and(|ch| ch.is_ascii_digit() || ch == '(' || ch == '-' || ch == '$')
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
            ("What is the sum of 2 and 3?", "5"),
            ("What is the product of 6 and 7?", "42"),
            ("What is the difference between 10 and 4?", "6"),
            ("What is the quotient of 10 and 2?", "5"),
        ] {
            let calc = parse(question).expect("parse").expect("calculation");
            assert_eq!(calc.exact, exact, "{question}");
        }
    }

    #[test]
    fn unit_calculations_and_conversions() {
        let calc = parse("What is 2 feet + 6 inches?").unwrap().unwrap();
        assert_eq!(calc.exact, "30 inches");
        assert!(calc.proof.contains("2 feet = 24 inches"));

        let calc = parse("What is 3 hours - 45 minutes?").unwrap().unwrap();
        assert_eq!(calc.exact, "135 minutes");

        let calc = parse("Convert 12 feet to inches").unwrap().unwrap();
        assert_eq!(calc.exact, "144 inches");

        let calc = parse("How many g are in 2.5 kg?").unwrap().unwrap();
        assert_eq!(calc.exact, "2500 g");
    }

    #[test]
    fn incompatible_units_refuse() {
        assert!(parse("What is 2 feet + 3 pounds?").is_err());
        assert!(parse("Convert 12 feet to pounds").is_err());
    }

    #[test]
    fn document_questions_fall_through() {
        assert!(parse("What is 12% of the document?").unwrap().is_none());
        assert!(parse("What is the Primordial Basis?").unwrap().is_none());
        assert!(parse("Who saw Alia?").unwrap().is_none());
        assert!(parse("What is 1984?").unwrap().is_none());
        assert!(parse("What is the sum of x and y?").unwrap().is_none());
        assert!(parse("What is the sum of 2 and the document?").unwrap().is_none());
    }

    #[test]
    fn division_by_zero_refuses() {
        assert!(parse("What is 1/0?").is_err());
    }
}
