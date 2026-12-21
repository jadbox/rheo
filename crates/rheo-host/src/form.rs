//! Retrieve a form the source attests: `tell me a Rumi poem` returns an
//! instance from the book, the way `make a web server` returns a program from a
//! programming book. Retrieval, not generation — the source already holds the
//! form, so the answer is quoted and selected by the request's own words.

/// A form request split into the form named and the words that select an
/// instance (a source name, a topic, or both).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The head noun after the request cue (`poem`, `story`, `fable`). rheo
    /// keeps no form list: the source's own name attests or refuses it.
    pub form: String,
    /// Content words outside the form: `Rumi` names the source, `parrot` names
    /// the story.
    pub subject: Vec<String>,
}

const CUES: &[&str] = &[
    "tell me a ",
    "tell me the ",
    "give me a ",
    "give me the ",
    "show me a ",
    "show me the ",
    "provide a ",
    "provide ",
    "recite a ",
    "recite ",
    "read me a ",
    "read me ",
    "write a ",
];

/// A generation request wears a retrieval cue ("write a poem in the style of
/// Rumi"). It is not retrieval; rheo refuses rather than mislabel a quote.
const GENERATION: &[&str] = &[
    " in the style of ",
    " in the manner of ",
    " in the voice of ",
    " inspired by ",
    " imagine ",
    " as if ",
];

const TOPIC_CUES: &[&str] = &[
    " about ",
    " of ",
    " from ",
    " with ",
    " in ",
    " on ",
    " for ",
    " that includes ",
    " that include ",
    " that mentions ",
    " that mention ",
    " that features ",
    " that feature ",
    " that contains ",
    " that contain ",
    " featuring ",
    " containing ",
    " including ",
];

const STOP: &[&str] = &[
    "a",
    "an",
    "the",
    "and",
    "or",
    "about",
    "of",
    "from",
    "with",
    "in",
    "on",
    "for",
    "to",
    "please",
    "some",
    "one",
    "me",
    "us",
    "that",
    "includes",
    "include",
    "mentions",
    "mention",
    "features",
    "feature",
    "contains",
    "contain",
    "featuring",
    "containing",
    "including",
];

/// Parse a retrieval cue into its form and subject words.
/// Returns the value when `!(GENERATION.iter().any(|cue| lower.contains(cue)))`, or `None` otherwise.
pub fn request(prompt: &str) -> Option<Request> {
    let trimmed = prompt.trim();
    let lower = trimmed.to_ascii_lowercase();
    let body = CUES.iter().find_map(|cue| lower.strip_prefix(cue))?;
    if GENERATION.iter().any(|cue| lower.contains(cue)) {
        return None;
    }
    let body = crate::reflect::strip_json_directive(body);
    let body = body.trim();
    // The form is the head noun; a topic phrase follows it: `Rumi poem about
    // love`, `poem that includes cat`. The cue words are grammar, not subject.
    let topic_at = TOPIC_CUES
        .iter()
        .filter_map(|cue| body.find(cue))
        .min()
        .unwrap_or(body.len());
    let head = body[..topic_at].trim();
    let topic = &body[topic_at..];
    let form = head
        .split_whitespace()
        .last()?
        .trim_matches(|ch: char| !ch.is_alphanumeric())
        .to_string();
    let mut subject = words(head);
    subject.extend(words(topic));
    subject.retain(|word| word != &form && !STOP.contains(&word.as_str()));
    Some(Request { form, subject })
}

/// Whether a request asks to retrieve a form. The cue is grammatical; the
/// source, not a list in rheo, decides whether the form is attested.
/// Returns `true` when `request(prompt)` is present.
pub fn recognizes(prompt: &str) -> bool {
    request(prompt).is_some()
}

/// Whether a form-shaped request asks for generation instead of retrieval
/// (`write a poem in the style of Rumi`). rheo refuses; it does not imitate.
/// Returns `true` when `prompt.trim().to_ascii_lowercase()` starts with any cue from `CUES`; `prompt.trim().to_ascii_lowercase()` contains any cue from `GENERATION`.
pub fn is_generation(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    CUES.iter().any(|cue| lower.starts_with(cue))
        && GENERATION.iter().any(|cue| lower.contains(cue))
}

