//! Shared document outline: normalized lines, markdown heading spans, fenced
//! code lines, and recipe block spans. Shape sections and domain induction
//! read this one structural view instead of re-detecting document format.

use regex::Regex;
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    pub level: usize,
    pub title: String,
    pub line: usize,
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
    pub fenced_lines: Vec<bool>,
    pub recipes: Vec<RecipeBlock>,
}

impl Outline {
    pub fn has_fences(&self) -> bool {
        self.fenced_lines.iter().any(|fenced| *fenced)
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
    let recipes = recipe_blocks(&lines);
    Outline {
        lines,
        markdown_headings,
        fenced_lines,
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
}
