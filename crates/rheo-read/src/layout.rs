//! Layout-preserving text from `scripts/pdf-to-text.sh --layout`.
//!
//! A region is a heading with layout evidence (height relative to the body,
//! column position) and the lines beneath it. It is a quoted view, not an
//! inferred fact: the answer is the region's lines and a page.
//!
//! The format is deliberately small:
//!
//! ```text
//! === page 1 ===
//! === line left=54 top=489 width=64 height=22 font=2 ===
//! SKILLS
//! === line left=54 top=552 width=64 height=15 font=3 ===
//! Languages
//! ```

use std::collections::BTreeMap;

/// A heading is at least this much taller than the body.
const HEADING_SCALE: f64 = 1.2;
/// A heading occupies less than this share of its column's width.
const HEADING_WIDTH_FRACTION: f64 = 0.8;
/// A gutter may contain this share of the densest column's ink.
const GUTTER_COVERAGE_RATIO: f64 = 0.15;
/// A gutter may contain at most this share of the page height as ink.
const GUTTER_COVERAGE_FRACTION: f64 = 0.1;
/// The smallest column break as a share of the page width.
const MIN_GUTTER_FRACTION: f64 = 0.02;
/// The document-title band as a share of the page height.
const TITLE_BAND_FRACTION: f64 = 0.05;

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub page: usize,
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub font: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub page: usize,
    pub top: f64,
    pub title: String,
    pub lines: Vec<String>,
}