/// Whether a source name attests the requested form: `poems-…` attests `poem`,
/// `105 Stories and Fables` attests `story`. This is morphology over the
/// source's own name, not a table of forms.
pub fn attests(name: &str, form: &str) -> bool {
    let form = form.to_ascii_lowercase();
    words(name).iter().any(|word| {
        *word == form
            || *word == format!("{form}s")
            || *word == format!("{form}es")
            || (form.ends_with('y') && *word == format!("{}ies", &form[..form.len() - 1]))
    })
}

/// Story titles from the book's own table of contents (`Title, page`). This is
/// the book's index of its stories, so it is authoritative over a Title Case
/// scan, which also matches front-matter headings.
pub fn toc_titles(text: &str) -> Vec<String> {
    let mut titles = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some((title, page)) = line.rsplit_once(',') else {
            continue;
        };
        let title = title.trim();
        let page = page.trim();
        if !page.is_empty()
            && page.chars().all(|ch| ch.is_ascii_digit())
            && is_title(title)
            && !titles.iter().any(|seen| seen == title)
        {
            titles.push(title.to_string());
        }
    }
    titles
}

/// The story titles of a source: Title Case headings, the book's own form.
pub fn story_titles(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| is_title(line))
        .map(str::to_string)
        .collect()
}

/// The indexed titles of a source: its table of contents when it has one, its
/// Title Case headings otherwise.
pub fn titles(text: &str) -> Vec<String> {
    let toc = toc_titles(text);
    if toc.is_empty() {
        story_titles(text)
    } else {
        toc
    }
}

/// Select the instance the request's subject words attest. A title match
/// outweighs a body match; with no subject words the first indexed instance is
/// returned. With subject words, an instance that mentions none of them is not
/// an answer: return `None`, so the caller can abstain.
pub fn select(text: &str, subject: &[String]) -> Option<(String, String)> {
    let titles = titles(text);
    let lines: Vec<&str> = text.lines().collect();
    // Heading positions computed once: a per-title `position` scan makes
    // selection quadratic in lines x titles (a Title-Case scan of a long
    // book yields thousands of candidate titles).
    let wanted: std::collections::BTreeSet<&str> = titles.iter().map(String::as_str).collect();
    let mut starts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if wanted.contains(trimmed) && !starts.contains_key(trimmed) {
            starts.insert(trimmed, index);
        }
    }
    let at = |title: &str| -> Option<(String, String)> {
        let start = *starts.get(title)?;
        story_from(&lines, start, title)
    };
    if subject.is_empty() {
        // Every score is 0 and the strict-greater keep-first rule makes
        // the first title with a body the winner; overlap scoring over
        // every body would only recompute zeros.
        for title in &titles {
            if let Some(found) = at(title) {
                return Some(found);
            }
        }
        return None;
    }
    let mut best: Option<(usize, String)> = None;
    for title in titles {
        let Some((_, body)) = at(&title) else {
            continue;
        };
        let score = 2 * overlap(&title, subject) + overlap(&body, subject);
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score > *best_score)
        {
            best = Some((score, title));
        }
    }
    let (score, title) = best?;
    if score == 0 {
        return None;
    }
    at(&title)
}

fn overlap(text: &str, subject: &[String]) -> usize {
    let words = words(text);
    subject.iter().filter(|token| words.contains(token)).count()
}

fn words(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

fn is_title(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    if !(2..=8).contains(&words.len()) {
        return false;
    }
    words.iter().enumerate().all(|(index, word)| {
        let mut chars = word.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        if first.is_uppercase() && chars.all(is_word_char) {
            return true;
        }
        // A small word may be lowercase only between the title's ends.
        index > 0 && index + 1 < words.len() && is_small_word(word)
    })
}

fn is_word_char(ch: char) -> bool {
    ch.is_lowercase() || matches!(ch, '\'' | '’' | '-' | '.')
}

fn is_small_word(word: &str) -> bool {
    matches!(
        word.to_ascii_lowercase().as_str(),
        "the"
            | "and"
            | "of"
            | "a"
            | "an"
            | "in"
            | "on"
            | "with"
            | "to"
            | "for"
            | "his"
            | "her"
            | "by"
            | "at"
            | "or"
            | "who"
            | "which"
            | "that"
            | "is"
            | "was"
    )
}

/// Whether a body reads as prose rather than a list of titles. A sentence
/// terminator on a line of several words is the cheap, source-independent
/// signal; a table of contents does not have one. The terminator may sit
/// inside a closing quote or bracket (`…as it seems!”` ends a story's last
/// line of dialogue, not a title list).
pub fn prose(body: &str) -> bool {
    body.lines().any(|line| {
        let line = line
            .trim_end()
            .trim_end_matches(['”', '’', '"', '\'', ')', ']']);
        line.split_whitespace().count() >= 4
            && line
                .chars()
                .last()
                .is_some_and(|ch| matches!(ch, '.' | '?' | '!'))
    })
}

/// The story `title` and its body, up to the next title. Page markers and
/// the printed folio digit before one are page furniture, not story
/// boundaries: a story continues across pages, and the next page's title
/// (when there is one) ends it.
pub fn story(text: &str, title: &str) -> Option<(String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|line| line.trim() == title)?;
    story_from(&lines, start, title)
}

