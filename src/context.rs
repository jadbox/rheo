//! Narrow context projection for manner questions (`How did X ...?`).
//!
//! An event row cites one sentence. A manner question needs the sentence(s)
//! immediately before it that explain how: the same paragraph, sharing a
//! participant or a causal connective. This is relation-agnostic: no death or
//! other relation vocabulary is hard-coded. Context lines are labelled by the
//! caller as context, never as an assertion.

/// Closed-class connectives that introduce manner or cause.
const CONNECTIVES: &[&str] = &[
    "because",
    "since",
    "therefore",
    "thus",
    "hence",
    "by",
    "with",
    "through",
    "after",
    "before",
    "when",
    "while",
    "caused",
    "causing",
    "using",
    "via",
];

/// Up to `limit` preceding sentences in the same paragraph that give the
/// manner/cause of `event`. `participants` are the entity surfaces of the row.
pub fn cause_context(
    page_text: &str,
    event: &str,
    participants: &[String],
    limit: usize,
) -> Vec<String> {
    if limit == 0 {
        return Vec::new();
    }
    let spans = sentence_spans(page_text);
    let target = normalize(event);
    if target.is_empty() {
        return Vec::new();
    }
    let Some(index) = spans
        .iter()
        .position(|(start, end)| normalize(&page_text[*start..*end]).contains(&target))
    else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    let mut cursor = index;
    while cursor > 0 && out.len() < limit {
        let previous = cursor - 1;
        // A blank line between sentences is a paragraph boundary; context does
        // not jump paragraphs.
        let gap = &page_text[spans[previous].1..spans[cursor].0];
        if gap.matches('\n').count() >= 2 {
            break;
        }
        let sentence = page_text[spans[previous].0..spans[previous].1].trim();
        if explains(sentence, participants) {
            out.push(sentence.split_whitespace().collect::<Vec<_>>().join(" "));
        }
        cursor = previous;
    }
    out.reverse();
    out
}

fn explains(sentence: &str, participants: &[String]) -> bool {
    let haystack = normalize(sentence);
    participants.iter().any(|participant| {
        let participant = normalize(participant);
        !participant.is_empty() && whole_phrase(&haystack, &participant)
    }) || CONNECTIVES
        .iter()
        .any(|connective| whole_phrase(&haystack, connective))
}

fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn whole_phrase(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    let mut start = 0usize;
    while let Some(at) = haystack[start..].find(needle) {
        let abs = start + at;
        let end = abs + needle.len();
        let left = haystack[..abs].chars().next_back();
        let right = haystack[end..].chars().next();
        if left.is_none_or(|ch| !ch.is_alphanumeric())
            && right.is_none_or(|ch| !ch.is_alphanumeric())
        {
            return true;
        }
        start = abs + needle.len();
    }
    false
}

/// Byte spans of sentences; closing quotes/brackets stay with the sentence.
fn sentence_spans(text: &str) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut start = 0usize;
    let mut index = 0usize;
    while index < text.len() {
        let ch = text[index..].chars().next().expect("char boundary");
        if matches!(ch, '.' | '!' | '?') {
            let mut end = index + ch.len_utf8();
            while end < text.len() {
                let next = text[end..].chars().next().expect("char boundary");
                if matches!(next, '"' | '\'' | ')' | ']' | '”' | '’') {
                    end += next.len_utf8();
                } else {
                    break;
                }
            }
            let boundary = text[end..].chars().next().is_none_or(char::is_whitespace);
            if boundary {
                let raw = &text[start..end];
                let lead = raw.len() - raw.trim_start().len();
                if start + lead < end {
                    spans.push((start + lead, end));
                }
                start = end;
            }
        }
        index += ch.len_utf8();
    }
    let raw = &text[start..];
    let lead = raw.len() - raw.trim_start().len();
    if start + lead < text.len() {
        spans.push((start + lead, text.len()));
    }
    spans
}

/// The actor named in the earliest context line: the first known entity
/// surface that is not one of the row's participants. Returns
/// `(display, line)`. Context, never an assertion.
pub fn origin(
    lines: &[String],
    known: &[(String, String)],
    participants: &[String],
) -> Option<(String, String)> {
    let excluded: Vec<String> = participants.iter().map(|p| normalize(p)).collect();
    for line in lines {
        let haystack = normalize(line);
        let mut best: Option<(usize, &str)> = None;
        for (surface, display) in known {
            if excluded.contains(&normalize(display)) {
                continue;
            }
            let needle = normalize(surface);
            if needle.is_empty() {
                continue;
            }
            if let Some(at) = first_phrase(&haystack, &needle)
                && best.is_none_or(|(position, _)| at < position)
            {
                best = Some((at, display));
            }
        }
        if let Some((_, display)) = best {
            return Some((display.to_string(), line.clone()));
        }
    }
    None
}

fn first_phrase(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    let mut start = 0usize;
    while let Some(at) = haystack[start..].find(needle) {
        let abs = start + at;
        let end = abs + needle.len();
        let left = haystack[..abs].chars().next_back();
        let right = haystack[end..].chars().next();
        if left.is_none_or(|ch| !ch.is_alphanumeric())
            && right.is_none_or(|ch| !ch.is_alphanumeric())
        {
            return Some(abs);
        }
        start = abs + needle.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_preceding_cause_sentence_is_context() {
        let page = "Halleck came in with his knife aimed for the face. \
                    The Fremen jerked backward and fell. \
                    He lay there, blood gushing from his mouth.";
        let context = cause_context(page, "jerked backward and fell", &["Namri".to_string()], 2);
        assert_eq!(
            context,
            vec!["Halleck came in with his knife aimed for the face.".to_string()]
        );
    }

    #[test]
    fn participant_and_connective_select_context() {
        let page = "A struck B with a knife. B fell hard. C watched from the wall.";
        assert_eq!(
            cause_context(page, "B fell hard", &["B".to_string()], 2),
            vec!["A struck B with a knife.".to_string()]
        );
    }

    #[test]
    fn origin_prefers_a_non_participant_in_the_earliest_line() {
        let known = vec![
            ("Gurney Halleck".to_string(), "Gurney Halleck".to_string()),
            ("Halleck".to_string(), "Gurney Halleck".to_string()),
            ("Namri".to_string(), "Namri".to_string()),
        ];
        let lines = vec![
            "In the same movement, Halleck swept the folds of cloth.".to_string(),
            "Namri's body hit him.".to_string(),
        ];
        assert_eq!(
            origin(&lines, &known, &["Namri".to_string()]),
            Some(("Gurney Halleck".to_string(), lines[0].clone()))
        );
        assert_eq!(
            origin(
                &lines,
                &known,
                &["Namri".to_string(), "Gurney Halleck".to_string()]
            ),
            None
        );
    }

    #[test]
    fn unrelated_previous_paragraph_is_not_context() {
        let page = "A sunny morning passed quietly.\n\nB fell hard.";
        assert!(
            cause_context(page, "B fell hard", &["B".to_string()], 2).is_empty(),
            "paragraph boundary must stop the walk"
        );
    }

    #[test]
    fn unrelated_same_paragraph_sentence_is_not_context() {
        let page = "Clouds drifted over the city. B fell hard.";
        assert!(cause_context(page, "B fell hard", &["B".to_string()], 2).is_empty());
    }
}
