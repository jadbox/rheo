//! The translator: a natural phrase to a clause sentence through a closed
//! lexicon. It is a separate stage on purpose — no string similarity, no
//! stemming, no embeddings. An unmapped phrase refuses by name.

/// The adapters a phrase may be translated for. The clause uses the source
/// language's idioms in its spans, so the language is an argument, not a
/// guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Rust,
    TypeScript,
    Python,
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

/// Split a literal list on `or` and on commas outside quotes, so `a, b, or c`
/// is three alternatives and `"a, b"` is one.
fn split_alternatives(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut quote: Option<char> = None;
    let mut start = 0usize;
    let mut at = 0usize;
    while at < text.len() {
        let ch = text[at..].chars().next().unwrap_or(' ');
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            }
            at += ch.len_utf8();
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
            at += ch.len_utf8();
            continue;
        }
        if ch == ',' {
            out.push(&text[start..at]);
            at += 1;
            start = at;
            continue;
        }
        if text[at..].starts_with(" or ") {
            out.push(&text[start..at]);
            at += 4;
            start = at;
            continue;
        }
        at += ch.len_utf8();
    }
    out.push(&text[start..]);
    out.into_iter()
        .map(str::trim)
        .filter(|piece| !piece.is_empty())
        .collect()
}
/// A declared predicate: the phrase cue, the method it names, and whether it
/// takes one argument. One table, one law.
const PREDICATES: [(&str, &str, bool); 4] = [
    (" is empty", "is_empty", false),
    (" starts with ", "starts_with", true),
    (" ends with ", "ends_with", true),
    (" contains ", "contains", true),
];
/// A literal alternative: a quoted string, a number, or a backticked
/// constant. A bare word is a predicate, not a literal.
fn literal(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches(',').trim();
    let fenced = text.starts_with('`') && text.ends_with('`') && text.len() >= 2;
    let inner = if fenced {
        &text[1..text.len() - 1]
    } else {
        text
    };
    let quote = char::from(34);
    let apostrophe = char::from(39);
    for mark in [quote, apostrophe] {
        if let Some(inside) = inner
            .strip_prefix(mark)
            .and_then(|rest| rest.strip_suffix(mark))
            && !inside.is_empty()
            && !inside.contains(mark)
        {
            return Some(inner.to_string());
        }
    }
    let number = inner.strip_prefix('-').unwrap_or(inner);
    let digits = !number.is_empty()
        && number.chars().all(|ch| ch.is_ascii_digit() || ch == '.')
        && number.chars().filter(|ch| *ch == '.').count() <= 1;
    if digits {
        return Some(inner.to_string());
    }
    // A fenced name is a constant; a bare word is a predicate.
    let name = fenced
        && !inner.is_empty()
        && inner
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
    name.then(|| inner.to_string())
}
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
const COUNT_CLASSES: [(&str, &str, bool); 5] = [
    ("words", "{owner}.split_whitespace()", true),
    ("lines", "{owner}.lines()", true),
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

/// A delimiter scan (`counts the D in S and returns the index of the last …`)
/// is the projector's scan law, not a count class: the phrase carries a second
/// clause, so the count table must not claim it.
/// Returns `true` when `text` contains " and returns the index of the last ".
fn is_scan_clause(text: &str) -> bool {
    text.contains(" and returns the index of the last ")
}

/// The two phrasings of a count: `counts the C in O` and
/// `returns the number of C in O`.
fn count_phrase(text: &str) -> Option<(&str, &str)> {
    if let Some(rest) = text.strip_prefix("counts the ") {
        return rest.split_once(" in ");
    }
    let rest = text.strip_prefix("returns the number of ")?;
    rest.split_once(" in ")
}

/// A filter condition stated as emptiness or presence of the element's noun:
/// `the key is not empty` over binder `pair` names `pair.key` and each
/// language's own predicate (`pair.key.length > 0`, `!pair.key.is_empty()`,
/// `pair.key`). One law, three spellings; a noun equal to the binder is the
/// element itself, and any other noun is the element's field.
/// Returns the value when `!(language == Language::Python)`, or `None` otherwise.
pub fn element_predicate(language: Language, condition: &str, binder: &str) -> Option<String> {
    let text = condition.trim().trim_end_matches('.').trim();
    let (subject, empty, negated) = [
        (" is not empty", true, true),
        (" is empty", true, false),
        (" is present", false, false),
        (" is absent", false, true),
    ]
    .iter()
    .find_map(|(suffix, empty, negated)| {
        text.strip_suffix(suffix)
            .map(|subject| (subject, *empty, *negated))
    })?;
    let subject = subject.trim().trim_start_matches("the ").trim();
    if subject.is_empty()
        || !subject
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == ' ')
    {
        return None;
    }
    let subject = subject.replace(' ', "_");
    let value = if subject == binder {
        binder.to_string()
    } else {
        format!("{binder}.{subject}")
    };
    // Python has no element-predicate row yet: the clause refuses by name
    // through the caller's `None`, never a guessed spelling.
    if language == Language::Python {
        return None;
    }
    Some(match (language, empty, negated) {
        (Language::TypeScript, true, false) => format!("{value}.length === 0"),
        (Language::TypeScript, true, true) => format!("{value}.length > 0"),
        (Language::TypeScript, false, false) => format!("{value} != null"),
        (Language::TypeScript, false, true) => format!("{value} == null"),
        (Language::Rust, true, false) => format!("{value}.is_empty()"),
        (Language::Rust, true, true) => format!("!{value}.is_empty()"),
        (Language::Rust, false, false) => format!("{value}.is_some()"),
        (Language::Rust, false, true) => format!("{value}.is_none()"),
        (Language::Python, _, _) => return None,
    })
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

/// The first-match predicate over an element name: even and odd use the value,
/// sign terms dereference the slice element.
fn term_predicate(term: &str, element: &str) -> Option<String> {
    match term.trim() {
        "even" => Some(format!("{element} % 2 == 0")),
        "odd" => Some(format!("{element} % 2 != 0")),
        "positive" => Some(format!("*{element} > 0")),
        "negative" => Some(format!("*{element} < 0")),
        _ => None,
    }
}

/// A phrase the translator recognised but could not map, or no phrase at all.
/// A recognised refusal must not be bypassed by the raw-sentence projector: it
/// is the translator stage's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranslateError {
    /// The sentence is not a declared phrase; another law may read it.
    NotAPhrase,
    /// A declared phrase whose term or class is not mapped.
    Refused(String),
}

