//! Counterfactual prompt shape: a negative hypothesis and the question it
//! scopes, in either order.
//!
//! This is grammar, not a list of sentences. Closed-class cues and
//! interrogative/auxiliary openers are data (`0068`); clause roles decide the
//! split, so `What if X did not Y, could Z?` and `Could Z if X did not Y?`
//! share one rule. A positive conditional (`If it rains, ...`) is not a
//! retraction and is not a counterfactual here.

/// Multi-word cues first: a cue is a phrase, matched at a word boundary.
const PHRASE_CUES: &[(&str, bool)] = &[
    // (cue, inherently negative)
    ("what if", false),
    ("in a world where", false),
    ("suppose", false),
    ("supposing", false),
    ("assuming", false),
    ("assume", false),
    ("imagine", false),
    ("unless", true),
    ("without", true),
    ("if", false),
    ("had", false),
];

const QUESTION_WORDS: &[&str] = &[
    "who", "whom", "whose", "what", "which", "how", "when", "where", "why", "whether",
];

const AUXILIARIES: &[&str] = &[
    "do", "does", "did", "is", "are", "was", "were", "can", "could", "would", "should", "might",
    "may", "must", "will", "shall", "have", "has", "had",
];

const NEGATIONS: &[&str] = &["not", "never", "n't"];

/// A positive conditional (`Could X if Y did Z?`, `If it rains, who ...?`).
/// The engine can retract an attested row (`=false`); it cannot assume a
/// positive condition, so the question is refused rather than answered on the
/// base ledger. `None` when the prompt is not conditional.
pub fn positive_conditional(prompt: &str) -> Option<(String, String)> {
    if split_counterfactual(prompt).is_some() {
        return None;
    }
    let clauses = clauses(prompt);
    if clauses.len() >= 2 {
        let condition = clauses
            .iter()
            .find(|clause| has_condition_cue(&clause.text))
            .map(|clause| strip_terminal(&clause.text));
        let question = clauses
            .iter()
            .find(|clause| clause.question || is_question(&clause.text))
            .map(|clause| as_question(&clause.text));
        if let (Some(condition), Some(question)) = (condition, question)
            && !same_clause(&condition, &question)
        {
            return Some((condition, question));
        }
    }
    let lower = prompt.to_ascii_lowercase();
    for marker in [" if ", " assuming ", " supposing "] {
        let Some(at) = lower.find(marker) else {
            continue;
        };
        if at == 0 {
            continue;
        }
        let main = prompt[..at].trim();
        let tail = prompt[at + marker.len()..].trim();
        if !main.is_empty() && !tail.is_empty() && is_question(main) {
            return Some((
                format!("{} {}", marker.trim(), strip_terminal(tail)),
                as_question(main),
            ));
        }
    }
    None
}

fn has_condition_cue(text: &str) -> bool {
    hypothesis_cue(&text.to_ascii_lowercase()).is_some()
}

/// Split a counterfactual prompt into `(hypothesis, main question)`.
/// `None` when the prompt does not have a negative hypothesis and a question.
pub fn split_counterfactual(prompt: &str) -> Option<(String, String)> {
    let clauses = clauses(prompt);
    if clauses.len() >= 2 {
        let hypothesis_index = clauses
            .iter()
            .position(|clause| is_hypothesis(&clause.text))?;
        let hypothesis = strip_terminal(&clauses[hypothesis_index].text);
        let question = clauses
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != hypothesis_index)
            .find(|(_, clause)| clause.question && !clause.text.is_empty())
            .or_else(|| {
                clauses
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| *index != hypothesis_index)
                    .find(|(_, clause)| is_question(&clause.text))
            })
            .map(|(_, clause)| as_question(&clause.text))?;
        if !same_clause(&hypothesis, &question) {
            return Some((hypothesis, question));
        }
    }
    subordinate_split(prompt)
}

/// Terminal punctuation belongs to the prompt, not to either clause.
fn strip_terminal(text: &str) -> String {
    text.trim()
        .trim_end_matches(['?', '.', ',', ';'])
        .trim()
        .to_string()
}

fn as_question(text: &str) -> String {
    format!("{}?", strip_terminal(text))
}

struct Clause {
    text: String,
    /// The clause ended in `?` in the prompt.
    question: bool,
}

fn same_clause(hypothesis: &str, question: &str) -> bool {
    hypothesis.eq_ignore_ascii_case(question.trim_end_matches('?'))
}

/// Split at top-level `?`, `;`, and `,` outside double quotes.
fn clauses(prompt: &str) -> Vec<Clause> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut ended_question = false;
    for ch in prompt.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                current.push(ch);
            }
            '?' | ';' | ',' if !quoted => {
                let text = current.trim().to_string();
                if !text.is_empty() {
                    out.push(Clause {
                        text,
                        question: ended_question || ch == '?',
                    });
                }
                current.clear();
                ended_question = false;
            }
            _ => current.push(ch),
        }
    }
    let text = current.trim().to_string();
    if !text.is_empty() {
        out.push(Clause {
            text,
            question: ended_question,
        });
    }
    out
}

