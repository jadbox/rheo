//! An exact-word matcher over text. A word is bounded by a non-alphanumeric,
//! non-`_` character on each side; the match is case-sensitive.

use super::{Refusal, TextSpan};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Matcher {
    /// `dogs` matches `dogs` and `dogs.`, never `dog`, `Dogs`, or `hotdogs`.
    ExactWord { needle: String },
    /// A regular expression over the text. The match is the span; the
    /// replacement is literal, never a capture template.
    Regex { pattern: String },
}

impl Matcher {
    pub fn exact_word(needle: impl Into<String>) -> Self {
        Self::ExactWord {
            needle: needle.into(),
        }
    }

    pub fn regex(pattern: impl Into<String>) -> Self {
        Self::Regex {
            pattern: pattern.into(),
        }
    }

    pub fn needle(&self) -> &str {
        match self {
            Self::ExactWord { needle } => needle,
            Self::Regex { pattern } => pattern,
        }
    }
}

/// Every exact-word occurrence, up to `limit`. A further occurrence refuses
/// `truncated` rather than silently editing an unseen one.
pub fn find_all(text: &str, matcher: &Matcher, limit: usize) -> Result<Vec<TextSpan>, Refusal> {
    let mut spans = Vec::new();
    match matcher {
        Matcher::ExactWord { needle } => {
            if needle.is_empty() {
                return Err(Refusal::new("no_match", "the matcher has an empty needle"));
            }
            let mut from = 0;
            while let Some(relative) = text[from..].find(needle.as_str()) {
                let start = from + relative;
                let end = start + needle.len();
                if word_start(text, start) && word_end(text, end) {
                    if spans.len() == limit {
                        return Err(Refusal::new(
                            "truncated",
                            format!(
                                "more than {limit} matches; raise the limit or narrow the file"
                            ),
                        ));
                    }
                    spans.push(span_of(text, start, end));
                }
                from = end;
            }
        }
        Matcher::Regex { pattern } => {
            let regex = regex::Regex::new(pattern)
                .map_err(|error| Refusal::new("bad_pattern", error.to_string()))?;
            for found in regex.find_iter(text) {
                if found.start() == found.end() {
                    return Err(Refusal::new(
                        "empty_match",
                        format!("`{pattern}` matches an empty span"),
                    ));
                }
                if spans.len() == limit {
                    return Err(Refusal::new(
                        "truncated",
                        format!("more than {limit} matches; raise the limit or narrow the file"),
                    ));
                }
                spans.push(span_of(text, found.start(), found.end()));
            }
        }
    }
    Ok(spans)
}

/// The number of exact-word occurrences (no limit).
pub fn count(text: &str, matcher: &Matcher) -> usize {
    find_all(text, matcher, usize::MAX)
        .map(|spans| spans.len())
        .unwrap_or(0)
}

fn word_start(text: &str, start: usize) -> bool {
    text[..start]
        .chars()
        .next_back()
        .is_none_or(|ch| !word_char(ch))
}

fn word_end(text: &str, end: usize) -> bool {
    text[end..].chars().next().is_none_or(|ch| !word_char(ch))
}

use rheo_effect::is_word_char as word_char;

pub fn span_of(text: &str, start: usize, end: usize) -> TextSpan {
    let prefix = &text[..start];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = prefix
        .rsplit('\n')
        .next()
        .map(|line| line.chars().count())
        .unwrap_or(0)
        + 1;
    TextSpan {
        start,
        end,
        line,
        column,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_exact_word_excludes_its_prefix_case_and_plural() {
        let text = "dog Dogs hotdogs dogs dogs";
        let spans = find_all(text, &Matcher::exact_word("dogs"), 10).expect("spans");
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].line, 1);
        assert_eq!(&text[spans[0].start..spans[0].end], "dogs");
        assert_eq!(count(text, &Matcher::exact_word("dog")), 1);
        assert_eq!(count(text, &Matcher::exact_word("Dogs")), 1);
        assert_eq!(count(text, &Matcher::exact_word("hotdogs")), 1);
    }

    #[test]
    fn a_second_match_past_the_limit_refuses() {
        let error = find_all("dogs dogs", &Matcher::exact_word("dogs"), 1).unwrap_err();
        assert_eq!(error.code, "truncated");
        assert!(find_all("dogs", &Matcher::exact_word("dogs"), 1).is_ok());
    }

    #[test]
    fn a_regex_matches_its_exact_spans_and_refuses_bad_or_empty_patterns() {
        let text = "dog dig dug";
        let spans = find_all(text, &Matcher::regex("d.g"), 10).expect("spans");
        assert_eq!(spans.len(), 3);
        assert_eq!(&text[spans[0].start..spans[0].end], "dog");
        assert_eq!(count(text, &Matcher::regex("d.g")), 3);
        assert_eq!(
            find_all("cat", &Matcher::regex("d.g"), 10)
                .expect("none")
                .len(),
            0
        );
        assert_eq!(
            find_all("x", &Matcher::regex("["), 10).unwrap_err().code,
            "bad_pattern"
        );
        assert_eq!(
            find_all("bbb", &Matcher::regex("a*"), 10).unwrap_err().code,
            "empty_match"
        );
        assert_eq!(
            find_all("dog dig", &Matcher::regex("d.g"), 1)
                .unwrap_err()
                .code,
            "truncated"
        );
    }

    #[test]
    fn punctuation_and_line_breaks_bound_a_word() {
        let text = "dogs.\n(dogs)";
        let spans = find_all(text, &Matcher::exact_word("dogs"), 10).expect("spans");
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[1].line, 2);
    }
}