fn story_from(lines: &[&str], start: usize, title: &str) -> Option<(String, String)> {
    let mut body = Vec::new();
    for (index, line) in lines.iter().enumerate().skip(start + 1) {
        let trimmed = line.trim();
        if trimmed.starts_with("=== page ") {
            continue;
        }
        if is_title(trimmed) {
            break;
        }
        // A bare folio digit is furniture only when a page marker follows
        // it; a bare digit elsewhere keeps its old meaning (a break).
        let is_folio = !trimmed.is_empty()
            && trimmed.chars().all(|ch| ch.is_ascii_digit())
            && lines[index + 1..]
                .iter()
                .find(|next| !next.trim().is_empty())
                .is_some_and(|next| next.trim().starts_with("=== page "));
        if is_folio {
            continue;
        }
        if !trimmed.is_empty() && trimmed.chars().all(|ch| ch.is_ascii_digit()) {
            break;
        }
        body.push(*line);
    }
    // Leading/trailing blank lines are trimmed; interior blanks stay as
    // paragraph breaks for the heal pass below.
    let mut lines: Vec<&str> = body
        .into_iter()
        .skip_while(|line| line.trim().is_empty())
        .map(str::trim_end)
        .collect();
    while lines.last().is_some_and(|line| line.trim().is_empty()) {
        lines.pop();
    }
    let body = heal_form_body(&lines.join("\n"));
    Some((title.to_string(), body))
}

/// Heal the extraction artifacts a retrieved instance carries from its
/// source: ligature glyphs set as their own word (`ﬂ ew` -> `flew`), a
/// drop-cap initial split from its word (`T here` / `T\n\nwo` -> `There` /
/// `Two`), and — for prose bodies only — typeset line wraps reflowed into
/// double-spaced paragraphs, with a word hyphenated at a wrap rejoined when
/// the continuation is lowercase, and a short terminator-final line before
/// a capitalized next line read as a paragraph end (the extraction kept
/// the wraps but lost the blank lines). Verse keeps its lines. `A`/`I`
/// openings never heal: the letter is a complete word.
fn heal_form_body(body: &str) -> String {
    let expanded = expand_ligatures(body);
    let healed = heal_drop_cap(&expanded);
    if prose(&healed) {
        reflow(&healed)
    } else {
        healed
    }
}

fn expand_ligatures(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        let expansion = match ch {
            '\u{FB00}' => Some("ff"),
            '\u{FB01}' => Some("fi"),
            '\u{FB02}' => Some("fl"),
            '\u{FB03}' => Some("ffi"),
            '\u{FB04}' => Some("ffl"),
            '\u{FB05}' | '\u{FB06}' => Some("st"),
            _ => None,
        };
        match expansion {
            Some(exp) => {
                out.push_str(exp);
                // A ligature glyph extracted as its own word rejoins its
                // lowercase continuation (`ﬂ ew` -> `flew`).
                if chars.peek() == Some(&' ')
                    && chars.clone().nth(1).is_some_and(|c| c.is_ascii_lowercase())
                {
                    chars.next();
                }
            }
            None => out.push(ch),
        }
    }
    out
}

fn heal_drop_cap(body: &str) -> String {
    let trimmed = body.trim_start();
    let mut chars = trimmed.chars();
    let Some(first) = chars.next() else {
        return body.to_string();
    };
    if !first.is_ascii_uppercase() || matches!(first, 'A' | 'I') {
        return body.to_string();
    }
    let rest = chars.as_str();
    let after = rest.trim_start();
    if after.len() == rest.len() {
        return body.to_string();
    }
    if !after.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
        return body.to_string();
    }
    let second: String = after.chars().take_while(|c| c.is_alphabetic()).collect();
    const FUNCTION: &[&str] = &[
        "am", "is", "was", "were", "are", "be", "been", "being", "had", "has", "have", "the",
        "and", "or", "but", "of", "to", "in", "on", "for", "with", "at", "by", "from", "an",
    ];
    if second.len() > 1 && FUNCTION.contains(&second.as_str()) {
        return body.to_string();
    }
    format!("{first}{after}")
}

