//! Domain-neutral document block forms.
//!
//! One structural view over `doc_outline` turns every document into ordered
//! block skeletons (definitions, claims, procedures, constraints, examples,
//! code, references, tables, lists, paragraphs). The shape model stores only
//! block roles, typed slots, generic vocabulary tokens and source spans; no
//! source sentence or code body ever enters a form.

use crate::doc_outline::{Outline, outline};
use regex::Regex;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

pub const DOCUMENT_SCHEME: &str = "document_form";

pub const BLOCK_ROLES: [&str; 12] = [
    "definition",
    "claim",
    "proof",
    "procedure",
    "constraint",
    "example",
    "code",
    "reference",
    "table",
    "list",
    "note",
    "paragraph",
];

/// Generic codegen vocabulary. A token is stored only when it appears in a
/// section's structural blocks (heading, code, list, table, constraint, ...),
/// never copied from prose.
pub const PLAN_VOCABULARY: [&str; 32] = [
    "input",
    "parse",
    "route",
    "validate",
    "state",
    "loop",
    "render",
    "respond",
    "persist",
    "motion",
    "spawn",
    "growth",
    "collision",
    "clear",
    "adversary",
    "resource",
    "schedule",
    "power",
    "goal",
    "score",
    "transform",
    "place",
    "win",
    "turn",
    "retry",
    "path",
    "projectile",
    "placement",
    "entry",
    "output",
    "stream",
    "storage",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockFormDraft {
    pub name: String,
    pub blocks: Vec<String>,
    pub slots: BTreeMap<String, String>,
    pub constraints: Vec<String>,
    pub locator: String,
    pub tokens: Vec<String>,
}

impl BlockFormDraft {
    pub fn shape_pattern(&self) -> serde_json::Value {
        json!({
            "scheme": DOCUMENT_SCHEME,
            "name": self.name,
            "blocks": self.blocks,
            "expression": format!("blocks: {}", self.blocks.join(" -> ")),
        })
    }

    pub fn shape_slots(&self) -> BTreeMap<String, String> {
        self.slots.clone()
    }

    /// Generic vocabulary tokens travel as surface bindings so equal block
    /// skeletons merge across sources while their observed token union remains.
    pub fn token_bindings(&self) -> Vec<(String, String)> {
        self.tokens
            .iter()
            .map(|token| ("token".to_string(), token.clone()))
            .collect()
    }
}

#[derive(Clone, Debug)]
struct Block {
    role: &'static str,
    start: usize,
    end: usize,
}

fn label_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)^(example|examples|note|warning|caution|tip|important|constraint|requirement|procedure|algorithm|definition|for example|for instance)\b\s*(?:[:.\-—]|$)")
            .unwrap()
    })
}

fn ordered_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\s*(?:\d+[.)]|\(\d+\)|step\s+\d+\s*[:.)-])\s+\S").unwrap())
}

fn bullet_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\s*[-*•]\s+\S").unwrap())
}

fn step_label_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(?i)^step\s+\d+\s*[:.)-]\s*\S").unwrap())
}

fn role_for_label(word: &str) -> &'static str {
    match word.to_ascii_lowercase().as_str() {
        "definition" => "definition",
        "procedure" | "algorithm" => "procedure",
        "example" | "examples" | "for example" | "for instance" => "example",
        "note" | "important" => "note",
        "warning" | "caution" | "tip" | "constraint" | "requirement" => "constraint",
        _ => "note",
    }
}

fn word_tokens(text: &str) -> BTreeSet<String> {
    text.split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

fn heading_role(title: &str) -> &'static str {
    let lower = title.to_ascii_lowercase();
    let has = |cues: &[&str]| cues.iter().any(|cue| lower.contains(cue));
    if has(&[
        "example",
        "usage",
        "demo",
        "tutorial",
        "walkthrough",
        "recipe",
    ]) {
        "example"
    } else if has(&[
        "constraint",
        "requirement",
        "rule",
        "warning",
        "note",
        "caveat",
        "limit",
        "error",
        "edge case",
    ]) {
        "constraint"
    } else if has(&[
        "reference",
        "option",
        "parameter",
        "attribute",
        "api",
        "method",
        "element",
        "command",
        "flag",
        "field",
        "type",
    ]) {
        "reference"
    } else if has(&["definition", "define", "glossary", "term"]) {
        "definition"
    } else if has(&["proof", "derive", "derivation"]) {
        "proof"
    } else if has(&[
        "procedure",
        "algorithm",
        "steps",
        "install",
        "setup",
        "workflow",
    ]) {
        "procedure"
    } else {
        "paragraph"
    }
}

