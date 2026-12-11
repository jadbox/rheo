//! The discourse graph: a book's relations, not only its claims.
//!
//! A claim extractor reads sentences; a domain master reads what the sentences
//! do to each other. This module keeps the author's own relations — a
//! definition, an argument, a contrast, an example, a question — with the
//! exact span that carries them. An answer is an assembly of attested
//! sentences under those relations, never a generated claim. A question the
//! text does not answer is a named refusal.

use regex::Regex;
use std::sync::OnceLock;

/// A source line. The book is the authority; the line is the citation.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cite {
    pub source: String,
    pub line: usize,
}

impl std::fmt::Display for Cite {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}:{}", self.source, self.line)
    }
}

/// What one sentence does in the argument, with the sentence it does it to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Relation {
    Definition { term: String, definiens: String },
    Argument {
        premise: String,
        conclusion: String,
        cue: String,
    },
    Contrast {
        left: String,
        right: String,
        cue: String,
    },
    Example {
        concept: String,
        instance: String,
        cue: String,
    },
    Question { text: String },
    Claim { text: String },
}

/// One attested sentence and its relation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    pub text: String,
    pub cite: Cite,
    pub relation: Relation,
}

/// The book's discourse structure, in source order.
#[derive(Clone, Debug, Default)]
pub struct DiscourseGraph {
    pub passages: Vec<Passage>,
}

/// The kind of assembly an answer is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerKind {
    Definition,
    Comparison,
    Argument,
    Example,
    Passages,
    Refusal,
}

impl AnswerKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Definition => "definition",
            Self::Comparison => "comparison",
            Self::Argument => "argument",
            Self::Example => "example",
            Self::Passages => "passages",
            Self::Refusal => "refusal",
        }
    }
}

/// An answer is a cited assembly, or a named refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub kind: AnswerKind,
    pub text: String,
    pub cites: Vec<Cite>,
}

impl Answer {
    fn refused(reason: impl Into<String>) -> Self {
        Self {
            kind: AnswerKind::Refusal,
            text: format!("The text does not answer this: {}.", reason.into()),
            cites: Vec::new(),
        }
    }

    pub fn render(&self) -> String {
        let mut out = self.text.clone();
        if !self.cites.is_empty() {
            out.push_str(&format!(
                " [{}]",
                self.cites
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        out
    }
}

fn definition_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)^(?P<term>[A-Z][^.]{0,90}?)\s+(?:is defined as|refers to|means|is called|is)\s+(?P<def>.+)$",
        )
        .expect("definition regex")
    })
}

fn distinction_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:distinction|difference) between\s+(?P<left>.+?)\s+and\s+(?P<right>.+?)(?:[.,]|$)",
        )
        .expect("distinction regex")
    })
}

fn term_of(term: &str) -> String {
    let term = term
        .trim()
        .trim_matches(|ch: char| ch == '"' || ch == '\'' || ch == ',')
        .trim();
    let lower = term.to_lowercase();
    for article in ["the ", "a ", "an "] {
        if lower.starts_with(article) {
            return term[article.len()..].trim().to_string();
        }
    }
    term.to_string()
}

/// An attribution is the author's frame, not the conclusion: `Bohm argues
/// that P` states `P`. The frame is kept in the citation, not repeated.
fn strip_attribution(text: &str) -> &str {
    for cue in [" argues that ", " claims that ", " says that ", " writes that "] {
        if let Some((frame, rest)) = text.split_once(cue)
            && frame.split_whitespace().count() <= 3
        {
            return rest;
        }
    }
    text
}

/// Split at a cue without requiring the sentence's own casing. The cue
/// tables are lowercase; `For example,` is the same cue as `for example,`.
fn split_cue<'a>(sentence: &'a str, cue: &str) -> Option<(&'a str, &'a str)> {
    let lower = sentence.to_ascii_lowercase();
    let at = lower.find(cue)?;
    let end = at + cue.len();
    Some((&sentence[..at], &sentence[end..]))
}

fn words(text: &str) -> usize {
    text.split_whitespace().count()
}

