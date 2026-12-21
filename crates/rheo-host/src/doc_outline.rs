//! Shared document outline: normalized lines, markdown heading spans, fenced
//! code lines, and recipe block spans. Shape sections and domain induction
//! read this one structural view instead of re-detecting document format.

use regex::Regex;
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    pub level: usize,
    pub title: String,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberedHeading {
    pub number: String,
    pub title: String,
    pub level: usize,
    pub line: usize,
}

/// One explicit theory block in a source: a labeled definition, axiom,
/// theorem, proposition, proof, article/section claim, or summary marker.
/// `end_line` is the replay span (usually the marker line or its first
/// content line); the text itself stays in the outline/source, never in the
/// domain model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TheoryBlock {
    pub kind: String,
    pub label: String,
    pub title: String,
    pub line: usize,
    pub end_line: usize,
    pub claim: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeRegion {
    pub start_line: usize,
    pub end_line: usize,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeBlock {
    pub title: String,
    pub title_line: usize,
    pub solution_start: usize,
    pub end_line: usize,
    pub solution_lines: Vec<(usize, String)>,
}

#[derive(Clone, Debug)]
pub struct Outline {
    pub lines: Vec<String>,
    pub markdown_headings: Vec<Heading>,
    pub numbered_headings: Vec<NumberedHeading>,
    pub theory_blocks: Vec<TheoryBlock>,
    pub fenced_lines: Vec<bool>,
    pub code_regions: Vec<CodeRegion>,
    pub recipes: Vec<RecipeBlock>,
}

impl Outline {
    pub fn has_fences(&self) -> bool {
        self.fenced_lines.iter().any(|fenced| *fenced)
    }

    pub fn line_in_code_region(&self, line: usize) -> bool {
        self.code_regions
            .iter()
            .any(|region| region.start_line <= line && line <= region.end_line)
    }

    pub fn line_in_recipe(&self, line: usize) -> bool {
        self.recipes
            .iter()
            .any(|recipe| recipe.title_line <= line && line <= recipe.end_line.saturating_add(1))
    }
}

pub fn outline(text: &str) -> Outline {
    let normalized = crate::learn::normalize_document(text);
    let lines: Vec<String> = normalized.lines().map(str::to_string).collect();
    let heading_re = heading_re();
    let mut markdown_headings = Vec::new();
    let mut fenced_lines = vec![false; lines.len()];
    let mut in_code = false;
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            fenced_lines[index] = true;
            in_code = !in_code;
            continue;
        }
        if in_code {
            fenced_lines[index] = true;
            continue;
        }
        if let Some(caps) = heading_re.captures(trimmed) {
            markdown_headings.push(Heading {
                level: caps[1].len(),
                title: caps[2].trim().to_string(),
                line: index + 1,
            });
        }
    }
    let numbered_headings = numbered_headings(&lines);
    let theory_blocks = theory_blocks(&lines);
    let recipes = recipe_blocks(&lines);
    let code_regions = code_regions(&lines, &fenced_lines);
    Outline {
        lines,
        markdown_headings,
        numbered_headings,
        theory_blocks,
        fenced_lines,
        code_regions,
        recipes,
    }
}

fn heading_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^(#{1,6})\s+(.+?)\s*#*\s*$").unwrap())
}

fn next_nonempty(lines: &[String], mut index: usize) -> Option<usize> {
    while index < lines.len() {
        if !lines[index].trim().is_empty() {
            return Some(index);
        }
        index += 1;
    }
    None
}

