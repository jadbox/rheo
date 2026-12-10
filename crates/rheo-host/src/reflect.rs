//! Answer self-reflection: before a text answer leaves rheo, check its prose
//! against the writing book's attested rules, the same way `improve this
//! sentence` checks a user's sentence. The step is deliberately narrow:
//!
//! - It runs only on *constructed* prose (rheo's own wording), never on an
//!   observed quote — a retrieved story or a reader passage is evidence, not
//!   draft text.
//! - It leaves fenced code, blockquotes, headings, tables, and JSON untouched.
//! - When a rule fires, the answer carries the rule and its quote, so the
//!   writing is checkable, not asserted.
//!
//! `serve --plain` disables this step. JSON output never reflects.

use crate::improve::Rule;
use std::fmt;

/// An answer and the writing rules that changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reflection {
    pub text: String,
    pub rules: Vec<Rule>,
}

impl fmt::Display for Reflection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.text)?;
        for rule in &self.rules {
            write!(f, "\n\n(writing: {} — “{}”)", rule.name, rule.quote)?;
        }
        Ok(())
    }
}

const JSON_CUES: &[&str] = &[
    "respond in json",
    "reply in json",
    "answer in json",
    "output json",
    "in json format",
    "as json",
];

/// Whether the prompt asks for a JSON answer. This is a directive, not a
/// content word: the request says how to answer, not what to answer.
/// Returns `true` when `prompt.to_ascii_lowercase()` contains any cue from `JSON_CUES`.
pub fn wants_json(prompt: &str) -> bool {
    let lower = prompt.to_ascii_lowercase();
    JSON_CUES.iter().any(|cue| lower.contains(cue))
}

/// Remove a JSON directive from a request so it cannot be mistaken for content
/// (`tell me a poem, respond in json` still names a poem, not a topic `json`).
/// Case is preserved: the directive is syntax, the rest is the user's text.
pub fn strip_json_directive(text: &str) -> String {
    let mut out = text.to_string();
    let mut removed = false;
    loop {
        let lower = out.to_ascii_lowercase();
        let next = JSON_CUES
            .iter()
            .filter_map(|cue| lower.find(cue).map(|at| (at, *cue)))
            .min_by_key(|(at, _)| *at);
        let Some((at, cue)) = next else {
            break;
        };
        out.replace_range(at..at + cue.len(), " ");
        removed = true;
    }
    if removed { out.trim().to_string() } else { out }
}

/// Reflect on an answer's prose. A JSON answer, a code fence, a quote, or a
/// table is passed through byte for byte.
pub fn answer(text: &str) -> Reflection {
    let trimmed = text.trim_start();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return Reflection {
            text: text.to_string(),
            rules: Vec::new(),
        };
    }
    let mut out = String::with_capacity(text.len());
    let mut rules: Vec<Rule> = Vec::new();
    let mut fence = false;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        let ending = &line[body.len()..];
        if body.trim_start().starts_with("```") {
            fence = !fence;
            out.push_str(line);
            continue;
        }
        if fence {
            out.push_str(line);
            continue;
        }
        match reflect_line(body) {
            Some(improved) => {
                if !rules.iter().any(|rule| rule.name == "coordinate clauses") {
                    rules.push(crate::improve::COORDINATION);
                }
                out.push_str(&improved);
                out.push_str(ending);
            }
            None => out.push_str(line),
        }
    }
    Reflection { text: out, rules }
}

/// Improve one prose line, preserving a list marker. `None` leaves the line
/// alone: a quote, heading, table row, command, or indented code is not
/// rheo's prose to rewrite.
fn reflect_line(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    if trimmed.is_empty()
        || trimmed.starts_with('#')
        || trimmed.starts_with('>')
        || trimmed.starts_with('|')
        || trimmed.starts_with('$')
        || trimmed.starts_with("```")
    {
        return None;
    }
    let indent = &line[..line.len() - trimmed.len()];
    if indent.contains("    ") {
        return None;
    }
    let (marker, prose) = if let Some(rest) = trimmed.strip_prefix("- ") {
        ("- ", rest)
    } else if let Some(rest) = trimmed.strip_prefix("* ") {
        ("* ", rest)
    } else if let Some(rest) = trimmed.strip_prefix("+ ") {
        ("+ ", rest)
    } else {
        ("", trimmed)
    };
    let improved = crate::improve::coordinate(prose)?;
    Some(format!("{indent}{marker}{improved}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn improves_constructed_prose_and_cites_the_rule() {
        let reflection =
            answer("**Plan.** I was tired so I napped and then ate and then went for walk.");
        assert!(
            reflection
                .text
                .contains("napped, ate, and then went for walk"),
            "{}",
            reflection.text
        );
        assert_eq!(reflection.rules.len(), 1);
        assert!(
            reflection
                .to_string()
                .contains("(writing: coordinate clauses")
        );
    }

    #[test]
    fn leaves_code_and_quotes_alone() {
        let text = "> A and then B and then C.\n\n```sh\nA and then B and then C\n```\n";
        let reflection = answer(text);
        assert_eq!(reflection.text, text);
        assert!(reflection.rules.is_empty());
    }

    #[test]
    fn leaves_json_alone() {
        let text = r#"{"answer":"A and then B and then C"}"#;
        let reflection = answer(text);
        assert_eq!(reflection.text, text);
        assert!(reflection.rules.is_empty());
    }

    #[test]
    fn reads_a_json_directive_without_eating_its_case() {
        assert!(wants_json("tell me a Rumi poem, respond in JSON"));
        assert_eq!(
            strip_json_directive("Tell Me a Poem, respond in JSON"),
            "Tell Me a Poem,"
        );
        assert!(!wants_json("make a web server in Rust"));
    }
}
