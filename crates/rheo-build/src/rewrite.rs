//! Surface rewrites: map attested sentence frames to the canonical grammar.
//!
//! A rewrite is exact and anchored. It never guesses: if the frame or the slot
//! does not match, it returns `None` and the canonical parser refuses. The
//! canonical grammar stays the authority; this module only moves words.

use crate::profile;

/// The first rewrite that matches, or `None`.
pub(crate) fn canonical(text: &str) -> Option<String> {
    word_order(text)
        .or_else(|| indirect_object(text))
        .or_else(|| frame(text))
}

/// `code me a server` -> `code a server`. The indirect object names the
/// reader, not the artifact; every construction verb accepts it. A rewrite
/// only moves the word, so an unknown verb refuses as before.
fn indirect_object(text: &str) -> Option<String> {
    let (verb, rest) = text.split_once(' ')?;
    if !profile::VERBS
        .iter()
        .any(|known| verb.eq_ignore_ascii_case(known))
    {
        return None;
    }
    let rest = plugin_api::strip_prefix_ci(rest, "me ")?;
    Some(format!("{verb} {rest}"))
}

fn frame(text: &str) -> Option<String> {
    turn_into(text)
        .or_else(|| save_as(text))
        .or_else(|| write_list_to(text))
        .or_else(|| write_to(text))
        .or_else(|| list_as(text))
        .or_else(|| put_in_list(text))
        .or_else(|| list_of_source(text))
        .or_else(|| list_of_items(text))
}

/// `turn <source> into <target>` -> `make <target> from <source>`.
fn turn_into(text: &str) -> Option<String> {
    let rest = plugin_api::strip_prefix_ci(text, "turn ")?;
    let (source, target) = split_ci(rest, " into ")?;
    transfer(source, target)
}

/// `save <source> as <target>` -> `make <target> from <source>`.
fn save_as(text: &str) -> Option<String> {
    let rest = plugin_api::strip_prefix_ci(text, "save ")?;
    let (source, target) = split_ci(rest, " as ")?;
    transfer(source, target)
}

fn transfer(source: &str, target: &str) -> Option<String> {
    let source = source.trim();
    if !is_source_phrase(source) {
        return None;
    }
    let (target, destination) = crate::split_destination(target);
    let goal = target_goal(&target)?;
    let source = normalize_source(source);
    let mut out = format!("make {goal} from {source}");
    if let Some(destination) = destination {
        out.push_str(&format!(" in {}", destination.display()));
    }
    Some(out)
}

/// `write a markdown list of <items> to <file>`.
fn write_list_to(text: &str) -> Option<String> {
    let rest = plugin_api::strip_prefix_ci(text, "write ")?;
    let (goal, items) = [
        ("an html list", "an html list of "),
        ("an html numbered list", "a numbered html list of "),
        ("a markdown list", "a markdown list of "),
    ]
    .into_iter()
    .find_map(|(goal, prefix)| plugin_api::strip_prefix_ci(rest, prefix).map(|items| (goal, items)))?;
    let (items, destination) = split_ci(items, " to ")?;
    let destination = destination.trim();
    let expected = if goal.contains("markdown") {
        ".md"
    } else {
        ".html"
    };
    if !destination.to_ascii_lowercase().ends_with(expected) {
        return None;
    }
    Some(format!(
        "make {goal} with items {} in {destination}",
        items.trim()
    ))
}

/// `write <source> to <file>` -> `make <target> from <source> in <file>`.
fn write_to(text: &str) -> Option<String> {
    let rest = plugin_api::strip_prefix_ci(text, "write ")?;
    let (source, destination) = split_ci(rest, " to ")?;
    let source = source.trim();
    if !is_source_phrase(source) {
        return None;
    }
    let destination = destination.trim();
    let goal = goal_for_extension(destination)?;
    Some(format!("make {goal} from {source} in {destination}"))
}

/// `list <items> as <target>` -> `make <target> with items <items>`.
fn list_as(text: &str) -> Option<String> {
    let rest = plugin_api::strip_prefix_ci(text, "list ")?;
    let (items, target) = split_ci(rest, " as ")?;
    let items = plugin_api::strip_prefix_ci(items.trim(), "the items ")
        .unwrap_or(items.trim())
        .trim();
    if !looks_like_items(items) {
        return None;
    }
    let (target, destination) = crate::split_destination(target);
    let goal = list_target(&target)?;
    let mut out = format!("make {goal} with items {items}");
    if let Some(destination) = destination {
        out.push_str(&format!(" in {}", destination.display()));
    }
    Some(out)
}

