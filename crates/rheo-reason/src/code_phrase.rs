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
        if owner.is_empty()
            || !owner
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!("the subject is not a name: {owner}"));
        }
        let property = property.trim();
        return match PROPERTIES.iter().find(|(phrase, _)| *phrase == property) {
            Some((_, shape)) => Ok(format!("returns `{}`.", shape.replace("{owner}", owner))),
            None => Err(format!("an unmapped property: {property}")),
        };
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
    // `counts the words in `text`` is the count mechanism's natural phrase.
    if let Some(text_name) = text.strip_prefix("counts the words in ") {
        let text_name = text_name.trim().trim_matches('`').trim();
        if text_name.is_empty()
            || !text_name
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!("the collection is not a name: {text_name}"));
        }
        return Ok(format!(
            "returns the count of `{text_name}.split_whitespace()`."
        ));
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
    Err(format!("an unmapped phrase: {text}"))
}
