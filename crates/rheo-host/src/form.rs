//! Retrieve a form the source attests: `tell me a Rumi poem` returns a poem or
//! story from the book, the way `make a web server` returns a program from a
//! programming book. Retrieval, not generation — the source already holds the
//! form, so the answer is quoted and labelled by the form the book attests.

/// Whether a request asks to retrieve a form (a poem, story, fable, quote).
pub fn recognizes(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    ["tell me a ", "tell me the ", "give me a ", "show me a ", "provide a ", "recite ", "write a "]
        .iter()
        .any(|cue| lower.contains(cue))
        && ["poem", "story", "fable", "quote", "parable", "verse"]
            .iter()
            .any(|form| lower.contains(form))
}

/// The story titles of a source: Title Case headings, the book's own form. A
/// significant word is capitalized; a small word (article, preposition,
/// conjunction) may be lowercase in the middle of the title.
pub fn story_titles(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| is_title(line))
        .map(str::to_string)
        .collect()
}

/// Story titles from the book's own table of contents (`Title, page`). This is
/// the book's index of its stories, so it is authoritative over a Title Case
/// scan, which also matches front-matter headings.
pub fn toc_titles(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter_map(|line| {
            let (title, page) = line.rsplit_once(',')?;
            let title = title.trim();
            let page = page.trim();
            if !page.is_empty() && page.chars().all(|ch| ch.is_ascii_digit()) && is_title(title) {
                Some(title.to_string())
            } else {
                None
            }
        })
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
        "the" | "and" | "of" | "a" | "an" | "in" | "on" | "with" | "to" | "for" | "his" | "her"
            | "by" | "at" | "or" | "who" | "which" | "that" | "is" | "was"
    )
}

/// The story `title` and its body, up to the next title or a page marker.
pub fn story(text: &str, title: &str) -> Option<(String, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|line| line.trim() == title)?;
    let mut body = Vec::new();
    for line in &lines[start + 1..] {
        let trimmed = line.trim();
        if is_title(trimmed)
            || trimmed.starts_with("=== page ")
            || (!trimmed.is_empty() && trimmed.chars().all(|ch| ch.is_ascii_digit()))
        {
            break;
        }
        body.push(*line);
    }
    // Trim the PDF drop-cap and trailing blank lines.
    let body = body
        .into_iter()
        .skip_while(|line| line.trim().is_empty())
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    Some((title.to_string(), body))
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

    #[test]
    fn recognizes_a_form_request() {
        assert!(recognizes("tell me a Rumi poem"));
        assert!(recognizes("give me a Rumi story"));
        assert!(!recognizes("who was possessed?"));
        assert!(!recognizes("make a web server in Rust"));
    }

    #[test]
    fn finds_story_titles() {
        let titles = story_titles(RUMI);
        assert_eq!(
            titles,
            vec!["The Zoroastrian and the Moslem".to_string(), "True Servitude".to_string()]
        );
    }

    #[test]
    fn reads_toc_titles() {
        let toc = "Introduction, 1\nThe Parrot and the Grocer, 6\nMerchant and Parrot, 10\n";
        assert_eq!(
            toc_titles(toc),
            vec![
                "The Parrot and the Grocer".to_string(),
                "Merchant and Parrot".to_string()
            ]
        );
    }

    #[test]
    fn extracts_a_story_body() {
        let (title, body) = story(RUMI, "The Zoroastrian and the Moslem").expect("story");
        assert_eq!(title, "The Zoroastrian and the Moslem");
        assert!(body.contains("wo men had been friends since childhood"), "{body}");
        assert!(!body.contains("True Servitude"), "{body}");
    }
}
