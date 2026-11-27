//! Deterministic proof-to-text projection.
//!
//! A sentence is emitted only from a proven atom, a lexicon phrase, and the
//! proof node's source span. There is no free generation: a missing phrase or a
//! missing span refuses. `Unknown` and contradiction produce no sentence.

use crate::canonical::GroundAtom;
use crate::complex::Tier;
use crate::proof::{NodeId, Support};
use crate::reason::{Answer, Knowledge};
use crate::translator::Lexicon;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sentence {
    pub text: String,
    pub span: String,
    pub tier: Tier,
    pub root: NodeId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RealizeError {
    MissingPhrase(String),
    NoTemplate(String),
    NoSpan(NodeId),
    AtomMismatch,
}

impl fmt::Display for RealizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingPhrase(value) => write!(f, "no lexicon phrase for `{value}`"),
            Self::NoTemplate(pred) => write!(f, "no sentence template for `{pred}`"),
            Self::NoSpan(root) => write!(f, "proof node {root} has no source span"),
            Self::AtomMismatch => write!(f, "proof root does not match the query"),
        }
    }
}

fn phrase<'a>(lexicon: &'a Lexicon, value: &str, predicates: &[&str]) -> Option<&'a str> {
    for predicate in predicates {
        if let Some(constant) = lexicon
            .constants
            .iter()
            .find(|constant| constant.pred == *predicate && constant.value == value)
        {
            return Some(constant.surface.as_str());
        }
    }
    None
}

fn claim_phrase<'a>(lexicon: &'a Lexicon, value: &str) -> Option<&'a str> {
    phrase(
        lexicon,
        value,
        &[
            "asserts",
            "holds",
            "supports",
            "entails",
            "thesis_claim",
            "obscures",
        ],
    )
}

fn require<'a>(
    lexicon: &'a Lexicon,
    value: &str,
    predicates: &[&str],
) -> Result<&'a str, RealizeError> {
    phrase(lexicon, value, predicates).ok_or_else(|| RealizeError::MissingPhrase(value.to_string()))
}

fn require_claim<'a>(lexicon: &'a Lexicon, value: &str) -> Result<&'a str, RealizeError> {
    claim_phrase(lexicon, value).ok_or_else(|| RealizeError::MissingPhrase(value.to_string()))
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Project one proven atom into a cited sentence.
pub fn realize(
    lexicon: &Lexicon,
    knowledge: &Knowledge,
    atom: &GroundAtom,
    root: NodeId,
) -> Result<Sentence, RealizeError> {
    let node = knowledge
        .proofs
        .nodes
        .get(root)
        .ok_or(RealizeError::NoSpan(root))?;
    if node.atom.key() != atom.key() {
        return Err(RealizeError::AtomMismatch);
    }
    let span = match &node.support {
        Support::Fact(span) => span.source.to_string(),
        Support::Rule { span, .. } => span.source.to_string(),
    };
    if span.is_empty() {
        return Err(RealizeError::NoSpan(root));
    }

    let text = match atom.pred.as_str() {
        "asserts" => {
            let claim = require_claim(lexicon, &atom.args[1])?;
            format!("The text asserts that {claim}.")
        }
        "holds" => {
            let scope = require(lexicon, &atom.args[0], &["scopes", "holds"])?;
            let claim = require_claim(lexicon, &atom.args[1])?;
            format!("In {scope}, {claim}.")
        }
        "scoped_claim" => {
            let scope = require(lexicon, &atom.args[2], &["scopes", "holds"])?;
            let claim = require_claim(lexicon, &atom.args[1])?;
            format!("In {scope}, the text asserts that {claim}.")
        }
        "supported_claim" => {
            let claim = require_claim(lexicon, &atom.args[1])?;
            format!("The text supports the claim that {claim}.")
        }
        "refuted_claim" => {
            let claim = require_claim(lexicon, &atom.args[1])?;
            format!("The text refutes the claim that {claim}.")
        }
        "supports" => {
            let claim = require_claim(lexicon, &atom.args[1])?;
            format!("The text gives a reason for the claim that {claim}.")
        }
        "entails" => {
            let left = require_claim(lexicon, &atom.args[0])?;
            let right = require_claim(lexicon, &atom.args[1])?;
            format!("{left} entails {right}.")
        }
        "refutes" => {
            let thesis = require(lexicon, &atom.args[1], &["thesis_claim", "refutes"])?;
            format!("The text refutes the thesis that {thesis}.")
        }
        "thesis_claim" => {
            let claim = require(lexicon, &atom.args[1], &["thesis_claim", "asserts"])?;
            format!("The thesis is that {claim}.")
        }
        "scopes" => {
            let scope = require(lexicon, &atom.args[1], &["scopes", "holds"])?;
            format!("The text ranges over {scope}.")
        }
        "grounds" => {
            let ground = require(lexicon, &atom.args[1], &["grounds"])?;
            format!("The argument is grounded in {ground}.")
        }
        "paths" => {
            let path = require(lexicon, &atom.args[1], &["paths"])?;
            format!("The argument concerns {path}.")
        }
        "manifests" => {
            let fruit = require(lexicon, &atom.args[1], &["manifests"])?;
            format!("The argument manifests {fruit}.")
        }
        "obscures" => {
            let claim = require_claim(lexicon, &atom.args[1])?;
            format!("The text obscures the claim that {claim}.")
        }
        "rejected" => {
            let snippet = require(lexicon, &atom.args[0], &["snippet", "rejected"])?;
            let error = require(lexicon, &atom.args[1], &["error", "rejected"])?;
            format!("Snippet {snippet} is rejected for {error}.")
        }
        "accepted" => {
            let snippet = require(lexicon, &atom.args[0], &["snippet", "accepted"])?;
            format!("Snippet {snippet} is accepted.")
        }
        other => return Err(RealizeError::NoTemplate(other.to_string())),
    };

    Ok(Sentence {
        text: capitalize(&text),
        span,
        tier: node.tier,
        root,
    })
}

/// A proven answer becomes one sentence; `Unknown` and contradiction produce
/// no sentence.
pub fn realize_answer(
    lexicon: &Lexicon,
    knowledge: &Knowledge,
    query: &GroundAtom,
    as_of: usize,
) -> Result<Option<Sentence>, RealizeError> {
    match knowledge.answer_at(query, as_of) {
        Answer::Proven { root, .. } => realize(lexicon, knowledge, query, root).map(Some),
        Answer::Unknown { .. } | Answer::Contradiction { .. } => Ok(None),
    }
}