/// The sentence splitter: a boundary is `.`, `?`, or `!` followed by an
/// uppercase start (or the buffer's end). A markdown heading, table row, and
/// fence are not prose sentences.
/// OCR page furniture is not prose: a page marker (`=== page 367 ===`) and a
/// running head (`Quantum theory and the implicate order 357`) are replaced by
/// blank lines, preserving the line count so the citation stays exact.
fn clean_layout(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let trimmed = line.trim();
        let page_marker = trimmed.starts_with("=== page ") && trimmed.ends_with("===");
        let words: Vec<&str> = trimmed.split_whitespace().collect();
        let running_head = !trimmed.is_empty()
            && words.len() <= 8
            && words.last().is_some_and(|word| word.chars().all(|ch| ch.is_ascii_digit()))
            && !trimmed.ends_with('.')
            && trimmed.chars().next().is_some_and(|ch| ch.is_uppercase());
        if page_marker || running_head {
            out.push('\n');
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

pub fn sentences(label: &str, text: &str) -> Vec<(String, Cite)> {
    // The reader's sentence splitter already handles wrapped lines, fences,
    // headings, and navigation. The discourse layer reuses it: one splitter.
    let cleaned = clean_layout(text);
    crate::reader::sentence_spans(&cleaned)
        .into_iter()
        .filter_map(|(start, end)| {
            let raw = cleaned[start..end].trim();
            if raw.is_empty()
                || raw.starts_with('#')
                || raw.starts_with('|')
                || raw.starts_with("```")
                || raw.starts_with("<img")
            {
                return None;
            }
            let line = cleaned[..start].matches('\n').count() + 1;
            Some((
                raw.to_string(),
                Cite {
                    source: label.to_string(),
                    line,
                },
            ))
        })
        .collect()
}

fn relation_of(sentence: &str) -> Relation {
    if sentence.trim_end().ends_with('?') {
        return Relation::Question {
            text: sentence.to_string(),
        };
    }
    if let Some(captures) = distinction_re().captures(sentence) {
        let left = captures["left"].trim().to_string();
        let right = captures["right"].trim().to_string();
        if words(&left) >= 2 && words(&right) >= 2 {
            return Relation::Contrast {
                left,
                right,
                cue: "distinction between".to_string(),
            };
        }
    }
    for cue in ["because", "since"] {
        if let Some((conclusion, premise)) = split_cue(sentence, &format!(" {cue} "))
            && words(conclusion) >= 3
            && words(premise) >= 3
        {
            return Relation::Argument {
                premise: premise.trim().trim_end_matches('.').to_string(),
                conclusion: conclusion.trim().to_string(),
                cue: cue.to_string(),
            };
        }
    }
    for cue in ["therefore", "thus", "hence", "consequently", "so"] {
        if let Some((premise, conclusion)) = split_cue(sentence, &format!(" {cue} "))
            && words(premise) >= 3
            && words(conclusion) >= 3
        {
            return Relation::Argument {
                premise: premise.trim().to_string(),
                conclusion: conclusion.trim().trim_end_matches('.').to_string(),
                cue: cue.to_string(),
            };
        }
    }
    for cue in [
        "but",
        "however,",
        "however",
        "unlike",
        "in contrast",
        "on the other hand",
        "whereas",
        "rather than",
    ] {
        if let Some((left, right)) = split_cue(sentence, &format!(" {cue} "))
            && words(left) >= 2
            && words(right) >= 2
        {
            return Relation::Contrast {
                left: left.trim().to_string(),
                right: right.trim().trim_end_matches('.').to_string(),
                cue: cue.to_string(),
            };
        }
    }
    for cue in ["for example,", "for instance,", "for example", "for instance", "such as", "consider"] {
        if let Some((concept, instance)) = split_cue(sentence, &format!("{cue} "))
            && words(instance) >= 3
        {
            return Relation::Example {
                concept: concept.trim().trim_end_matches(',').to_string(),
                instance: instance.trim().trim_end_matches('.').to_string(),
                cue: cue.to_string(),
            };
        }
    }
    if let Some(captures) = definition_re().captures(sentence) {
        let term = term_of(&captures["term"]);
        let definiens = captures["def"].trim().trim_end_matches('.').to_string();
        // A copula with a content verb in its subject ("Bohm argues that ...")
        // is an argument, not a definition; the cue relations run first.
        let verbal = [" argues", " claims", " says", " differs", " shows", " means"]
            .iter()
            .any(|cue| term.to_lowercase().ends_with(cue));
        if !term.is_empty() && words(&term) <= 8 && !definiens.is_empty() && !verbal {
            return Relation::Definition { term, definiens };
        }
    }
    Relation::Claim {
        text: sentence.to_string(),
    }
}

/// Read a text into its discourse graph. The graph is the book's own
/// relations, in source order; no claim is admitted here.
pub fn read(label: &str, text: &str) -> DiscourseGraph {
    let passages = sentences(label, text)
        .into_iter()
        .map(|(sentence, cite)| Passage {
            relation: relation_of(&sentence),
            text: sentence,
            cite,
        })
        .collect();
    DiscourseGraph { passages }
}

fn normalized(text: &str) -> String {
    text.trim()
        .trim_matches(|ch: char| ch.is_ascii_punctuation() || ch == '\u{2019}')
        .to_lowercase()
}

fn mentions(text: &str, term: &str) -> bool {
    let term = normalized(&term_of(term));
    if term.is_empty() {
        return false;
    }
    let haystack = normalized(text);
    if haystack.contains(&term) {
        return true;
    }
    // A plural is the same term for a mention; the reader is not a stemmer.
    haystack.contains(&format!("{term}s")) || haystack.contains(&format!("{term}es"))
}

fn key_terms(text: &str) -> Vec<String> {
    const STOP: [&str; 24] = [
        "what", "which", "who", "whom", "whose", "why", "how", "does", "did", "do", "is",
        "are", "was", "were", "the", "a", "an", "of", "to", "in", "on", "for", "and", "that",
    ];
    normalized(text)
        .split(|ch: char| !ch.is_alphanumeric() && ch != '-')
        .filter(|word| word.len() >= 4 && !STOP.contains(word))
        .map(str::to_string)
        .collect()
}

fn score(text: &str, terms: &[String]) -> usize {
    let haystack = normalized(text);
    terms.iter().filter(|term| haystack.contains(term.as_str())).count()
}

fn passage_text(relation: &Relation) -> &str {
    match relation {
        Relation::Definition { term, definiens } => {
            // The definiens is the quoted content; the term labels it.
            let _ = term;
            definiens
        }
        _ => "",
    }
}

fn definitions<'a>(
    graph: &'a DiscourseGraph,
    term: &str,
) -> Vec<&'a Passage> {
    graph
        .passages
        .iter()
        .filter(|passage| match &passage.relation {
            Relation::Definition { term: defined, .. } => {
                // The exact term is the definition. A superstring ("the super
                // implicate order") is a different term; the reader must not
                // answer the wrong question by containment.
                normalized(defined) == normalized(&term_of(term))
            }
            _ => false,
        })
        .collect()
}