impl std::fmt::Display for TranslateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAPhrase => write!(f, "not a declared phrase"),
            Self::Refused(reason) => write!(f, "{reason}"),
        }
    }
}

/// The marker a translator returns when no row matched. A NUL cannot occur in
/// a sentence, so it cannot collide with a user's input.
const NOT_A_PHRASE: &str = "\u{0}not a declared phrase";

pub fn translate(language: Language, text: &str) -> Result<String, TranslateError> {
    // The projector's own filter/map/reduce grammar may be written without
    // fences. The words that delimit each code part are fixed, so fencing is a
    // parse of the declared grammar, not a phrase table.
    if !text.contains('`')
        && let Some(sentence) = fence_declared(text)
    {
        return Ok(sentence);
    }
    // A count phrase names a class. An unknown class is the translator's
    // refusal in every language, including one with no count row of its own:
    // the raw projector would otherwise read the phrase as a value.
    if let Some((class, owner)) = count_phrase(text).filter(|_| !is_scan_clause(text)) {
        if !COUNT_CLASSES
            .iter()
            .any(|(name, _, _)| *name == class.trim())
        {
            return Err(TranslateError::Refused(format!(
                "an unmapped count class: {}",
                class.trim()
            )));
        }
        let owner = owner.trim().trim_matches('`').trim();
        if owner.is_empty()
            || !owner
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(TranslateError::Refused(format!(
                "the subject is not a name: {owner}"
            )));
        }
    }
    let mapped = match language {
        Language::Rust => translate_rust(text),
        Language::TypeScript => translate_ts(text),
        Language::Python => translate_py(text),
    };
    match mapped {
        Ok(sentence) => Ok(sentence),
        Err(reason) if reason == NOT_A_PHRASE => Err(TranslateError::NotAPhrase),
        Err(reason) => Err(TranslateError::Refused(reason)),
    }
}

/// A comparison phrase is the operator it names: `x is at least n` is
/// `x >= n`. The cue words are fixed, so this is a declared phrase rewrite,
/// not string similarity; the operands are kept verbatim.
pub fn comparatives(text: &str) -> String {
    const PHRASES: [(&str, &str); 6] = [
        (" is greater than or equal to ", " >= "),
        (" is less than or equal to ", " <= "),
        (" is at least ", " >= "),
        (" is at most ", " <= "),
        (" is more than ", " > "),
        (" is fewer than ", " < "),
    ];
    let mut out = text.to_string();
    for (phrase, operator) in PHRASES {
        out = out.replace(phrase, operator);
    }
    out.replace(" is less than ", " < ")
        .replace(" is equal to ", " == ")
        .replace(" is not equal to ", " != ")
}

