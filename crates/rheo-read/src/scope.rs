//! Scope cues in the question: page, pages, chapter, part, section.
//!
//! The question is the source; the flags are the machine override. Parsing is
//! conservative: a cue word must precede its number (`more than 50` is a
//! threshold, not a page), and a dotted number is a section only after
//! `section`.

use crate::structure::DocScope;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cue {
    Page(usize),
    Pages(usize, usize),
    Chapter(String),
    Part(String),
    Section(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extracted {
    pub cues: Vec<Cue>,
    pub comparison: bool,
    /// The question with the scope phrases and comparison cue removed.
    pub question: String,
    /// The question with the scope phrases removed, comparison words kept.
    /// `how many remain events` is a question about a kind, not a comparison.
    pub raw_question: String,
}

pub fn extract(tokens: &[String]) -> Extracted {
    let mut cues = Vec::new();
    let mut comparison = false;
    let mut kept = Vec::new();
    let mut kept_all = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        if let Some((cue, used)) = parse_cue(tokens, index) {
            cues.push(cue);
            index += used;
            continue;
        }
        let token = tokens[index].as_str();
        kept_all.push(token.to_string());
        if matches!(
            token,
            "same"
                | "remain"
                | "remains"
                | "remained"
                | "still"
                | "change"
                | "changed"
                | "differ"
                | "differs"
                | "consistent"
                | "match"
                | "matches"
        ) {
            comparison = true;
        } else {
            kept.push(token.to_string());
        }
        index += 1;
    }
    Extracted {
        cues,
        comparison,
        question: kept.join(" "),
        raw_question: kept_all.join(" "),
    }
}

fn parse_cue(tokens: &[String], index: usize) -> Option<(Cue, usize)> {
    let value = tokens.get(index + 1)?;
    // `the last chapter` puts the modifier before the cue.
    if matches!(tokens[index].as_str(), "first" | "last") {
        let level = value.as_str();
        let cue = match level {
            "chapter" => Cue::Chapter(tokens[index].clone()),
            "part" => Cue::Part(tokens[index].clone()),
            "section" => Cue::Section(tokens[index].clone()),
            _ => return None,
        };
        return Some((cue, 2));
    }
    match tokens[index].as_str() {
        "page" => Some((Cue::Page(number(value)?), 2)),
        "pages" => {
            let start = number(value)?;
            if let Some(end) = tokens.get(index + 2).and_then(|token| number(token))
                && end >= start
            {
                return Some((Cue::Pages(start, end), 3));
            }
            Some((Cue::Page(start), 2))
        }
        "chapter" | "part" => {
            let number = value
                .trim_matches(|ch: char| !ch.is_alphanumeric())
                .to_string();
            if number.is_empty() {
                return None;
            }
            if !number.chars().all(|ch| ch.is_ascii_digit())
                && !matches!(number.as_str(), "first" | "last")
            {
                return None;
            }
            let cue = if tokens[index] == "chapter" {
                Cue::Chapter(number)
            } else {
                Cue::Part(number)
            };
            Some((cue, 2))
        }
        "section" => {
            let value = value.trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '.');
            if value.contains('.') && value.chars().any(|ch| ch.is_ascii_digit()) {
                Some((Cue::Section(value.to_string()), 2))
            } else if !value.is_empty() && value.chars().all(|ch| ch.is_ascii_digit()) {
                Some((Cue::Section(value.to_string()), 2))
            } else {
                None
            }
        }
        _ => None,
    }
}

fn number(token: &str) -> Option<usize> {
    token
        .trim_matches(|ch: char| !ch.is_ascii_digit())
        .parse()
        .ok()
}

/// One page range, with a label for the transcript.
pub type Resolved = (usize, usize, String);

pub fn resolve(cue: &Cue, structure: &[DocScope]) -> Result<Resolved, String> {
    match cue {
        Cue::Page(page) => Ok((*page, *page, format!("page {page}"))),
        Cue::Pages(start, end) => Ok((*start, *end, format!("pages {start}-{end}"))),
        Cue::Chapter(number) => find(structure, "chapter", number),
        Cue::Part(number) => find(structure, "part", number),
        Cue::Section(number) => find(structure, "section", number),
    }
}