fn passages_with<'a>(graph: &'a DiscourseGraph, term: &str) -> Vec<&'a Passage> {
    graph
        .passages
        .iter()
        .filter(|passage| mentions(&passage.text, term))
        .collect()
}

impl DiscourseGraph {
    /// Answer a question by assembling the text's own relations. The question
    /// compiler is a closed lexicon of shapes; an unshaped question is a
    /// retrieval or a refusal, never a guess.
    pub fn ask(&self, question: &str) -> Answer {
        let lower = normalized(question);
        if let Some(term) = lower
            .strip_prefix("what is ")
            .or_else(|| lower.strip_prefix("what are "))
            .or_else(|| lower.strip_prefix("define "))
            .or_else(|| {
                lower
                    .strip_prefix("what does ")
                    .filter(|rest| rest.ends_with(" mean") || rest.ends_with(" refer to"))
            })
        {
            let term = term
                .strip_suffix(" mean")
                .or_else(|| term.strip_suffix(" refer to"))
                .unwrap_or(term)
                .trim();
            return self.define(term);
        }
        if let Some(rest) = lower
            .strip_prefix("how does ")
            .and_then(|rest| rest.split_once(" differ from "))
            .or_else(|| {
                lower
                    .strip_prefix("what is the difference between ")
                    .and_then(|rest| rest.split_once(" and "))
            })
        {
            return self.compare(rest.0, rest.1);
        }
        if let Some(rest) = lower.strip_prefix("compare ")
            && let Some((left, right)) = rest.split_once(" and ")
        {
            return self.compare(left, right);
        }
        if let Some(rest) = lower.strip_prefix("why ") {
            return self.explain(rest);
        }
        if let Some(rest) = lower
            .strip_prefix("what example ")
            .or_else(|| lower.strip_prefix("give an example of "))
        {
            let concept = rest
                .strip_prefix("shows ")
                .or_else(|| rest.strip_prefix("of "))
                .unwrap_or(rest);
            return self.example(concept);
        }
        if let Some(term) = lower
            .strip_prefix("what does the text say about ")
            .or_else(|| lower.strip_prefix("what is said about "))
            .or_else(|| lower.strip_prefix("what does the book say about "))
        {
            return self.retrieve(term);
        }
        self.retrieve(question)
    }

