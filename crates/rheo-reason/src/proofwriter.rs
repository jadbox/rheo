//! ProofWriter adapter: map facts/rules into local frames, evaluate, and
//! replay proof certificates.
//!
//! No benchmark corpus is embedded here. The adapter accepts ProofWriter JSONL
//! records (flexible across `theory` strings/arrays and proof strings/lists),
//! reads the natural-language theory with the first-order local-frame reader,
//! and emits a deterministic certificate whose replay re-evaluates the
//! example and checks every atom/guard frame/span path.

use crate::first_order::{Outcome, evaluate_closed_world_hypothesis, evaluate_document};
use crate::local_frame::{FrameProvenance, MissingLink, ReadingProvenance};
use crate::propositional::Truth;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GoldAnswer {
    True,
    False,
    Unknown,
}

impl GoldAnswer {
    pub fn parse(text: &str) -> Result<Self, String> {
        match text.trim().to_ascii_lowercase().as_str() {
            "true" => Ok(Self::True),
            "false" => Ok(Self::False),
            "unknown" | "uncertain" => Ok(Self::Unknown),
            other => Err(format!("unsupported ProofWriter answer `{other}`")),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::True => "True",
            Self::False => "False",
            Self::Unknown => "Unknown",
        }
    }

    fn from_truth(truth: Truth) -> Self {
        match truth {
            Truth::True => Self::True,
            Truth::False => Self::False,
            Truth::Uncertain => Self::Unknown,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofWriterExample {
    pub id: String,
    pub theory: String,
    pub question: String,
    pub answer: GoldAnswer,
    pub official_proof: Vec<String>,
}

impl ProofWriterExample {
    pub fn theory_text(&self) -> String {
        self.theory.clone()
    }

    pub fn proof_uses_naf(&self) -> bool {
        self.official_proof.iter().any(|chunk| {
            chunk
                .split(|ch: char| !ch.is_ascii_alphanumeric())
                .any(|word| word.to_ascii_lowercase().starts_with("naf"))
        })
    }
}

fn flatten_proof_value(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Null => {}
        Value::String(text) => {
            for line in text.lines() {
                let line = line.trim();
                if !line.is_empty() {
                    out.push(line.to_string());
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                flatten_proof_value(item, out);
            }
        }
        Value::Object(map) => {
            for key in ["steps", "proof", "proofs", "text", "conclusion"] {
                if let Some(item) = map.get(key) {
                    flatten_proof_value(item, out);
                }
            }
        }
        other => out.push(other.to_string()),
    }
}

fn extract_theory(value: &Value) -> Result<String, String> {
    match value {
        Value::String(text) => Ok(text.trim().to_string()),
        Value::Array(items) => {
            let mut parts = Vec::new();
            for item in items {
                match item {
                    Value::String(text) => parts.push(text.trim().to_string()),
                    Value::Object(map) => {
                        for key in ["text", "sentence", "premise", "rule", "fact"] {
                            if let Some(Value::String(text)) = map.get(key) {
                                parts.push(text.trim().to_string());
                                break;
                            }
                        }
                    }
                    other => parts.push(other.to_string()),
                }
            }
            parts.retain(|part| !part.is_empty());
            if parts.is_empty() {
                Err("empty ProofWriter theory".to_string())
            } else {
                Ok(parts.join("\n"))
            }
        }
        Value::Object(map) => {
            let mut parts = Vec::new();
            for key in ["facts", "rules", "sentences"] {
                if let Some(Value::Array(items)) = map.get(key) {
                    for entry in items {
                        if let Value::String(text) = entry {
                            parts.push(text.trim().to_string());
                        }
                    }
                }
            }
            parts.retain(|part| !part.is_empty());
            if parts.is_empty() {
                Err("ProofWriter theory object has no facts/rules".to_string())
            } else {
                Ok(parts.join("\n"))
            }
        }
        _ => Err("missing or unsupported ProofWriter theory".to_string()),
    }
}

fn split_context_sentences(context: &str) -> Vec<String> {
    let bytes = context.as_bytes();
    let mut markers = Vec::new();
    for index in 0..bytes.len() {
        if (index == 0 || bytes[index - 1].is_ascii_whitespace())
            && context[index..].starts_with("sent")
        {
            let mut digits = index + 4;
            while digits < bytes.len() && bytes[digits].is_ascii_digit() {
                digits += 1;
            }
            if digits > index + 4 && bytes.get(digits) == Some(&b':') {
                markers.push((index, digits + 1));
            }
        }
    }
    let mut out = Vec::new();
    for (offset, (start, content)) in markers.iter().enumerate() {
        let end = markers
            .get(offset + 1)
            .map(|(next, _)| *next)
            .unwrap_or(bytes.len());
        let sentence = context[*content..end].trim();
        if !sentence.is_empty() {
            out.push(sentence.to_string());
        }
        let _ = start;
    }
    out
}

fn parse_marker_value(text: &str, marker: &str) -> Option<String> {
    let at = text.find(marker)?;
    let rest = &text[at + marker.len()..];
    let value = rest.split(';').next().unwrap_or(rest).trim();
    (!value.is_empty()).then(|| value.to_string())
}

fn parse_translation_record(value: &Value, en: &str) -> Result<ProofWriterExample, String> {
    let question_marker = "$question$ = ";
    let context_marker = "$context$ = ";
    let question_at = en
        .find(question_marker)
        .ok_or_else(|| "ProofWriter translation missing $question$".to_string())?
        + question_marker.len();
    let context_at = en
        .find(context_marker)
        .ok_or_else(|| "ProofWriter translation missing $context$".to_string())?;
    let question = en[question_at..context_at]
        .trim()
        .trim_end_matches(';')
        .trim()
        .to_string();
    if question.is_empty() {
        return Err("ProofWriter translation has empty question".to_string());
    }
    let context = en[context_at + context_marker.len()..].trim();
    let sentences = split_context_sentences(context);
    if sentences.is_empty() {
        return Err("ProofWriter translation has empty context".to_string());
    }
    let mut answer_text = value
        .get("answer")
        .and_then(Value::as_str)
        .map(str::to_string);
    let mut proof_chunks = Vec::new();
    let ro = value
        .get("translation")
        .and_then(|translation| translation.get("ro"))
        .and_then(Value::as_str);
    if let Some(ro) = ro {
        if let Some(answer) = parse_marker_value(ro, "$answer$ = ") {
            answer_text = Some(answer);
        }
        if let Some(proof_at) = ro.find("$proof$ = ") {
            let proof_text = &ro[proof_at + "$proof$ = ".len()..];
            for chunk in proof_text.split(" ; ") {
                let chunk = chunk.trim();
                if !chunk.is_empty() {
                    proof_chunks.push(chunk.to_string());
                }
            }
        }
    }
    let answer = answer_text
        .as_deref()
        .ok_or_else(|| "ProofWriter translation missing answer".to_string())?;
    let answer = GoldAnswer::parse(answer)?;
    let id = value
        .get("id")
        .map(|id| match id {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .unwrap_or_default();
    Ok(ProofWriterExample {
        id,
        theory: sentences.join("\n"),
        question,
        answer,
        official_proof: proof_chunks,
    })
}

pub fn parse_example_value(value: &Value) -> Result<ProofWriterExample, String> {
    if let Some(en) = value
        .get("translation")
        .and_then(|translation| translation.get("en"))
        .and_then(Value::as_str)
        && en.contains("$question$")
        && en.contains("$context$")
    {
        return parse_translation_record(value, en);
    }
    let id = value
        .get("id")
        .map(|id| match id {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .unwrap_or_default();
    let theory = value
        .get("theory")
        .or_else(|| value.get("premises"))
        .ok_or_else(|| "missing ProofWriter theory".to_string())?;
    let theory = extract_theory(theory)?;
    let question = value
        .get("question")
        .or_else(|| value.get("query"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| "missing ProofWriter question".to_string())?
        .to_string();
    let answer = value
        .get("answer")
        .or_else(|| value.get("label"))
        .and_then(Value::as_str)
        .ok_or_else(|| "missing ProofWriter answer".to_string())?;
    let answer = GoldAnswer::parse(answer)?;
    let mut official_proof = Vec::new();
    for key in ["proof", "proofs"] {
        if let Some(proof) = value.get(key) {
            flatten_proof_value(proof, &mut official_proof);
        }
    }
    Ok(ProofWriterExample {
        id,
        theory,
        question,
        answer,
        official_proof,
    })
}

pub fn parse_jsonl(jsonl: &str) -> Result<Vec<ProofWriterExample>, String> {
    let mut examples = Vec::new();
    for (index, line) in jsonl.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let value: Value = serde_json::from_str(line)
            .map_err(|error| format!("ProofWriter line {}: {error}", index + 1))?;
        let mut example = parse_example_value(&value)
            .map_err(|error| format!("ProofWriter line {}: {error}", index + 1))?;
        if example.id.is_empty() {
            example.id = format!("line-{}", index + 1);
        }
        examples.push(example);
    }
    Ok(examples)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProofCertificate {
    pub id: String,
    pub answer: GoldAnswer,
    pub proof_kind: String,
    pub steps: usize,
    pub branches: usize,
    pub readings: usize,
    pub spans: Vec<usize>,
    pub frames: Vec<FrameProvenance>,
    pub reading_provenance: Vec<ReadingProvenance>,
    pub missing_links: Vec<MissingLink>,
    pub hypothetical_assumptions: Vec<String>,
    pub closed_world: bool,
    pub official_proof: Vec<String>,
}

impl ProofCertificate {
    fn from_outcome(example: &ProofWriterExample, outcome: &Outcome, closed_world: bool) -> Self {
        let mut spans = outcome.premises.clone();
        spans.sort_unstable();
        spans.dedup();
        Self {
            id: example.id.clone(),
            answer: GoldAnswer::from_truth(outcome.truth),
            proof_kind: outcome.proof_kind.to_string(),
            steps: outcome.steps,
            branches: outcome.branches,
            readings: outcome.readings,
            spans,
            frames: outcome.frames.clone(),
            reading_provenance: outcome.reading_provenance.clone(),
            missing_links: outcome.missing_links.clone(),
            hypothetical_assumptions: outcome.hypothetical_assumptions.clone(),
            closed_world,
            official_proof: example.official_proof.clone(),
        }
    }

    /// Check that every reading atom/guard has a frame with rules and spans.
    pub fn provenance_complete(&self) -> bool {
        if !self
            .frames
            .iter()
            .all(|frame| frame.arity >= 1 && !frame.rules.is_empty() && !frame.spans.is_empty())
        {
            return false;
        }
        self.reading_provenance.iter().all(|trace| {
            !trace.rules.is_empty()
                && !trace.atoms.is_empty()
                && trace
                    .atoms
                    .iter()
                    .chain(trace.guards.iter())
                    .all(|key| self.frames.iter().any(|frame| &frame.key == key))
        })
    }

    /// Re-run the example and check the certificate matches the fresh outcome
    /// and every atom/guard frame/span path.
    pub fn replay(&self, example: &ProofWriterExample) -> bool {
        if !self.provenance_complete() {
            return false;
        }
        let outcome = if self.closed_world {
            evaluate_closed_world_hypothesis(&example.theory_text(), &example.question)
        } else {
            evaluate_document(&example.theory_text(), &example.question)
        };
        let Ok(outcome) = outcome else {
            return false;
        };
        self == &Self::from_outcome(example, &outcome, self.closed_world)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvalStatus {
    Correct,
    Wrong,
    Refused,
}

impl EvalStatus {
    pub fn code(self) -> &'static str {
        match self {
            Self::Correct => "correct",
            Self::Wrong => "wrong",
            Self::Refused => "refused",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evaluation {
    pub id: String,
    pub expected: GoldAnswer,
    pub predicted: Option<GoldAnswer>,
    pub status: EvalStatus,
    pub refusal: Option<String>,
    pub replayed: bool,
    pub naf_dependent: bool,
    pub certificate: Option<ProofCertificate>,
}

pub fn evaluate_example(example: &ProofWriterExample) -> Evaluation {
    evaluate_example_with_mode(example, false)
}

pub fn evaluate_example_closed_world_hypothesis(example: &ProofWriterExample) -> Evaluation {
    evaluate_example_with_mode(example, true)
}

fn evaluate_example_with_mode(example: &ProofWriterExample, closed_world: bool) -> Evaluation {
    let naf_dependent = example.proof_uses_naf();
    let outcome = if closed_world {
        evaluate_closed_world_hypothesis(&example.theory_text(), &example.question)
    } else {
        evaluate_document(&example.theory_text(), &example.question)
    };
    match outcome {
        Ok(outcome) => {
            let predicted = GoldAnswer::from_truth(outcome.truth);
            let certificate = ProofCertificate::from_outcome(example, &outcome, closed_world);
            let replayed = certificate.replay(example);
            let status = if predicted == example.answer {
                EvalStatus::Correct
            } else {
                EvalStatus::Wrong
            };
            Evaluation {
                id: example.id.clone(),
                expected: example.answer,
                predicted: Some(predicted),
                status,
                refusal: None,
                replayed,
                naf_dependent,
                certificate: Some(certificate),
            }
        }
        Err(error) => Evaluation {
            id: example.id.clone(),
            expected: example.answer,
            predicted: None,
            status: EvalStatus::Refused,
            refusal: Some(error.to_string()),
            replayed: false,
            naf_dependent,
            certificate: None,
        },
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AdapterReport {
    pub total: usize,
    pub correct: usize,
    pub wrong: usize,
    pub refused: usize,
    pub replayed: usize,
    pub naf_disagreements: usize,
    pub evaluations: Vec<Evaluation>,
}

impl AdapterReport {
    pub fn summary(&self) -> String {
        format!(
            "proofwriter: {}/{} correct, {} wrong ({} NAF-dependent), {} refused, {} replayed",
            self.correct,
            self.total,
            self.wrong,
            self.naf_disagreements,
            self.refused,
            self.replayed
        )
    }
}

pub fn evaluate_examples(examples: &[ProofWriterExample]) -> AdapterReport {
    let evaluations: Vec<Evaluation> = examples.iter().map(evaluate_example).collect();
    let mut report = AdapterReport {
        total: evaluations.len(),
        evaluations,
        ..AdapterReport::default()
    };
    for evaluation in &report.evaluations {
        match evaluation.status {
            EvalStatus::Correct => report.correct += 1,
            EvalStatus::Wrong => report.wrong += 1,
            EvalStatus::Refused => report.refused += 1,
        }
        if evaluation.replayed {
            report.replayed += 1;
        }
        if evaluation.status == EvalStatus::Wrong && evaluation.naf_dependent {
            report.naf_disagreements += 1;
        }
    }
    report
}

pub fn evaluate_jsonl(jsonl: &str) -> Result<AdapterReport, String> {
    let examples = parse_jsonl(jsonl)?;
    Ok(evaluate_examples(&examples))
}

pub fn evaluate_jsonl_file(path: impl AsRef<std::path::Path>) -> Result<AdapterReport, String> {
    let path = path.as_ref();
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    evaluate_jsonl(&text)
}

pub fn evaluate_jsonl_closed_world_hypothesis(jsonl: &str) -> Result<AdapterReport, String> {
    let examples = parse_jsonl(jsonl)?;
    let evaluations: Vec<Evaluation> = examples
        .iter()
        .map(evaluate_example_closed_world_hypothesis)
        .collect();
    let mut report = AdapterReport {
        total: evaluations.len(),
        evaluations,
        ..AdapterReport::default()
    };
    for evaluation in &report.evaluations {
        match evaluation.status {
            EvalStatus::Correct => report.correct += 1,
            EvalStatus::Wrong => report.wrong += 1,
            EvalStatus::Refused => report.refused += 1,
        }
        if evaluation.replayed {
            report.replayed += 1;
        }
        if evaluation.status == EvalStatus::Wrong && evaluation.naf_dependent {
            report.naf_disagreements += 1;
        }
    }
    Ok(report)
}

pub fn evaluate_jsonl_file_closed_world_hypothesis(
    path: impl AsRef<std::path::Path>,
) -> Result<AdapterReport, String> {
    let path = path.as_ref();
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("read {}: {error}", path.display()))?;
    evaluate_jsonl_closed_world_hypothesis(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"id":"pw-true","theory":"The tiger is big. If the tiger is big then the tiger is round.","question":"The tiger is round.","answer":"True","proof":["The tiger is big.","Therefore the tiger is round."]}
{"id":"pw-false","theory":"The tiger is not round.","question":"The tiger is round.","answer":"False","proof":"The tiger is not round."}
{"id":"pw-unknown","theory":"The tiger is big.","question":"The tiger is round.","answer":"Unknown"}
{"id":"pw-array","theory":["The cat is small.","If the cat is small then the cat is quick."],"question":"The cat is quick.","answer":"True","proofs":[{"steps":["The cat is small."]}]}
"#;

    #[test]
    fn parses_and_replays_proofwriter_jsonl() {
        let examples = parse_jsonl(SAMPLE).expect("parse");
        let report = evaluate_examples(&examples);
        assert_eq!(report.total, 4, "{}", report.summary());
        assert_eq!(report.correct, 4, "{}", report.summary());
        assert_eq!(report.wrong, 0, "{}", report.summary());
        assert_eq!(report.refused, 0, "{}", report.summary());
        assert_eq!(report.replayed, 4, "{}", report.summary());
        assert!(report.summary().contains("4/4 correct"));
        for evaluation in &report.evaluations {
            let certificate = evaluation.certificate.as_ref().expect("certificate");
            assert!(certificate.provenance_complete(), "{certificate:?}");
            assert!(!certificate.reading_provenance.is_empty());
            assert!(!certificate.frames.is_empty());
            let example = examples
                .iter()
                .find(|example| example.id == evaluation.id)
                .expect("example");
            assert!(certificate.replay(example));
        }
    }

    #[test]
    fn replay_rejects_tampered_certificates_and_reports_refusals() {
        let examples = parse_jsonl(SAMPLE).expect("parse");
        let evaluation = evaluate_example(&examples[0]);
        let mut tampered = evaluation.certificate.clone().expect("certificate");
        tampered.answer = GoldAnswer::False;
        assert!(!tampered.replay(&examples[0]));
        assert!(
            evaluation
                .certificate
                .expect("certificate")
                .official_proof
                .len()
                == 2
        );

        let refused = evaluate_example(
            &parse_jsonl(
                r#"{"id":"pw-refused","theory":"All people whose dogs bark are tired. Rina is tired.","question":"Rina is tired.","answer":"True"}"#,
            )
            .expect("parse")[0],
        );
        assert_eq!(refused.status, EvalStatus::Refused);
        assert!(refused.refusal.is_some());
        assert!(!refused.replayed);

        let wrong = evaluate_example(
            &parse_jsonl(
                r#"{"id":"pw-wrong","theory":"The tiger is big.","question":"The tiger is big.","answer":"False"}"#,
            )
            .expect("parse")[0],
        );
        assert_eq!(wrong.status, EvalStatus::Wrong);
        assert_eq!(wrong.predicted, Some(GoldAnswer::True));

        let naf_example = parse_jsonl(
            r#"{"id":"pw-naf","theory":"The cat is furry. If someone is furry and not round then they are red.","question":"The cat is red.","answer":"True","proof":"naf1"}"#,
        )
        .expect("parse")[0].clone();
        let naf = evaluate_example(&naf_example);
        assert_eq!(naf.status, EvalStatus::Wrong);
        assert!(naf.naf_dependent);
        assert_eq!(naf.predicted, Some(GoldAnswer::Unknown));

        let hypothetical = evaluate_example_closed_world_hypothesis(&naf_example);
        assert_eq!(hypothetical.status, EvalStatus::Correct, "{hypothetical:?}");
        assert_eq!(hypothetical.predicted, Some(GoldAnswer::True));
        assert!(hypothetical.replayed);
        let certificate = hypothetical.certificate.expect("certificate");
        assert!(certificate.closed_world);
        assert!(!certificate.hypothetical_assumptions.is_empty());
        assert!(certificate.replay(&naf_example));
    }

    #[test]
    fn parses_official_translation_en_ro_records() {
        let sample = r#"{"translation":{"en":"$answer$ ; $proof$ ; $question$ = Gary is big. ; $context$ = sent1: Gary is blue. sent2: All blue people are big.","ro":"$answer$ = True ; $proof$ = sent1"}}"#;
        let examples = parse_jsonl(sample).expect("translation jsonl");
        assert_eq!(examples.len(), 1);
        assert_eq!(
            examples[0].theory,
            "Gary is blue.\nAll blue people are big."
        );
        assert_eq!(examples[0].question, "Gary is big.");
        assert_eq!(examples[0].answer, GoldAnswer::True);
        assert_eq!(examples[0].official_proof, vec!["sent1".to_string()]);
        let evaluation = evaluate_example(&examples[0]);
        assert_eq!(evaluation.status, EvalStatus::Correct, "{evaluation:?}");
        assert!(evaluation.replayed);
        assert!(!evaluation.naf_dependent);
    }
}