/// `keeps each x in xs when c and maps each x to f and returns the sum of
/// them` -> the fenced sentence the projector reads. Each optional stage is
/// independent: filter+map+reduce, filter+map, filter+reduce, map+reduce, map.
fn fence_declared(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches('.').trim();
    let (binder, rest) = if let Some(rest) = text.strip_prefix("keeps each ") {
        rest.split_once(" in ")?
    } else {
        let rest = text.strip_prefix("maps each ")?;
        rest.split_once(" in ")?
    };
    let binder = binder.trim();
    // The rest begins at the collection: `<collection> when <condition>...` or
    // `<collection> to <value>...`.
    let fenced_set = |set: &str| format!("`{binder}` in `{set}`");
    let sentence = if let Some((collection, after)) = rest.split_once(" when ") {
        let set = fenced_set(collection.trim());
        // A filter followed by a join is a render: the join is its own stage.
        if let Some((condition, separator)) = after
            .split_once(", then joins the results with ")
            .or_else(|| after.split_once(" then joins the results with "))
            .or_else(|| after.split_once(" then joins with "))
        {
            return Some(format!(
                "keeps each {set} when `{}`, then joins the results with `{}`.",
                condition.trim(),
                separator.trim()
            ));
        }
        // The condition ends at the next declared stage, or the sentence does.
        let (condition, tail) = match after.split_once(" and maps each ") {
            Some((condition, tail)) => (condition.trim(), Some(tail)),
            None => match after.split_once(" and returns the ") {
                Some((condition, tail)) => {
                    return Some(format!(
                        "keeps each {set} when `{condition}` and returns the {tail}."
                    ));
                }
                None => (after.trim(), None),
            },
        };
        match tail {
            Some(tail) => {
                let (map_binder, tail) = tail.split_once(" to ")?;
                if map_binder.trim() != binder {
                    return None;
                }
                if let Some((value, separator)) = tail.split_once(" then joins the results with ") {
                    return Some(format!(
                        "keeps each {set} when `{condition}` and maps each `{binder}` to `{}`, then joins the results with `{}`.",
                        value.trim(),
                        separator.trim()
                    ));
                }
                match tail.split_once(" and returns the ") {
                    Some((value, op)) => format!(
                        "keeps each {set} when `{condition}` and maps each `{binder}` to `{}` and returns the {op}.",
                        value.trim()
                    ),
                    None => format!(
                        "keeps each {set} when `{condition}` and maps each `{binder}` to `{}`.",
                        tail.trim()
                    ),
                }
            }
            None => format!("keeps each {set} when `{condition}`."),
        }
    } else if let Some((collection, after)) = rest.split_once(" to ") {
        let set = fenced_set(collection.trim());
        // A map followed by a join is a render: the join clause is its own
        // stage, never part of the mapped value.
        if let Some((value, separator)) = after
            .split_once(" then joins the results with ")
            .or_else(|| after.split_once(", then joins the results with "))
            .or_else(|| after.split_once(" then joins with "))
        {
            return Some(format!(
                "maps each {set} to `{}`, then joins the results with `{}`.",
                value.trim(),
                separator.trim()
            ));
        }
        match after.split_once(" and returns the ") {
            Some((value, op)) => format!(
                "maps each {set} to `{}` and returns the {op}.",
                value.trim()
            ),
            None => format!("maps each {set} to `{}`.", after.trim()),
        }
    } else {
        return None;
    };
    let _ = sentence;
    Some(sentence)
}

/// A name: backticks stripped, alphanumeric or underscore only.
fn name_only(text: &str) -> Option<String> {
    let text = text.trim().trim_matches('`').trim();
    (!text.is_empty())
        .then_some(text)
        .filter(|text| {
            text.chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        })
        .map(str::to_string)
}


/// A plain English singular for a regular plural: `names` → `name`,
/// `bodies` → `body`, `classes` → `class`. The collection names one element
/// when the phrase joins it.
fn singular(word: &str) -> String {
    if let Some(stem) = word.strip_suffix("ies") {
        return format!("{stem}y");
    }
    for suffix in ["ses", "xes", "zes", "ches", "shes"] {
        if let Some(stem) = word.strip_suffix(suffix) {
            return format!("{stem}{}", &suffix[..suffix.len() - 2]);
        }
    }
    word.strip_suffix('s').unwrap_or(word).to_string()
}

/// A declared join separator, named by the phrase.
fn separator_value(text: &str) -> Option<&'static str> {
    match text.trim() {
        "a comma" | "a comma and a space" => Some("\", \""),
        "a space" => Some("\" \""),
        "a newline" | "a line break" => Some("\"\\n\""),
        "a semicolon" => Some("\"; \""),
        "an empty string" | "nothing" => Some("\"\""),
        _ => None,
    }
}