fn heading_lines(outline: &Outline) -> BTreeMap<usize, String> {
    let mut headings = BTreeMap::new();
    for heading in &outline.markdown_headings {
        headings.insert(heading.line, heading.title.clone());
    }
    for heading in &outline.numbered_headings {
        headings.insert(heading.line, heading.title.clone());
    }
    for block in &outline.theory_blocks {
        if matches!(block.kind.as_str(), "article" | "chapter" | "part") {
            let title = if block.title.is_empty() {
                format!("{} {}", block.kind, block.label)
            } else {
                block.title.clone()
            };
            headings.insert(block.line, title);
        }
    }
    for recipe in &outline.recipes {
        headings.insert(recipe.title_line, recipe.title.clone());
    }
    headings
}

fn overlaps(blocks: &[Block], start: usize, end: usize) -> bool {
    blocks
        .iter()
        .any(|block| start <= block.end && block.start <= end)
}

fn push_span(blocks: &mut Vec<Block>, role: &'static str, start: usize, end: usize) {
    if start == 0 || end < start || overlaps(blocks, start, end) {
        return;
    }
    blocks.push(Block { role, start, end });
}

fn detect_special_blocks(outline: &Outline, lines: &[&str]) -> Vec<Block> {
    let mut blocks = Vec::new();
    // Code regions (fences and page-form declarations).
    for region in &outline.code_regions {
        push_span(&mut blocks, "code", region.start_line, region.end_line);
    }
    // Recipes are procedures with a title and solution.
    for recipe in &outline.recipes {
        push_span(&mut blocks, "procedure", recipe.title_line, recipe.end_line);
    }
    // Explicit theory blocks.
    for block in &outline.theory_blocks {
        let role = match block.kind.as_str() {
            "definition" => Some("definition"),
            "theorem" | "lemma" | "proposition" | "corollary" | "axiom" | "rule" => Some("claim"),
            "proof" => Some("proof"),
            "summary" => Some("note"),
            "section" if block.claim => Some("claim"),
            "article" | "chapter" | "part" | "section" => None,
            _ => None,
        };
        if let Some(role) = role {
            push_span(
                &mut blocks,
                role,
                block.line,
                block.end_line.max(block.line),
            );
        }
    }
    // Tables (pipe rows).
    let mut index = 0usize;
    while index < lines.len() {
        let line_no = index + 1;
        if outline.line_in_code_region(line_no) {
            index += 1;
            continue;
        }
        if lines[index].matches('|').count() >= 2 {
            let start = line_no;
            let mut end = line_no;
            let mut next = index + 1;
            while next < lines.len() {
                let next_line = lines[next];
                if next_line.trim().is_empty() {
                    break;
                }
                if next_line.matches('|').count() < 2 {
                    break;
                }
                end = next + 1;
                next += 1;
            }
            if end > start {
                push_span(&mut blocks, "table", start, end);
            }
            index = next;
            continue;
        }
        index += 1;
    }
    // Ordered lists / step sequences.
    index = 0;
    while index < lines.len() {
        let line_no = index + 1;
        if outline.line_in_code_region(line_no) || !ordered_re().is_match(lines[index]) {
            index += 1;
            continue;
        }
        let start = line_no;
        let mut end = line_no;
        let mut count = 1usize;
        let mut next = index + 1;
        while next < lines.len() {
            let candidate = lines[next].trim();
            if candidate.is_empty() || candidate.starts_with("=== page") {
                // Blank lines and page breaks may sit between list items.
                let mut probe = next + 1;
                while probe < lines.len()
                    && (lines[probe].trim().is_empty()
                        || lines[probe].trim().starts_with("=== page"))
                {
                    probe += 1;
                }
                if probe < lines.len()
                    && ordered_re().is_match(lines[probe])
                    && !outline.line_in_code_region(probe + 1)
                {
                    next = probe;
                    continue;
                }
                break;
            }
            if ordered_re().is_match(candidate) {
                count += 1;
                end = next + 1;
                next += 1;
                continue;
            }
            break;
        }
        if count >= 2 {
            push_span(&mut blocks, "procedure", start, end);
        }
        index = next.max(index + 1);
    }
    // Bullet lists: classified by the nearest heading cue.
    let headings = heading_lines(outline);
    index = 0;
    while index < lines.len() {
        let line_no = index + 1;
        if outline.line_in_code_region(line_no) || !bullet_re().is_match(lines[index]) {
            index += 1;
            continue;
        }
        let start = line_no;
        let mut end = line_no;
        let mut count = 1usize;
        let mut next = index + 1;
        while next < lines.len() {
            let candidate = lines[next].trim();
            if candidate.is_empty() || candidate.starts_with("=== page") {
                let mut probe = next + 1;
                while probe < lines.len()
                    && (lines[probe].trim().is_empty()
                        || lines[probe].trim().starts_with("=== page"))
                {
                    probe += 1;
                }
                if probe < lines.len()
                    && bullet_re().is_match(lines[probe])
                    && !outline.line_in_code_region(probe + 1)
                {
                    next = probe;
                    continue;
                }
                break;
            }
            if bullet_re().is_match(candidate) {
                count += 1;
                end = next + 1;
                next += 1;
                continue;
            }
            break;
        }
        if count >= 2 {
            let heading = headings
                .range(..=start)
                .next_back()
                .map(|(_, title)| title.as_str())
                .unwrap_or("");
            let role = match heading_role(heading) {
                "reference" | "example" | "constraint" | "procedure" => heading_role(heading),
                _ => "list",
            };
            push_span(&mut blocks, role, start, end);
        }
        index = next.max(index + 1);
    }
    // Labeled blocks and step lines.
    for (index, raw) in lines.iter().enumerate() {
        let line = raw.trim();
        let line_no = index + 1;
        if line.is_empty() || outline.line_in_code_region(line_no) {
            continue;
        }
        if step_label_re().is_match(line) {
            push_span(&mut blocks, "procedure", line_no, line_no);
            continue;
        }
        if let Some(caps) = label_re().captures(line) {
            let word = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            let role = role_for_label(word);
            // A label followed by content on the same line is one block; a
            // standalone marker extends to its first non-empty content line.
            let mut end = line_no;
            if line[word.len()..]
                .trim()
                .trim_start_matches([':', '.', '-', '—'])
                .is_empty()
                && let Some(next) = (line_no + 1..=lines.len()).find(|line| {
                    !lines[line - 1].trim().is_empty()
                        && !lines[line - 1].trim().starts_with("=== page")
                })
            {
                end = next;
            }
            push_span(&mut blocks, role, line_no, end);
        }
    }
    blocks.sort_by_key(|block| (block.start, block.end, block.role));
    blocks
}