/// `put <items> in a <kind> list` -> `make <target> with items <items>`.
fn put_in_list(text: &str) -> Option<String> {
    let rest = plugin_api::strip_prefix_ci(text, "put ")?;
    let (items, kind) = split_ci(rest, " in a ")?;
    let items = items.trim();
    if !looks_like_items(items) {
        return None;
    }
    let (kind, destination) = crate::split_destination(kind);
    let lower = kind.trim().to_ascii_lowercase();
    if !lower.contains("list") {
        return None;
    }
    let ordered =
        lower.contains("numbered") || (lower.contains("ordered") && !lower.contains("unordered"));
    let goal = if ordered {
        "an html numbered list"
    } else {
        "an html list"
    };
    let mut out = format!("make {goal} with items {items}");
    if let Some(destination) = destination {
        out.push_str(&format!(" in {}", destination.display()));
    }
    Some(out)
}

/// `make a list of the chapters in <doc>` -> `make an html list from the
/// section titles of <doc>`.
fn list_of_source(text: &str) -> Option<String> {
    let (verb, rest) = split_verb(text)?;
    let rest = plugin_api::strip_prefix_ci(rest, "a list of ")?;
    let rest = rest.trim();
    let (noun, doc) = match split_ci(rest, " of ").or_else(|| split_ci(rest, " in ")) {
        Some((noun, doc)) => (noun.trim(), Some(doc.trim())),
        None => (rest, None),
    };
    let cue = source_cue(noun)?;
    Some(match doc {
        Some(doc) => format!("{verb} an html list from the {cue} of {doc}"),
        None => format!("{verb} an html list from the {cue}"),
    })
}

/// `make an ordered list of <items>` -> `make an html numbered list with
/// items <items>`.
fn list_of_items(text: &str) -> Option<String> {
    let (verb, rest) = split_verb(text)?;
    let rest = rest.trim();
    let (ordered, rest) = [
        (true, "an ordered list of "),
        (true, "a numbered list of "),
        (false, "an unordered list of "),
        (false, "a bulleted list of "),
        (false, "a list of "),
    ]
    .into_iter()
    .find_map(|(ordered, prefix)| plugin_api::strip_prefix_ci(rest, prefix).map(|rest| (ordered, rest)))?;
    let (items, destination) = crate::split_destination(rest);
    if !looks_like_items(&items) {
        return None;
    }
    let goal = if ordered {
        "an html numbered list"
    } else {
        "an html list"
    };
    let mut out = format!("{verb} {goal} with items {}", items.trim());
    if let Some(destination) = destination {
        out.push_str(&format!(" in {}", destination.display()));
    }
    Some(out)
}

/// Word-order and preposition variants that keep the same target.
fn word_order(text: &str) -> Option<String> {
    let (verb, rest) = split_verb(text)?;
    let lower = rest.to_ascii_lowercase();
    let (from, to) = [
        ("a numbered html ", "an html numbered "),
        ("an ordered html ", "an html ordered "),
        ("a unordered html ", "an html "),
        ("an unordered html ", "an html "),
        ("an unordered list in html ", "an html list "),
        ("a numbered list in html ", "an html numbered list "),
        ("an ordered list in html ", "an html numbered list "),
        ("a table in markdown ", "a markdown table "),
        ("a table in html ", "an html table "),
    ]
    .into_iter()
    .find(|(from, _)| lower.starts_with(from))?;
    Some(format!("{verb} {to}{}", &rest[from.len()..]))
}

fn split_verb(text: &str) -> Option<(&str, &str)> {
    let (verb, rest) = text.split_once(' ')?;
    profile::VERBS
        .iter()
        .any(|known| verb.eq_ignore_ascii_case(known))
        .then_some((verb, rest))
}


pub(crate) fn split_ci<'a>(text: &'a str, separator: &str) -> Option<(&'a str, &'a str)> {
    let mut quote = None;
    for (index, ch) in text.char_indices() {
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            }
            continue;
        }
        if matches!(ch, '\'' | '"') {
            quote = Some(ch);
            continue;
        }
        let Some(head) = text.get(index..index + separator.len()) else {
            break;
        };
        if head.eq_ignore_ascii_case(separator) {
            return Some((&text[..index], &text[index + separator.len()..]));
        }
    }
    None
}

fn is_source_phrase(source: &str) -> bool {
    let lower = source.trim().to_ascii_lowercase();
    let lower = lower.strip_prefix("the ").unwrap_or(&lower);
    if lower.starts_with("pages ") || lower.starts_with("page ") {
        return true;
    }
    if lower == "first page"
        || lower == "last page"
        || lower.starts_with("first page of ")
        || lower.starts_with("last page of ")
    {
        return true;
    }
    for cue in [
        "section titles",
        "section headings",
        "chapter titles",
        "chapter headings",
        "chapters",
        "sections",
        "headings",
    ] {
        if lower == cue {
            return true;
        }
        let Some(rest) = lower.strip_prefix(cue) else {
            continue;
        };
        let rest = rest.trim_start();
        if rest.starts_with("of ") || rest.starts_with("in ") {
            return true;
        }
    }
    false
}

