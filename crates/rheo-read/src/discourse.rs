//! The discourse graph: a book's relations, not only its claims.
//!
//! A claim extractor reads sentences; a domain master reads what the sentences
//! do to each other. This module keeps the author's own relations — a
//! definition, an argument, a contrast, an example, a question — with the
//! exact span that carries them. An answer is an assembly of attested
//! sentences under those relations, never a generated claim. A question the
//! text does not answer is a named refusal.

use regex::Regex;
use rheo_reason::field::{Cell, Field};
use rheo_reason::field_views::FieldProjection;
use std::collections::{BTreeMap, BTreeSet};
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
    Definition {
        term: String,
        definiens: String,
    },
    Argument {
        premise: String,
        conclusion: String,
        cue: String,
        /// The premise's own line when it is a separate sentence; `None` when
        /// the premise and conclusion share one sentence.
        premise_cite: Option<Cite>,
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
    Question {
        text: String,
    },
    Claim {
        text: String,
    },
}

/// One attested sentence and its relation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    pub text: String,
    pub cite: Cite,
    /// The paragraph the sentence belongs to: the enfoldment unit for an
    /// argument whose premise and conclusion are separate sentences.
    pub paragraph: usize,
    pub relation: Relation,
}

/// The book's discourse structure, in source order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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

/// `X, which we call Y` or `X we call Y`: the term is Y, the concept is X.
/// A naming is a definition: the text introduces the term and its concept in
/// one sentence.
fn naming_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?P<definiens>[A-Za-z][^,;.]{3,120}?)[,]?\s+(?:which\s+)?(?:we\s+)?(?:propose\s+to\s+)?call(?:ed)?\s+(?P<term>[A-Za-z][^,;.]{2,80}?)(?:\s+or\s+[^,;.]+)?(?:[.,;]|$)",
        )
        .expect("naming regex")
    })
}

/// A naming's term may carry an alias (`or the enfolded order`) or a citation
/// (`[1]`); the term is the first name.
fn clean_term(term: &str) -> String {
    let term = term.split(" or ").next().unwrap_or(term);
    let term = term.split('[').next().unwrap_or(term);
    term_of(term.trim())
}

