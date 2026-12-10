//! Conservative document structure over page-marked text.
//!
//! A heading is a standalone short line: `Chapter N` (or `Part`/`Book`), or a
//! dotted section number `N.M` followed by a capitalised title. Nothing else is
//! structure: the text layer has no font or layout, so a guess from an ALL-CAPS
//! line or a page break would be a fiction. A document without such lines has no
//! structure, and a scoped question refuses.

use crate::reader::pages;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocScope {
    pub level: String,
    /// `"5"` for a chapter, `"5.2"` for a section.
    pub number: String,
    pub title: String,
    pub start: usize,
    pub end: usize,
}

impl DocScope {
    pub fn id(&self) -> String {
        format!("{}_{}", self.level, self.number)
    }

    /// Returns `true` when `self.start` is less than or equal to `page`;
    /// `page` is less than or equal to `self.end`.
    pub fn contains(&self, page: usize) -> bool {
        self.start <= page && page <= self.end
    }
}

pub fn detect(text: &str) -> Vec<DocScope> {
    let pages = pages(text);
    let last = pages.last().map(|page| page.number).unwrap_or(0);
    let mut heads: Vec<(usize, String, String, String)> = Vec::new();
    for page in &pages {
        for line in page.text.lines() {
            let line = line.trim();
            if let Some((level, number)) = heading(line) {
                heads.push((page.number, level, number, line.to_string()));
            }
        }
    }
    // A table of contents repeats the headings; the body is the later run.
    let mut unique: Vec<(usize, String, String, String)> = Vec::new();
    for head in heads {
        if let Some(slot) = unique
            .iter_mut()
            .find(|existing| existing.1 == head.1 && existing.2 == head.2)
        {
            *slot = head;
        } else {
            unique.push(head);
        }
    }
    unique.sort_by_key(|head| head.0);

    let chapter_ends: Vec<(usize, usize)> = unique
        .iter()
        .enumerate()
        .filter(|(_, head)| head.1 != "section")
        .map(|(index, head)| {
            let end = unique
                .iter()
                .skip(index + 1)
                .find(|next| next.1 != "section")
                .map(|next| next.0.saturating_sub(1))
                .unwrap_or(last);
            (head.0, end)
        })
        .collect();

    let mut scopes = Vec::new();
    for (index, (page, level, number, title)) in unique.iter().enumerate() {
        let next = unique.get(index + 1).map(|head| head.0.saturating_sub(1));
        let end = if *level == "section" {
            let parent_end = chapter_ends
                .iter()
                .filter(|(start, _)| start <= page)
                .map(|(_, end)| *end)
                .next_back()
                .unwrap_or(last);
            next.map_or(parent_end, |next| next.min(parent_end))
        } else {
            chapter_ends
                .iter()
                .find(|(start, _)| start == page)
                .map(|(_, end)| *end)
                .unwrap_or(last)
        };
        scopes.push(DocScope {
            level: level.clone(),
            number: number.clone(),
            title: title.clone(),
            start: *page,
            end,
        });
    }
    scopes
}

/// `Some((level, number))` when the line is a heading, never otherwise.
fn heading(line: &str) -> Option<(String, String)> {
    if line.len() < 5 || line.len() > 90 || line.ends_with('.') {
        return None;
    }
    let lower = line.to_lowercase();
    for level in ["chapter", "part", "book"] {
        if line.len() > 60 || !lower.starts_with(level) {
            continue;
        }
        // Slice the original, not the lowercased line: the title's case is the
        // signal that separates `Chapter 2 The Middle` from `Chapter 2 covers`.
        let rest = &line[level.len()..];
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let rest = rest.trim_start();
        let token = rest.split_whitespace().next()?;
        let number = token.parse::<usize>().ok()?;
        let tail = rest[token.len()..].trim_start();
        if !title_starts_capitalised(tail) {
            return None;
        }
        return Some((level.to_string(), number.to_string()));
    }
    // A dotted number at the start of a short line is a section heading,
    // as is a plain number (`5.` or `5`) with a capitalised title — the
    // contracts/specs shape (`5. Term.`).
    let token = line.split_whitespace().next()?;
    let number = token.trim_end_matches('.');
    let plain = !number.is_empty() && number.chars().all(|ch| ch.is_ascii_digit());
    let parts: Vec<&str> = token.split('.').collect();
    let dotted = parts.len() >= 2 && parts.iter().all(|part| part.parse::<u32>().is_ok());
    if !plain && !dotted {
        return None;
    }
    let tail = line[token.len()..].trim_start();
    if !title_starts_capitalised(tail) {
        return None;
    }
    Some(("section".to_string(), number.to_string()))
}

/// A title after the number is capitalised or absent; a lowercase word is prose.
fn title_starts_capitalised(tail: &str) -> bool {
    match tail.chars().next() {
        None => true,
        Some(ch) => ch.is_uppercase() || ch.is_ascii_digit() || ch == ':',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chapters_are_detected_and_ranged() {
        let text = "=== page 1 ===\nPreface\n\n\u{c}=== page 2 ===\nCHAPTER 1\nIntro\n\n\u{c}=== page 4 ===\nCHAPTER 2\nThe Middle\n\n\u{c}=== page 6 ===\nEnd\n";
        let scopes = detect(text);
        assert_eq!(scopes.len(), 2);
        assert_eq!(scopes[0].number, "1");
        assert_eq!((scopes[0].start, scopes[0].end), (2, 3));
        assert_eq!(scopes[1].number, "2");
        assert_eq!((scopes[1].start, scopes[1].end), (4, 6));
    }

    #[test]
    fn sections_nest_under_their_chapter() {
        let text = "=== page 1 ===\nCHAPTER 5\nIntro\n\n\u{c}=== page 2 ===\n5.1 First\nA\n\n\u{c}=== page 3 ===\n5.2 Second\nB\n\n\u{c}=== page 5 ===\nCHAPTER 6\nC\n";
        let scopes = detect(text);
        let chapter = scopes
            .iter()
            .find(|scope| scope.level == "chapter" && scope.number == "5")
            .expect("chapter 5");
        assert_eq!((chapter.start, chapter.end), (1, 4));
        let first = scopes
            .iter()
            .find(|scope| scope.number == "5.1")
            .expect("5.1");
        assert_eq!((first.start, first.end), (2, 2));
        let second = scopes
            .iter()
            .find(|scope| scope.number == "5.2")
            .expect("5.2");
        assert_eq!((second.start, second.end), (3, 4));
    }

    #[test]
    fn a_sentence_that_mentions_a_chapter_is_not_a_heading() {
        let text = "=== page 1 ===\nChapter 1 covers the basics of the language.\nPART of the issue is layout.\n3.5 miles is not a heading.\n";
        assert!(detect(text).is_empty());
    }

    #[test]
    fn a_document_without_headings_has_no_structure() {
        let text = "=== page 1 ===\nJust prose.\n\n=== page 2 ===\nMore prose.\n";
        assert!(detect(text).is_empty());
    }

    #[test]
    fn a_scope_contains_its_page_range_only() {
        let scope = DocScope {
            level: "chapter".to_string(),
            number: "5".to_string(),
            title: "Methods".to_string(),
            start: 2,
            end: 4,
        };
        assert!(scope.contains(2));
        assert!(scope.contains(4));
        assert!(!scope.contains(1));
        assert!(!scope.contains(5));
    }
}