fn normalize_source(source: &str) -> String {
    let lower = source.to_ascii_lowercase();
    for (from, to) in [
        ("the chapters in ", "the chapters of "),
        ("chapters in ", "chapters of "),
        ("the sections in ", "the sections of "),
        ("sections in ", "sections of "),
        ("the headings in ", "the headings of "),
        ("headings in ", "headings of "),
    ] {
        if lower.starts_with(from) {
            return format!("{to}{}", &source[from.len()..]);
        }
    }
    if let Some(doc) = plugin_api::strip_prefix_ci(source, "the first page of ") {
        return format!("page 1 of {}", doc.trim());
    }
    let trimmed = source.trim().to_ascii_lowercase();
    if trimmed == "the first page" || trimmed == "first page" {
        return "page 1".to_string();
    }
    if let Some(doc) = plugin_api::strip_prefix_ci(source, "the last page of ") {
        return format!("page 1 of {}", doc.trim());
    }
    source.to_string()
}

fn target_goal(target: &str) -> Option<&'static str> {
    let lower = target.trim().to_ascii_lowercase();
    match lower.as_str() {
        "markdown" | "markdown file" | "a markdown file" | "text" | "a text file" => {
            Some("markdown")
        }
        "an html list" | "html list" | "a bulleted list" | "bulleted list" | "a list" | "list" => {
            Some("an html list")
        }
        "a numbered html list" | "an ordered html list" | "a numbered list" | "an ordered list" => {
            Some("an html numbered list")
        }
        "a markdown list" | "markdown list" | "a bulleted markdown list" => Some("a markdown list"),
        _ => None,
    }
}

fn list_target(target: &str) -> Option<&'static str> {
    match target.trim().to_ascii_lowercase().as_str() {
        "html" | "an html list" | "html list" => Some("an html list"),
        "markdown" | "a markdown list" | "markdown list" => Some("a markdown list"),
        _ => None,
    }
}

fn goal_for_extension(destination: &str) -> Option<&'static str> {
    let lower = destination.to_ascii_lowercase();
    (lower.ends_with(".md") || lower.ends_with(".txt")).then_some("markdown")
}

fn source_cue(noun: &str) -> Option<&'static str> {
    let lower = noun.trim().to_ascii_lowercase();
    match lower.trim_start_matches("the ").trim() {
        "chapters" | "sections" | "headings" | "titles" | "chapter titles" | "section titles"
        | "chapter headings" | "section headings" => Some("section titles"),
        _ => None,
    }
}

fn looks_like_items(text: &str) -> bool {
    text.contains(',') || text.to_ascii_lowercase().contains(" and ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_the_verb_frames() {
        assert_eq!(
            canonical("turn pages 3-5 of book.pdf into markdown").as_deref(),
            Some("make markdown from pages 3-5 of book.pdf")
        );
        assert_eq!(
            canonical("save pages 14-26 as markdown in notes.md").as_deref(),
            Some("make markdown from pages 14-26 in notes.md")
        );
        assert_eq!(
            canonical("write pages 3-5 of book.pdf to notes.md").as_deref(),
            Some("make markdown from pages 3-5 of book.pdf in notes.md")
        );
        assert_eq!(
            canonical("list the items a, b, c as html").as_deref(),
            Some("make an html list with items a, b, c")
        );
        assert_eq!(
            canonical("put cat, dog in a bulleted list").as_deref(),
            Some("make an html list with items cat, dog")
        );
        assert_eq!(
            canonical("make a list of the chapters in book.pdf").as_deref(),
            Some("make an html list from the section titles of book.pdf")
        );
        assert_eq!(
            canonical("build an ordered list of one, two, three in steps.html").as_deref(),
            Some("build an html numbered list with items one, two, three in steps.html")
        );
        assert_eq!(
            canonical("make a numbered html list with items x, y").as_deref(),
            Some("make an html numbered list with items x, y")
        );
        assert_eq!(
            canonical("make a table in markdown with headers A, B and rows 1, 2").as_deref(),
            Some("make a markdown table with headers A, B and rows 1, 2")
        );
        assert_eq!(
            canonical("list 'a as b', c as html").as_deref(),
            Some("make an html list with items 'a as b', c")
        );
        assert_eq!(
            canonical("write a markdown list of a, b, c to list.md").as_deref(),
            Some("make a markdown list with items a, b, c in list.md")
        );
        assert_eq!(
            canonical("turn the first page of book.pdf into an html list").as_deref(),
            Some("make an html list from page 1 of book.pdf")
        );
        assert_eq!(
            canonical("turn the section titles into an html list").as_deref(),
            Some("make an html list from the section titles")
        );
        assert_eq!(
            canonical("write the section headings to outline.md").as_deref(),
            Some("make markdown from the section headings in outline.md")
        );
        assert_eq!(
            canonical("make a list of the chapters").as_deref(),
            Some("make an html list from the section titles")
        );
    }

    #[test]
    fn refuses_ambiguous_frames() {
        assert_eq!(canonical("put the chapter titles in a bulleted list"), None);
        assert_eq!(
            canonical("turn pages 1-2 of book.pdf into frobnicate"),
            None
        );
    }
}