fn recipe_at(lines: &[String], index: usize) -> Option<RecipeBlock> {
    let raw_title = lines.get(index)?.trim();
    if raw_title.len() < 3 || raw_title.len() > 90 {
        return None;
    }
    if matches!(
        raw_title,
        "Problem" | "Solution" | "Discussion" | "See Also" | "Introduction" | "Contents"
    ) || raw_title.starts_with("=== page")
        || raw_title.contains('|')
        || raw_title.starts_with("Figure")
        || raw_title.starts_with("Table")
        || raw_title.starts_with("Chapter ")
    {
        return None;
    }
    let problem = next_nonempty(lines, index + 1)?;
    if lines[problem].trim() != "Problem" {
        return None;
    }
    let mut solution = None;
    let mut cursor = problem + 1;
    let mut problem_text = String::new();
    while cursor < lines.len() {
        let line = lines[cursor].trim();
        if line == "Solution" {
            solution = Some(cursor);
            break;
        }
        if line.starts_with("=== page") {
            cursor += 1;
            continue;
        }
        if line == "Discussion" || line == "Problem" {
            return None;
        }
        problem_text.push_str(line);
        problem_text.push(' ');
        cursor += 1;
    }
    let solution = solution?;
    let words = problem_text
        .split_whitespace()
        .filter(|word| word.chars().any(|ch| ch.is_ascii_alphabetic()))
        .count();
    if words < 4 {
        return None;
    }
    let mut end_line = solution + 1;
    let mut solution_lines = Vec::new();
    while end_line < lines.len() {
        let line = lines[end_line].trim();
        if line == "Discussion" || line == "See Also" || line == "Problem" {
            break;
        }
        if line.starts_with("=== page") {
            end_line += 1;
            continue;
        }
        if recipe_at(lines, end_line).is_some() {
            break;
        }
        if !line.is_empty() {
            solution_lines.push((end_line + 1, lines[end_line].clone()));
        }
        end_line += 1;
    }
    if solution_lines.iter().all(|(_, line)| line.trim().len() < 3) {
        return None;
    }
    Some(RecipeBlock {
        title: raw_title.to_string(),
        title_line: index + 1,
        solution_start: solution + 1,
        end_line,
        solution_lines,
    })
}

fn recipe_blocks(lines: &[String]) -> Vec<RecipeBlock> {
    let mut out = Vec::new();
    for index in 0..lines.len() {
        if let Some(recipe) = recipe_at(lines, index) {
            out.push(recipe);
        }
    }
    out
}

fn numbered_heading_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^(\d+(?:\.\d+)+)\.?\s+(.+)$").unwrap())
}

fn is_toc_title(title: &str) -> bool {
    if title.contains(". .") || title.contains("..") {
        return true;
    }
    let trimmed = title.trim();
    if let Some((_, tail)) = trimmed.rsplit_once(' ')
        && !tail.is_empty()
        && tail.chars().all(|ch| ch.is_ascii_digit())
    {
        return true;
    }
    false
}

fn numbered_headings(lines: &[String]) -> Vec<NumberedHeading> {
    let re = numbered_heading_re();
    let mut by_number: BTreeMap<String, NumberedHeading> = BTreeMap::new();
    for (index, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        if line.len() > 120 {
            continue;
        }
        let Some(caps) = re.captures(line) else {
            continue;
        };
        let number = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let title = caps.get(2).map(|m| m.as_str()).unwrap_or("").trim();
        if title.len() < 3
            || !title
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_uppercase())
            || is_toc_title(title)
            || number.split('.').count() > 2
        {
            continue;
        }
        if let Some(next) = next_nonempty(lines, index + 1) {
            let following = lines[next].trim();
            if following.chars().all(|ch| ch.is_ascii_digit()) || re.is_match(following) {
                continue;
            }
        }
        let level = number.split('.').count();
        by_number.insert(
            number.to_string(),
            NumberedHeading {
                number: number.to_string(),
                title: title.to_string(),
                level,
                line: index + 1,
            },
        );
    }
    let mut out: Vec<NumberedHeading> = by_number.into_values().collect();
    out.sort_by_key(|heading| heading.line);
    out
}

fn prop_block_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^(?:(?:PROP\.?|PROPOSITION))\s+([IVXLCDM]+|[0-9]+)\.?\s+(.+)$").unwrap()
    })
}

fn named_theorem_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^((?:[A-Z][A-Za-z0-9'\-]*\s+){1,8}(?:Lemma|Theorem|Proposition|Corollary|Definition|Axiom))\.\s+(.+)$")
            .unwrap()
    })
}