fn find(structure: &[DocScope], level: &str, number: &str) -> Result<Resolved, String> {
    let scope = match number {
        "first" => structure.iter().find(|scope| scope.level == level),
        "last" => structure.iter().rev().find(|scope| scope.level == level),
        _ => structure
            .iter()
            .find(|scope| scope.level == level && scope.number == number),
    };
    let Some(scope) = scope else {
        let have = structure
            .iter()
            .filter(|scope| scope.level == level)
            .map(|scope| scope.number.clone())
            .collect::<Vec<_>>();
        if have.is_empty() {
            return Err(format!(
                "no {level} structure detected ({level} {number} refused); use page ranges (`pages A B`)"
            ));
        }
        return Err(format!(
            "no {level} {number}; have {level} {}",
            have.join(", ")
        ));
    };
    Ok((scope.start, scope.end, format!("{level} {}", scope.number)))
}

/// Intersect several constraints on one scope. Empty means the constraints
/// disagree, and the tool refuses rather than choosing one.
pub fn intersect(scopes: &[Resolved]) -> Result<Resolved, String> {
    if scopes.is_empty() {
        return Err("no scope".to_string());
    }
    let start = scopes.iter().map(|(start, _, _)| *start).max().unwrap_or(0);
    let end = scopes.iter().map(|(_, end, _)| *end).min().unwrap_or(0);
    if start > end {
        let labels = scopes
            .iter()
            .map(|(_, _, label)| label.clone())
            .collect::<Vec<_>>()
            .join(" and ");
        return Err(format!("{labels} do not overlap"));
    }
    let label = scopes
        .iter()
        .map(|(_, _, label)| label.clone())
        .collect::<Vec<_>>()
        .join(", ");
    Ok((start, end, label))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(text: &str) -> Vec<String> {
        crate::reader::tokenize(text)
    }

    #[test]
    fn cues_are_extracted_and_removed_from_the_question() {
        let extracted = extract(&tokens("on page 50 in section 5.5, who is alia related to"));
        assert_eq!(extracted.cues.len(), 2);
        assert!(extracted.question.contains("who is alia"));
        assert!(!extracted.question.contains("page"));
        assert!(!extracted.question.contains("section"));
    }

    #[test]
    fn more_than_fifty_is_not_a_page() {
        let extracted = extract(&tokens("did more than 50 people die"));
        assert!(extracted.cues.is_empty(), "{extracted:?}");
    }

    #[test]
    fn a_comparison_cue_is_recorded() {
        let extracted = extract(&tokens(
            "does the desire in chapter 5 remain the same in chapter 8",
        ));
        assert!(extracted.comparison);
        assert_eq!(extracted.cues.len(), 2);
    }

    #[test]
    fn the_last_chapter_is_a_cue_and_resolves_to_the_last_one() {
        let extracted = extract(&tokens(
            "do the feel events in chapter 1 remain the same in the last chapter",
        ));
        assert_eq!(extracted.cues.len(), 2);
        assert!(matches!(&extracted.cues[1], Cue::Chapter(number) if number == "last"));
        let structure = vec![
            crate::structure::DocScope {
                level: "chapter".to_string(),
                number: "1".to_string(),
                title: "CHAPTER 1".to_string(),
                start: 1,
                end: 10,
            },
            crate::structure::DocScope {
                level: "chapter".to_string(),
                number: "2".to_string(),
                title: "CHAPTER 2".to_string(),
                start: 11,
                end: 20,
            },
        ];
        let last = resolve(&extracted.cues[1], &structure).expect("last");
        assert_eq!((last.0, last.1), (11, 20));
    }

    #[test]
    fn a_page_range_needs_two_numbers() {
        let extracted = extract(&tokens("between pages 130-140 who died"));
        assert_eq!(extracted.cues, vec![Cue::Pages(130, 140)]);
    }

    #[test]
    fn intersecting_scopes_refuses_disagreement() {
        assert!(intersect(&[]).is_err());
        let merged = intersect(&[
            (1, 5, "chapter 1".to_string()),
            (3, 8, "chapter 2".to_string()),
        ])
        .expect("overlap");
        assert_eq!(merged, (3, 5, "chapter 1, chapter 2".to_string()));
        assert!(intersect(&[(1, 2, "a".to_string()), (5, 6, "b".to_string()),]).is_err());
    }
}