/// `Could X if Y did not Z?` / `Could X without Y?`: the main clause leads and
/// a subordinator introduces the hypothesis.
fn subordinate_split(prompt: &str) -> Option<(String, String)> {
    let lower = prompt.to_ascii_lowercase();
    for (marker, negative) in [
        (" if ", false),
        (" unless ", true),
        (" without ", true),
        (" assuming ", false),
        (" supposing ", false),
    ] {
        let Some(at) = lower.find(marker) else {
            continue;
        };
        if at == 0 {
            continue;
        }
        let main = prompt[..at].trim();
        let tail = prompt[at + marker.len()..].trim();
        if main.is_empty() || tail.is_empty() || !is_question(main) {
            continue;
        }
        // `without` inside an ordinary factual question (`How much notice is
        // required to terminate without Cause?`) is a prepositional modifier,
        // not a counterfactual retraction. Treat `without` as counterfactual
        // only when the main clause carries modal/hypothetical phrasing
        // (`would`, `could`, `might`, `what happens`).
        if marker == " without " {
            let main_lower = main.to_ascii_lowercase();
            let hypothetical = ["would", "could", "might", "what happens", "what if"]
                .iter()
                .any(|cue| main_lower.contains(cue));
            if !hypothetical {
                continue;
            }
        }
        let negated = negative || is_negated(tail);
        if !negated {
            continue;
        }
        let marker = marker.trim();
        return Some((
            format!("{marker} {}", strip_terminal(tail)),
            as_question(main),
        ));
    }
    None
}

/// An auxiliary-initial clause is a yes/no question (`Could X ...`,
/// `Did X ...`). WH-initial clauses are handled by their own shapes.
/// Returns `true` when `AUXILIARIES` contains `first_word(text).as_str()`.
pub fn auxiliary_initial(text: &str) -> bool {
    AUXILIARIES.contains(&first_word(text).as_str())
}

fn first_word(text: &str) -> String {
    text.split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '\'')
        .to_ascii_lowercase()
}

fn hypothesis_cue(lower: &str) -> Option<(&'static str, bool)> {
    let padded = format!(" {} ", lower.trim());
    for (cue, negative) in PHRASE_CUES {
        if padded.starts_with(&format!(" {cue} ")) {
            return Some((cue, *negative));
        }
    }
    None
}

fn is_negated(text: &str) -> bool {
    text.to_ascii_lowercase().split_whitespace().any(|word| {
        let word = word.trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '\'');
        NEGATIONS.contains(&word) || word.contains("n't")
    })
}

fn is_question(text: &str) -> bool {
    let mut words = text.split_whitespace().map(|w| {
        w.trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '\'')
            .to_ascii_lowercase()
    });
    let mut word = words.next().unwrap_or_default();
    if matches!(word.as_str(), "and" | "or" | "but") {
        word = words.next().unwrap_or_default();
    }
    QUESTION_WORDS.contains(&word.as_str()) || AUXILIARIES.contains(&word.as_str())
}

fn is_hypothesis(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    if let Some((_, negative)) = hypothesis_cue(&lower) {
        return negative || is_negated(&lower);
    }
    // No cue: a negated non-question clause is still a hypothesis
    // (`X did not die, could Z?`).
    is_negated(&lower) && !is_question(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(prompt: &str) -> (String, String) {
        split_counterfactual(prompt).unwrap_or_else(|| panic!("no split: {prompt}"))
    }

    #[test]
    fn leading_hypothesis_forms() {
        for prompt in [
            "If Mipham had not summarized the meditation, who would summarize it?",
            "Suppose Mipham didn't summarize the meditation; who would summarize it?",
            "Had Mipham not summarized the meditation, who would summarize it?",
            "What if Mipham had not summarized the meditation? Who would summarize it?",
            "Without Mipham, who summarizes the meditation?",
            "Assuming Mipham did not summarize it, who would summarize it?",
        ] {
            assert!(split_counterfactual(prompt).is_some(), "{prompt}");
        }
    }

    #[test]
    fn modal_and_trailing_hypothesis_forms() {
        let (hyp, main) = split("What if X did not die, could Z rule?");
        assert_eq!(hyp, "What if X did not die");
        assert_eq!(main, "could Z rule?");
        let (hyp, main) = split("Could Z see A if X did not die?");
        assert_eq!(hyp, "if X did not die");
        assert_eq!(main, "Could Z see A?");
        let (hyp, main) = split("Could Z work without X?");
        assert_eq!(hyp, "without X");
        assert_eq!(main, "Could Z work?");
        let (hyp, main) = split("X did not die, could Z rule?");
        assert_eq!(hyp, "X did not die");
        assert_eq!(main, "could Z rule?");
    }

    #[test]
    fn positive_conditionals_are_detected_separately() {
        let (condition, main) =
            positive_conditional("Could Jessica see Alia if Paul died?").unwrap();
        assert_eq!(condition, "if Paul died");
        assert_eq!(main, "Could Jessica see Alia?");
        let (condition, main) = positive_conditional("If it rains, who goes outside?").unwrap();
        assert_eq!(condition, "If it rains");
        assert_eq!(main, "who goes outside?");
        assert!(positive_conditional("What if X did not die, who rules?").is_none());
        assert!(positive_conditional("Who saw Alia?").is_none());
    }

    #[test]
    fn positive_conditionals_and_plain_questions_are_not_counterfactuals() {
        for prompt in [
            "If it rains, who goes outside?",
            "Could Z see A if X died?",
            "Who saw Alia?",
            "Could Z see A?",
            "What if it rains? Who goes outside?",
            "What does Rheo predict, and what does it NOT predict?",
            "Does it run locally, or does it not require a GPU?",
            "How much notice is required to terminate without Cause?",
            "Can the service start without a config file?",
        ] {
            assert!(split_counterfactual(prompt).is_none(), "{prompt}");
        }
    }
}