    fn define(&self, term: &str) -> Answer {
        let defs = definitions(self, term);
        if let Some(passage) = defs.first() {
            let Relation::Definition { term: defined, definiens } = &passage.relation else {
                unreachable!()
            };
            return Answer {
                kind: AnswerKind::Definition,
                text: format!(
                    "The text defines {defined} as: \"{definiens}\"."
                ),
                cites: vec![passage.cite.clone()],
            };
        }
        self.retrieve(term)
    }

    fn compare(&self, left: &str, right: &str) -> Answer {
        let left_def = definitions(self, left).into_iter().next();
        let right_def = definitions(self, right).into_iter().next();
        let contrast = self
            .passages
            .iter()
            .find(|passage| {
                matches!(&passage.relation, Relation::Contrast { .. })
                    && mentions(&passage.text, left)
                    && mentions(&passage.text, right)
            })
            .or_else(|| {
                // A comparison needs a sentence that names both terms; one
                // side is a different contrast.
                self.passages.iter().find(|passage| {
                    matches!(&passage.relation, Relation::Contrast { .. })
                        && mentions(&passage.text, left)
                        && mentions(&passage.text, right)
                })
            })
            .or_else(|| {
                self.passages.iter().find(|passage| {
                    matches!(&passage.relation, Relation::Argument { .. })
                        && mentions(&passage.text, left)
                        && mentions(&passage.text, right)
                })
            });
        if left_def.is_none() && right_def.is_none() && contrast.is_none() {
            return Answer::refused(format!(
                "the text has no definition or contrast for {left} and {right}"
            ));
        }
        let mut text = format!("The text distinguishes {left} and {right}.");
        let mut cites = Vec::new();
        for def in [left_def, right_def].into_iter().flatten() {
            text.push_str(&format!(" \"{}\"", passage_text(&def.relation)));
            cites.push(def.cite.clone());
        }
        if let Some(passage) = contrast {
            text.push_str(&format!(" It contrasts them: \"{}\"", passage.text));
            cites.push(passage.cite.clone());
        }
        Answer {
            kind: AnswerKind::Comparison,
            text,
            cites,
        }
    }

    fn explain(&self, rest: &str) -> Answer {
        let terms = key_terms(rest);
        let argument = self
            .passages
            .iter()
            .filter_map(|passage| match &passage.relation {
                Relation::Argument { premise, conclusion, cue } => {
                    let conclusion_score = score(conclusion, &terms);
                    // The conclusion, not the premise, must answer the
                    // question; a shared premise word is not the claim.
                    (conclusion_score > 0).then_some((
                        conclusion_score * 2 + score(premise, &terms),
                        passage,
                        premise,
                        conclusion,
                        cue,
                    ))
                }
                _ => None,
            })
            .max_by_key(|(score, ..)| *score);
        if let Some((_, passage, premise, conclusion, cue)) = argument {
            return Answer {
                kind: AnswerKind::Argument,
                text: format!(
                    "The text argues that {} because {premise} (cue: \"{cue}\").",
                    strip_attribution(conclusion)
                ),
                cites: vec![passage.cite.clone()],
            };
        }
        let hits = passages_with(self, rest);
        if hits.is_empty() {
            return Answer::refused(format!("no argument or passage states \"why {rest}\""));
        }
        let mut text = format!(
            "The text does not state an argument for the question \"why {rest}\"; it says:"
        );
        let mut cites = Vec::new();
        for passage in hits.iter().take(2) {
            text.push_str(&format!(" \"{}\"", passage.text));
            cites.push(passage.cite.clone());
        }
        Answer {
            kind: AnswerKind::Passages,
            text,
            cites,
        }
    }