/// Reflow wrapped prose lines into paragraphs: lines within a paragraph
/// join with a space (a word hyphenated at the wrap rejoins when the
/// continuation is lowercase), and paragraphs separate by one blank line.
fn reflow(body: &str) -> String {
    fn flush(out: &mut String, paragraph: &mut String) {
        if paragraph.is_empty() {
            return;
        }
        if !out.is_empty() {
            // Prose responses double-space paragraphs: one blank line
            // reads as a wrap, two read as a paragraph break.
            out.push_str("\n\n\n");
        }
        out.push_str(paragraph);
        paragraph.clear();
    }
    let lines: Vec<&str> = body.lines().collect();
    // Typeset measure: wrapped lines fill the column; a paragraph's last
    // line is short. Some extractions lose every blank-line break but keep
    // the wraps, so a short terminator-final line before a capitalized
    // next line is an attested paragraph end (layout, not invention).
    let width = lines
        .iter()
        .map(|line| line.trim().chars().count())
        .max()
        .unwrap_or(0);
    let mut out = String::new();
    let mut paragraph = String::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush(&mut out, &mut paragraph);
            continue;
        }
        if paragraph.ends_with('-')
            && trimmed
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_lowercase())
        {
            paragraph.pop();
            paragraph.push_str(trimmed);
        } else {
            if !paragraph.is_empty() {
                paragraph.push(' ');
            }
            paragraph.push_str(trimmed);
        }
        let count = trimmed.chars().count();
        let layout_end = width >= 20
            && count * 100 <= width * 85
            && trimmed
                .trim_end_matches(['”', '’', '"', '\'', ')', ']'])
                .chars()
                .last()
                .is_some_and(|ch| matches!(ch, '.' | '?' | '!'));
        if layout_end
            && lines[index + 1..]
                .iter()
                .find(|next| !next.trim().is_empty())
                .is_some_and(|next| {
                    next.trim()
                        .chars()
                        .next()
                        .is_some_and(|ch| ch.is_uppercase() || matches!(ch, '“' | '"'))
                })
        {
            flush(&mut out, &mut paragraph);
        }
    }
    flush(&mut out, &mut paragraph);
    out
}

/// Surface cues attested by supported shapes for a requested form scheme.
/// Only cues from multi-source supported shapes are returned, ranked in the
/// shape model's support order.
pub fn shape_cues(model: &crate::model::ShapeModel, form: &str) -> Vec<(String, String)> {
    let form = form.trim().to_ascii_lowercase();
    let form = form.trim_end_matches('s');
    let supported: std::collections::BTreeSet<&str> = model
        .ranked_shapes()
        .into_iter()
        .filter(|shape| {
            shape.scheme == form
                && model.shape_support(shape) == crate::model::ShapeSupport::Supported
        })
        .map(|shape| shape.id.as_str())
        .collect();
    if supported.is_empty() {
        return Vec::new();
    }
    let mut cues: Vec<(String, String)> = model
        .surface_bindings
        .iter()
        .filter(|binding| {
            binding
                .get("shape")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|shape| supported.contains(shape))
        })
        .filter_map(|binding| {
            let role = binding.get("role")?.as_str()?.to_string();
            let surface = binding.get("surface")?.as_str()?.to_string();
            Some((role, surface))
        })
        .collect();
    cues.sort();
    cues.dedup();
    cues
}