fn split_label_rest(rest: &str) -> Option<(String, String)> {
    let mut parts = rest.splitn(2, char::is_whitespace);
    let raw_first = parts.next().unwrap_or("");
    let first = raw_first.trim_end_matches([':', '.', ')', '-']);
    let after = parts.next().unwrap_or("").trim_start();
    if first.is_empty() {
        return None;
    }
    let numeric = first.chars().all(|ch| ch.is_ascii_digit() || ch == '.')
        && first.chars().any(|ch| ch.is_ascii_digit());
    let roman = !first.is_empty() && first.chars().all(|ch| "IVXLCDM".contains(ch));
    if !numeric && !roman {
        return None;
    }
    Some((first.to_string(), after.to_string()))
}

fn strip_title_punct(text: &str) -> String {
    text.trim_start_matches([':', '-', '—', '.', ')', ' '])
        .trim()
        .to_string()
}

fn parse_theory_line(line: &str) -> Option<TheoryBlock> {
    if line.starts_with("PROP")
        && let Some(caps) = prop_block_re().captures(line)
    {
        return Some(TheoryBlock {
            kind: "proposition".to_string(),
            label: caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string(),
            title: caps
                .get(2)
                .map(|m| m.as_str())
                .unwrap_or("")
                .trim()
                .to_string(),
            line: 0,
            end_line: 0,
            claim: true,
        });
    }
    if line == "Proof"
        || line.starts_with("Proof.")
        || line.starts_with("Proof:")
        || line.starts_with("Proof--")
    {
        let rest = line
            .strip_prefix("Proof")
            .unwrap_or("")
            .trim_start_matches(['.', ':', '-', ' ']);
        return Some(TheoryBlock {
            kind: "proof".to_string(),
            label: String::new(),
            title: rest.trim().to_string(),
            line: 0,
            end_line: 0,
            claim: false,
        });
    }
    if let Some(caps) = named_theorem_re().captures(line) {
        let prefix = caps.get(1).map(|m| m.as_str()).unwrap_or("").trim();
        let keyword = prefix
            .split_whitespace()
            .last()
            .unwrap_or("")
            .to_ascii_lowercase();
        let claim = matches!(
            keyword.as_str(),
            "lemma" | "theorem" | "proposition" | "corollary" | "definition" | "axiom"
        );
        if claim {
            return Some(TheoryBlock {
                kind: keyword,
                label: String::new(),
                title: prefix.to_string(),
                line: 0,
                end_line: 0,
                claim,
            });
        }
    }
    for word in ["ARTICLE", "SECTION", "CHAPTER", "PART"] {
        if line == word
            || line.starts_with(&format!("{word} "))
            || line.starts_with(&format!("{word}."))
        {
            let rest = line[word.len()..].trim_start();
            let kind = word.to_ascii_lowercase();
            if kind == "article" {
                let label = rest.trim().trim_end_matches('.');
                if label.is_empty() || label.contains(' ') || line.len() > 40 {
                    return None;
                }
                let valid = label.chars().all(|ch| ch.is_ascii_digit())
                    || label.chars().all(|ch| "IVXLCDM".contains(ch))
                    || label
                        .chars()
                        .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit());
                if !valid {
                    return None;
                }
                return Some(TheoryBlock {
                    kind: "article".to_string(),
                    label: label.to_string(),
                    title: String::new(),
                    line: 0,
                    end_line: 0,
                    claim: false,
                });
            }
            if kind == "part" {
                let rest = rest.trim();
                let (label, title) =
                    split_label_rest(rest).unwrap_or((String::new(), String::new()));
                if label.is_empty()
                    || (!title.is_empty()
                        && !title
                            .chars()
                            .filter(|ch| ch.is_alphabetic())
                            .all(|ch| ch.is_ascii_uppercase()))
                {
                    return None;
                }
                return Some(TheoryBlock {
                    kind: "part".to_string(),
                    label,
                    title,
                    line: 0,
                    end_line: 0,
                    claim: false,
                });
            }
            if kind == "section" {
                let mut parts = rest.splitn(2, char::is_whitespace);
                let raw_label = parts.next().unwrap_or("");
                let label = raw_label.trim_end_matches('.');
                let title = parts.next().unwrap_or("").trim_start_matches('.').trim();
                if label.is_empty()
                    || !label.chars().all(|ch| ch.is_ascii_digit())
                    || title.len() < 12
                    || !title
                        .chars()
                        .next()
                        .is_some_and(|ch| ch.is_ascii_uppercase())
                {
                    return None;
                }
                return Some(TheoryBlock {
                    kind: "section".to_string(),
                    label: label.to_string(),
                    title: title.to_string(),
                    line: 0,
                    end_line: 0,
                    claim: true,
                });
            }
            return None;
        }
    }
    let upper_keywords = [
        ("DEFINITION", "definition", true),
        ("DEFINITIONS", "definition", false),
        ("AXIOM", "axiom", true),
        ("LEMMA", "lemma", true),
        ("COROLLARY", "corollary", true),
        ("THEOREM", "theorem", true),
        ("RULE", "rule", true),
    ];
    for (word, kind, claim) in upper_keywords {
        if line == word
            || line.starts_with(&format!("{word} "))
            || line.starts_with(&format!("{word}."))
        {
            let rest = line[word.len()..].trim_start();
            let (label, title) = if let Some((label, rest)) = split_label_rest(rest) {
                (label, strip_title_punct(&rest))
            } else if rest.starts_with("--") || rest.starts_with(':') || rest.starts_with('.') {
                (String::new(), strip_title_punct(rest))
            } else {
                return None;
            };
            return Some(TheoryBlock {
                kind: kind.to_string(),
                label,
                title,
                line: 0,
                end_line: 0,
                claim,
            });
        }
    }
    let keywords = [
        ("Definition", "definition", true),
        ("Theorem", "theorem", true),
        ("Lemma", "lemma", true),
        ("Proposition", "proposition", true),
        ("Corollary", "corollary", true),
        ("Axiom", "axiom", true),
        ("Rule", "rule", true),
        ("Summary", "summary", false),
        ("Article", "article", false),
        ("Section", "section", false),
        ("Chapter", "chapter", false),
        ("Part", "part", false),
    ];
    let keyword = line.split_whitespace().next().unwrap_or("");
    let keyword = keyword.trim_end_matches(|ch: char| !ch.is_ascii_alphanumeric());
    let (word, kind, default_claim) = keywords
        .iter()
        .find(|(word, _, _)| *word == keyword)
        .copied()?;
    let rest = line[word.len()..].trim_start();
    match kind {
        "article" => {
            if rest.is_empty() || line.len() > 40 {
                return None;
            }
            let label = rest.trim().trim_end_matches('.');
            if label.contains(' ') || label.is_empty() {
                return None;
            }
            if !(label.chars().all(|ch| ch.is_ascii_digit())
                || label.chars().all(|ch| "IVXLCDM".contains(ch)))
            {
                return None;
            }
            Some(TheoryBlock {
                kind: kind.to_string(),
                label: label.to_string(),
                title: String::new(),
                line: 0,
                end_line: 0,
                claim: false,
            })
        }
        "section" => {
            let mut parts = rest.splitn(2, char::is_whitespace);
            let raw_label = parts.next().unwrap_or("");
            let label = raw_label.trim_end_matches('.');
            let title = parts.next().unwrap_or("").trim_start_matches('.').trim();
            if label.is_empty()
                || !label.chars().all(|ch| ch.is_ascii_digit())
                || title.len() < 12
                || !title
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_uppercase())
            {
                return None;
            }
            Some(TheoryBlock {
                kind: kind.to_string(),
                label: label.to_string(),
                title: title.to_string(),
                line: 0,
                end_line: 0,
                claim: true,
            })
        }
        "chapter" | "part" => {
            if rest.is_empty() {
                return None;
            }
            let (label, title) = if let Some((label, rest)) = split_label_rest(rest) {
                (label, strip_title_punct(&rest))
            } else {
                return None;
            };
            if !title.is_empty()
                && (!title
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_uppercase())
                    || title.contains(". ."))
            {
                return None;
            }
            if line.len() > 100 {
                return None;
            }
            Some(TheoryBlock {
                kind: kind.to_string(),
                label,
                title,
                line: 0,
                end_line: 0,
                claim: false,
            })
        }
        _ => {
            let mut title = String::new();
            let mut label = String::new();
            if !rest.is_empty() {
                if rest.starts_with(':') || rest.starts_with('-') || rest.starts_with('—') {
                    title = strip_title_punct(rest);
                } else if let Some((parsed_label, parsed_rest)) = split_label_rest(rest) {
                    label = parsed_label;
                    title = strip_title_punct(&parsed_rest);
                } else {
                    return None;
                }
            }
            if title.is_empty() && !rest.is_empty() && label.is_empty() {
                return None;
            }
            Some(TheoryBlock {
                kind: kind.to_string(),
                label,
                title,
                line: 0,
                end_line: 0,
                claim: default_claim,
            })
        }
    }
}