    fn example(&self, concept: &str) -> Answer {
        let terms = key_terms(concept);
        let found = self
            .passages
            .iter()
            .filter_map(|passage| match &passage.relation {
                Relation::Example { concept, instance, cue } => {
                    let score = score(concept, &terms) + score(instance, &terms);
                    (score > 0).then_some((score, passage, instance, cue))
                }
                _ => None,
            })
            .max_by_key(|(score, ..)| *score);
        if let Some((_, passage, instance, cue)) = found {
            return Answer {
                kind: AnswerKind::Example,
                text: format!("The text gives an example ({cue}): \"{instance}\"."),
                cites: vec![passage.cite.clone()],
            };
        }
        let hits = passages_with(self, concept);
        if hits.is_empty() {
            return Answer::refused(format!("no example or passage names {concept}"));
        }
        Answer {
            kind: AnswerKind::Passages,
            text: format!("The text does not mark an example of {concept}; it says: \"{}\".", hits[0].text),
            cites: vec![hits[0].cite.clone()],
        }
    }

    fn retrieve(&self, term: &str) -> Answer {
        let hits = passages_with(self, term);
        if hits.is_empty() {
            return Answer::refused(format!("the text does not name {term}"));
        }
        let mut text = format!("The text touches on {term}:");
        let mut cites = Vec::new();
        for passage in hits.iter().take(3) {
            text.push_str(&format!(" \"{}\"", passage.text));
            cites.push(passage.cite.clone());
        }
        Answer {
            kind: AnswerKind::Passages,
            text,
            cites,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{read, AnswerKind};

    const TEXT: &str = "\
The implicate order is defined as an unbroken wholeness in which each part contains the whole.
The explicate order is the unfolded order of separate things.
The implicate order differs from the explicate order because the explicate order is a projection of the implicate order.
Bohm argues that the quantum potential is not a force because it carries information rather than energy.
For example, the interference pattern shows the active information of the slits.
Which order is primary?
";

    #[test]
    fn a_definition_is_quoted_with_its_line() {
        let graph = read("book.md", TEXT);
        let answer = graph.ask("What is the implicate order?");
        assert_eq!(answer.kind, AnswerKind::Definition, "{answer:?}");
        assert!(answer.text.contains("unbroken wholeness"), "{answer:?}");
        assert_eq!(answer.cites[0].line, 1);
    }

    #[test]
    fn a_comparison_uses_both_definitions_and_the_texts_contrast() {
        let graph = read("book.md", TEXT);
        let answer = graph.ask("How does the implicate order differ from the explicate order?");
        assert_eq!(answer.kind, AnswerKind::Comparison, "{answer:?}");
        assert!(answer.text.contains("projection"), "{answer:?}");
        assert!(answer.cites.len() >= 2, "{answer:?}");
    }

    #[test]
    fn a_why_question_reconstructs_the_argument() {
        let graph = read("book.md", TEXT);
        let answer = graph.ask("Why is the quantum potential not a force?");
        assert_eq!(answer.kind, AnswerKind::Argument, "{answer:?}");
        assert!(
            answer.text.contains("carries information rather than energy"),
            "{answer:?}"
        );
        assert!(answer.cites[0].line >= 4);
    }

    #[test]
    fn an_example_question_quotes_the_instance() {
        let graph = read("book.md", TEXT);
        let answer = graph.ask("What example shows active information?");
        assert_eq!(answer.kind, AnswerKind::Example, "{answer:?}");
        assert!(answer.text.contains("interference pattern"), "{answer:?}");
    }

    #[test]
    fn an_out_of_text_question_is_a_named_refusal() {
        let graph = read("book.md", TEXT);
        let answer = graph.ask("What is the holomovement?");
        assert_eq!(answer.kind, AnswerKind::Refusal, "{answer:?}");
        assert!(answer.text.contains("does not"), "{answer:?}");
        assert!(answer.cites.is_empty());
    }

    #[test]
    fn a_sentence_is_not_generated_beyond_the_text() {
        let graph = read("book.md", TEXT);
        let answer = graph.ask("What is the explicate order?");
        let source = TEXT.to_lowercase();
        // Every quoted clause is a substring of the source; the template is
        // the only new text.
        for quote in answer.text.split('"').skip(1).step_by(2) {
            assert!(
                source.contains(&quote.to_lowercase()),
                "invented quote: {quote}"
            );
        }
    }
}
