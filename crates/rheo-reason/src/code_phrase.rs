//! The translator: a natural phrase to a clause sentence through a closed
//! lexicon. It is a separate stage on purpose — no string similarity, no
//! stemming, no embeddings. An unmapped phrase refuses by name.

/// The adapters a phrase may be translated for. The clause uses the source
/// language's idioms in its spans, so the language is an argument, not a
/// guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Rust,
}

/// A declared call template: a phrase pattern and the expression it names.
/// A `{name}` word matches one name (backticked or bare); the literal words
/// between placeholders must match exactly. One table, one matcher.
const CALLS: [(&str, &str); 2] = [
    ("repeats {text} {times} times", "{text}.repeat({times})"),
    (
        "clamps {value} between {lo} and {hi}",
        "{value}.max({lo}).min({hi})",
    ),
];

/// The first call template the phrase matches, with its placeholders filled.
fn call_phrase(text: &str) -> Option<String> {
    for (pattern, shape) in CALLS {
        if let Some(captures) = match_template(pattern, text) {
            let mut made = shape.to_string();
            for (name, value) in captures {
                made = made.replace(&format!("{{{name}}}"), &value);
            }
            return Some(made);
        }
    }
    None
}

/// Match one phrase against a pattern word by word. A placeholder captures a
/// single name; a literal word must be equal.
fn match_template(pattern: &str, text: &str) -> Option<Vec<(String, String)>> {
    let pattern_words: Vec<&str> = pattern.split_whitespace().collect();
    let text_words: Vec<&str> = text.split_whitespace().collect();
    if pattern_words.len() != text_words.len() {
        return None;
    }
    let mut captures = Vec::new();
    for (expected, seen) in pattern_words.iter().zip(&text_words) {
        if let Some(name) = expected
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'))
        {
            let value = seen.trim().trim_matches('`').trim();
            if value.is_empty()
                || !value
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
            {
                return None;
            }
            captures.push((name.to_string(), value.to_string()));
        } else if expected != seen {
            return None;
        }
    }
    Some(captures)
}

/// A declared count class: the phrase, the expression it counts over, and
/// whether the count is the reader's reduction clause (a collection) or a
/// single expression (a filtered character class).
const COUNT_CLASSES: [(&str, &str, bool); 4] = [
    ("words", "{owner}.split_whitespace()", true),
    (
        "digits",
        "{owner}.chars().filter(|c| c.is_ascii_digit()).count()",
        false,
    ),
    (
        "letters",
        "{owner}.chars().filter(|c| c.is_alphabetic()).count()",
        false,
    ),
    (
        "spaces",
        "{owner}.chars().filter(|c| c.is_whitespace()).count()",
        false,
    ),
];

/// The two phrasings of a count: `counts the C in O` and
/// `returns the number of C in O`.
fn count_phrase(text: &str) -> Option<(&str, &str)> {
    if let Some(rest) = text.strip_prefix("counts the ") {
        return rest.split_once(" in ");
    }
    let rest = text.strip_prefix("returns the number of ")?;
    rest.split_once(" in ")
}

/// A declared property of a value: the phrase and the expression it names.
/// One table, one law: the phrase names an expression over the owner, not a
/// case. A property outside the table refuses by name.
const PROPERTIES: [(&str, &str); 4] = [
    ("length", "{owner}.len()"),
    ("name", "{owner}.name.clone()"),
    ("first word", "{owner}.split_whitespace().next().unwrap()"),
    ("last word", "{owner}.split_whitespace().last().unwrap()"),
];

/// The closed lexicon: a natural phrase and the predicate it names.
const TERMS: [(&str, &str); 2] = [("even", "x % 2 == 0"), ("odd", "x % 2 != 0")];

pub fn translate(language: Language, text: &str) -> Result<String, String> {
    match language {
        Language::Rust => translate_rust(text),
    }
}

