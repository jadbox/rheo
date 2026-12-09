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
///
/// A compaction request must *ask to compact*, not merely contain a word that
/// happens to name an artifact (`compact disc`, `summary element`). The first
/// content word after a polite prefix is the command; a strong phrase may
/// override a question, but a bare noun never does.
pub fn classify_intent(prompt: &str) -> AskIntent {
    let lower = prompt.to_lowercase();
    let first = first_command_word(&lower);
    let audit = AUDIT_CUES.iter().any(|cue| lower.contains(cue));
    let compact = STRONG_COMPACT.iter().any(|cue| lower.contains(cue))
        || first.is_some_and(|word| COMPACT_VERBS.contains(&word));
    let interrogative = INTERROGATIVES
        .iter()
        .any(|cue| lower.starts_with(cue) && lower.as_bytes().get(cue.len()) == Some(&b' '));
    let audit_verb = first.is_some_and(|word| AUDIT_VERBS.contains(&word));

    if audit && (interrogative || audit_verb) {
        return AskIntent::AuditLogic;
    }
    if first.is_some_and(|word| matches!(word, "audit" | "weed")) {
        return AskIntent::AuditLogic;
    }
    if compact {
        return AskIntent::Compact;
    }
    if audit {
        return AskIntent::AuditLogic;
    }
    AskIntent::Query
}

const COMPACT_VERBS: &[&str] = &[
    "compact",
    "condense",
    "condensed",
    "condensing",
    "distill",
    "simplify",
    "simplified",
    "simply",
    "prune",
    "abridge",
    "abridged",
    "summarize",
    "summarized",
    "summarizing",
    "summarise",
    "summarised",
    "trim",
    "shorten",
];

/// Phrases that unambiguously ask for compaction without relying on the first
/// word. A bare `compact` or `summary` is deliberately absent: `compact disc`
/// and `summary element` are artifacts, not requests.
const STRONG_COMPACT: &[&str] = &[
    "dead code",
    "dead prose",
    "essential claims",
    "essential functions",
    "essential form",
    "to its essence",
    "to the essential",
    "remove redundant",
    "remove boilerplate",
    "cut complexity",
    "reduce complexity",
    "complexity can be reduced",
    "compact this",
    "condense this",
    "simplify this",
    "summarize this",
    "summarise this",
    "summary of this",
    "summary of the",
    "condensed overview",
    "condensed version",
    "overview with page numbers",
    "overview by page",
];

const AUDIT_CUES: &[&str] = &[
    "inconsistent",
    "inconsistencies",
    "contradiction",
    "contradictions",
    "illogical",
    "logical inconsistency",
    "logical",
    "weed",
];

const AUDIT_VERBS: &[&str] = &["weed", "audit", "check", "find", "scan"];

const INTERROGATIVES: &[&str] = &[
    "who", "what", "which", "where", "when", "how", "why", "does", "do", "did", "is", "are", "was",
    "were", "can", "could", "should", "would",
];

const POLITE_PREFIXES: &[&str] = &[
    "please ",
    "can you ",
    "could you ",
    "would you ",
    "will you ",
    "i want you to ",
    "i'd like you to ",
    "help me ",
    "let's ",
    "lets ",
    "go ahead and ",
];

fn first_command_word(lower: &str) -> Option<&str> {
    let mut rest = lower.trim_start();
    loop {
        let mut changed = false;
        for prefix in POLITE_PREFIXES {
            if let Some(tail) = rest.strip_prefix(prefix) {
                rest = tail.trim_start();
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    rest.split_whitespace()
        .next()
        .map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()))
        .filter(|word| !word.is_empty())
}

/// True when the prompt asks to apply the proposed edits.
/// Returns `true` when `[ "and save", "save a copy", "save the copy", "save changes", "save it", "apply", "write the changes", "write changes", ].iter().any(|cue| lower.contains(cue))`.
pub fn wants_apply(prompt: &str) -> bool {
    let lower = prompt.to_lowercase();
    [
        "and save",
        "save a copy",
        "save the copy",
        "save changes",
        "save it",
        "apply",
        "write the changes",
        "write changes",
    ]
    .iter()
    .any(|cue| lower.contains(cue))
}

/// True when the prompt asks to overwrite in place rather than save a copy.
/// Returns `true` when `["overwrite", "in place", "in-place", "replace the file"].iter().any(|cue| lower.contains(cue))`.
pub fn wants_overwrite(prompt: &str) -> bool {
    let lower = prompt.to_lowercase();
    ["overwrite", "in place", "in-place", "replace the file"]
        .iter()
        .any(|cue| lower.contains(cue))
}

/// Words protected from edit-distance autocorrect so command vocabulary is
/// never rewritten (e.g. `prose` -> `prove`).
/// Returns `true` when `matches!( word, "prose" | "compact" | "condense" | "condensed" | "condensing" | "overview" | "simplify" | "simplified" | "summarize" | "summarized" | "summary" | "summarise" | "simply" | "abridge" | "abridged" | "distill" | "prune" | "reduce" | "complexity" | "audit" | "weed" | "scan" | "dead" | "redundant" | "essential" | "claims" | "code" | "crate" | "module" | "function" | "boilerplate" | "logic" | "logical" | "illogical" | "contradiction" | "contradictions" | "inconsistent" | "inconsistencies" | "consistency" )`.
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
            | "distill"
            | "prune"
            | "reduce"
            | "complexity"
            | "audit"
            | "weed"
            | "scan"
            | "dead"
            | "redundant"
            | "essential"
            | "claims"
            | "code"
            | "crate"
            | "module"
            | "function"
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
/// Returns `true` when `lower.contains("overview with page numbers") || lower.contains("overview by page")`.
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
    fn a_noun_that_names_an_artifact_is_not_a_compaction_request() {
        for p in [
            "what is a compact disc",
            "describe the summary element",
            "explain compact disc",
            "find the summary element",
        ] {
            assert_eq!(classify_intent(p), AskIntent::Query, "{p}");
        }
        for p in [
            "Summarize this file",
            "Summarize",
            "compact this prose",
            "condense this to its essential claims",
            "what dead code can be removed?",
        ] {
            assert_eq!(classify_intent(p), AskIntent::Compact, "{p}");
        }
        for p in [
            "what is illogical or contradictory here?",
            "weed out illogical problems",
            "what logical inconsistencies or dead prose are in this document?",
            "audit this module",
        ] {
            assert_eq!(classify_intent(p), AskIntent::AuditLogic, "{p}");
        }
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

    #[test]
    fn edit_keywords_and_protected_words_are_recognized() {
        assert!(wants_apply("compact dead code and save"));
        assert!(wants_apply("apply this"));
        assert!(!wants_apply("what is a summary element"));
        assert!(wants_overwrite("compact and overwrite"));
        assert!(wants_overwrite("in place"));
        assert!(!wants_overwrite("save a copy"));
        assert!(is_protected_intent_word("prose"));
        assert!(is_protected_intent_word("simplify"));
        assert!(!is_protected_intent_word("banana"));
    }
}