fn theory_blocks(lines: &[String]) -> Vec<TheoryBlock> {
    let mut out = Vec::new();
    let mut seen_chapters = std::collections::BTreeSet::new();
    let mut in_license_footer = false;
    for (index, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("section 1. general terms of use")
            || (lower.contains("general terms of use") && lower.contains("project gutenberg"))
        {
            in_license_footer = true;
        }
        if in_license_footer || line.is_empty() || line.len() > 240 {
            continue;
        }
        let Some(mut block) = parse_theory_line(line) else {
            continue;
        };
        block.line = index + 1;
        block.end_line = index + 1;
        if block.kind == "chapter" || block.kind == "part" {
            let key = (block.kind.clone(), block.label.clone(), block.title.clone());
            if !seen_chapters.insert(key) {
                continue;
            }
        }
        if block.title.is_empty()
            && block.kind != "article"
            && block.kind != "chapter"
            && block.kind != "part"
            && let Some(next) = next_nonempty(lines, index + 1)
        {
            block.end_line = next + 1;
        }
        out.push(block);
    }
    out
}

fn strip_code_prefixes(mut line: &str) -> &str {
    loop {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("pub(")
            && let Some(close) = rest.find(')')
        {
            line = &rest[close + 1..];
            continue;
        }
        let prefixes = [
            "pub ",
            "async ",
            "unsafe ",
            "export ",
            "default ",
            "public ",
            "private ",
            "protected ",
            "static ",
            "override ",
        ];
        if let Some(rest) = prefixes
            .iter()
            .find_map(|prefix| trimmed.strip_prefix(prefix))
        {
            line = rest;
        } else {
            return trimmed;
        }
    }
}

