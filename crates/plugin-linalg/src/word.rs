//! Closed word-problem templates compiled to exact linear systems.
//!
//! Each template is a declared surface form over prompt sentences. A sentence
//! that does not match a template falls through; a template that does match
//! carries every premise sentence as its span. No language model fills a slot.

use crate::{Answer, Equation, numbers, sentences, solve_system};
use rheo_math::exact::Exact;
use std::collections::BTreeMap;

fn one() -> Exact {
    Exact::from_integer(1.into())
}

fn equation(variables: &[String], rhs: Exact, text: String) -> Equation {
    let mut coeffs = BTreeMap::new();
    for name in variables {
        coeffs.insert(name.clone(), one());
    }
    Equation { coeffs, rhs, text }
}

fn clean_item(text: &str) -> Option<String> {
    let text = text
        .trim()
        .trim_matches(|ch: char| ch == ',' || ch == '.' || ch == '?' || ch == '!' || ch == ':');
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() || words.len() > 4 {
        return None;
    }
    let words = match words.first() {
        Some(word) if matches!(*word, "a" | "an" | "the") && words.len() > 1 => &words[1..],
        _ => &words[..],
    };
    if words.is_empty()
        || words.iter().any(|word| {
            !word
                .chars()
                .all(|ch| ch.is_ascii_alphabetic() || ch == '-' || ch == '\'')
        })
    {
        return None;
    }
    Some(words.join(" ").to_ascii_lowercase())
}

fn contains_word(text: &str, word: &str) -> bool {
    text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '-')
        .any(|part| part.eq_ignore_ascii_case(word))
}

fn parse_total_pair(sentence: &str) -> Option<(String, String, Exact)> {
    let lower = sentence.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("the total cost of ") {
        let (left, rest) = rest.split_once(" and ")?;
        let (right, tail) = rest
            .split_once(" is ")
            .or_else(|| rest.split_once(" are "))?;
        let (total, _) = numbers(tail).into_iter().next()?;
        return Some((clean_item(left)?, clean_item(right)?, total));
    }
    if !(lower.contains(" in total")
        || lower.contains(" altogether")
        || lower.contains(" together")
        || lower.contains(" total"))
    {
        return None;
    }
    let (index, sep) = if let Some(index) = lower.find(" cost ") {
        (index, " cost ".len())
    } else if let Some(index) = lower.find(" are ") {
        (index, " are ".len())
    } else {
        let index = lower.find(" is ")?;
        (index, " is ".len())
    };
    let left = &lower[..index];
    let right = &lower[index + sep..];
    let (total, _) = numbers(right).into_iter().last()?;
    let (a, b) = left.split_once(" and ")?;
    Some((clean_item(a)?, clean_item(b)?, total))
}

fn parse_more_less(sentence: &str, items: &[String]) -> Option<(String, String, Exact, bool)> {
    let lower = sentence.to_ascii_lowercase();
    let (index, marker_len, more) = if let Some(index) = lower.find(" more expensive than ") {
        (index, " more expensive than ".len(), true)
    } else if let Some(index) = lower.find(" more than ") {
        (index, " more than ".len(), true)
    } else if let Some(index) = lower.find(" less than ") {
        (index, " less than ".len(), false)
    } else {
        let index = lower.find(" cheaper than ")?;
        (index, " cheaper than ".len(), false)
    };
    let left = &lower[..index];
    let right = &lower[index + marker_len..];
    let subject = items.iter().find(|item| contains_word(left, item))?.clone();
    let object = items
        .iter()
        .find(|item| *item != &subject && contains_word(right, item))?
        .clone();
    let (amount, _) = numbers(left).into_iter().last()?;
    Some((subject, object, amount, more))
}

fn cost_problem(question: &str) -> Option<Answer> {
    let parts = sentences(question);
    let mut total_index = None;
    let mut total_pair = None;
    for (index, sentence) in parts.iter().enumerate() {
        if let Some(pair) = parse_total_pair(sentence) {
            total_index = Some(index);
            total_pair = Some(pair);
            break;
        }
    }
    let (total_index, (a, b, total)) = (total_index?, total_pair?);
    let items = vec![a.clone(), b.clone()];
    let mut relation_index = None;
    let mut relation = None;
    for (index, sentence) in parts.iter().enumerate() {
        if index == total_index {
            continue;
        }
        if let Some(found) = parse_more_less(sentence, &items) {
            relation_index = Some(index);
            relation = Some(found);
            break;
        }
    }
    let (relation_index, (subject, object, amount, subject_more)) = (relation_index?, relation?);
    let asked = parts.iter().rev().find_map(|sentence| {
        if !(sentence.contains('?')
            || sentence.to_ascii_lowercase().starts_with("how much")
            || sentence.to_ascii_lowercase().starts_with("what is"))
        {
            return None;
        }
        let lower = sentence.to_ascii_lowercase();
        let matches: Vec<String> = items
            .iter()
            .filter(|item| contains_word(&lower, item))
            .cloned()
            .collect();
        (matches.len() == 1).then(|| matches[0].clone())
    })?;
    let variables = vec![a.clone(), b.clone()];
    let total_text = parts[total_index].clone();
    let relation_text = parts[relation_index].clone();
    let mut eqs = Vec::new();
    eqs.push(equation(&variables, total.clone(), total_text.clone()));
    let mut relation_coeffs = BTreeMap::new();
    relation_coeffs.insert(subject.clone(), one());
    relation_coeffs.insert(object.clone(), -one());
    let rhs = if subject_more { amount } else { -amount };
    eqs.push(Equation {
        coeffs: relation_coeffs,
        rhs,
        text: relation_text.clone(),
    });
    let spans = vec![
        format!("prompt:sentence:{}:{total_text}", total_index + 1),
        format!("prompt:sentence:{}:{relation_text}", relation_index + 1),
    ];
    Some(solve_system(
        "cost_word_problem",
        eqs,
        variables,
        vec![asked],
        spans,
        format!("{total_text}; {relation_text}"),
    ))
}

