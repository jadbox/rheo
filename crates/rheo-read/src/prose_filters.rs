//! Shared prose filters: page furniture and meta-discourse.
//!
//! These are structural predicates over a sentence, not claims. The compaction
//! layer uses them to label scaffolding; the claim layer uses them to keep a
//! running header or a "we'll see" sentence out of the rule ledger. One law,
//! two callers.

pub(crate) fn is_page_furniture(sentence: &str) -> bool {
    let trimmed = sentence.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("<!--") && lower.ends_with("-->") {
        return true;
    }
    if lower.starts_with("=== page ") && lower.ends_with("===") {
        return true;
    }
    // Standalone page numbers like "46", "46.", "p. 46", "page 46", "- 46 -".
    let stripped = lower
        .trim_end_matches('.')
        .trim_start_matches("page ")
        .trim_start_matches("p.")
        .trim_matches(|c: char| c == '-' || c.is_whitespace());
    if !stripped.is_empty() && stripped.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    // Running header/footer: e.g. "46 CHAPTER 2 PROGRAM STRUCTURE" or "2.1 NAMES 47"
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() >= 2 && words.len() <= 10 {
        let has_edge_number = words
            .first()
            .is_some_and(|w| w.chars().all(|c| c.is_ascii_digit()))
            || words
                .last()
                .is_some_and(|w| w.chars().all(|c| c.is_ascii_digit()));
        let mostly_upper = words
            .iter()
            .filter(|w| w.chars().any(|c| c.is_ascii_alphabetic()))
            .all(|w| {
                w.chars()
                    .filter(|c| c.is_ascii_alphabetic())
                    .all(|c| c.is_ascii_uppercase())
            });
        if has_edge_number && mostly_upper {
            return true;
        }
    }
    false
}

/// A code block or code-heavy line is data, not an asserted prose event.
/// This is a surface test, not a language law: two code marks are enough to
/// refuse a claim/event from a worked example or a struct literal.
pub(crate) fn is_code_like(sentence: &str) -> bool {
    let text = sentence.trim();
    if text.starts_with("```") || text.starts_with("~~~") {
        return true;
    }
    // A shell statement is code even without braces: `echo 'you own the
    // file.'` is one branch of a script, not an assertion about the reader.
    if [
        "echo ", "if [", "elif ", "for ", "while ", "case ", "fi", "done", "then", "else",
    ]
    .iter()
    .any(|prefix| text.starts_with(prefix))
    {
        return true;
    }
    let marks = [
        "::", "=>", "[]", "{}", "{", "}", ":=", "func ", "package ", "import ", "var ", "const ",
        "type ", "struct {",
    ]
    .iter()
    .filter(|mark| text.contains(*mark))
    .count();
    marks >= 2
}

pub(crate) fn is_meta_discourse(sentence: &str) -> bool {
    let lower = sentence
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    let has_first_second = [
        "we ", "we'll", "we've", "we're", "we’ll", "we’ve", "we’re", "our ", "us ", "you ",
        "you'll", "you’ll", "your ", "i ", "i'll", "let's", "let’s", "let us ",
    ]
    .iter()
    .any(|p| lower.starts_with(p) || lower.contains(&format!(" {p}")));

    let has_meta_cue = [
        "we'll see",
        "we’ll see",
        "we will see",
        "we shall see",
        "we've seen",
        "we’ve seen",
        "we saw",
        "as we saw",
        "as we'll see",
        "as we’ll see",
        "in this chapter",
        "in the next chapter",
        "in the previous chapter",
        "in this section",
        "in the next section",
        "in this book",
        "this is a sketch",
        "as noted above",
        "as mentioned earlier",
        "you will see",
        "you can see",
    ]
    .iter()
    .any(|cue| lower.contains(cue));

    has_first_second && has_meta_cue
}

/// A bibliographic line, not a premise. This is used only to keep the
/// review-only near-duplicate report clean; it never removes prose.
pub(crate) fn is_reference(sentence: &str) -> bool {
    let sentence = sentence.trim();
    if sentence.is_empty() {
        return false;
    }
    let years = sentence
        .split(|ch: char| !ch.is_ascii_digit())
        .filter(|part| part.len() == 4 && (part.starts_with("19") || part.starts_with("20")))
        .count();
    let commas = sentence.matches(',').count();
    let has_press = [
        "Press",
        "University",
        "Journal",
        "Proc.",
        "Vol.",
        "ed.",
        "pp.",
    ]
    .iter()
    .any(|cue| sentence.contains(cue));
    if years > 0 && (commas >= 2 || has_press) {
        return true;
    }
    // A quoted title followed by `in` and a publication cue is a citation even
    // when the year wrapped to the next line.
    let quoted = sentence.contains('‘') || sentence.contains('’') || sentence.contains('“');
    quoted && sentence.contains(" in ") && (commas >= 1 || has_press)
}
