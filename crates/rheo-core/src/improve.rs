//! Sentence improvement: the prose projection of the construction law.
//!
//! A construction request resolves a source document and applies its attested
//! transformations, citing the source. `make a web server` does this against a
//! programming book's listings; `improve this sentence: X` does the same
//! against a writing book's rules. rheo improves nothing it cannot ground in
//! the book — an unattested flaw is left untouched, never rewritten by a model.

use std::fmt;

/// A rule the writing book attests and the quote it comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub name: &'static str,
    pub quote: &'static str,
}

/// An improved sentence and the rules that produced it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Improvement {
    pub text: String,
    pub rules: Vec<Rule>,
}

impl fmt::Display for Improvement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.text)?;
        if self.rules.is_empty() {
            write!(f, "\n\n(no attested rule applies)")?;
        } else {
            for rule in &self.rules {
                write!(f, "\n\n({}: “{}”)", rule.name, rule.quote)?;
            }
        }
        Ok(())
    }
}

/// The writing book's rule against stringing clauses together (`Improve your
/// Writing Skills`, Grammar / Clarity and brevity).
pub(crate) const COORDINATION: Rule = Rule {
    name: "coordinate clauses",
    quote: "do not string together clauses which are grammatically unrelated",
};

/// Whether a request asks to improve a sentence.
pub fn recognizes(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    (lower.contains("improve") || lower.contains("rewrite"))
        && (lower.contains("sentence")
            || lower.contains("phrase")
            || lower.contains(':')
            || lower.contains('\'')
            || lower.contains('"'))
}

/// The sentence a request quotes, else the text after its last colon.
pub fn sentence_of(prompt: &str) -> Option<String> {
    let mut quote = None;
    let mut start = 0;
    for (index, ch) in prompt.char_indices() {
        match quote {
            Some(open) if ch == open => return Some(prompt[start..index].to_string()),
            Some(_) => {}
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                start = index + ch.len_utf8();
            }
            None => {}
        }
    }
    let colon = prompt.rfind(':')?;
    let tail = prompt[colon + 1..].trim();
    (!tail.is_empty()).then(|| tail.trim_end_matches('.').to_string())
}

/// Improve a sentence by the writing book's attested rules.
pub fn improve(sentence: &str) -> Improvement {
    let mut text = sentence.trim().trim_end_matches('.').to_string();
    let mut rules = Vec::new();
    if let Some(coordinated) = coordinate(&text) {
        text = coordinated;
        rules.push(COORDINATION.clone());
    }
    text.push('.');
    Improvement { text, rules }
}

/// Collapse a `A and then B and then C` chain into a punctuated series
/// `A, B, and then C` — the book's "do not string together clauses".
pub(crate) fn coordinate(sentence: &str) -> Option<String> {
    const SEP: &str = " and then ";
    let parts: Vec<&str> = sentence.split(SEP).collect();
    if parts.len() < 3 {
        return None;
    }
    let mut out = String::new();
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            if index + 1 == parts.len() {
                out.push_str(", and then ");
            } else {
                out.push_str(", ");
            }
        }
        out.push_str(part);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_an_improve_request() {
        assert!(recognizes(
            "Please improve this sentence: 'I was tired so I napped and then ate and then went for walk'"
        ));
        assert!(recognizes("Improve sentence: 'the dog ran'"));
        assert!(recognizes("rewrite this sentence: 'the dog ran'"));
        assert!(recognizes("improve: 'the dog ran'"));
        assert!(!recognizes("who was possessed?"));
        assert!(!recognizes("make a web server in Rust"));
    }

    #[test]
    fn extracts_the_quoted_sentence() {
        assert_eq!(
            sentence_of("improve this sentence: 'I was tired so I napped'").as_deref(),
            Some("I was tired so I napped")
        );
        assert_eq!(
            sentence_of("improve: the dog ran fast").as_deref(),
            Some("the dog ran fast")
        );
    }

    #[test]
    fn collapses_an_and_then_chain() {
        let improvement = improve("I was tired so I napped and then ate and then went for walk");
        assert_eq!(
            improvement.text,
            "I was tired so I napped, ate, and then went for walk."
        );
        assert_eq!(improvement.rules.len(), 1);
    }

    #[test]
    fn leaves_a_single_coordination_alone() {
        let improvement = improve("I napped and then ate");
        assert_eq!(improvement.text, "I napped and then ate.");
        assert!(improvement.rules.is_empty());
    }
}
