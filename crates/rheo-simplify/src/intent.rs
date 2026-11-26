//! Target-kind and intent classification for `rheo ask` simplify/condense
//! and logic-audit prompts.

use std::path::{Path, PathBuf};

/// What artifact `rheo ask` is targeting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetKind {
    RhlProgram(PathBuf),
    CodeWorkspace(PathBuf),
    CodeFile(PathBuf),
    ProseDocument,
}

/// High-level intent extracted before autocorrect or library fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskIntent {
    Compact,
    AuditLogic,
    Query,
}

/// Classify a prompt into `Compact`, `AuditLogic`, or `Query`.
pub fn classify_intent(prompt: &str) -> AskIntent {
    let lower = prompt.to_lowercase();
    if [
        "compact",
        "condense",
        "condensed",
        "condensing",
        "distill",
        "essential",
        "dead code",
        "dead prose",
        "redundant",
        "simplify",
        "simplified",
        "simply ",
        "prune",
        "boilerplate",
        "reduce",
        "reduced",
        "complexity",
        "abridge",
        "abridged",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
    {
        return AskIntent::Compact;
    }
    let interrogative = ["who ", "what ", "which ", "where ", "when ", "how "]
        .iter()
        .any(|q| lower.starts_with(q));
    if !interrogative
        && [
            "summarize",
            "summarized",
            "summarizing",
            "summarise",
            "summarised",
            "summary",
            "overview",
        ]
        .iter()
        .any(|kw| lower.contains(kw))
    {
        return AskIntent::Compact;
    }
    if [
        "inconsistent",
        "inconsistencies",
        "contradiction",
        "contradictions",
        "illogical",
        "logical",
        "weed",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
    {
        return AskIntent::AuditLogic;
    }
    AskIntent::Query
}

/// Words protected from edit-distance autocorrect so command vocabulary is
/// never rewritten (e.g. `prose` -> `prove`).
pub fn is_protected_intent_word(word: &str) -> bool {
    matches!(
        word,
        "prose"
            | "compact"
            | "condense"
            | "condensed"
            | "condensing"
            | "overview"
            | "simplify"
            | "simplified"
            | "summarize"
            | "summarized"
            | "summary"
            | "summarise"
            | "simply"
            | "abridge"
            | "abridged"
            | "dead"
            | "redundant"
            | "essential"
            | "claims"
            | "code"
            | "crate"
            | "module"
            | "function"
            | "distill"
            | "prune"
            | "boilerplate"
            | "logic"
            | "logical"
            | "illogical"
            | "contradiction"
            | "contradictions"
            | "inconsistent"
            | "inconsistencies"
            | "consistency"
    )
}

pub fn is_code_file_path(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "rs" | "go"
                        | "ts"
                        | "tsx"
                        | "js"
                        | "jsx"
                        | "py"
                        | "c"
                        | "cc"
                        | "cpp"
                        | "h"
                        | "hpp"
                        | "toml"
                )
            })
}

pub fn is_code_workspace_dir(path: &Path) -> bool {
    path.is_dir()
        && (path.join("Cargo.toml").is_file()
            || path.join("go.mod").is_file()
            || path.join("package.json").is_file()
            || path.join("pyproject.toml").is_file())
}

/// Find an existing `.rhl`, source code, or document path mentioned inside `question`.
pub fn target_in_question(question: &str) -> Option<(PathBuf, String)> {
    let lower = question.to_ascii_lowercase();
    let mut ends: Vec<usize> = Vec::new();
    for extension in [
        "rhl", "rs", "go", "ts", "tsx", "js", "jsx", "py", "c", "cc", "cpp", "h", "hpp", "toml",
        "pdf", "txt", "markdown", "md",
    ] {
        let needle = format!(".{extension}");
        for (at, _) in lower.match_indices(&needle) {
            let end = at + needle.len();
            let after = lower[end..].chars().next();
            if after.is_none_or(|ch| !ch.is_alphanumeric()) && !ends.contains(&end) {
                ends.push(end);
            }
        }
    }
    ends.sort_unstable();
    for end in ends {
        let mut starts: Vec<usize> = question[..end]
            .char_indices()
            .filter(|(_, ch)| ch.is_whitespace() || matches!(ch, '"' | '\'' | '(' | '['))
            .map(|(at, ch)| at + ch.len_utf8())
            .collect();
        starts.insert(0, 0);
        for start in starts {
            let candidate = question[start..end].trim();
            let path = PathBuf::from(candidate);
            if path.is_file() {
                let mut rest = String::with_capacity(question.len());
                rest.push_str(question[..start].trim_end());
                let tail = question[end..].trim_start();
                if !rest.is_empty() && !tail.is_empty() {
                    rest.push(' ');
                }
                rest.push_str(tail);
                return Some((path, rest.trim().to_string()));
            }
        }
    }
    None
}

