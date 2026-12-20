//! JustLogic CSV adapter: read local validation records without embedding a
//! corpus and evaluate each record through the pure propositional reader.
//!
//! Gold labels are used only for measurement after the answer; the adapter
//! never enters the answer path and contains no benchmark vocabulary.

use crate::propositional::{self, Truth};
use std::collections::BTreeMap;
use std::fs;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JustLogicExample {
    pub id: String,
    pub premises: Vec<String>,
    pub question: String,
    pub label: String,
    pub depth: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JustLogicStatus {
    Correct,
    WrongDefinite,
    WrongUncertain,
    Refused,
}

impl JustLogicStatus {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Correct => "correct",
            Self::WrongDefinite => "wrong-definite",
            Self::WrongUncertain => "wrong-uncertain",
            Self::Refused => "refused",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JustLogicEvaluation {
    pub id: String,
    pub depth: usize,
    pub gold: String,
    pub answer: Option<String>,
    pub status: JustLogicStatus,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DepthStats {
    pub total: usize,
    pub correct: usize,
    pub wrong_definite: usize,
    pub wrong_uncertain: usize,
    pub refused: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JustLogicReport {
    pub total: usize,
    pub correct: usize,
    pub wrong_definite: usize,
    pub wrong_uncertain: usize,
    pub refused: usize,
    pub by_depth: BTreeMap<usize, DepthStats>,
    pub evaluations: Vec<JustLogicEvaluation>,
}

impl JustLogicReport {
    pub fn summary(&self) -> String {
        format!(
            "justlogic: {}/{} correct, {} wrong definite, {} wrong uncertain, {} refused",
            self.correct, self.total, self.wrong_definite, self.wrong_uncertain, self.refused
        )
    }
}

fn parse_csv_records(text: &str) -> Result<Vec<Vec<String>>, String> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(ch);
            }
            continue;
        }
        match ch {
            '"' if field.is_empty() => quoted = true,
            ',' => record.push(std::mem::take(&mut field)),
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                record.push(std::mem::take(&mut field));
                if !record.iter().all(|field| field.is_empty()) {
                    records.push(std::mem::take(&mut record));
                } else {
                    record.clear();
                }
            }
            '\n' => {
                record.push(std::mem::take(&mut field));
                if !record.iter().all(|field| field.is_empty()) {
                    records.push(std::mem::take(&mut record));
                } else {
                    record.clear();
                }
            }
            other => field.push(other),
        }
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        if !record.iter().all(|field| field.is_empty()) {
            records.push(record);
        }
    }
    if quoted {
        return Err("unterminated quoted CSV field".to_string());
    }
    Ok(records)
}

fn parse_premises(raw: &str) -> Result<Vec<String>, String> {
    let raw = raw.trim();
    if !raw.starts_with('[') || !raw.ends_with(']') {
        return Ok(vec![raw.to_string()]);
    }
    let inner = &raw[1..raw.len() - 1];
    let mut chars = inner.chars().peekable();
    let mut out = Vec::new();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() || ch == ',' {
            chars.next();
            continue;
        }
        if ch != '\'' && ch != '"' {
            return Err(format!("justlogic premises: unexpected `{ch}`"));
        }
        let quote = ch;
        chars.next();
        let mut item = String::new();
        let mut closed = false;
        while let Some(next) = chars.next() {
            if next == '\\' {
                if let Some(escaped) = chars.next() {
                    match escaped {
                        'n' => item.push('\n'),
                        't' => item.push('\t'),
                        'r' => item.push('\r'),
                        other => item.push(other),
                    }
                }
            } else if next == quote {
                closed = true;
                break;
            } else {
                item.push(next);
            }
        }
        if !closed {
            return Err("justlogic premises: unterminated string".to_string());
        }
        out.push(item);
    }
    Ok(out)
}

fn column_index(header: &[String], name: &str) -> Result<usize, String> {
    header
        .iter()
        .position(|column| column.trim().eq_ignore_ascii_case(name))
        .ok_or_else(|| format!("justlogic CSV missing column `{name}`"))
}

pub fn parse_csv(text: &str) -> Result<Vec<JustLogicExample>, String> {
    let records = parse_csv_records(text)?;
    let Some(header) = records.first() else {
        return Ok(Vec::new());
    };
    let id_at = column_index(header, "id")?;
    let premises_at = column_index(header, "premises")?;
    let question_at = column_index(header, "question")?;
    let label_at = column_index(header, "label")?;
    let depth_at = header
        .iter()
        .position(|column| column.trim().eq_ignore_ascii_case("depth"))
        .unwrap_or(usize::MAX);
    let mut examples = Vec::new();
    for row in records.iter().skip(1) {
        if row.len() <= premises_at.max(question_at).max(label_at).max(id_at) {
            return Err("justlogic CSV row has too few columns".to_string());
        }
        let premises = parse_premises(row[premises_at].trim())?;
        let depth = if depth_at < row.len() {
            row[depth_at]
                .trim()
                .parse::<usize>()
                .map_err(|_| format!("justlogic invalid depth `{}`", row[depth_at]))?
        } else {
            0
        };
        examples.push(JustLogicExample {
            id: row[id_at].trim().to_string(),
            premises,
            question: row[question_at].trim().to_string(),
            label: row[label_at].trim().to_string(),
            depth,
        });
    }
    Ok(examples)
}