/// The TypeScript spellings of the same phrases. The phrase is the interface;
/// the method name is the adapter's. A phrase with no TypeScript spelling
/// refuses by name rather than emitting a Rust call.
/// `returns the average of `values`, or 0 when there are none`: a total
/// average. The bare average states no empty case and is not this row.
fn stated_average(text: &str) -> Option<String> {
    let rest = text.strip_prefix("returns the average of ")?;
    let (owner, rest) = rest.split_once(", or ")?;
    let owner = name_only(owner)?;
    let rest = rest.trim();
    let default = rest
        .strip_suffix(" when there are none")
        .or_else(|| rest.strip_suffix(" when there is none"))?
        .trim()
        .trim_matches('`')
        .trim();
    if default.is_empty()
        || !default
            .chars()
            .all(|ch| ch.is_ascii_digit() || ch == '.' || ch == '-')
    {
        return None;
    }
    Some(format!(
        "returns the average of `{owner}`, or `{default}` when there are none."
    ))
}

/// Python's translator rows: the count classes, spelled as Python
/// expressions over the owner name. Every other phrase is `NOT_A_PHRASE`
/// here — the shared projector reads it, as it does for the other
/// adapters' unlisted phrases. One table, three spellings: the mechanism
/// never changes per language, only the expression does.
fn translate_py(text: &str) -> Result<String, String> {
    let text = text.trim().trim_end_matches('.').trim();
    // A delimiter scan is one law (`spec::scan_clause`), not a bare count:
    // its phrase carries a second clause (`and returns the index …`).
    if is_scan_clause(text) {
        return Err(NOT_A_PHRASE.to_string());
    }
    if let Some((class, owner)) = count_phrase(text) {
        let owner = name_only(owner)
            .ok_or_else(|| format!("the subject is not a name: {}", owner.trim()))?;
        return match class.trim() {
            // Collection classes: the count of the converted value.
            "words" => Ok(format!("returns the count of `{owner}.split()`.")),
            "lines" => Ok(format!("returns the count of `{owner}.splitlines()`.")),
            // Single-expression classes: the filtered character count.
            "digits" => Ok(format!(
                "returns `len([c for c in {owner} if c.isdigit()])`."
            )),
            "letters" => Ok(format!(
                "returns `len([c for c in {owner} if c.isalpha()])`."
            )),
            "spaces" => Ok(format!(
                "returns `len([c for c in {owner} if c.isspace()])`."
            )),
            other => Err(format!("an unmapped count class: {other}")),
        };
    }
    Err(NOT_A_PHRASE.to_string())
}