pub(crate) fn code_ident_after(rest: &str) -> (&str, &str) {
    let rest = rest.trim_start();
    let ident = rest
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .next()
        .unwrap_or("");
    let after = rest[ident.len()..].trim_start();
    (ident, after)
}

fn code_declaration_line(raw: &str) -> bool {
    let line = strip_code_prefixes(raw);
    for prefix in ["fn ", "func ", "function "] {
        let Some(rest) = line.strip_prefix(prefix) else {
            continue;
        };
        let rest = if prefix == "func " && rest.trim_start().starts_with('(') {
            let rest = rest.trim_start();
            rest.find(')')
                .map(|close| rest[close + 1..].trim_start())
                .unwrap_or(rest)
        } else {
            rest.trim_start()
        };
        let (ident, after) = code_ident_after(rest);
        if ident.is_empty()
            || !ident
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            || !after.contains('(')
        {
            return false;
        }
        let after_params = after
            .split_once(')')
            .map(|(_, tail)| tail.trim_start())
            .unwrap_or("");
        if prefix == "function " {
            return after_params.starts_with('{') || after_params.starts_with("=>");
        }
        return true;
    }
    for prefix in ["struct ", "enum ", "class ", "interface "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            let (ident, after) = code_ident_after(rest);
            return !ident.is_empty()
                && ident
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
                && (after.is_empty()
                    || after.starts_with(['{', '(', ';', '<', ':'])
                    || after.starts_with("extends ")
                    || after.starts_with("implements ")
                    || after.starts_with("where "));
        }
    }
    for prefix in ["package ", "module ", "namespace "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            let (ident, after) = code_ident_after(rest);
            return !ident.is_empty()
                && ident
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
                && (after.is_empty() || after.starts_with([';', '{']) || after.starts_with("//"));
        }
    }
    if let Some(rest) = line.strip_prefix("type ") {
        let (ident, after) = code_ident_after(rest);
        return !ident.is_empty()
            && ident
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
            && (after.starts_with(['=', '{'])
                || ["struct", "interface", "class", "enum", "alias"]
                    .iter()
                    .any(|keyword| {
                        after
                            .strip_prefix(keyword)
                            .is_some_and(|tail| tail.is_empty() || tail.starts_with(' '))
                    }));
    }
    for prefix in ["const ", "let ", "var "] {
        if let Some(rest) = line.strip_prefix(prefix) {
            let (ident, after) = code_ident_after(rest);
            return !ident.is_empty()
                && ident
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
                && (after.starts_with('=') || after.starts_with(':'));
        }
    }
    false
}