fn detect_paragraphs(
    lines: &[&str],
    occupied: &[bool],
    headings: &BTreeMap<usize, String>,
) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut start = None;
    let mut end = 0usize;
    let flush = |start: usize, end: usize, blocks: &mut Vec<Block>| {
        if end < start {
            return;
        }
        let text = lines[start - 1..end].join(" ");
        let words = text
            .split_whitespace()
            .filter(|word| word.chars().any(|ch| ch.is_ascii_alphabetic()))
            .count();
        if words >= 4 && text.chars().any(|ch| ch.is_ascii_alphabetic()) {
            blocks.push(Block {
                role: "paragraph",
                start,
                end,
            });
        }
    };
    for (index, line) in lines.iter().enumerate() {
        let line_no = index + 1;
        let trimmed = line.trim();
        let skip = trimmed.is_empty()
            || trimmed.starts_with("=== page")
            || headings.contains_key(&line_no)
            || occupied[line_no - 1];
        if skip {
            if let Some(start) = start.take() {
                flush(start, end, &mut blocks);
            }
            continue;
        }
        if start.is_none() {
            start = Some(line_no);
        }
        end = line_no;
    }
    if let Some(start) = start {
        flush(start, end, &mut blocks);
    }
    blocks
}

fn section_vocabulary(
    lines: &[&str],
    headings: &BTreeMap<usize, String>,
    blocks: &[Block],
    start: usize,
    end: usize,
) -> Vec<String> {
    let mut tokens = BTreeSet::new();
    for title in headings.range(start..=end).map(|(_, title)| title) {
        for word in word_tokens(title) {
            if PLAN_VOCABULARY.contains(&word.as_str()) {
                tokens.insert(word);
            }
        }
    }
    for block in blocks {
        if block.role == "paragraph" {
            continue;
        }
        for line_no in block.start..=block.end.min(lines.len()) {
            let upper = lines[line_no - 1].to_ascii_lowercase();
            for word in word_tokens(&upper) {
                if PLAN_VOCABULARY.contains(&word.as_str()) {
                    tokens.insert(word);
                }
            }
        }
    }
    tokens.into_iter().collect()
}