pub fn translate_ts(text: &str) -> Result<String, String> {
    let text = text.trim().trim_end_matches('.').trim();
    if let Some(clause) = stated_average(text) {
        return Ok(clause);
    }
    // Language-neutral mechanism phrases: the clause names the mechanism, the
    // adapter spells the expression.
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
    const PREDICATES_TS: [(&str, &str, bool); 4] = [
        (" is empty", "{owner}.length === 0", false),
        (" starts with ", "{owner}.startsWith({arg})", true),
        (" ends with ", "{owner}.endsWith({arg})", true),
        (" contains ", "{owner}.includes({arg})", true),
    ];
    if let Some(owner) = text.strip_prefix("reverses ")
        && let Some(owner) = name_only(owner)
    {
        return Ok(format!("returns `[...{owner}].reverse().join(\"\")`."));
    }
    if let Some(rest) = text.strip_prefix("returns ")
        && let Some((owner, target)) = rest.split_once(" in ")
        && let Some(owner) = name_only(owner)
    {
        let method = match target.trim() {
            "lowercase" => Some("toLowerCase"),
            "uppercase" => Some("toUpperCase"),
            _ => None,
        };
        if let Some(method) = method {
            return Ok(format!("returns `{owner}.{method}()`."));
        }
    }
    if let Some(rest) = text.strip_prefix("returns the smallest and largest values in ")
        && let Some(owner) = name_only(rest)
    {
        // The clause carries this language's idioms, not Rust's: `*element`
        // and a tuple would be emitted verbatim and would not compile.
        let element = singular(&owner);
        return Ok(format!(
            "binds `let min` to `{owner}[0]`; binds `let max` to `{owner}[0]`; for each `{element}` in `{owner}` [when `{element} < min`, then sets `min` to `{element}`; when `{element} > max`, then sets `max` to `{element}`]; returns `[min, max]`."
        ));
    }
    if let Some(rest) = text.strip_prefix("returns the sum of the ")
        && let Some((term, owner)) = rest.split_once(" values in ")
        && let Some(owner) = name_only(owner)
    {
        let predicate = match term.trim() {
            "even" => "x % 2 == 0",
            "odd" => "x % 2 != 0",
            "positive" => "x > 0",
            "negative" => "x < 0",
            other => return Err(format!("an unmapped term: {other}")),
        };
        return Ok(format!(
            "keeps the `{owner}` when `{predicate}` and returns the sum of them."
        ));
    }
    if let Some(rest) = text.strip_prefix("returns the index of the first ")
        && let Some((term, rest)) = rest.split_once(" value in ")
        && let Some((collection, default)) = rest.split_once(", or ")
    {
        let collection = name_only(collection)
            .ok_or_else(|| format!("the collection is not a name: {collection}"))?;
        let element = singular(&collection);
        let predicate = term_predicate(term, &element)
            .ok_or_else(|| format!("an unmapped term: {}", term.trim()))?;
        let default = default
            .trim()
            .strip_suffix(" when there is none")
            .ok_or_else(|| format!("an unmapped phrase: {text}"))?
            .trim()
            .trim_matches('`');
        // TypeScript spells a predicate index as `findIndex`, whose empty
        // value is `-1`. Any other default has no adapter row and refuses;
        // the Rust `iter().enumerate()` / `Some(index)` spelling is not this
        // language's sentence.
        if default.parse::<i64>().is_ok() {
            let predicate = predicate.strip_prefix('*').unwrap_or(&predicate);
            return Ok(format!(
                "returns the index of the first `{element}` in `{collection}` when `{predicate}`, or `{default}` when there is none."
            ));
        }
        return Err(format!(
            "an index with the empty value `{default}` has no TypeScript shape; \
             a `findIndex` returns `-1`"
        ));
    }
    if let Some(rest) = text.strip_prefix("returns the first ")
        && let Some((term, rest)) = rest.split_once(" value in ")
        && let Some((collection, _default)) = rest.split_once(", or ")
    {
        let collection = name_only(collection)
            .ok_or_else(|| format!("the collection is not a name: {collection}"))?;
        let element = singular(&collection);
        let predicate = term_predicate(term, &element)
            .ok_or_else(|| format!("an unmapped term: {}", term.trim()))?;
        return Err(format!(
            "a first `{element}` in `{collection}` ({predicate}) has no TypeScript sentence yet; \
             a `find` expression is restated verbatim"
        ));
    }
    for (word, clause) in [("largest", "largest"), ("smallest", "smallest")] {
        if let Some(rest) = text.strip_prefix(&format!("returns the {word} value in "))
            && let Some(owner) = name_only(rest)
        {
            return Ok(format!("returns the {clause} of `{owner}`."));
        }
    }
    if let Some(rest) = text.strip_prefix("joins the ")
        && let Some((collection, separator)) = rest.split_once(" with ")
        && let Some(collection) = name_only(collection)
        && let Some(sep) = separator_value(separator)
    {
        let element = singular(&collection);
        return Ok(format!(
            "maps each `{element}` in `{collection}` to `{element}.clone()`, then joins the results with `{sep}`."
        ));
    }
    if let Some(singular) = text.strip_prefix("doubles every ")
        && let Some(singular) = name_only(singular)
    {
        let collection = plugin_api::plural(&singular);
        return Ok(format!(
            "maps each `{singular}` in `{collection}` to `{singular} * 2`."
        ));
    }
    // A count class names a collection, and TypeScript spells that collection
    // as a converted value: the reader reads `<collection>.length` as the
    // count of `<collection>`, so the clause reads back verbatim.
    if let Some((class, owner)) = count_phrase(text) {
        let owner = name_only(owner)
            .ok_or_else(|| format!("the subject is not a name: {}", owner.trim()))?;
        let collection = match class.trim() {
            "words" => format!("{owner}.trim().split(/\\s+/).filter(Boolean)"),
            "lines" => format!(
                "{owner}.split(/\\r?\\n/).filter((line, at, all) => at < all.length - 1 || line.length > 0)"
            ),
            "spaces" => format!("{owner}.split(\"\").filter((ch) => /\\s/.test(ch))"),
            "digits" => format!("{owner}.split(\"\").filter((ch) => /\\d/.test(ch))"),
            "letters" => format!("{owner}.split(\"\").filter((ch) => /\\p{{L}}/u.test(ch))"),
            other => return Err(format!("an unmapped count class: {other}")),
        };
        return Ok(format!("returns the count of `{collection}`."));
    }
    if let Some(rest) = text.strip_prefix("returns whether ") {
        for (cue, shape, takes_arg) in PREDICATES_TS {
            if takes_arg {
                if let Some((owner, argument)) = rest.split_once(cue)
                    && let (Some(owner), Some(argument)) = (name_only(owner), name_only(argument))
                {
                    let made = shape.replace("{owner}", &owner).replace("{arg}", &argument);
                    return Ok(format!("returns `{made}`."));
                }
            } else if let Some(owner) = rest.strip_suffix(cue)
                && let Some(owner) = name_only(owner)
            {
                return Ok(format!("returns `{}`.", shape.replace("{owner}", &owner)));
            }
        }
    }
    Err(NOT_A_PHRASE.to_string())
}