fn gold_truth(label: &str) -> Option<Truth> {
    match label.trim().to_ascii_lowercase().as_str() {
        "true" => Some(Truth::True),
        "false" => Some(Truth::False),
        "uncertain" | "unknown" => Some(Truth::Uncertain),
        _ => None,
    }
}

pub fn evaluate_example(example: &JustLogicExample) -> JustLogicEvaluation {
    let text = example.premises.join("\n");
    match propositional::evaluate_document(&text, &example.question) {
        Ok(outcome) => {
            let answer = outcome.truth.label().to_string();
            let Some(gold) = gold_truth(&example.label) else {
                return JustLogicEvaluation {
                    id: example.id.clone(),
                    depth: example.depth,
                    gold: example.label.clone(),
                    answer: Some(answer),
                    status: JustLogicStatus::Refused,
                    reason: format!("unsupported gold label `{}`", example.label),
                };
            };
            if outcome.truth == gold {
                JustLogicEvaluation {
                    id: example.id.clone(),
                    depth: example.depth,
                    gold: example.label.clone(),
                    answer: Some(answer),
                    status: JustLogicStatus::Correct,
                    reason: String::new(),
                }
            } else if outcome.truth == Truth::Uncertain {
                JustLogicEvaluation {
                    id: example.id.clone(),
                    depth: example.depth,
                    gold: example.label.clone(),
                    answer: Some(answer),
                    status: JustLogicStatus::WrongUncertain,
                    reason: format!("expected {} but answered UNCERTAIN", example.label),
                }
            } else {
                JustLogicEvaluation {
                    id: example.id.clone(),
                    depth: example.depth,
                    gold: example.label.clone(),
                    answer: Some(answer.clone()),
                    status: JustLogicStatus::WrongDefinite,
                    reason: format!("expected {} but answered {}", example.label, answer),
                }
            }
        }
        Err(error) => JustLogicEvaluation {
            id: example.id.clone(),
            depth: example.depth,
            gold: example.label.clone(),
            answer: None,
            status: JustLogicStatus::Refused,
            reason: format!("propositional fragment: {error}"),
        },
    }
}

pub fn evaluate_csv_text(text: &str) -> Result<JustLogicReport, String> {
    let examples = parse_csv(text)?;
    let mut report = JustLogicReport::default();
    for example in &examples {
        let evaluation = evaluate_example(example);
        report.total += 1;
        let depth = report.by_depth.entry(example.depth).or_default();
        depth.total += 1;
        match evaluation.status {
            JustLogicStatus::Correct => {
                report.correct += 1;
                depth.correct += 1;
            }
            JustLogicStatus::WrongDefinite => {
                report.wrong_definite += 1;
                depth.wrong_definite += 1;
            }
            JustLogicStatus::WrongUncertain => {
                report.wrong_uncertain += 1;
                depth.wrong_uncertain += 1;
            }
            JustLogicStatus::Refused => {
                report.refused += 1;
                depth.refused += 1;
            }
        }
        report.evaluations.push(evaluation);
    }
    Ok(report)
}

pub fn evaluate_csv_file(path: &str) -> Result<JustLogicReport, String> {
    let text = fs::read_to_string(path)
        .map_err(|error| format!("read justlogic CSV `{path}`: {error}"))?;
    evaluate_csv_text(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quoted_csv_and_measurement_only_uses_gold_after_answer() {
        let csv = "id,premises,conclusion,question,label,arg,statements,depth\n\
1,\"[\"\"It rains.\"\",\"\"The ground is wet.\"\"]\",,The ground is wet.,TRUE,,,2\n\
2,\"[\"\"It rains.\"\",\"\"The ground is wet.\"\"]\",,It rains.,FALSE,,,2\n";
        let examples = parse_csv(csv).expect("CSV");
        assert_eq!(examples.len(), 2);
        assert_eq!(examples[0].premises.len(), 2);
        assert_eq!(
            parse_premises("[\"A person's claim.\", 'Another, with comma.']").expect("mixed"),
            vec![
                "A person's claim.".to_string(),
                "Another, with comma.".to_string()
            ]
        );
        let report = evaluate_csv_text(csv).expect("report");
        assert_eq!(report.total, 2);
        assert_eq!(report.wrong_definite, 1);
        assert_eq!(report.by_depth.get(&2).map(|depth| depth.total), Some(2));
        assert!(report.summary().starts_with("justlogic: "));
    }
}