fn translate_rust(text: &str) -> Result<String, String> {
    let text = text.trim().trim_end_matches('.').trim();
    // `returns the first even value in `xs`, or `None` when there is none`
    if let Some(rest) = text.strip_prefix("returns the first ")
        && let Some((term, rest)) = rest.split_once(" value in ")
    {
        let (collection, default) = rest
            .split_once(", or ")
            .ok_or_else(|| format!("an unmapped phrase: {text}"))?;
        // The phrase has the first-value shape; a term outside the table
        // refuses by name.
        let default = default
            .trim()
            .strip_suffix(" when there is none")
            .ok_or_else(|| format!("an unmapped phrase: {text}"))?
            .trim();
        let predicate = TERMS
            .iter()
            .find(|(word, _)| *word == term.trim())
            .map(|(_, predicate)| *predicate)
            .ok_or_else(|| format!("an unmapped term: {}", term.trim()))?;
        let collection = collection.trim().trim_matches('`').trim();
        let default = default.trim_matches('`').trim();
        if collection.is_empty()
            || !collection
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!("the collection is not a name: {collection}"));
        }
        return Ok(format!(
            "for each `x` in `{collection}` [when `{predicate}`, then `return Some(*x)`]; returns `{default}`."
        ));
    }
    // `keeps only the positive values` is the filter mechanism's natural
    // phrase: a declared sign and the collection's name.
    if let Some(rest) = text.strip_prefix("keeps only the ") {
        let (term, collection) = rest
            .split_once(' ')
            .ok_or_else(|| format!("an unmapped phrase: {text}"))?;
        let predicate = match term.trim() {
            "positive" => "x > 0",
            "negative" => "x < 0",
            other => return Err(format!("an unmapped term: {other}")),
        };
        let collection = collection.trim().trim_matches('`').trim();
        if collection.is_empty()
            || !collection
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!("the collection is not a name: {collection}"));
        }
        return Ok(format!("keeps the `{collection}` when `{predicate}`."));
    }
    // `returns the <property> of `owner``: the property table names the
    // expression. A property outside the table refuses by name.
    if let Some(rest) = text.strip_prefix("returns the ")
        && let Some((property, owner)) = rest.split_once(" of ")
    {
        let owner = owner.trim().trim_matches('`').trim();
        // The law claims only a single name; a phrase whose owner is not a
        // name (`the number of words in text`) belongs to a later law.
        if !owner.is_empty()
            && owner
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            let property = property.trim();
            return match PROPERTIES.iter().find(|(phrase, _)| *phrase == property) {
                Some((_, shape)) => Ok(format!("returns `{}`.", shape.replace("{owner}", owner))),
                None => Err(format!("an unmapped property: {property}")),
            };
        }
    }
    // `tells whether `xs` is empty` is the one emptiness predicate.
    if let Some(slot) = text.strip_prefix("tells whether ") {
        let slot = slot
            .trim()
            .strip_suffix(" is empty")
            .ok_or_else(|| format!("an unmapped phrase: {text}"))?
            .trim()
            .trim_matches('`')
            .trim();
        if slot.is_empty()
            || !slot
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!("the subject is not a name: {slot}"));
        }
        return Ok(format!("returns `{slot}.is_empty()`."));
    }
    // `counts the <class> in `text``, or `returns the number of <class>
    // in `text``: one count-class table, one law.
    if let Some((class, owner)) = count_phrase(text) {
        let owner = owner.trim().trim_matches('`').trim();
        if owner.is_empty()
            || !owner
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!("the subject is not a name: {owner}"));
        }
        let class = class.trim();
        return match COUNT_CLASSES.iter().find(|(name, _, _)| *name == class) {
            Some((_, shape, true)) => Ok(format!(
                "returns the count of `{}`.",
                shape.replace("{owner}", owner)
            )),
            Some((_, shape, false)) => {
                Ok(format!("returns `{}`.", shape.replace("{owner}", owner)))
            }
            None => Err(format!("an unmapped count class: {class}")),
        };
    }
    // `adds up the values` is the sum mechanism's natural phrase.
    if let Some(collection) = text.strip_prefix("adds up the ") {
        let collection = collection.trim().trim_matches('`').trim();
        if collection.is_empty()
            || !collection
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!("the collection is not a name: {collection}"));
        }
        return Ok(format!("returns the sum of `{collection}`."));
    }
    // A declared call template: the phrase names an expression over its
    // placeholders. A phrase with no template refuses by name.
    if let Some(expression) = call_phrase(text) {
        return Ok(format!("returns `{expression}`."));
    }
    Err(format!("an unmapped phrase: {text}"))
}