fn sum_difference_problem(question: &str) -> Option<Answer> {
    let lower = question.to_ascii_lowercase();
    if !(lower.contains("sum of two numbers")
        || (lower.contains("two numbers") && lower.contains("sum")))
    {
        return None;
    }
    if !(lower.contains("difference") || lower.contains("more than the other")) {
        return None;
    }
    let parts = sentences(question);
    let premise = parts
        .iter()
        .find(|sentence| {
            let lower = sentence.to_ascii_lowercase();
            lower.contains("sum") && (lower.contains("difference") || lower.contains("other"))
        })
        .cloned()?;
    let lower_premise = premise.to_ascii_lowercase();
    let sum_clause = lower_premise
        .split(" and ")
        .find(|part| part.contains("sum"))
        .unwrap_or(&lower_premise);
    let difference_clause = lower_premise
        .split(" and ")
        .find(|part| part.contains("difference") || part.contains("other"))
        .unwrap_or(&lower_premise);
    let (sum, _) = numbers(sum_clause).into_iter().next()?;
    let (difference, _) = numbers(difference_clause).into_iter().next()?;
    let variables = vec!["larger".to_string(), "smaller".to_string()];
    let mut eqs = Vec::new();
    eqs.push(equation(&variables, sum, premise.clone()));
    let mut diff_coeffs = BTreeMap::new();
    diff_coeffs.insert("larger".to_string(), one());
    diff_coeffs.insert("smaller".to_string(), -one());
    eqs.push(Equation {
        coeffs: diff_coeffs,
        rhs: difference,
        text: premise.clone(),
    });
    let lower_question = question.to_ascii_lowercase();
    let query = if lower_question.contains("larger")
        || lower_question.contains("larger number")
        || lower_question.contains("greater")
        || lower_question.contains("bigger")
    {
        vec!["larger".to_string()]
    } else if lower_question.contains("smaller")
        || lower_question.contains("lesser")
        || lower_question.contains("smaller number")
    {
        vec!["smaller".to_string()]
    } else if lower_question.contains("two numbers")
        || lower_question.contains("both numbers")
        || lower_question.contains("what are the numbers")
    {
        variables.clone()
    } else {
        return None;
    };
    let span = format!("prompt:sentence:1:{premise}");
    Some(solve_system(
        "number_word_problem",
        eqs,
        variables,
        query,
        vec![span],
        premise,
    ))
}

fn count_word(text: &str) -> Option<usize> {
    for (word, count) in [
        ("two", 2),
        ("three", 3),
        ("four", 4),
        ("five", 5),
        ("six", 6),
    ] {
        if contains_word(text, word) {
            return Some(count);
        }
    }
    numbers(text).into_iter().find_map(|(_, token)| {
        token
            .parse::<usize>()
            .ok()
            .filter(|count| (2..=6).contains(count))
    })
}