fn translate_rust(text: &str) -> Result<String, String> {
    let text = text.trim().trim_end_matches('.').trim();
    if let Some(clause) = stated_average(text) {
        return Ok(clause);
    }
    // `joins the names with a comma`: map the element's clone, then join.
    if let Some(rest) = text.strip_prefix("joins the ")
        && let Some((collection, separator)) = rest.split_once(" with ")
        && let Some(collection) = name_only(collection)
        && let Some(sep) = separator_value(separator)
    {
        let element = singular(&collection);
        return Ok(format!(
            "maps each `{element}` in `{collection}` to `{element}.clone()`, then joins the results with `{sep}`."
        ));
    }
    // `doubles every value`: a map over the element's regular plural.
    if let Some(singular) = text.strip_prefix("doubles every ")
        && let Some(singular) = name_only(singular)
    {
        let collection = plugin_api::plural(&singular);
        return Ok(format!(
            "maps each `{singular}` in `{collection}` to `{singular} * 2`."
        ));
    }
    // `returns the index of the first negative value in `values``: the same
    // first-match law, carrying the index instead of the value.
    if let Some(rest) = text.strip_prefix("returns the index of the first ")
        && let Some((term, rest)) = rest.split_once(" value in ")
        && let Some((collection, default)) = rest.split_once(", or ")
    {
        let collection = name_only(collection)
            .ok_or_else(|| format!("the collection is not a name: {collection}"))?;
        let element = singular(&collection);
        let predicate = term_predicate(term, &element)
            .ok_or_else(|| format!("an unmapped term: {}", term.trim()))?;
        let default = default
            .trim()
            .strip_suffix(" when there is none")
            .ok_or_else(|| format!("an unmapped phrase: {text}"))?
            .trim()
            .trim_matches('`');
        // A stated integer empty value is the neutral index row; `None` is
        // the Rust Option spelling.
        if default.parse::<i64>().is_ok() {
            let predicate = predicate.strip_prefix('*').unwrap_or(&predicate);
            return Ok(format!(
                "returns the index of the first `{element}` in `{collection}` when `{predicate}`, or `{default}` when there is none."
            ));
        }
        return Ok(format!(
            "for each `(index, {element})` in `{collection}.iter().enumerate()` [when `{predicate}`, then `return Some(index)`]; returns `{default}`."
        ));
    }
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
        let collection = collection.trim().trim_matches('`').trim();
        let default = default.trim_matches('`').trim();
        if collection.is_empty()
            || !collection
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!("the collection is not a name: {collection}"));
        }
        let element = singular(collection);
        let predicate = term_predicate(term, &element)
            .ok_or_else(|| format!("an unmapped term: {}", term.trim()))?;
        // The neutral clause names the element, not the adapter's reference
        // artifact: the Rust emitter binds the copied element, TypeScript its
        // own value.
        let predicate = predicate.strip_prefix('*').unwrap_or(&predicate);
        return Ok(format!(
            "returns the first `{element}` in `{collection}` when `{predicate}`, or `{default}` when there is none."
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
    // `returns the smallest and largest values in `xs``: one pass, two
    // accumulators. The empty case is not stated, so the clause starts from
    // the first element.
    if let Some(rest) = text.strip_prefix("returns the smallest and largest values in ")
        && let Some(owner) = name_only(rest)
    {
        let element = singular(&owner);
        return Ok(format!(
            "binds `mut min` to `{owner}[0]`; binds `mut max` to `{owner}[0]`; for each {element} in `{owner}` [when `*{element} < min`, then sets `min` to `*{element}`; when `*{element} > max`, then sets `max` to `*{element}`]; returns `(min, max)`."
        ));
    }
    // `returns the sum of the even values in `xs``: a filter then a sum.
    if let Some(rest) = text.strip_prefix("returns the sum of the ")
        && let Some((term, owner)) = rest.split_once(" values in ")
        && let Some(owner) = name_only(owner)
    {
        let predicate = match term.trim() {
            "even" => "x % 2 == 0",
            "odd" => "x % 2 != 0",
            "positive" => "x > 0",
            "negative" => "x < 0",
            other => return Err(format!("an unmapped term: {other}")),
        };
        return Ok(format!(
            "keeps the `{owner}` when `{predicate}` and returns the sum of them."
        ));
    }
    // `returns the largest value in `xs``: a reduction over the collection.
    // The value noun is the sentence's; the clause names the reduction.
    for (word, clause) in [("largest", "largest"), ("smallest", "smallest")] {
        if let Some(rest) = text.strip_prefix(&format!("returns the {word} value in "))
            && let Some(owner) = name_only(rest)
        {
            return Ok(format!("returns the {clause} of `{owner}`."));
        }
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
            // A reduction is the clause grammar's own sentence
            // (`returns the sum of `values``); the translator must not claim
            // it as an unmapped property.
            if matches!(
                property,
                "sum" | "product" | "largest" | "smallest" | "count"
            ) {
                return Err(NOT_A_PHRASE.to_string());
            }
            // An average is not a total function: refuse with the reason.
            if property == "average" {
                return Err(format!(
                    "an average of a possibly empty collection is not a total function; state the empty case for `{owner}`"
                ));
            }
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
    // An average is not a total function: the empty case has no value, and
    // the projector has no guarded division. Refuse with the reason instead
    // of emitting a division that panics on an empty collection.
    if let Some(owner) = text.strip_prefix("returns the average of ") {
        let owner = owner.trim().trim_matches(char::from(96)).trim();
        if !owner.is_empty() {
            return Err(format!(
                "an average of a possibly empty collection is not a total function; state the empty case for `{owner}`"
            ));
        }
    }

    // returns <owner> with the spaces trimmed: a trim and a fresh string.
    if let Some(rest) = text.strip_prefix("returns ")
        && let Some(owner) = rest
            .strip_suffix(" with the spaces trimmed")
            .or_else(|| rest.strip_suffix(" with the whitespace trimmed"))
    {
        let owner = owner.trim().trim_matches(char::from(96)).trim();
        if !owner.is_empty()
            && owner
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Ok(format!("returns `{owner}.trim().to_string()`."));
        }
    }
    // returns whether <owner> has any <class>: a quantifier over characters.
    if let Some(rest) = text.strip_prefix("returns whether ")
        && let Some((owner, class)) = rest.split_once(" has any ")
    {
        let owner = owner.trim().trim_matches(char::from(96)).trim();
        if !owner.is_empty()
            && owner
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            let predicate = match class.trim() {
                "digits" => "c.is_ascii_digit()",
                "letters" => "c.is_alphabetic()",
                "spaces" => "c.is_whitespace()",
                other => return Err(format!("an unmapped character class: {other}")),
            };
            return Ok(format!("returns `{owner}.chars().any(|c| {predicate})`."));
        }
    }

    // reverses <owner>: one character reversal.
    if let Some(owner) = text.strip_prefix("reverses ")
        && let Some(owner) = name_only(owner)
    {
        return Ok(format!(
            "returns `{owner}.chars().rev().collect::<String>()`."
        ));
    }
    // returns <owner> in lowercase / uppercase: the same conversion, phrased
    // as the returned state rather than the verb.
    if let Some(rest) = text.strip_prefix("returns ")
        && let Some((owner, target)) = rest.split_once(" in ")
        && let Some(owner) = name_only(owner)
    {
        let method = match target.trim() {
            "lowercase" => Some("to_lowercase"),
            "uppercase" => Some("to_uppercase"),
            _ => None,
        };
        if let Some(method) = method {
            return Ok(format!("returns `{owner}.{method}()`."));
        }
    }

    // turns <owner> into lowercase / uppercase: the case conversion a user
    // asks for, named by its target.
    if let Some(rest) = text.strip_prefix("turns ")
        && let Some((owner, target)) = rest.split_once(" into ")
    {
        let owner = owner.trim().trim_matches(char::from(96)).trim();
        if !owner.is_empty()
            && owner
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            let method = match target.trim() {
                "lowercase" => "to_lowercase",
                "uppercase" => "to_uppercase",
                other => return Err(format!("an unmapped conversion: {other}")),
            };
            return Ok(format!("returns `{owner}.{method}()`."));
        }
    }

    // returns how many <class> <owner> has: the count classes in the phrasing
    // a user writes. A collection class takes .count(); a filtered class is
    // already a count expression.
    if let Some(rest) = text.strip_prefix("returns how many ")
        && let Some((class, owner)) = rest.split_once(" ")
        && let Some(owner) = owner.trim().strip_suffix(" has").map(str::trim)
    {
        let owner = owner.trim_matches(char::from(96)).trim();
        if !owner.is_empty()
            && owner
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            let class = class.trim();
            if let Some((_, shape, collection)) =
                COUNT_CLASSES.iter().find(|(name, _, _)| *name == class)
            {
                let made = shape.replace("{owner}", owner);
                let made = if *collection {
                    format!("{made}.count()")
                } else {
                    made
                };
                return Ok(format!("returns `{made}`."));
            }
            return Err(format!("an unmapped count class: {class}"));
        }
    }

    // counts the <class> in <owner>: the same classes, as a reduction.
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
    // `returns whether `text` starts with `prefix``: a declared
    // predicate over a name, with an optional argument name.
    if let Some(rest) = text.strip_prefix("returns whether ") {
        let name = |text: &str| -> Option<String> {
            let text = text.trim().trim_matches('`').trim();
            (!text.is_empty())
                .then_some(text)
                .filter(|text| {
                    text.chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                })
                .map(str::to_string)
        };
        for (cue, method, takes_arg) in PREDICATES {
            if takes_arg {
                if let Some((owner, argument)) = rest.split_once(cue)
                    && let (Some(owner), Some(argument)) = (name(owner), name(argument))
                {
                    return Ok(format!("returns `{owner}.{method}({argument})`."));
                }
            } else if let Some(owner) = rest.strip_suffix(cue)
                && let Some(owner) = name(owner)
            {
                return Ok(format!("returns `{owner}.{method}()`."));
            }
        }
    }

    // `returns whether `raw` is "yes" or "on"`: a disjunction of literals.
    // Each alternative must be a literal (a quoted string, a number, or a
    // backticked constant); a bare word is a predicate, not a literal, so
    // `returns whether `name` is empty` is not this law.
    if let Some(rest) = text.strip_prefix("returns whether ")
        && let Some((owner, alternatives)) = rest.split_once(" is ")
    {
        let owner = owner.trim().trim_matches('`').trim();
        if !owner.is_empty()
            && owner
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            let mut literals = Vec::new();
            let mut valid = true;
            for piece in split_alternatives(alternatives) {
                match literal(piece) {
                    Some(value) => literals.push(value),
                    None => {
                        valid = false;
                        break;
                    }
                }
            }
            if valid && !literals.is_empty() {
                let comparisons: Vec<String> = literals
                    .iter()
                    .map(|value| format!("{owner} == {value}"))
                    .collect();
                return Ok(format!("returns `{}`.", comparisons.join(" || ")));
            }
        }
    }

    // `skips the leading spaces in `text``: the loop that stops at the
    // first non-space. Prose names no variable, so the law declares one; the
    // clause is the reader's own structural while, and it compiles.
    if let Some(owner) = text
        .strip_prefix("skips the leading spaces in ")
        .or_else(|| text.strip_prefix("skips the leading whitespace in "))
    {
        let owner = owner.trim().trim_matches('`').trim();
        if owner.is_empty()
            || !owner
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(format!("the subject is not a name: {owner}"));
        }
        return Ok(format!(
            "binds `mut index` to `0`; while `index < {owner}.len()` [when `!{owner}.as_bytes()[index].is_ascii_whitespace()` [then `break`]; sets `index` to `index + 1`]; returns `index`."
        ));
    }

    // A declared call template: the phrase names an expression over its
    // placeholders. A phrase with no template refuses by name.
    if let Some(expression) = call_phrase(text) {
        return Ok(format!("returns `{expression}`."));
    }
    Err(NOT_A_PHRASE.to_string())
}