fn brace_delta(line: &str) -> i32 {
    let opens = line.chars().filter(|ch| *ch == '{').count() as i32;
    let closes = line.chars().filter(|ch| *ch == '}').count() as i32;
    opens - closes
}

fn code_regions(lines: &[String], fenced_lines: &[bool]) -> Vec<CodeRegion> {
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        if fenced_lines[index] {
            let start = index;
            while index < lines.len() && fenced_lines[index] {
                index += 1;
            }
            out.push(CodeRegion {
                start_line: start + 1,
                end_line: index,
                kind: "fence".to_string(),
            });
            continue;
        }
        if code_declaration_line(&lines[index]) {
            let start = index;
            let mut depth = brace_delta(&lines[index]);
            let mut end = index;
            index += 1;
            while depth > 0 && index < lines.len() && !fenced_lines[index] {
                let trimmed = lines[index].trim();
                if trimmed.is_empty() || trimmed.starts_with("=== page") {
                    break;
                }
                depth += brace_delta(&lines[index]);
                end = index;
                index += 1;
            }
            out.push(CodeRegion {
                start_line: start + 1,
                end_line: end + 1,
                kind: "page".to_string(),
            });
            continue;
        }
        index += 1;
    }
    out.sort_by_key(|region| (region.start_line, region.end_line));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_shares_headings_fences_and_recipe_spans() {
        let text = "# Title\n\n## Types\n\n```x\nfn f() {}\n```\n\nRecipe Name\nProblem\nYou want a thing now.\nSolution\n<widget kind=\"a\">\nDiscussion\nok\n";
        let parsed = outline(text);
        assert_eq!(parsed.markdown_headings.len(), 2);
        assert!(parsed.has_fences());
        assert_eq!(parsed.recipes.len(), 1);
        assert_eq!(parsed.recipes[0].title, "Recipe Name");
        assert!(parsed.fenced_lines.iter().any(|fenced| *fenced));
    }

    #[test]
    fn outline_extracts_numbered_headings_and_theory_blocks_without_toc_noise() {
        let text = [
            "1.1 First Topic . . . . . . 12",
            "1.2 Second Topic . . . . . . 18",
            "Chapter 1",
            "",
            "1.1 First Topic",
            "Prose explanation with enough words to be body text.",
            "",
            "1.2 Second Topic",
            "More prose explanation with enough words to be body text.",
            "",
            "Definition",
            "A function maps each input to one output.",
            "",
            "Theorem 2.1: Limit Laws",
            "The limit of a sum is the sum of limits.",
            "",
            "Soundness Theorem. For any sentences, validity follows from provability.",
            "",
            "PROP. I.  Substance is prior to its modifications.",
            "Proof.--This is clear from definitions.",
            "",
            "Section 1.  All legislative Powers herein granted shall be vested",
            "in a Congress.",
            "",
        ]
        .join("\n");
        let parsed = outline(&text);
        let numbers: Vec<&str> = parsed
            .numbered_headings
            .iter()
            .map(|heading| heading.number.as_str())
            .collect();
        assert_eq!(numbers, vec!["1.1", "1.2"]);
        assert!(parsed.theory_blocks.iter().any(|block| {
            block.kind == "definition" && block.line == 11 && block.end_line == 12 && block.claim
        }));
        assert!(parsed.theory_blocks.iter().any(|block| {
            block.kind == "theorem"
                && block.label == "2.1"
                && block.title.contains("Limit Laws")
                && block.claim
        }));
        assert!(
            parsed
                .theory_blocks
                .iter()
                .any(|block| { block.kind == "proposition" && block.label == "I" && block.claim })
        );
        assert!(parsed.theory_blocks.iter().any(|block| {
            block.kind == "theorem" && block.title == "Soundness Theorem" && block.claim
        }));
        assert!(
            parsed
                .theory_blocks
                .iter()
                .any(|block| { block.kind == "proof" && !block.claim })
        );
        assert!(
            parsed
                .theory_blocks
                .iter()
                .any(|block| { block.kind == "section" && block.label == "1" && block.claim })
        );
    }

    #[test]
    fn outline_code_regions_include_fences_and_page_code_only() {
        let text = [
            "Prose line mentioning function f(x) = x + 1 in mathematics.",
            "const server = Bun.serve({",
            "port: 3000,",
            "fetch(req) {",
            "return new Response(\"ok\");",
            "},",
            "});",
            "function playPause() {",
            "var audio = document.getAudio();",
            "play();",
            "}",
            "```ts",
            "export function alpha() { return 1; }",
            "```",
            "",
        ]
        .join("\n");
        let parsed = outline(&text);
        assert!(parsed.line_in_code_region(2));
        assert!(parsed.line_in_code_region(6));
        assert!(parsed.line_in_code_region(8));
        assert!(parsed.line_in_code_region(13));
        assert!(!parsed.line_in_code_region(1));
        assert!(
            parsed
                .code_regions
                .iter()
                .any(|region| region.kind == "fence" && region.start_line == 12)
        );
        assert!(!parsed.line_in_recipe(2));
    }

    #[test]
    fn theory_outline_rejects_prose_markers_toc_and_license_footer() {
        let text = [
            "1.1 Section One . . . . . . 12",
            "1.2 Section Two . . . . . . 18",
            "Chapter 1",
            "",
            "Rule of law is important in this paragraph.",
            "Section 5(a) of the statute is discussed in prose.",
            "section. The links within this element are prose.",
            "DEFINITIONS.",
            "",
            "Definition",
            "A limit describes the value a function approaches.",
            "",
            "ARTICLE 2",
            "Section 1.  The executive Power shall be vested in a President",
            "of the United States.",
            "",
            "PART II",
            "",
            "Section 1. General Terms of Use and Redistributing Project Gutenberg",
            "Section 2. Information about the Mission of Project Gutenberg",
            "",
        ]
        .join("\n");
        let parsed = outline(&text);
        assert!(parsed.numbered_headings.is_empty());
        assert!(parsed.theory_blocks.iter().any(|block| {
            block.kind == "definition"
                && block.title.is_empty()
                && block.end_line == 11
                && block.claim
        }));
        assert!(
            parsed
                .theory_blocks
                .iter()
                .any(|block| { block.kind == "article" && block.label == "2" && !block.claim })
        );
        assert!(
            parsed
                .theory_blocks
                .iter()
                .any(|block| { block.kind == "section" && block.label == "1" && block.claim })
        );
        assert!(
            parsed
                .theory_blocks
                .iter()
                .any(|block| { block.kind == "part" && block.label == "II" && !block.claim })
        );
        assert!(
            !parsed
                .theory_blocks
                .iter()
                .any(|block| block.title.contains("Project Gutenberg")),
            "{:?}",
            parsed.theory_blocks
        );
        assert!(
            !parsed
                .theory_blocks
                .iter()
                .any(|block| block.kind == "rule")
        );
    }
}