fn consecutive_problem(question: &str) -> Option<Answer> {
    let lower = question.to_ascii_lowercase();
    if !lower.contains("consecutive integers") && !lower.contains("consecutive integer") {
        return None;
    }
    let premise = sentences(question).into_iter().find(|sentence| {
        sentence
            .to_ascii_lowercase()
            .contains("consecutive integer")
    })?;
    let lower_premise = premise.to_ascii_lowercase();
    let count = count_word(&lower_premise)?;
    if !(2..=6).contains(&count) {
        return None;
    }
    let sum_marker = [
        " sum to ",
        " sum is ",
        " add up to ",
        " total is ",
        " total of ",
    ]
    .iter()
    .find_map(|marker| lower_premise.find(marker).map(|at| at + marker.len()));
    let tail = match sum_marker {
        Some(at) => &lower_premise[at..],
        None => {
            let at = lower_premise.find("sum")?;
            &lower_premise[at..]
        }
    };
    let (sum, _) = numbers(tail).into_iter().next()?;
    let variables: Vec<String> = match count {
        2 => vec!["smallest".into(), "largest".into()],
        3 => vec!["smallest".into(), "middle".into(), "largest".into()],
        4 => vec![
            "smallest".into(),
            "second".into(),
            "third".into(),
            "largest".into(),
        ],
        5 => vec![
            "smallest".into(),
            "second".into(),
            "middle".into(),
            "fourth".into(),
            "largest".into(),
        ],
        _ => vec![
            "smallest".into(),
            "second".into(),
            "third".into(),
            "fourth".into(),
            "fifth".into(),
            "largest".into(),
        ],
    };
    let mut eqs = Vec::new();
    eqs.push(equation(&variables, sum, premise.clone()));
    for window in variables.windows(2) {
        let mut coeffs = BTreeMap::new();
        coeffs.insert(window[1].clone(), one());
        coeffs.insert(window[0].clone(), -one());
        eqs.push(Equation {
            coeffs,
            rhs: one(),
            text: format!("{} - {} = 1", window[1], window[0]),
        });
    }
    let lower_question = question.to_ascii_lowercase();
    let query = if lower_question.contains("largest") || lower_question.contains("greatest") {
        vec![variables.last().cloned().unwrap()]
    } else if lower_question.contains("smallest") || lower_question.contains("least") {
        vec![variables.first().cloned().unwrap()]
    } else if lower_question.contains("middle") {
        if count % 2 == 0 {
            return Some(Answer::Refused(
                "an even count of consecutive integers has no single middle integer".to_string(),
            ));
        }
        vec!["middle".to_string()]
    } else if lower_question.contains("second") {
        variables.get(1).cloned().map(|name| vec![name])?
    } else if lower_question.contains("what are the")
        || lower_question.contains("find the integers")
        || lower_question.contains("what are they")
    {
        variables.clone()
    } else {
        return None;
    };
    let span = format!("prompt:sentence:1:{premise}");
    let answer = solve_system(
        "consecutive_integers",
        eqs,
        variables,
        query,
        vec![span],
        premise.clone(),
    );
    if let Answer::Solved(solved) = &answer
        && solved
            .values
            .iter()
            .any(|(_, value)| value.contains('/') || value.contains('.'))
    {
        return Some(Answer::Refused(format!(
            "the stated sum {sum_text} does not give integer consecutive values",
            sum_text = solved.result
        )));
    }
    Some(answer)
}

fn age_problem(question: &str) -> Option<Answer> {
    let parts = sentences(question);
    let mut relation_index = None;
    let mut relation = None;
    for (index, sentence) in parts.iter().enumerate() {
        let lower = sentence.to_ascii_lowercase();
        let marker = lower
            .find(" years older than ")
            .map(|at| (at, " years older than ".len(), true))
            .or_else(|| {
                lower
                    .find(" years younger than ")
                    .map(|at| (at, " years younger than ".len(), false))
            });
        let Some((at, len, older)) = marker else {
            continue;
        };
        let left = lower[..at].trim();
        let (name_part, amount_part) = left.split_once(" is ")?;
        let name_a = clean_item(name_part)?;
        let right = &lower[at + len..];
        let name_b = clean_item(right)?;
        let (amount, _) = numbers(amount_part).into_iter().last()?;
        relation_index = Some(index);
        relation = Some((name_a, name_b, amount, older));
        break;
    }
    let (relation_index, (a, b, amount, a_older)) = (relation_index?, relation?);
    let total_index = parts.iter().position(|sentence| {
        let lower = sentence.to_ascii_lowercase();
        (lower.contains("together") || lower.contains("ages sum") || lower.contains("age sum"))
            && !numbers(sentence).is_empty()
    })?;
    let total_sentence = parts[total_index].clone();
    let (total, _) = numbers(&total_sentence).into_iter().last()?;
    let variables = vec![a.clone(), b.clone()];
    let mut relation_coeffs = BTreeMap::new();
    relation_coeffs.insert(a.clone(), one());
    relation_coeffs.insert(b.clone(), -one());
    let rhs = if a_older { amount } else { -amount };
    let relation_text = parts[relation_index].clone();
    let eqs = vec![
        equation(&variables, total, total_sentence.clone()),
        Equation {
            coeffs: relation_coeffs,
            rhs,
            text: relation_text.clone(),
        },
    ];
    let last_sentence = parts
        .iter()
        .rev()
        .find(|sentence| {
            let lower = sentence.to_ascii_lowercase();
            sentence.contains('?')
                || lower.starts_with("how old")
                || lower.starts_with("what is")
                || lower.starts_with("find")
        })
        .cloned()
        .unwrap_or_else(|| question.to_ascii_lowercase());
    let lower_question = last_sentence.to_ascii_lowercase();
    let query: Vec<String> = variables
        .iter()
        .filter(|name| contains_word(&lower_question, name))
        .cloned()
        .collect();
    let query = if query.is_empty() {
        variables.clone()
    } else {
        query
    };
    let spans = vec![
        format!("prompt:sentence:{}:{relation_text}", relation_index + 1),
        format!("prompt:sentence:{}:{total_sentence}", total_index + 1),
    ];
    Some(solve_system(
        "age_word_problem",
        eqs,
        variables,
        query,
        spans,
        format!("{relation_text}; {total_sentence}"),
    ))
}

pub(crate) fn try_solve(question: &str) -> Option<Answer> {
    cost_problem(question)
        .or_else(|| sum_difference_problem(question))
        .or_else(|| consecutive_problem(question))
        .or_else(|| age_problem(question))
}