fn term_of(term: &str) -> String {
    let term = term
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches(|ch: char| ch == '"' || ch == '\'' || ch == ',')
        .to_string();
    let term = term.trim();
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
    for cue in [
        " argues that ",
        " claims that ",
        " says that ",
        " writes that ",
    ] {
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
/// A hyphen at a line end is a wrap, not a word boundary: `neces-\nsary` is
/// `necessary`. The join is layout, not a paraphrase; the citation line is
/// unchanged.
fn join_wrapped_hyphen(text: &str) -> String {
    text.replace("-\r\n", "").replace("-\n", "")
}

/// OCR page furniture is not prose: a page marker (`=== page 367 ===`) and a
/// running head (`Quantum theory and the implicate order 357`) are replaced by
/// blank lines, preserving the line count so the citation stays exact.
fn clean_layout(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let trimmed = line.trim();
        let page_marker = (trimmed.starts_with("=== page ") && trimmed.ends_with("==="))
            || trimmed.starts_with("<!--");
        let words: Vec<&str> = trimmed.split_whitespace().collect();
        let running_head = !trimmed.is_empty()
            && words.len() <= 8
            && words
                .last()
                .is_some_and(|word| word.chars().all(|ch| ch.is_ascii_digit()))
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
    let mut out = Vec::new();
    let mut line = 1usize;
    let mut last = 0usize;
    for (start, end) in crate::reader::sentence_spans(&cleaned) {
        line += cleaned[last..start].matches('\n').count();
        last = start;
        let raw = cleaned[start..end].trim();
        if raw.is_empty()
            || raw.starts_with('#')
            || raw.starts_with('|')
            || raw.starts_with("```")
            || raw.starts_with("<img")
            || raw.starts_with("- **")
            || raw.starts_with("* **")
        {
            continue;
        }
        let raw = join_wrapped_hyphen(raw);
        out.push((
            raw,
            Cite {
                source: label.to_string(),
                line,
            },
        ));
    }
    out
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
                premise_cite: None,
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
                premise_cite: None,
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
        "while",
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
    for cue in [
        "for example,",
        "for instance,",
        "for example",
        "for instance",
        "such as",
        "consider",
    ] {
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
    if let Some(captures) = naming_re().captures(sentence) {
        let term = clean_term(&captures["term"]);
        let definiens = captures["definiens"]
            .trim()
            .trim_end_matches(',')
            .to_string();
        if !term.is_empty() && words(&term) <= 8 && !definiens.is_empty() {
            return Relation::Definition { term, definiens };
        }
    }
    if let Some(captures) = definition_re().captures(sentence) {
        let term = term_of(&captures["term"]);
        let definiens = captures["def"].trim().trim_end_matches('.').to_string();
        // A copula with a content verb in its subject ("Bohm argues that ...")
        // is an argument, not a definition; the cue relations run first.
        let verbal = [
            " argues", " claims", " says", " differs", " shows", " means",
        ]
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
    // The reader's paragraph blocks are the enfoldment unit. A conclusion cue
    // at the start of a sentence takes the previous sentence in the same
    // paragraph as its premise; a one-sentence argument is the degenerate
    // case the cue parser already handles.
    let blocks = crate::query::prose::read_document(label, text, &|_| true).blocks;
    let paragraph_of = |line: usize| {
        let at = blocks.partition_point(|(_, end)| *end < line);
        if at < blocks.len() && (blocks[at].0..=blocks[at].1).contains(&line) {
            at
        } else {
            0
        }
    };
    let mut passages: Vec<Passage> = sentences(label, text)
        .into_iter()
        .map(|(sentence, cite)| Passage {
            paragraph: paragraph_of(cite.line),
            relation: relation_of(&sentence),
            text: sentence,
            cite,
        })
        .collect();
    for index in 0..passages.len() {
        let Some(cue) = conclusion_cue(&passages[index].text) else {
            continue;
        };
        let paragraph = passages[index].paragraph;
        let previous = (0..index).rev().find(|at| {
            passages[*at].paragraph == paragraph
                && !matches!(passages[*at].relation, Relation::Question { .. })
        });
        let Some(previous) = previous else { continue };
        let conclusion = strip_cue(&passages[index].text, cue);
        if words(&conclusion) < 3 || words(&passages[previous].text) < 3 {
            continue;
        }
        passages[index].relation = Relation::Argument {
            premise: passages[previous].text.trim_end_matches('.').to_string(),
            conclusion,
            cue: cue.to_string(),
            premise_cite: Some(passages[previous].cite.clone()),
        };
    }
    for index in 0..passages.len() {
        let Some(cue) = contrast_cue(&passages[index].text) else {
            continue;
        };
        if !matches!(passages[index].relation, Relation::Claim { .. }) {
            continue;
        }
        let paragraph = passages[index].paragraph;
        let previous = (0..index).rev().find(|at| {
            passages[*at].paragraph == paragraph
                && !matches!(passages[*at].relation, Relation::Question { .. })
        });
        let Some(previous) = previous else { continue };
        let right = strip_cue(&passages[index].text, cue);
        if words(&right) < 3 || words(&passages[previous].text) < 3 {
            continue;
        }
        passages[index].relation = Relation::Contrast {
            left: passages[previous].text.trim_end_matches('.').to_string(),
            right,
            cue: cue.to_string(),
        };
    }
    DiscourseGraph { passages }
}

/// A contrast cue at the start of a sentence: the previous sentence in the
/// paragraph is the left side.
fn contrast_cue(text: &str) -> Option<&'static str> {
    const CUES: [&str; 6] = [
        "on the other hand",
        "in contrast",
        "by contrast",
        "conversely",
        "however",
        "unlike",
    ];
    let lower = text.to_ascii_lowercase();
    CUES.iter().copied().find(|cue| {
        lower.starts_with(&format!("{cue},"))
            || lower.starts_with(&format!("{cue} "))
            || lower.starts_with(&format!("{cue}:"))
    })
}

/// The conclusion cue at the start of a sentence, if any.
fn conclusion_cue(text: &str) -> Option<&'static str> {
    const CUES: [&str; 7] = [
        "therefore",
        "thus",
        "hence",
        "consequently",
        "accordingly",
        "it follows that",
        "so",
    ];
    let lower = text.to_ascii_lowercase();
    CUES.iter().copied().find(|cue| {
        lower.starts_with(&format!("{cue},"))
            || lower.starts_with(&format!("{cue} "))
            || lower.starts_with(&format!("{cue}:"))
    })
}

fn strip_cue(text: &str, cue: &str) -> String {
    text[cue.len()..]
        .trim_start_matches(|ch: char| ch == ',' || ch == ':' || ch.is_whitespace())
        .trim_end_matches('.')
        .to_string()
}

fn normalized(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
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

/// The subject+predicate word sequence of a claim: articles are dropped, and
/// the first auxiliary/copula is removed (it is leading in a why-question and
/// the matrix verb in a conclusion). The sequence is order-sensitive, so a
/// reversed subject and predicate is a different claim.
const AUX: [&str; 17] = [
    "is", "are", "was", "were", "has", "have", "had", "does", "do", "did", "can", "could", "will",
    "would", "should", "must", "may",
];

fn claim_words(text: &str) -> Vec<String> {
    let lower = normalized(strip_attribution(text));
    let mut words: Vec<String> = lower
        .split(|ch: char| !ch.is_alphanumeric() && ch != '-')
        .filter(|word| !word.is_empty() && !matches!(*word, "the" | "a" | "an"))
        .map(str::to_string)
        .collect();
    if let Some(at) = words.iter().position(|word| AUX.contains(&word.as_str())) {
        words.remove(at);
    }
    words
}

/// The candidate declaratives of a why-question: the leading auxiliary moves
/// after each possible subject boundary. `is the quantum potential not a
/// force` yields `the quantum potential is not a force` among the candidates.
fn why_targets(rest: &str) -> Vec<String> {
    let lower = normalized(rest);
    let words: Vec<&str> = lower.split_whitespace().collect();
    let Some(aux) = words.first().copied().filter(|word| AUX.contains(word)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for at in 1..words.len() {
        let mut candidate: Vec<&str> = words[1..at].to_vec();
        candidate.push(aux);
        candidate.extend_from_slice(&words[at..]);
        out.push(candidate.join(" "));
    }
    out
}

fn key_terms(text: &str) -> Vec<String> {
    const STOP: [&str; 24] = [
        "what", "which", "who", "whom", "whose", "why", "how", "does", "did", "do", "is", "are",
        "was", "were", "the", "a", "an", "of", "to", "in", "on", "for", "and", "that",
    ];
    normalized(text)
        .split(|ch: char| !ch.is_alphanumeric() && ch != '-')
        .filter(|word| word.len() >= 4 && !STOP.contains(word))
        .map(str::to_string)
        .collect()
}

fn score(text: &str, terms: &[String]) -> usize {
    let haystack = normalized(text);
    terms
        .iter()
        .filter(|term| haystack.contains(term.as_str()))
        .count()
}

/// Whether a contrast names the two sides, in either order. A paragraph
/// contrast keeps the left side in the relation, not in the cue sentence.
fn contrast_names(passage: &Passage, left: &str, right: &str) -> bool {
    match &passage.relation {
        Relation::Contrast {
            left: relation_left,
            right: relation_right,
            ..
        } => {
            (mentions(relation_left, left) && mentions(relation_right, right))
                || (mentions(relation_left, right) && mentions(relation_right, left))
                || (mentions(&passage.text, left) && mentions(&passage.text, right))
        }
        _ => false,
    }
}

/// A meta-discourse frame is not the contrast: `In this way we clarify our
/// earlier statement that X` states X. The frame stays in the citation.
fn strip_frame(text: &str) -> &str {
    const FRAMES: [&str; 6] = [
        "In this way we clarify our earlier statement that",
        "We have seen that",
        "It follows that",
        "This means that",
        "In other words,",
        "As we have said,",
    ];
    let lower = text.to_ascii_lowercase();
    for frame in FRAMES {
        let mut at = 0usize;
        let mut matched = true;
        for word in frame.split_whitespace().map(str::to_ascii_lowercase) {
            let Some(found) = lower[at..].find(&word) else {
                matched = false;
                break;
            };
            if !lower[at..at + found]
                .chars()
                .all(|ch| ch.is_whitespace() || ch == ',')
            {
                matched = false;
                break;
            }
            at += found + word.len();
        }
        if matched {
            return text[at..].trim_start_matches(|ch: char| {
                ch.is_whitespace() || ch == ',' || ch == ';' || ch == ':'
            });
        }
    }
    text
}

fn relation_rank(relation: &Relation) -> u8 {
    match relation {
        Relation::Definition { .. } => 0,
        Relation::Contrast { .. } => 1,
        Relation::Argument { .. } => 2,
        Relation::Example { .. } => 3,
        Relation::Question { .. } => 4,
        Relation::Claim { .. } => 5,
    }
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

fn definitions<'a>(graph: &'a DiscourseGraph, term: &str) -> Vec<&'a Passage> {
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

/// Whether the question names one of the discourse shapes. A question
/// outside them is left to the reader; the graph never guesses a shape.
pub fn is_shaped(question: &str) -> bool {
    let lower = normalized(question);
    lower.starts_with("what is ")
        || lower.starts_with("what are ")
        || lower.starts_with("define ")
        || (lower.starts_with("what does ")
            && (lower.ends_with(" mean") || lower.ends_with(" refer to")))
        || (lower.starts_with("how does ") && lower.contains(" differ from "))
        || lower.starts_with("what is the difference between ")
        || lower.starts_with("compare ")
        || lower.starts_with("why ")
        || lower.starts_with("what example ")
        || lower.starts_with("give an example of ")
        || lower.starts_with("what does the text say about ")
        || lower.starts_with("what is said about ")
        || lower.starts_with("what does the book say about ")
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
            let Relation::Definition { term: defined, .. } = &passage.relation else {
                unreachable!()
            };
            return Answer {
                kind: AnswerKind::Definition,
                text: format!(
                    "The text defines {defined}: \"{}\"",
                    passage.text.trim_end_matches('.')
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
            .filter(|passage| contrast_names(passage, left, right))
            .min_by_key(|passage| words(&passage.text))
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
        // Minimality: a contrast that names both sides is the whole answer;
        // the definitions are only the fallback when no contrast names both.
        if let Some(passage) = contrast {
            let text = match &passage.relation {
                Relation::Contrast {
                    left: relation_left,
                    right: relation_right,
                    cue,
                } => {
                    if cue == "distinction between" {
                        // The sentence states both sides and their descriptions;
                        // the split at `and` cuts the right side.
                        format!(
                            "The text distinguishes {left} and {right}. It contrasts them: \"{}\"",
                            passage.text
                        )
                    } else {
                        format!(
                            "The text distinguishes {left} and {right}. It contrasts \"{}\" with \"{}\".",
                            strip_frame(relation_left),
                            strip_frame(relation_right)
                        )
                    }
                }
                _ => format!(
                    "The text distinguishes {left} and {right}. It contrasts them: \"{}\"",
                    passage.text
                ),
            };
            return Answer {
                kind: AnswerKind::Comparison,
                text,
                cites: vec![passage.cite.clone()],
            };
        }
        let mut text = format!("The text distinguishes {left} and {right}.");
        let mut cites = Vec::new();
        for def in [left_def, right_def].into_iter().flatten() {
            text.push_str(&format!(" \"{}\"", passage_text(&def.relation)));
            cites.push(def.cite.clone());
        }
        Answer {
            kind: AnswerKind::Comparison,
            text,
            cites,
        }
    }

    fn explain(&self, rest: &str) -> Answer {
        let target_words = claim_words(rest);
        // The engine's `Spec` is the claim object: project each candidate
        // declarative of the question and match the conclusion's span-free
        // `Spec` key. The syntactic sequence is the fallback for a conclusion
        // the claim reader cannot parse.
        let target_specs: BTreeSet<String> = why_targets(rest)
            .into_iter()
            .filter_map(|candidate| rheo_reason::spec::project_prose("why", &candidate).ok())
            .map(|spec| spec.key())
            .collect();
        let argument = self
            .passages
            .iter()
            .find(|passage| match &passage.relation {
                Relation::Argument { conclusion, .. } => {
                    let conclusion = strip_attribution(conclusion);
                    let spec_match = rheo_reason::spec::project_prose("why", conclusion)
                        .ok()
                        .is_some_and(|spec| target_specs.contains(&spec.key()));
                    spec_match
                        || (!target_words.is_empty() && claim_words(conclusion) == target_words)
                }
                _ => false,
            });
        if let Some(passage) = argument
            && let Relation::Argument {
                premise,
                conclusion,
                cue,
                premise_cite,
            } = &passage.relation
        {
            let mut cites = vec![passage.cite.clone()];
            if let Some(cite) = premise_cite
                && cite != &passage.cite
            {
                cites.push(cite.clone());
            }
            return Answer {
                kind: AnswerKind::Argument,
                text: format!(
                    "The text argues that {} because \"{premise}\" (cue: \"{cue}\").",
                    strip_attribution(conclusion)
                ),
                cites,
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
        for passage in hits.iter().take(1) {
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
                Relation::Example {
                    concept,
                    instance,
                    cue,
                } => {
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
            text: format!(
                "The text does not mark an example of {concept}; it says: \"{}\".",
                hits[0].text
            ),
            cites: vec![hits[0].cite.clone()],
        }
    }

    fn retrieve(&self, term: &str) -> Answer {
        let hits = passages_with(self, term);
        if hits.is_empty() {
            return Answer::refused(format!("the text does not name {term}"));
        }
        // Minimality: one supporting passage, preferring a definition or a
        // contrast over a bare claim, then the shortest.
        let passage = hits
            .iter()
            .min_by_key(|passage| (relation_rank(&passage.relation), words(&passage.text)))
            .expect("a hit");
        Answer {
            kind: AnswerKind::Passages,
            text: format!("The text touches on {term}: \"{}\"", passage.text),
            cites: vec![passage.cite.clone()],
        }
    }
}

fn discourse_cell(path: Vec<String>, label: impl Into<String>) -> Cell {
    Cell::new(path, label)
        .with_law("discourse:view")
        .with_contact(false)
}

fn project_cite(field: &mut Field, base: &[String], cite: &Cite) {
    let mut source = base.to_vec();
    source.push("source".to_string());
    field.observe(discourse_cell(source, cite.source.clone()));
    let mut line = base.to_vec();
    line.push("line".to_string());
    field.observe(discourse_cell(line, cite.line.to_string()));
}

fn push_relation(field: &mut Field, base: &[String], name: &str, value: impl Into<String>) {
    let mut path = base.to_vec();
    path.push(name.to_string());
    field.observe(discourse_cell(path, value));
}

impl FieldProjection for DiscourseGraph {
    fn project_into(&self, field: &mut Field) {
        for (index, passage) in self.passages.iter().enumerate() {
            let base = vec![
                "discourse".to_string(),
                "passage".to_string(),
                index.to_string(),
            ];
            let mut path = base.clone();
            path.push("text".to_string());
            field.observe(discourse_cell(path, passage.text.clone()));
            let mut cite = base.clone();
            cite.push("cite".to_string());
            project_cite(field, &cite, &passage.cite);
            let mut paragraph = base.clone();
            paragraph.push("paragraph".to_string());
            field.observe(discourse_cell(paragraph, passage.paragraph.to_string()));
            let relation_base = {
                let mut path = base;
                path.push("relation".to_string());
                path
            };
            let mut kind = relation_base.clone();
            kind.push("kind".to_string());
            match &passage.relation {
                Relation::Definition { term, definiens } => {
                    field.observe(discourse_cell(kind, "definition"));
                    push_relation(field, &relation_base, "term", term.clone());
                    push_relation(field, &relation_base, "definiens", definiens.clone());
                }
                Relation::Argument {
                    premise,
                    conclusion,
                    cue,
                    premise_cite,
                } => {
                    field.observe(discourse_cell(kind, "argument"));
                    push_relation(field, &relation_base, "premise", premise.clone());
                    push_relation(field, &relation_base, "conclusion", conclusion.clone());
                    push_relation(field, &relation_base, "cue", cue.clone());
                    if let Some(cite) = premise_cite {
                        let mut cite_base = relation_base.clone();
                        cite_base.push("premise_cite".to_string());
                        project_cite(field, &cite_base, cite);
                    }
                }
                Relation::Contrast { left, right, cue } => {
                    field.observe(discourse_cell(kind, "contrast"));
                    push_relation(field, &relation_base, "left", left.clone());
                    push_relation(field, &relation_base, "right", right.clone());
                    push_relation(field, &relation_base, "cue", cue.clone());
                }
                Relation::Example {
                    concept,
                    instance,
                    cue,
                } => {
                    field.observe(discourse_cell(kind, "example"));
                    push_relation(field, &relation_base, "concept", concept.clone());
                    push_relation(field, &relation_base, "instance", instance.clone());
                    push_relation(field, &relation_base, "cue", cue.clone());
                }
                Relation::Question { text } => {
                    field.observe(discourse_cell(kind, "question"));
                    push_relation(field, &relation_base, "text", text.clone());
                }
                Relation::Claim { text } => {
                    field.observe(discourse_cell(kind, "claim"));
                    push_relation(field, &relation_base, "text", text.clone());
                }
            }
        }
    }

    fn from_field(field: &Field) -> Result<Self, String> {
        let mut cells: BTreeMap<Vec<String>, &Cell> = BTreeMap::new();
        for (_, cell) in field.cells() {
            if cell.path.first().map(String::as_str) != Some("discourse") {
                continue;
            }
            if let Some(existing) = cells.insert(cell.path.clone(), cell)
                && existing.label != cell.label
            {
                return Err(format!(
                    "discourse projection: conflicting cells at `{:?}`",
                    cell.path
                ));
            }
        }
        let mut indices = BTreeSet::new();
        for path in cells.keys() {
            if path.get(1).map(String::as_str) == Some("passage")
                && let Some(index) = path.get(2)
            {
                indices.insert(
                    index
                        .parse::<usize>()
                        .map_err(|_| format!("discourse projection: invalid passage `{index}`"))?,
                );
            }
        }
        let mut passages = Vec::new();
        for index in 0..indices.len() {
            if !indices.contains(&index) {
                return Err(format!("discourse projection: gap at passage {index}"));
            }
            let base = vec![
                "discourse".to_string(),
                "passage".to_string(),
                index.to_string(),
            ];
            let get = |suffix: &[&str]| -> Option<&str> {
                let mut path = base.clone();
                path.extend(suffix.iter().map(|part| (*part).to_string()));
                cells.get(&path).map(|cell| cell.label.as_str())
            };
            let required = |suffix: &[&str]| -> Result<&str, String> {
                get(suffix).ok_or_else(|| {
                    format!("discourse projection: passage {index} missing `{suffix:?}`")
                })
            };
            let cite = Cite {
                source: required(&["cite", "source"])?.to_string(),
                line: required(&["cite", "line"])?
                    .parse::<usize>()
                    .map_err(|_| "discourse projection: invalid cite line".to_string())?,
            };
            let paragraph = required(&["paragraph"])?
                .parse::<usize>()
                .map_err(|_| "discourse projection: invalid paragraph".to_string())?;
            let relation = match required(&["relation", "kind"])? {
                "definition" => Relation::Definition {
                    term: required(&["relation", "term"])?.to_string(),
                    definiens: required(&["relation", "definiens"])?.to_string(),
                },
                "argument" => Relation::Argument {
                    premise: required(&["relation", "premise"])?.to_string(),
                    conclusion: required(&["relation", "conclusion"])?.to_string(),
                    cue: required(&["relation", "cue"])?.to_string(),
                    premise_cite: match get(&["relation", "premise_cite", "source"]) {
                        Some(source) => Some(Cite {
                            source: source.to_string(),
                            line: required(&["relation", "premise_cite", "line"])?
                                .parse::<usize>()
                                .map_err(|_| {
                                    "discourse projection: invalid premise cite line".to_string()
                                })?,
                        }),
                        None => None,
                    },
                },
                "contrast" => Relation::Contrast {
                    left: required(&["relation", "left"])?.to_string(),
                    right: required(&["relation", "right"])?.to_string(),
                    cue: required(&["relation", "cue"])?.to_string(),
                },
                "example" => Relation::Example {
                    concept: required(&["relation", "concept"])?.to_string(),
                    instance: required(&["relation", "instance"])?.to_string(),
                    cue: required(&["relation", "cue"])?.to_string(),
                },
                "question" => Relation::Question {
                    text: required(&["relation", "text"])?.to_string(),
                },
                "claim" => Relation::Claim {
                    text: required(&["relation", "text"])?.to_string(),
                },
                other => {
                    return Err(format!("discourse projection: unknown relation `{other}`"));
                }
            };
            passages.push(Passage {
                text: required(&["text"])?.to_string(),
                cite,
                paragraph,
                relation,
            });
        }
        Ok(Self { passages })
    }
}

#[cfg(test)]
mod tests {
    use super::{AnswerKind, read, why_targets};

    const TEXT: &str = "\
The implicate order is defined as an unbroken wholeness in which each part contains the whole.
The explicate order is the unfolded order of separate things.
The implicate order differs from the explicate order because the explicate order is a projection of the implicate order.
Bohm argues that the quantum potential is not a force because it carries information rather than energy.
For example, the interference pattern shows the active information of the slits.
Which order is primary?
";

    #[test]
    fn the_discourse_gold_answers_are_supported() {
        // The gold set: one text, six questions, each a cited assembly or a
        // named refusal. Every quote must be a substring of the source and
        // every expected line must be cited.
        let graph = read("book.md", TEXT);
        let gold: [(&str, AnswerKind, &[&str], &[usize]); 6] = [
            (
                "What is the implicate order?",
                AnswerKind::Definition,
                &["unbroken wholeness"],
                &[1],
            ),
            (
                "How does the implicate order differ from the explicate order?",
                AnswerKind::Comparison,
                &["projection"],
                &[3],
            ),
            (
                "Why is the quantum potential not a force?",
                AnswerKind::Argument,
                &["carries information rather than energy"],
                &[4],
            ),
            (
                "What example shows active information?",
                AnswerKind::Example,
                &["interference pattern"],
                &[5],
            ),
            (
                "What is the holomovement?",
                AnswerKind::Refusal,
                &["does not"],
                &[],
            ),
            (
                "What does the text say about the explicate order?",
                AnswerKind::Passages,
                &["unfolded order"],
                &[2],
            ),
        ];
        for (question, kind, phrases, lines) in gold {
            let answer = graph.ask(question);
            assert_eq!(answer.kind, kind, "{question}: {answer:?}");
            for phrase in phrases {
                assert!(
                    answer.text.to_lowercase().contains(&phrase.to_lowercase()),
                    "{question}: {answer:?}"
                );
            }
            for line in lines {
                assert!(
                    answer.cites.iter().any(|cite| cite.line == *line),
                    "{question}: expected line {line}: {answer:?}"
                );
            }
            for quote in answer.text.split('"').skip(1).step_by(2) {
                assert!(
                    TEXT.to_lowercase().contains(&quote.to_lowercase()),
                    "{question}: invented quote {quote:?}"
                );
            }
        }
    }

    #[test]
    fn a_discourse_question_is_shaped() {
        assert!(super::is_shaped("What is the implicate order?"));
        assert!(super::is_shaped("How does X differ from Y?"));
        assert!(super::is_shaped(
            "Why is the quantum potential not a force?"
        ));
        assert!(!super::is_shaped("who was possessed?"));
    }

    #[test]
    fn a_definition_is_quoted_with_its_line() {
        let graph = read("book.md", TEXT);
        let answer = graph.ask("What is the implicate order?");
        assert_eq!(answer.kind, AnswerKind::Definition, "{answer:?}");
        assert!(answer.text.contains("unbroken wholeness"), "{answer:?}");
        assert_eq!(answer.cites[0].line, 1);
    }

    #[test]
    fn a_comparison_uses_the_contrast_that_names_both() {
        let graph = read("book.md", TEXT);
        let answer = graph.ask("How does the implicate order differ from the explicate order?");
        assert_eq!(answer.kind, AnswerKind::Comparison, "{answer:?}");
        assert!(answer.text.contains("projection"), "{answer:?}");
        assert_eq!(
            answer.cites.len(),
            1,
            "minimal: the contrast alone: {answer:?}"
        );
    }

    #[test]
    fn a_why_question_reconstructs_the_argument() {
        let graph = read("book.md", TEXT);
        let answer = graph.ask("Why is the quantum potential not a force?");
        assert_eq!(answer.kind, AnswerKind::Argument, "{answer:?}");
        assert!(
            answer
                .text
                .contains("carries information rather than energy"),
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
    fn a_paragraph_conclusion_pairs_with_its_premise() {
        let text = "The implicate order is universal in quantum fields.\nTherefore, the implicate order is a general order.\n";
        let graph = read("book.md", text);
        let answer = graph.ask("Why is the implicate order a general order?");
        assert_eq!(answer.kind, AnswerKind::Argument, "{answer:?}");
        assert!(
            answer.text.contains("universal in quantum fields"),
            "{answer:?}"
        );
        assert_eq!(answer.cites.len(), 2, "{answer:?}");
        assert_eq!(answer.cites[0].line, 2);
        assert_eq!(answer.cites[1].line, 1);
    }

    #[test]
    fn the_why_identity_uses_the_engine_spec() {
        let targets = why_targets("is the quantum potential not a force");
        assert!(
            targets
                .iter()
                .any(|target| target == "the quantum potential is not a force"),
            "{targets:?}"
        );
        let spec = rheo_reason::spec::project_prose("q", "the quantum potential is not a force")
            .expect("spec");
        assert!(
            spec.effects.iter().any(|effect| effect.kind == "predicate"),
            "{spec:?}"
        );
        let graph = read("book.md", TEXT);
        let answer = graph.ask("Why is the quantum potential not a force?");
        assert_eq!(answer.kind, AnswerKind::Argument, "{answer:?}");
    }

    #[test]
    fn a_retrieval_is_the_shortest_supporting_passage() {
        let text = "The implicate order is a whole. The implicate order is the unbroken wholeness in which each part contains the whole and every region enfolds the entire universe.\n";
        let graph = read("book.md", text);
        let answer = graph.ask("What does the text say about the implicate order?");
        assert_eq!(answer.kind, AnswerKind::Passages, "{answer:?}");
        assert_eq!(answer.cites.len(), 1, "{answer:?}");
        assert!(answer.text.contains("a whole"), "{answer:?}");
    }

    #[test]
    fn a_why_question_matches_the_conclusion_terms_not_a_shared_word() {
        let text = "The quantum potential is a field.\nTherefore, the quantum potential is not a force.\nThe implicate order is general.\nTherefore, the implicate order is universal.\n";
        let graph = read("book.md", text);
        let answer = graph.ask("Why is the quantum potential not a force?");
        assert_eq!(answer.kind, AnswerKind::Argument, "{answer:?}");
        assert!(answer.text.contains("a field"), "{answer:?}");
        assert!(!answer.text.contains("implicate"), "{answer:?}");
    }

    #[test]
    fn a_why_question_does_not_match_a_reversed_subject_and_predicate() {
        let text = "The quantum potential is a field.\nTherefore, the quantum potential is a force.\nThe force is the quantum potential.\nTherefore, the force is the quantum potential.\n";
        let graph = read("book.md", text);
        let answer = graph.ask("Why is the quantum potential a force?");
        assert_eq!(answer.kind, AnswerKind::Argument, "{answer:?}");
        assert!(answer.text.contains("a field"), "{answer:?}");
        assert!(
            !answer.text.contains("The force is the quantum potential"),
            "{answer:?}"
        );
    }

    #[test]
    fn a_why_question_with_no_matching_conclusion_is_not_an_argument() {
        let text =
            "The quantum potential is a field.\nTherefore, the quantum potential is local.\n";
        let graph = read("book.md", text);
        let answer = graph.ask("Why is the quantum potential not a force?");
        assert_ne!(answer.kind, AnswerKind::Argument, "{answer:?}");
    }

    #[test]
    fn a_we_call_sentence_names_its_term() {
        let text = "The basic idea is to introduce a new concept of order, which we call the implicate order.\n";
        let graph = read("book.md", text);
        let answer = graph.ask("What is the implicate order?");
        assert_eq!(answer.kind, AnswerKind::Definition, "{answer:?}");
        assert!(answer.text.contains("new concept of order"), "{answer:?}");
    }

    #[test]
    fn a_paragraph_contrast_pairs_with_the_previous_sentence() {
        let text = "An explicate structure has parts that are separate and outside each other.\nOn the other hand, an implicate order has the whole enfolded in each part.\n";
        let graph = read("book.md", text);
        let answer = graph.ask("How does an explicate structure differ from an implicate order?");
        assert_eq!(answer.kind, AnswerKind::Comparison, "{answer:?}");
        assert!(answer.text.contains("separate and outside"), "{answer:?}");
        assert!(answer.text.contains("whole enfolded"), "{answer:?}");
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
    fn sentence_citations_stay_on_their_lines_after_skipped_structure() {
        let text = "# Heading\n\n```\ncode();\n```\n\nA definition is a sentence.\n";
        let found = super::sentences("book.md", text);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1.line, 7, "{found:?}");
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

    #[test]
    fn discourse_graph_round_trips_through_field_and_refuses_after_retraction() {
        use rheo_reason::field::Field;
        use rheo_reason::field_views::FieldProjection;
        let text = "An explicate structure has parts that are separate and outside each other.\nOn the other hand, an implicate order has the whole enfolded in each part.\nA field is a physical quantity.\n";
        let graph = read("book.md", text);
        let mut field = Field::new();
        graph.project_into(&mut field);
        let replayed = super::DiscourseGraph::from_field(&Field::replay(field.events()))
            .expect("discourse replay");
        assert_eq!(replayed, graph);
        let key = field
            .cells()
            .find(|(_, cell)| {
                cell.path.len() == 4
                    && cell.path[0] == "discourse"
                    && cell.path[1] == "passage"
                    && cell.path[2] == "0"
                    && cell.path[3] == "text"
            })
            .map(|(key, _)| key.clone())
            .expect("passage text cell");
        let mut retracted = field;
        assert!(retracted.retract(&key, "passage withdrawn"));
        assert!(super::DiscourseGraph::from_field(&retracted).is_err());
    }
}