/// Parse the layout text. A missing attribute is `0`; the text is the markers
/// between line headers, joined with spaces when a line wraps.
pub fn parse(text: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut page = 1usize;
    let mut pending: Option<(f64, f64, f64, f64, u32)> = None;
    let mut buffer = String::new();
    for raw in text.lines() {
        let line = raw.trim_end();
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("=== page ") {
            flush(&mut pending, &mut buffer, page, &mut lines);
            page = rest
                .split_whitespace()
                .next()
                .and_then(|number| number.parse().ok())
                .unwrap_or(page);
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("=== line ") {
            flush(&mut pending, &mut buffer, page, &mut lines);
            pending = Some((
                attr(rest, "left"),
                attr(rest, "top"),
                attr(rest, "width"),
                attr(rest, "height"),
                attr(rest, "font") as u32,
            ));
            continue;
        }
        if pending.is_some() {
            if !buffer.is_empty() {
                buffer.push(' ');
            }
            buffer.push_str(trimmed);
        }
    }
    flush(&mut pending, &mut buffer, page, &mut lines);
    lines
}

fn flush(
    pending: &mut Option<(f64, f64, f64, f64, u32)>,
    buffer: &mut String,
    page: usize,
    out: &mut Vec<Line>,
) {
    let Some((left, top, width, height, font)) = pending.take() else {
        buffer.clear();
        return;
    };
    let text = buffer.trim().to_string();
    buffer.clear();
    if text.is_empty() {
        return;
    }
    out.push(Line {
        page,
        left,
        top,
        width,
        height,
        font,
        text,
    });
}

fn attr(attrs: &str, name: &str) -> f64 {
    let needle = format!("{name}=");
    let Some(start) = attrs.find(&needle) else {
        return 0.0;
    };
    let rest = &attrs[start + needle.len()..];
    let value = rest
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_end_matches('=');
    value.parse().unwrap_or(0.0)
}

/// The last content word of a yes/no question, when it occurs in a region.
/// This is an occurrence view, not an inference: the line is quoted.
pub fn term_view(text: &str, question: &str, source: &str) -> Option<String> {
    let lines = parse(text);
    let keywords = question_keywords(question);
    let term = keywords.last()?;
    for region in regions(&lines) {
        for line in &region.lines {
            if word_matches(line, term) {
                return Some(format!(
                    "term: {term} — {} p{} [Observed]\n  {line}\n\
                     note: the term occurs here; this is not an inference",
                    region.title, region.page
                ));
            }
        }
    }
    for line in &lines {
        if word_matches(&line.text, term) {
            return Some(format!(
                "term: {term} — {} p{} [Observed]\n  {}\n\
                 note: the term occurs here; this is not an inference",
                source, line.page, line.text
            ));
        }
    }
    None
}

fn word_matches(line: &str, term: &str) -> bool {
    line.to_lowercase()
        .split(|ch: char| !ch.is_alphanumeric())
        .any(|word| word == term)
}

/// The last region whose title matches a content word in the question.
/// The title match is exact per token, never a body substring.
/// Returns the value when `!(lines.is_empty()) && !(keywords.is_empty())`, or `None` otherwise.
pub fn region_view(text: &str, question: &str, source: &str) -> Option<String> {
    let lines = parse(text);
    if lines.is_empty() {
        return None;
    }
    let keywords = question_keywords(question);
    if keywords.is_empty() {
        return None;
    }
    let mut best: Option<Region> = None;
    for region in regions(&lines) {
        if title_matches(&region.title, &keywords) {
            best = Some(region);
        }
    }
    let region = best?;
    Some(format!(
        "region: {} — {} p{} [Observed]\n{}\n\
         note: quoted lines in the region; not an inferred fact",
        region.title,
        source,
        region.page,
        region.lines.join("\n")
    ))
}

fn regions(lines: &[Line]) -> Vec<Region> {
    let mut by_page: BTreeMap<usize, Vec<&Line>> = BTreeMap::new();
    for line in lines {
        by_page.entry(line.page).or_default().push(line);
    }
    let mut regions = Vec::new();
    for (page, page_lines) in by_page {
        let body = body_height(&page_lines);
        if body <= 0.0 {
            continue;
        }
        let page_width = page_lines
            .iter()
            .map(|line| line.left + line.width)
            .fold(0.0, f64::max);
        let page_height = page_lines
            .iter()
            .map(|line| line.top + line.height)
            .fold(0.0, f64::max);
        let gutter = gutter(&page_lines, page_width, page_height);
        let max_height = page_lines
            .iter()
            .map(|line| line.height)
            .fold(0.0, f64::max);
        let mut columns: [Vec<&Line>; 2] = [Vec::new(), Vec::new()];
        for line in &page_lines {
            columns[column_of(line, gutter)].push(line);
        }
        for column in &columns {
            if column.is_empty() {
                continue;
            }
            let column_left = column
                .iter()
                .map(|line| line.left)
                .fold(f64::INFINITY, f64::min);
            let column_right = column
                .iter()
                .map(|line| line.left + line.width)
                .fold(0.0, f64::max);
            let column_width = (column_right - column_left).max(page_width.min(1.0));
            let mut heads: Vec<&Line> = column
                .iter()
                .copied()
                .filter(|line| is_heading(line, body, max_height, page_height, column_width, page))
                .collect();
            heads.sort_by(|a, b| {
                a.top
                    .partial_cmp(&b.top)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            for (index, head) in heads.iter().enumerate() {
                let end = heads[index + 1..]
                    .iter()
                    .find(|next| next.height >= head.height)
                    .map(|next| next.top)
                    .unwrap_or(f64::INFINITY);
                let mut content: Vec<&Line> = column
                    .iter()
                    .copied()
                    .filter(|line| line.top >= head.top && line.top < end)
                    .collect();
                content.sort_by(|a, b| {
                    a.top
                        .partial_cmp(&b.top)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(
                            a.left
                                .partial_cmp(&b.left)
                                .unwrap_or(std::cmp::Ordering::Equal),
                        )
                });
                regions.push(Region {
                    page,
                    top: head.top,
                    title: head.text.clone(),
                    lines: content.iter().map(|line| line.text.clone()).collect(),
                });
            }
        }
    }
    regions
}

fn body_height(lines: &[&Line]) -> f64 {
    let mut heights: Vec<f64> = lines
        .iter()
        .map(|line| line.height)
        .filter(|height| *height > 0.0)
        .collect();
    if heights.is_empty() {
        return 0.0;
    }
    heights.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    heights[heights.len() / 4]
}

/// A heading is taller than the body and shorter than its column. The document
/// title (the tallest line at the top of page 1) is not a region.
fn is_heading(
    line: &Line,
    body: f64,
    max_height: f64,
    page_height: f64,
    column_width: f64,
    page: usize,
) -> bool {
    if line.height < body * HEADING_SCALE {
        return false;
    }
    let text = line.text.trim();
    if text.len() < 2 {
        return false;
    }
    if text.starts_with('•') || text.starts_with('-') || text.starts_with('*') {
        return false;
    }
    if !text.chars().any(char::is_alphabetic) {
        return false;
    }
    if line.width > column_width * HEADING_WIDTH_FRACTION {
        return false;
    }
    !(page == 1 && line.height >= max_height && line.top < page_height * TITLE_BAND_FRACTION)
}

/// A gutter is a wide vertical band with little ink. Summing each line's height
/// per x makes a spanning title a thin crossing (a few percent), not a wall:
/// the column is the tall coverage, the gutter is the low valley. Two columns
/// are enough for the measured resumes and manuals.
fn gutter(lines: &[&Line], page_width: f64, page_height: f64) -> Option<(f64, f64)> {
    if page_width <= 0.0 || page_height <= 0.0 {
        return None;
    }
    let width = page_width.ceil() as usize + 1;
    let mut coverage = vec![0.0f64; width];
    for line in lines {
        if line.width <= 0.0 {
            continue;
        }
        let start = line.left.max(0.0).floor() as usize;
        let end = (line.left + line.width).min(page_width).ceil() as usize;
        for slot in coverage.iter_mut().take(end.min(width)).skip(start) {
            *slot += line.height;
        }
    }
    let max = coverage.iter().copied().fold(0.0, f64::max);
    if max <= 0.0 {
        return None;
    }
    let limit = (max * GUTTER_COVERAGE_RATIO).min(page_height * GUTTER_COVERAGE_FRACTION);
    let mut bands: Vec<(usize, usize)> = Vec::new();
    let mut start: Option<usize> = None;
    for (x, value) in coverage.iter().copied().enumerate() {
        if value <= limit {
            start.get_or_insert(x);
        } else if let Some(begin) = start.take() {
            bands.push((begin, x));
        }
    }
    if let Some(begin) = start {
        bands.push((begin, width));
    }
    let minimum = (page_width * MIN_GUTTER_FRACTION).ceil() as usize;
    bands
        .into_iter()
        .filter(|(begin, end)| *begin > 0 && *end < width && end - begin >= minimum)
        .max_by_key(|(begin, end)| end - begin)
        .map(|(begin, end)| (begin as f64, end as f64))
}

fn column_of(line: &Line, gutter: Option<(f64, f64)>) -> usize {
    let Some((left, right)) = gutter else {
        return 0;
    };
    let middle = line.left + line.width / 2.0;
    usize::from(middle >= (left + right) / 2.0)
}

fn title_matches(title: &str, keywords: &[String]) -> bool {
    let lower = title.to_lowercase();
    lower
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|token| !token.is_empty())
        .any(|token| keywords.iter().any(|keyword| token == keyword))
}

fn question_keywords(question: &str) -> Vec<String> {
    const STOP: &[&str] = &[
        "what", "is", "are", "was", "were", "the", "a", "an", "of", "on", "in", "for", "to",
        "does", "do", "did", "please", "tell", "me", "about", "resume", "cv", "attached",
        "document", "file", "and", "or", "with", "has", "have", "had", "how", "who", "where",
        "when", "why", "which", "give", "show", "list",
    ];
    question
        .to_lowercase()
        .split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| word.len() > 2 && !STOP.contains(word))
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "\
=== page 1 ===
=== line left=54 top=100 width=64 height=22 font=2 ===
SKILLS
=== line left=54 top=130 width=80 height=15 font=3 ===
Rust
=== line left=54 top=145 width=80 height=15 font=3 ===
Go
=== line left=54 top=160 width=80 height=15 font=3 ===
Azure
=== line left=326 top=100 width=100 height=22 font=2 ===
EXPERIENCE
=== line left=326 top=130 width=120 height=15 font=3 ===
Built the platform.
";

    #[test]
    fn a_region_takes_only_its_column() {
        let view = region_view(PAGE, "what are the skills?", "resume.pdf").expect("region");
        assert!(view.contains("region: SKILLS"), "{view}");
        assert!(view.contains("Rust"), "{view}");
        assert!(view.contains("Go"), "{view}");
        assert!(!view.contains("Built the platform."), "{view}");
    }

    #[test]
    fn a_wide_line_in_a_column_does_not_break_the_gutter() {
        let text = "\
=== page 1 ===
=== line left=54 top=100 width=64 height=22 font=2 ===
SKILLS
=== line left=54 top=130 width=80 height=15 font=3 ===
Rust
=== line left=326 top=100 width=100 height=22 font=2 ===
EXPERIENCE
=== line left=326 top=130 width=480 height=15 font=3 ===
Built the platform at a very large company.
=== line left=757 top=150 width=107 height=15 font=3 ===
Jul 2020
";
        let view = region_view(text, "what are the skills?", "resume.pdf").expect("region");
        assert!(view.contains("Rust"), "{view}");
        assert!(!view.contains("Built the platform"), "{view}");
    }

    #[test]
    fn a_spanning_title_does_not_close_the_gutter() {
        let mut text = String::from("=== page 1 ===\n");
        text.push_str("=== line left=54 top=20 width=473 height=41 font=7 ===\nJONATHAN DUNLAP\n");
        text.push_str("=== line left=54 top=100 width=64 height=22 font=2 ===\nSKILLS\n");
        for line in 0..20 {
            text.push_str(&format!(
                "=== line left=54 top={} width=80 height=15 font=3 ===\nskill {line}\n",
                130 + line * 15
            ));
        }
        text.push_str("=== line left=326 top=100 width=100 height=22 font=2 ===\nEXPERIENCE\n");
        for line in 0..20 {
            text.push_str(&format!(
                "=== line left=326 top={} width=400 height=15 font=3 ===\njob {line}\n",
                130 + line * 15
            ));
        }
        text.push_str("=== line left=54 top=1000 width=100 height=10 font=3 ===\nfooter\n");
        let view = region_view(&text, "what are the skills?", "resume.pdf").expect("region");
        assert!(view.contains("skill 0"), "{view}");
        assert!(!view.contains("job 0"), "{view}");
    }

    #[test]
    fn a_term_occurrence_names_its_region() {
        let view = term_view(PAGE, "Does Jonathan know Azure?", "resume.pdf").expect("term");
        assert!(view.contains("term: azure"), "{view}");
        assert!(view.contains("SKILLS"), "{view}");
        assert!(view.contains("Azure"), "{view}");
    }

    #[test]
    fn an_absent_term_has_no_occurrence() {
        assert!(term_view(PAGE, "Does Jonathan know Cobol?", "resume.pdf").is_none());
    }

    #[test]
    fn a_question_without_a_region_title_abstains() {
        assert!(region_view(PAGE, "who was possessed?", "resume.pdf").is_none());
    }

    #[test]
    fn the_page_title_is_not_a_region() {
        let text = "\
=== page 1 ===
=== line left=100 top=20 width=300 height=41 font=7 ===
JONATHAN DUNLAP
=== line left=100 top=80 width=64 height=22 font=2 ===
SKILLS
=== line left=100 top=110 width=80 height=15 font=3 ===
Rust
";
        let view = region_view(text, "what are the skills?", "resume.pdf").expect("region");
        assert!(view.contains("region: SKILLS"), "{view}");
        assert!(!view.contains("region: JONATHAN DUNLAP"), "{view}");
    }
}