#[cfg(test)]
mod fence_tests {
    use super::{Language, translate};

    #[test]
    fn a_declared_mechanism_without_fences_gets_its_code_parts_fenced() {
        let sentence = translate(
            Language::TypeScript,
            "keeps each expense in expenses when expense.amount > 0 and maps each expense to expense.amount and returns the sum of them",
        )
        .expect("fence");
        assert_eq!(
            sentence,
            "keeps each `expense` in `expenses` when `expense.amount > 0` and maps each `expense` to `expense.amount` and returns the sum of them."
        );
    }

    #[test]
    fn each_optional_stage_is_its_own_sentence() {
        for (text, want) in [
            (
                "keeps each value in values when value > 2",
                "keeps each `value` in `values` when `value > 2`.",
            ),
            (
                "maps each value in values to value * 2",
                "maps each `value` in `values` to `value * 2`.",
            ),
            (
                "maps each value in values to value * 2 and returns the sum of them",
                "maps each `value` in `values` to `value * 2` and returns the sum of them.",
            ),
        ] {
            assert_eq!(translate(Language::Rust, text).expect(text), want);
        }
    }
}

#[cfg(test)]
mod comparative_tests {
    use super::comparatives;

    #[test]
    fn a_comparison_phrase_is_its_operator() {
        assert_eq!(
            comparatives("keeps each x in xs when x is at least n"),
            "keeps each x in xs when x >= n"
        );
        assert_eq!(
            comparatives("keeps each x in xs when x is fewer than n"),
            "keeps each x in xs when x < n"
        );
        // An operator already written is left alone.
        assert_eq!(
            comparatives("keeps each x in xs when x >= n"),
            "keeps each x in xs when x >= n"
        );
    }
}

#[cfg(test)]
mod naming_generated {
    use super::is_scan_clause;

    /// Generated from the doc's literal and gated by the starts-with mutant:
    /// the doc names the phrase, the body tests containment.
    #[test]
    fn is_scan_clause_states_its_contract() {
        assert_eq!(is_scan_clause(" and returns the index of the last "), true);
        assert_eq!(is_scan_clause("x and returns the index of the last "), true);
        assert_eq!(is_scan_clause(" and returns the index of the last x"), true);
        assert_eq!(is_scan_clause("counts the fence"), false);
    }
}