/// Resolve `TargetKind` from parsed root/positionals and prompt text.
pub fn detect_target_kind(root: Option<&Path>, positionals: &[String], prompt: &str) -> TargetKind {
    if let Some(root) = root {
        return TargetKind::CodeWorkspace(root.to_path_buf());
    }
    for pos in positionals {
        let p = Path::new(pos);
        if p.is_file()
            && p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("rhl"))
        {
            return TargetKind::RhlProgram(p.to_path_buf());
        }
        if is_code_file_path(p) {
            return TargetKind::CodeFile(p.to_path_buf());
        }
        if is_code_workspace_dir(p) {
            return TargetKind::CodeWorkspace(p.to_path_buf());
        }
    }
    if let Some((p, _)) = target_in_question(prompt) {
        if p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("rhl"))
        {
            return TargetKind::RhlProgram(p);
        }
        if is_code_file_path(&p) {
            return TargetKind::CodeFile(p);
        }
        if is_code_workspace_dir(&p) {
            return TargetKind::CodeWorkspace(p);
        }
    }
    TargetKind::ProseDocument
}

/// Extract an explicit positive integer chapter number from prompts like
/// `"simplify chapter 15"` or `"condense ch. 3"`.
pub fn extract_chapter_cue(prompt: &str) -> Option<String> {
    let tokens: Vec<&str> = prompt.split_whitespace().collect();
    for pair in tokens.windows(2) {
        let head = pair[0]
            .trim_matches(|c: char| !c.is_ascii_alphanumeric())
            .to_ascii_lowercase();
        if !matches!(head.as_str(), "chapter" | "ch") {
            continue;
        }
        let num = pair[1].trim_matches(|c: char| !c.is_ascii_alphanumeric());
        if !num.is_empty()
            && num.bytes().all(|b| b.is_ascii_digit())
            && num.parse::<usize>().is_ok_and(|n| n > 0)
        {
            return Some(num.to_string());
        }
    }
    None
}

/// Return true when the prompt explicitly asks to keep page markers in the display output.
pub fn wants_page_numbers(prompt: &str) -> bool {
    let lower = prompt.to_ascii_lowercase();
    lower.contains("overview with page numbers") || lower.contains("overview by page")
}

/// Remove `=== page N ===` marker lines from display output.
pub fn strip_page_markers(text: &str) -> String {
    let mut out = Vec::new();
    let mut just_stripped = false;
    for line in text.lines() {
        let t = line.trim();
        let is_marker = t
            .strip_prefix("=== page ")
            .and_then(|r| r.strip_suffix(" ==="))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        if is_marker {
            just_stripped = true;
            continue;
        }
        if just_stripped
            && t.is_empty()
            && out.last().is_some_and(|prev: &&str| prev.trim().is_empty())
        {
            continue;
        }
        just_stripped = false;
        out.push(line);
    }
    let mut result = out.join("\n");
    if text.ends_with('\n') && !result.is_empty() {
        result.push('\n');
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_condense_and_simplify_prompts_classify_as_compact() {
        for p in [
            "Condense rules.rhl",
            "Please simply rules.rhl",
            "Give me a condensed overview of notes.md",
            "compact dead code",
            "abridge this section",
        ] {
            assert_eq!(classify_intent(p), AskIntent::Compact, "{p}");
        }
        assert_eq!(
            classify_intent("what logical inconsistencies exist?"),
            AskIntent::AuditLogic
        );
        assert_eq!(classify_intent("who was possessed?"), AskIntent::Query);
    }

    #[test]
    fn target_in_question_extracts_rhl_and_code_files() {
        let dir = std::env::temp_dir().join(format!("rheo-simplify-intent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let rhl = dir.join("sample.rhl");
        std::fs::write(&rhl, "sort x.\n").unwrap();
        let prompt = format!("Please simply {}", rhl.display());
        let (found, cleaned) = target_in_question(&prompt).expect("target");
        assert_eq!(found, rhl);
        assert_eq!(cleaned, "Please simply");
        assert_eq!(
            detect_target_kind(None, std::slice::from_ref(&prompt), &prompt),
            TargetKind::RhlProgram(rhl)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn extract_chapter_cue_finds_explicit_chapter_numbers_only() {
        assert_eq!(
            extract_chapter_cue("simplify chapter 15").as_deref(),
            Some("15")
        );
        assert_eq!(
            extract_chapter_cue("Give me a condensed overview of Ch. 3, please.").as_deref(),
            Some("3")
        );
        assert_eq!(extract_chapter_cue("simplify pages 10-20"), None);
        assert_eq!(extract_chapter_cue("give me top 5 takeaways"), None);
        assert_eq!(extract_chapter_cue("simplify chapter 0"), None);
    }

    #[test]
    fn strip_page_markers_respects_overview_with_page_numbers_phrases() {
        assert!(!wants_page_numbers("Summarize chapter 1"));
        assert!(wants_page_numbers("Give me an overview with page numbers"));
        assert!(wants_page_numbers("Overview by page for chapter 15"));
        assert_eq!(
            classify_intent("Give me an overview with page numbers"),
            AskIntent::Compact
        );
        assert_eq!(
            classify_intent("Overview by page for chapter 15"),
            AskIntent::Compact
        );
        let sample =
            "--- compacted ---\n=== page 15 ===\nChapter 1\n\n=== page 16 ===\nMore text.\n";
        assert_eq!(
            strip_page_markers(sample),
            "--- compacted ---\nChapter 1\n\nMore text.\n"
        );
    }
}