/// Whether a supported shape's surface cue is attested in the request text.
pub fn shape_cue_attested(model: &crate::model::ShapeModel, form: &str, text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    shape_cues(model, form)
        .into_iter()
        .any(|(_, cue)| lower.contains(&cue.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUMI: &str = "\
=== page 1 ===
The Zoroastrian and the Moslem

T

wo men had been friends since childhood; one was a Moslem and the
other a Zoroastrian.

159

=== page 2 ===
True Servitude

A

destitute man was standing by the side of the road.
";

    const TOC: &str = "\
The Parrot and the Grocer, 6
The Lover Who Was Nothing, 25
Merchant and Parrot, 10

=== page 1 ===
The Parrot and the Grocer

T

here was once a grocer who owned a green parrot.

=== page 2 ===
The Lover Who Was Nothing

A

lover had nothing, yet love was everywhere.

=== page 3 ===
Merchant and Parrot

A

merchant owned a parrot.
";

    #[test]
    fn recognizes_a_form_request() {
        assert!(recognizes("tell me a Rumi poem"));
        assert!(recognizes("provide a Rumi poem"));
        assert!(recognizes("tell me a poem"));
        assert!(!recognizes("who was possessed?"));
        assert!(!recognizes("make a web server in Rust"));
        // A generation request is not retrieval.
        assert!(!recognizes("write a poem in the style of Rumi"));
    }

    #[test]
    fn parses_the_form_and_its_subject() {
        assert_eq!(
            request("provide a Rumi poem"),
            Some(Request {
                form: "poem".to_string(),
                subject: vec!["rumi".to_string()]
            })
        );
        assert_eq!(
            request("tell me the story of the parrot and the grocer"),
            Some(Request {
                form: "story".to_string(),
                subject: vec!["parrot".to_string(), "grocer".to_string()]
            })
        );
        assert_eq!(
            request("Tell me a poem that includes cat"),
            Some(Request {
                form: "poem".to_string(),
                subject: vec!["cat".to_string()]
            })
        );
        // A response directive is not part of the request's subject.
        assert_eq!(
            request("tell me a Rumi poem, respond in json"),
            Some(Request {
                form: "poem".to_string(),
                subject: vec!["rumi".to_string()]
            })
        );
    }

    #[test]
    fn a_source_name_attests_its_forms() {
        assert!(attests("poems-Book-of-Rumi", "poem"));
        assert!(attests(
            "poems-Book-of-Rumi_-105-Stories-and-Fables-that-Illumine-Delight-and-Inform-PDFDrive-.pdf.txt",
            "poem"
        ));
        assert!(attests("105 Stories and Fables", "story"));
        assert!(attests("105 Stories and Fables", "fable"));
        assert!(!attests("The Go Programming Language", "story"));
    }

    #[test]
    fn selects_the_instance_the_subject_names() {
        let (title, body) =
            select(TOC, &["parrot".to_string(), "grocer".to_string()]).expect("a matching story");
        assert_eq!(title, "The Parrot and the Grocer");
        assert!(body.contains("green parrot"), "{body}");

        let (title, _) = select(TOC, &["love".to_string()]).expect("a body match");
        assert_eq!(title, "The Lover Who Was Nothing");

        assert!(
            select(TOC, &["quantum".to_string()]).is_none(),
            "an unattested topic abstains"
        );
        let (title, _) = select(TOC, &[]).expect("the first instance");
        assert_eq!(title, "The Parrot and the Grocer");
    }

    #[test]
    fn reads_toc_titles() {
        assert_eq!(
            toc_titles(TOC),
            vec![
                "The Parrot and the Grocer".to_string(),
                "The Lover Who Was Nothing".to_string(),
                "Merchant and Parrot".to_string()
            ]
        );
    }

    #[test]
    fn prose_is_not_a_list_of_titles() {
        assert!(prose(
            "There was once a grocer who owned a green parrot.\nHe kept watch."
        ));
        assert!(!prose(
            "The Precious Treasury of the Basic Space\nThe Precious Treasury of Pith Instructions"
        ));
        // Dialogue-final prose: the terminator sits inside the closing quote.
        assert!(prose(
            "One must never compare oneself to others, even on the surface; truly nothing is as it seems!\u{201D}"
        ));
    }

    #[test]
    fn extracts_a_story_body() {
        let (title, body) = story(RUMI, "The Zoroastrian and the Moslem").expect("story");
        assert_eq!(title, "The Zoroastrian and the Moslem");
        assert!(
            body.contains("Two men had been friends since childhood"),
            "{body}"
        );
        assert!(!body.contains("True Servitude"), "{body}");
    }
    #[test]
    fn story_body_heals_drop_cap_ligature_hyphen_and_reflows_paragraphs() {
        let text = "=== page 1 ===\nThe Parrot and the Grocer\n\nT here was once a grocer who owned a parrot. The parrot \u{FB02} ew about in fright and stopped speak-\ning suddenly.\n\nA cat entered the shop.\n";
        let (title, body) = story(text, "The Parrot and the Grocer").expect("story");
        assert_eq!(title, "The Parrot and the Grocer");
        assert!(body.starts_with("There was once a grocer"), "{body}");
        assert!(body.contains("flew about"), "{body}");
        assert!(body.contains("stopped speaking suddenly."), "{body}");
        assert!(!body.contains("speak-\n"), "{body}");
        // Paragraphs are double-spaced: exactly one blank line's worth of
        // extra space (three newlines) between them, never more.
        assert!(body.contains("\n\n\nA cat entered the shop."), "{body}");
        assert!(!body.contains("\n\n\n\n"), "{body}");
    }

    #[test]
    fn a_story_continues_across_page_markers() {
        // The parrot story's shape in the extracted book: the printed folio
        // and the page marker fall mid-story (p30 ends "...came into luck.",
        // p31 continues). Neither may truncate the body; the next title does.
        let text = "=== page 29 ===\nThe Parrot and the Grocer\n\nA grocer owned a parrot who sang all day long.\nAfter three days and nights of remorse and suffering the parrot\u{2019}s silence, the grocer came into luck.\n6\n\n=== page 31 ===\nA bald darvish walked into the shop, and instantly the parrot began to speak once more.\n\n=== page 32 ===\nThe Angel of Death\n\nSolomon held daily audiences for his subjects.\n";
        let (title, body) = story(text, "The Parrot and the Grocer").expect("story");
        assert_eq!(title, "The Parrot and the Grocer");
        assert!(
            body.contains("A bald darvish walked into the shop"),
            "continuation past the page marker: {body}"
        );
        assert!(!body.contains("=== page"), "{body}");
        assert!(
            !body.lines().any(|line| line.trim() == "6"),
            "folio digit kept as prose: {body}"
        );
        assert!(!body.contains("Angel of Death"), "{body}");
        assert!(!body.contains("Solomon held"), "{body}");
    }

    #[test]
    fn a_short_final_line_is_a_paragraph_end() {
        // Wrapped typeset lines run to the measure (73–78 here); paragraph
        // final lines are short (35, 59). A full-width line ending in `.`
        // before a capitalized sentence is a wrap, not a break.
        let text = "=== page 1 ===\nThe Parrot and the Grocer\n\nA grocer owned a handsome green parrot who sang sweetly all day long in\nthe shop and spoke most eloquently with every customer who came in daily.\nHe kept careful watch over the little shop from dawn until lamps were lit\nat nightfall every day of the week.\nOne day a cat suddenly ran into the shop chasing a mouse straight through\nthe door and knocked the almond oil bottles from the shelf.\nThe grocer returned at noon to find the floor slippery with oil and the parrot\nperching guiltily in the corner beside the broken glass.\n";
        let (_, body) = story(text, "The Parrot and the Grocer").expect("story");
        assert!(
            body.contains("came in daily. He kept careful watch"),
            "full-width wrap kept as one paragraph: {body}"
        );
        assert!(
            body.contains("were lit at nightfall every day of the week.\n\n\nOne day a cat"),
            "short final line breaks: {body}"
        );
        assert!(
            body.contains("from the shelf.\n\n\nThe grocer returned"),
            "second short final line breaks: {body}"
        );
    }

    #[test]
    fn shape_cues_require_supported_shapes_and_surface_bindings() {
        use crate::model::{ShapeModel, ShapeProvenance, ShapeRecord};
        let mut model = ShapeModel::empty();
        let mut shape = ShapeRecord::new(
            "conditional",
            std::collections::BTreeMap::new(),
            serde_json::json!({"relation": "conditional"}),
            vec![
                ShapeProvenance {
                    source: "doc:one".to_string(),
                    source_hash: "h1".to_string(),
                    kind: "doc".to_string(),
                    locator: "line:1".to_string(),
                },
                ShapeProvenance {
                    source: "doc:two".to_string(),
                    source_hash: "h2".to_string(),
                    kind: "doc".to_string(),
                    locator: "line:2".to_string(),
                },
            ],
        );
        shape.id = shape.compute_id();
        let id = shape.id.clone();
        model.upsert(shape);
        model.add_surface_binding(&id, "conclusion", "then", "h1");
        assert_eq!(
            shape_cues(&model, "conditional"),
            vec![("conclusion".to_string(), "then".to_string())]
        );
        assert!(shape_cue_attested(
            &model,
            "conditional",
            "If it rains, then the street is wet"
        ));
        assert!(!shape_cue_attested(&model, "conditional", "It rains"));
    }
}