fn form_name(roles: &[String]) -> String {
    let raw = format!("doc_{}", roles.join("_"));
    if raw.len() <= 64 {
        raw
    } else {
        let cut = raw[..64].trim_end_matches('_');
        format!("{cut}_{}", format_args!("{:08x}", fnv1a32(raw.as_bytes())))
    }
}

fn fnv1a32(bytes: &[u8]) -> u32 {
    let mut hash = 2_166_136_261u32;
    for byte in bytes {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    hash
}

/// Extract text-free document block forms from one normalized document.
pub fn extract(text: &str) -> Vec<BlockFormDraft> {
    let outline = outline(text);
    let lines: Vec<&str> = outline.lines.iter().map(String::as_str).collect();
    if lines.is_empty() {
        return Vec::new();
    }
    let headings = heading_lines(&outline);
    let special = detect_special_blocks(&outline, &lines);
    let mut occupied = vec![false; lines.len()];
    for block in &special {
        for line in block.start.max(1)..=block.end.min(lines.len()) {
            occupied[line - 1] = true;
        }
    }
    for line in headings.keys() {
        if *line >= 1 && *line <= occupied.len() {
            occupied[line - 1] = true;
        }
    }
    let paragraphs = detect_paragraphs(&lines, &occupied, &headings);
    let mut blocks = special;
    blocks.extend(paragraphs);
    blocks.sort_by_key(|block| (block.start, block.end, block.role));

    // Sections split on detected headings; heading-less documents are one
    // shape section so prose-only books still contribute their block skeleton.
    let mut sections: Vec<(usize, usize)> = Vec::new();
    if headings.is_empty() {
        sections.push((1, lines.len()));
    } else {
        let starts: Vec<usize> = headings.keys().copied().collect();
        if starts[0] > 1 {
            sections.push((1, starts[0] - 1));
        }
        for (index, start) in starts.iter().enumerate() {
            let end = starts
                .get(index + 1)
                .map(|next| next.saturating_sub(1))
                .unwrap_or(lines.len());
            sections.push((*start, end));
        }
    }

    let mut drafts = Vec::new();
    for (start, end) in sections {
        let section_blocks: Vec<Block> = blocks
            .iter()
            .filter(|block| block.start >= start && block.end <= end && block.role != "paragraph")
            .cloned()
            .collect();
        let paragraph_blocks: Vec<Block> = blocks
            .iter()
            .filter(|block| block.start >= start && block.end <= end && block.role == "paragraph")
            .cloned()
            .collect();
        let mut ordered: Vec<&Block> = section_blocks
            .iter()
            .chain(paragraph_blocks.iter())
            .collect();
        ordered.sort_by_key(|block| (block.start, block.end));
        let mut roles: Vec<String> = Vec::new();
        for block in ordered {
            if !roles.iter().any(|known| known == block.role) {
                roles.push(block.role.to_string());
            }
        }
        if roles.is_empty() {
            continue;
        }
        // A pure paragraph section is the base prose form; keep it once per
        // document section skeleton, still merged across sources by support.
        let tokens = section_vocabulary(&lines, &headings, &section_blocks, start, end);
        let locator = format!("line:{start}-{end}");
        drafts.push(make_draft(roles.clone(), locator.clone(), tokens.clone()));
        // Generalize away surrounding prose: the structural block order is the
        // transferable form. Equal core skeletons merge across all documents.
        if roles.iter().any(|role| role == "paragraph") && roles.len() > 1 {
            let core: Vec<String> = roles
                .into_iter()
                .filter(|role| role != "paragraph")
                .collect();
            if !core.is_empty() {
                drafts.push(make_draft(core, locator, tokens));
            }
        }
    }
    drafts
}

fn make_draft(roles: Vec<String>, locator: String, tokens: Vec<String>) -> BlockFormDraft {
    let name = form_name(&roles);
    let slots: BTreeMap<String, String> = roles
        .iter()
        .map(|role| (role.clone(), role.clone()))
        .collect();
    let constraints: Vec<String> = roles
        .windows(2)
        .map(|pair| format!("order:{}_before_{}", pair[0], pair[1]))
        .collect();
    BlockFormDraft {
        name,
        blocks: roles,
        slots,
        constraints,
        locator,
        tokens,
    }
}

/// Whether a token is a generic block role accepted by document forms.
pub fn is_block_role(role: &str) -> bool {
    BLOCK_ROLES.contains(&role)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: &str = r#"# Input and Output

## Validate

1. Read the input value.
2. Check the guard.
3. Return the output.

Warning: rejected input must not be persisted.

Example: a valid input is accepted.
"#;

    const SECOND: &str = r#"# Parser

## Validate

1. Read the request.
2. Validate the guard.
3. Respond with the output.

Warning: missing input must not be stored.
"#;

    #[test]
    fn block_forms_capture_order_without_source_prose() {
        let drafts = extract(FIRST);
        assert!(
            drafts
                .iter()
                .any(|draft| draft.blocks == vec!["procedure", "constraint", "example"]),
            "{drafts:?}"
        );
        let draft = drafts
            .iter()
            .find(|draft| draft.blocks == vec!["procedure", "constraint", "example"])
            .unwrap();
        assert_eq!(draft.name, "doc_procedure_constraint_example");
        assert_eq!(
            draft.slots.get("procedure").map(String::as_str),
            Some("procedure")
        );
        assert_eq!(
            draft.constraints,
            vec![
                "order:procedure_before_constraint",
                "order:constraint_before_example"
            ]
        );
        assert!(draft.tokens.contains(&"input".to_string()), "{draft:?}");
        assert!(draft.tokens.contains(&"validate".to_string()), "{draft:?}");
        assert!(draft.tokens.contains(&"output".to_string()), "{draft:?}");
        let json = serde_json::to_string(&draft.shape_pattern()).unwrap();
        assert!(!json.contains("Read the input value"), "{json}");
        assert!(!json.contains("rejected input"), "{json}");
        assert!(
            draft
                .token_bindings()
                .iter()
                .any(|(role, token)| role == "token" && token == "validate")
        );
    }

    #[test]
    fn same_skeleton_merges_across_sources_and_different_order_stays_distinct() {
        let first = extract(FIRST);
        let second = extract(SECOND);
        assert!(
            first
                .iter()
                .any(|draft| draft.name == "doc_procedure_constraint_example")
        );
        assert!(
            second
                .iter()
                .any(|draft| draft.name == "doc_procedure_constraint")
        );
        assert!(
            !first
                .iter()
                .any(|draft| draft.name == "doc_procedure_constraint")
        );
        let reversed =
            extract("1. One step here.\n2. Two steps here.\n\nDefinition: a thing is a type.\n");
        assert!(
            reversed
                .iter()
                .any(|draft| draft.blocks == vec!["procedure", "definition"]),
            "{reversed:?}"
        );
    }

    #[test]
    fn paragraph_only_document_learns_paragraph_form_and_keeps_unknown_roles_out() {
        let drafts = extract(
            "A distinction differs from another distinction.\n\nA rule relates that distinction to an order.\n",
        );
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].name, "doc_paragraph");
        assert_eq!(drafts[0].blocks, vec!["paragraph"]);
        assert!(is_block_role("paragraph"));
        assert!(!is_block_role("made_up"));
    }

    #[test]
    fn prose_surrounding_a_procedure_generalizes_to_the_core_block_form() {
        let drafts = extract(
            "# Run it\n\nRead the input and validate the guard.\n\n1. First step here.\n2. Second step here.\n\nWarning: keep the output.\n",
        );
        assert!(
            drafts
                .iter()
                .any(|draft| draft.name == "doc_procedure_constraint"),
            "{drafts:?}"
        );
        let core = drafts
            .iter()
            .find(|draft| draft.name == "doc_procedure_constraint")
            .unwrap();
        assert_eq!(core.blocks, vec!["procedure", "constraint"]);
        assert!(!core.blocks.contains(&"paragraph".to_string()));
        assert!(core.tokens.contains(&"output".to_string()), "{core:?}");
    }
}
