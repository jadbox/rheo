//! Numeric consistency over prose.
//!
//! Two sentence shapes do all the work: a **part** states a quantity that
//! accrues ("phase two takes 6 weeks"), and a **bound** limits the total ("the
//! project ships in 12 weeks"). Parts in one dimension are converted to the
//! bound's unit and summed; if the sum exceeds the bound, the document
//! contradicts itself and the sentences that carry the numbers are the
//! conflict.
//!
//! Reading is one forward pass over a sentence. A verb sets the role of the
//! numbers that follow it, a run of numbers separated by commas or `and`
//! shares one unit and sums, and a unit ends the run. That is the whole
//! grammar; everything it cannot place is counted as skipped rather than
//! guessed:
//!
//! - a number with no dimension (`3 apples`) is not a quantity;
//! - a lower bound (`at least 12 weeks`) cannot be overrun, so it is not a bound;
//! - a hedged part (`about 5 weeks`) has no exact value, so it is not summed;
//! - two upper bounds in one dimension leave the parts unattributable, and the
//!   audit says so instead of assigning them to both.
//!
//! Three clause forms are read:
//!
//! - **accrual / bound**: a role verb plus a physical quantity (`takes 5 weeks`,
//!   `ships in 12 weeks`); parts in one dimension sum against the bound.
//! - **count assertion**: an integer and a plural kind (`201 binaries`,
//!   `the bundle has 201 binaries`); the declared subject is carried with the
//!   claim.
//! - **ratio**: `n/m` or `n of m` and an optional kind (`30/30 exact`,
//!   `1 of 10 quantities`); it is a fraction, not a count.
//!
//! Count and ratio claims are compared only when they share a subject, a unit
//! kind, a role, and a section. A different value for the same subject in one
//! scope is a contradiction; the same pair across sections is a state change,
//! not a contradiction. A range (`1–2 hours`) and an open bound (`70+`) have no
//! exact value and refuse.

use rheo_math::exact::{Exact, format_exact};
use rheo_math::units::{self, Dimension};

const ACCRUAL: &[&str] = &[
    "take", "requir", "need", "last", "spend", "cost", "use", "consum",
];
const DEADLINE: &[&str] = &[
    "ship", "deliver", "complet", "finish", "deadline", "due", "launch", "releas", "budget", "cap",
    "limit",
];
const HEDGE: &[&str] = &[
    "about",
    "approximately",
    "roughly",
    "around",
    "nearly",
    "almost",
];
const LOWER: &[&str] = &["least", "minimum", "earlier", "fewer"];

/// A verb that asserts a value (`the release has 3 binaries`, `the suite is
/// 807 tests`). It sets the subject but never opens an accrual run.
const DECLARATIVE: &[&str] = &[
    "is",
    "are",
    "was",
    "were",
    "has",
    "have",
    "had",
    "contains",
    "contain",
    "includes",
    "include",
    "holds",
    "hold",
    "reports",
    "report",
    "totals",
    "total",
    "comprises",
    "comprise",
    "counts",
    "count",
    "remains",
    "remain",
];

/// A cue that the value is not exact. A range, an open bound, or a hedge has
/// no single value, so it refuses rather than joining a comparison.
const INEXACT: &[&str] = &[
    "up",
    "most",
    "more",
    "less",
    "fewer",
    "over",
    "under",
    "some",
    "several",
    "many",
    "about",
    "approximately",
    "roughly",
    "around",
    "nearly",
    "almost",
];

/// A cue that the sentence reports another state, so two values are a
/// revision, not a contradiction.
const STATE: &[&str] = &[
    "before",
    "after",
    "previously",
    "formerly",
    "earlier",
    "later",
    "now",
    "currently",
    "revised",
    "updated",
    "was",
    "were",
    "used",
];

const PREPOSITIONS: &[&str] = &[
    "of", "to", "in", "on", "at", "by", "for", "from", "with", "without", "into", "onto", "over",
    "under", "about", "across", "within", "per", "as", "via", "through", "between", "among",
];

/// Function words that cannot head a subject or name a counted kind.
const STOP: &[&str] = &[
    "a", "an", "the", "this", "that", "these", "those", "it", "its", "they", "them", "their",
    "there", "we", "our", "you", "your", "he", "him", "his", "she", "her", "i", "me", "my", "us",
    "is", "are", "was", "were", "be", "been", "being", "has", "have", "had", "do", "does", "did",
    "done", "can", "could", "should", "would", "will", "shall", "may", "might", "must", "and",
    "or", "but", "nor", "so", "if", "then", "than", "as", "of", "to", "in", "on", "at", "by",
    "for", "with", "without", "from", "into", "onto", "over", "under", "about", "across", "within",
    "per", "not", "no", "yes", "all", "any", "some", "each", "every", "both", "either", "neither",
    "more", "most", "less", "least", "fewer", "many", "much", "such", "only", "also", "still",
    "now", "just", "very", "too", "again", "here", "when", "where", "which", "who", "whom",
    "whose", "what", "why", "how", "one", "two", "three", "four", "five", "six", "seven", "eight",
    "nine", "ten",
];

const NUMBERS: &[(&str, i64)] = &[
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("seven", 7),
    ("eight", 8),
    ("nine", 9),
    ("ten", 10),
    ("eleven", 11),
    ("twelve", 12),
    ("thirteen", 13),
    ("fourteen", 14),
    ("fifteen", 15),
    ("sixteen", 16),
    ("seventeen", 17),
    ("eighteen", 18),
    ("nineteen", 19),
    ("twenty", 20),
    ("thirty", 30),
    ("forty", 40),
    ("fifty", 50),
    ("sixty", 60),
    ("seventy", 70),
    ("eighty", 80),
    ("ninety", 90),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A quantity that adds to the total.
    Part,
    /// A limit the total must not exceed.
    Bound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    pub section: String,
    pub sentence: String,
    /// The source line the sentence begins on.
    pub line: usize,
    pub unit: String,
    pub dimension: Dimension,
    pub value: Exact,
    pub role: Role,
    /// The noun phrase the clause attributes the value to, when the sentence
    /// states one. A claim without a subject is read but never compared.
    pub subject: Option<String>,
    /// A fraction (`n/m`, `n of m`), not a count of the subject.
    pub ratio: bool,
    /// An assertion of a value, as opposed to an accrual that joins a sum.
    pub declared: bool,
}

/// A cited sentence: the line it begins on and the sentence itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub sentence: String,
}

/// Two assertions of one quantity for one subject that cannot both hold.
///
/// The overrun variant carries this proof so a reader that already matches the
/// three declared finding kinds keeps compiling; a sum overrun never sets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disagreement {
    pub subject: String,
    pub unit: String,
    pub low: Span,
    pub high: Span,
}

impl Claim {
    pub fn value_text(&self) -> String {
        format_exact(&self.value)
    }
}

/// One sentence whose removal brings the total back under the bound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cut {
    pub section: String,
    pub sentence: String,
    pub remaining: Exact,
}

impl Cut {
    pub fn remaining_text(&self) -> String {
        format_exact(&self.remaining)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overrun {
    pub unit: String,
    pub total: Exact,
    pub limit: Exact,
    /// Indices into `Audit::claims`; the parts and the bound that conflict.
    pub parts: Vec<usize>,
    pub bound: usize,
    pub cuts: Vec<Cut>,
    /// The subject both sides attribute the value to, when there is one.
    pub subject: Option<String>,
    /// The pair proof when this is a disagreement, not a sum overrun.
    pub disagreement: Option<Disagreement>,
}

impl Overrun {
    pub fn total_text(&self) -> String {
        format_exact(&self.total)
    }

    pub fn limit_text(&self) -> String {
        format_exact(&self.limit)
    }

    /// The conflicting sentences, each once, parts first.
    pub fn conflict<'a>(&self, claims: &'a [Claim]) -> Vec<&'a Claim> {
        let mut seen: Vec<&str> = Vec::new();
        let mut out = Vec::new();
        for &index in self.parts.iter().chain(std::iter::once(&self.bound)) {
            let claim = &claims[index];
            if seen.contains(&claim.sentence.as_str()) {
                continue;
            }
            seen.push(&claim.sentence);
            out.push(claim);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// The parts sum past the one bound that governs them.
    Overrun(Overrun),
    /// More than one upper bound in one dimension: the parts cannot be assigned.
    Unattributed { unit: String, bounds: Vec<usize> },
    /// Two adjacent quantities joined by `+`, `plus`, or `and` have incompatible dimensions.
    DimensionError {
        section: String,
        sentence: String,
        left_unit: String,
        left_dimension: Dimension,
        right_unit: String,
        right_dimension: Dimension,
    },
}

#[derive(Debug, Clone, Default)]
pub struct Audit {
    pub sections: usize,
    pub claims: Vec<Claim>,
    /// Dimensioned numbers the audit could not place.
    pub skipped: usize,
    pub findings: Vec<Finding>,
}

impl Audit {
    pub fn clean(&self) -> bool {
        self.findings.is_empty()
    }

    /// A real overrun or dimension error, as opposed to an unattributed bound.
    /// Returns `true` when `self.findings.iter().any(|finding| { matches!( finding, Finding::Overrun(_) | Finding::DimensionError { .. } ) })`.
    pub fn contradicts(&self) -> bool {
        self.findings.iter().any(|finding| {
            matches!(
                finding,
                Finding::Overrun(_) | Finding::DimensionError { .. }
            )
        })
    }

    pub fn render(&self) -> String {
        let mut out = format!(
            "checked {} quantities, skipped {} across {} sections\n",
            self.claims.len(),
            self.skipped,
            self.sections
        );
        if self.clean() {
            out.push_str("no numeric contradiction\n");
            return out;
        }
        let mut sections: Vec<&str> = Vec::new();
        for finding in &self.findings {
            match finding {
                Finding::Unattributed { unit, bounds } => {
                    out.push_str(&format!(
                        "cannot attribute: {} upper bounds in {} (",
                        bounds.len(),
                        unit
                    ));
                    let names: Vec<String> = bounds
                        .iter()
                        .map(|index| format!("§{}", self.claims[*index].section))
                        .collect();
                    out.push_str(&names.join(", "));
                    out.push_str(")\n");
                }
                Finding::DimensionError {
                    section,
                    sentence,
                    left_unit,
                    left_dimension,
                    right_unit,
                    right_dimension,
                } => {
                    out.push_str(&format!(
                        "dimension error: cannot add {left_unit} ({left_dimension:?}) and {right_unit} ({right_dimension:?})\n"
                    ));
                    out.push_str(&format!("  §{section:<20} {sentence}\n"));
                    if !sections.contains(&section.as_str()) {
                        sections.push(section);
                    }
                }
                Finding::Overrun(overrun) => {
                    if let (Some(pair), Some(&high)) =
                        (&overrun.disagreement, overrun.parts.first())
                    {
                        out.push_str(&format!(
                            "disagreement: `{}` states {} {} and {} {}\n",
                            pair.subject,
                            overrun.limit_text(),
                            pair.unit,
                            overrun.total_text(),
                            pair.unit
                        ));
                        for index in [overrun.bound, high] {
                            let claim = &self.claims[index];
                            out.push_str(&format!(
                                "  §{:<20} line {}: {}\n",
                                claim.section, claim.line, claim.sentence
                            ));
                            if !sections.contains(&claim.section.as_str()) {
                                sections.push(&claim.section);
                            }
                        }
                        continue;
                    }
                    let subject = overrun
                        .subject
                        .as_ref()
                        .map(|subject| format!(" for `{subject}`"))
                        .unwrap_or_default();
                    out.push_str(&format!(
                        "contradiction: {} {} exceeds {} {}{subject}\n",
                        overrun.total_text(),
                        overrun.unit,
                        overrun.limit_text(),
                        overrun.unit
                    ));
                    for claim in overrun.conflict(&self.claims) {
                        out.push_str(&format!("  §{:<20} {}\n", claim.section, claim.sentence));
                        if !sections.contains(&claim.section.as_str()) {
                            sections.push(&claim.section);
                        }
                    }
                    if overrun.cuts.is_empty() {
                        out.push_str(
                            "cut: no sentence removal fixes it; revise a quantity instead\n",
                        );
                    }
                    for cut in &overrun.cuts {
                        out.push_str(&format!(
                            "cut: §{} — removing \"{}\" leaves {} {}\n",
                            cut.section,
                            cut.sentence,
                            format_exact(&cut.remaining),
                            overrun.unit
                        ));
                    }
                }
            }
        }
        if !sections.is_empty() {
            out.push_str(&format!("sections to revise: {}\n", sections.join(", ")));
        }
        out
    }
}

/// Read a document's numeric claims and report the ones that cannot all hold.
pub fn audit(text: &str) -> Audit {
    let mut found = Audit::default();
    for (section, body) in sections(text) {
        found.sections += 1;
        for (sentence, line) in sentences(&body) {
            if !looks_like_prose(&sentence) {
                continue;
            }
            let words = tokens(&sentence);
            let lower = bound_is_lower(&words);
            let (claims, skipped, dim_errors) = read(&words, &sentence, &section, line, lower);
            found.claims.extend(claims);
            found.skipped += skipped;
            found.findings.extend(dim_errors);
        }
    }
    found.findings.extend(findings(&found.claims));
    found.findings.extend(disagreements(&found.claims));
    found
}

/// A sentence read as prose, not an equation, an index line, or a table row.
fn looks_like_prose(sentence: &str) -> bool {
    let mut letters = 0usize;
    let mut words = 0usize;
    for word in sentence.split_whitespace() {
        words += 1;
        if word.chars().any(|c| c.is_alphabetic()) {
            letters += 1;
        }
        if word.chars().any(|c| {
            matches!(
                c,
                '=' | '(' | ')' | '[' | ']' | '{' | '}' | '∫' | '∑' | '√' | '^' | '~' | '≈'
            )
        }) {
            return false;
        }
    }
    words >= 4 && letters * 2 >= words
}

/// A bound stated as a floor cannot be exceeded, so it is not a bound.
fn bound_is_lower(words: &[String]) -> bool {
    words.iter().any(|word| LOWER.iter().any(|cue| word == cue))
}

fn stem(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

/// The role a verb sets for the numbers after it.
fn classify(word: &str) -> Option<Role> {
    let word = stem(word);
    if DEADLINE.iter().any(|prefix| word.starts_with(prefix)) {
        return Some(Role::Bound);
    }
    if ACCRUAL.iter().any(|prefix| word.starts_with(prefix)) {
        return Some(Role::Part);
    }
    None
}

fn number(token: &str) -> Option<Exact> {
    if token.starts_with(|c: char| c.is_ascii_digit()) {
        return rheo_math::exact::parse(token).ok();
    }
    let word = NUMBERS
        .iter()
        .find(|(name, _)| *name == token)
        .map(|(_, value)| *value)?;
    Some(Exact::from_integer(word.into()))
}

fn unmark(word: &str) -> &str {
    word.trim_matches(|c: char| matches!(c, '*' | '`' | '_' | '"' | '\''))
}

/// A number, a `n/m` fraction, or a `n-noun` count compound. The flag is true
/// for a fraction.
fn quantity(word: &str) -> Option<(Exact, bool)> {
    // A numeral inside a code span is an example or an identifier (`0100`),
    // not a claim about the document.
    if word.contains('`') {
        return None;
    }
    let word = unmark(word);
    if let Some((numerator, denominator)) = word.split_once('/')
        && !numerator.is_empty()
        && !denominator.is_empty()
        && numerator.chars().all(|c| c.is_ascii_digit())
        && denominator.chars().all(|c| c.is_ascii_digit())
    {
        let numerator = rheo_math::exact::parse(numerator).ok()?;
        let denominator = rheo_math::exact::parse(denominator).ok()?;
        if denominator == Exact::from_integer(0.into()) {
            return None;
        }
        return Some((numerator / denominator, true));
    }
    number(word).map(|value| (value, false))
}

/// `1–2`, `1-2`, `70+`, `~40`: a range or an open bound has no exact value.
fn is_inexact_number(word: &str) -> bool {
    if word.contains('`') {
        return false;
    }
    let word = unmark(word);
    if word.starts_with('~') || word.ends_with('+') {
        return word.chars().any(|c| c.is_ascii_digit());
    }
    if word.contains('–') || word.contains('—') {
        return word.chars().any(|c| c.is_ascii_digit());
    }
    if let Some((left, right)) = word.split_once('-') {
        return !left.is_empty()
            && !right.is_empty()
            && left.chars().all(|c| c.is_ascii_digit())
            && right.chars().all(|c| c.is_ascii_digit());
    }
    false
}

/// `45-case`, `30-prompt`: an integer and the kind it counts.
fn compound(word: &str) -> Option<(Exact, String)> {
    if word.contains('`') {
        return None;
    }
    let word = unmark(word);
    let (left, right) = word.split_once('-')?;
    if left.is_empty()
        || right.len() < 2
        || right.contains('-')
        || !left.chars().all(|c| c.is_ascii_digit())
        || !right.chars().all(|c| c.is_alphabetic())
    {
        return None;
    }
    Some((
        rheo_math::exact::parse(left).ok()?,
        units::singularize(right),
    ))
}

/// A physical unit. Named resources are counts, handled by `count_kind`.
fn unit_of(word: &str) -> Option<units::Unit> {
    let unit = units::resolve(unmark(word));
    (!matches!(unit.dimension, Dimension::Named(_))).then_some(unit)
}

/// A plural kind a number counts (`tests`, `binaries`, `laws`).
fn count_kind(word: &str) -> Option<String> {
    let word = stem(unmark(word));
    if word.len() < 4 || !word.chars().all(|c| c.is_alphabetic()) || STOP.contains(&word) {
        return None;
    }
    let plural = word.ends_with('s')
        && !word.ends_with("ss")
        && !word.ends_with("us")
        && !word.ends_with("is")
        && !word.ends_with("ous");
    plural.then(|| units::singularize(word))
}

/// The kind a fraction is about (`30/30 exact`, `3763/3763 explained`).
fn kind_word(word: &str) -> Option<String> {
    let word = stem(unmark(word));
    if word.len() < 2 || !word.chars().all(|c| c.is_alphabetic()) || STOP.contains(&word) {
        return None;
    }
    Some(units::singularize(word))
}

fn is_modifier(word: &str) -> bool {
    let word = stem(unmark(word));
    word.len() >= 2 && word.chars().all(|c| c.is_alphabetic()) && !STOP.contains(&word)
}

fn declares(word: &str) -> bool {
    DECLARATIVE.contains(&stem(unmark(word)))
}

fn opens_clause(word: &str) -> bool {
    classify(word).is_some() || declares(word)
}

fn content_word(word: &str) -> Option<String> {
    let word = stem(unmark(word));
    if word.len() < 2 || STOP.contains(&word) || word.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    word.chars()
        .all(|c| c.is_alphabetic() || matches!(c, '-' | '_' | '.' | '/'))
        .then(|| word.to_string())
}

/// The noun phrase before a clause verb, without determiners (`The release` ->
/// `release`). A missing subject is `None`, and a claim without one is never
/// compared.
fn subject_of(clause: &[String]) -> Option<String> {
    let tail: Vec<&String> = clause.iter().rev().take(4).rev().collect();
    (!tail.is_empty()).then(|| {
        tail.into_iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    })
}

#[allow(clippy::too_many_arguments)]
fn push_claim(
    claims: &mut Vec<Claim>,
    section: &str,
    sentence: &str,
    line: usize,
    unit: units::Unit,
    value: Exact,
    role: Role,
    subject: Option<String>,
    ratio: bool,
    declared: bool,
) {
    claims.push(Claim {
        section: section.to_string(),
        sentence: sentence.to_string(),
        line,
        unit: unit.name.clone(),
        dimension: unit.dimension,
        value,
        role,
        subject,
        ratio,
        declared,
    });
}

/// One forward pass: a verb sets the role and the subject, numbers accumulate
/// into a run, and a unit closes the run. Adjacent sums (`+`, `plus`, or `and`
/// in a role clause) reduce when dimensions match and emit `DimensionError`
/// when they differ. Count and ratio kinds close a run without a role verb.
fn read(
    words: &[String],
    sentence: &str,
    section: &str,
    line: usize,
    lower_bound: bool,
) -> (Vec<Claim>, usize, Vec<Finding>) {
    let mut claims: Vec<Claim> = Vec::new();
    let mut skipped = 0;
    let mut dim_errors = Vec::new();
    let mut role: Option<Role> = None;
    let mut declared = false;
    let mut run: Option<Exact> = None;
    let mut run_label: Option<String> = None;
    let mut ratio = false;
    let mut partitive: Option<Exact> = None;
    let mut hedged = false;
    let mut subject: Option<String> = None;
    let mut clause: Vec<String> = Vec::new();
    let mut modifiers = 0usize;
    let mut last_qty: Option<(units::Unit, bool)> = None;
    let mut pending_sum = false;
    for (index, word) in words.iter().enumerate() {
        if is_inexact_number(word) {
            skipped += 1;
            run = None;
            run_label = None;
            ratio = false;
            partitive = None;
            modifiers = 0;
            last_qty = None;
            pending_sum = false;
            continue;
        }
        if let Some((value, is_ratio)) = quantity(word) {
            // `phase one takes`: a number in front of the verb labels the
            // subject; it is not a quantity.
            if !is_ratio
                && let Some(next) = words.get(index + 1)
                && opens_clause(next)
            {
                let label = content_word(word).or_else(|| {
                    let word = stem(unmark(word));
                    word.chars()
                        .all(|c| c.is_alphabetic())
                        .then(|| word.to_string())
                });
                if let Some(label) = label {
                    clause.push(label);
                }
                run = None;
                run_label = None;
                ratio = false;
                partitive = None;
                modifiers = 0;
                continue;
            }
            if partitive.is_none() && !is_ratio && !ratio {
                run = Some(match run {
                    Some(sum) => sum + value,
                    None => value,
                });
                run_label = Some(match &run {
                    Some(value) => format_exact(value),
                    None => stem(unmark(word)).to_string(),
                });
            } else {
                run = Some(value);
                run_label = Some(stem(unmark(word)).to_string());
                ratio = is_ratio;
            }
            modifiers = 0;
            continue;
        }
        if matches!(word.as_str(), "+" | "plus") {
            if last_qty.is_some() {
                pending_sum = true;
            }
            continue;
        }
        if word == "and" {
            if role.is_some() && last_qty.is_some() && run.is_none() {
                pending_sum = true;
            }
            continue;
        }
        if matches!(word.as_str(), "," | "&") {
            // A held modifier does not bridge a list boundary: `one order,
            // one ledger` is a list, not a sum. A plain number run does
            // (`5, 6, and 4 weeks`).
            if modifiers > 0 {
                run = None;
                run_label = None;
                partitive = None;
                modifiers = 0;
            }
            // A fraction with no kind is still a claim (`0/2`).
            if ratio && let Some(value) = run.take() {
                partitive = None;
                push_claim(
                    &mut claims,
                    section,
                    sentence,
                    line,
                    units::resolve("ratio"),
                    value,
                    role.unwrap_or(Role::Part),
                    subject.clone(),
                    true,
                    true,
                );
                last_qty = Some((units::resolve("ratio"), true));
            }
            subject = None;
            clause.clear();
            continue;
        }
        if HEDGE.contains(&word.as_str()) || INEXACT.contains(&word.as_str()) {
            hedged = true;
            continue;
        }
        if word == "of" {
            if let Some(value) = run.take() {
                if value.is_integer() {
                    partitive = Some(value);
                    modifiers = 0;
                    continue;
                }
                skipped += 1;
            }
            subject = None;
            clause.clear();
            modifiers = 0;
            ratio = false;
            last_qty = None;
            pending_sum = false;
            continue;
        }
        if let Some(found) = classify(word) {
            // A verb opens a new clause: a number before it belongs to the
            // previous one (`phase one` is a label, not a quantity).
            run = None;
            run_label = None;
            ratio = false;
            partitive = None;
            modifiers = 0;
            last_qty = None;
            pending_sum = false;
            subject = subject_of(&clause);
            clause.clear();
            role = Some(found);
            declared = false;
            hedged = false;
            continue;
        }
        // A declarative sets the subject, but never overrides a bound that a
        // word already stated (`the budget is 2000 dollars`).
        if declares(word) && role.is_none() {
            run = None;
            run_label = None;
            ratio = false;
            partitive = None;
            modifiers = 0;
            last_qty = None;
            pending_sum = false;
            subject = subject_of(&clause);
            clause.clear();
            role = Some(Role::Part);
            declared = true;
            hedged = false;
            continue;
        }
        // `a week` is one week when the next word is a unit that ends the
        // phrase. `a second question` is an ordinal, not a duration.
        if matches!(word.as_str(), "a" | "an")
            && role.is_some()
            && words
                .get(index + 1)
                .and_then(|next| unit_of(next))
                .is_some()
            && words
                .get(index + 2)
                .and_then(|after| content_word(after))
                .is_none()
        {
            run = Some(Exact::from_integer(1.into()));
            run_label = Some("1".to_string());
            continue;
        }
        if let Some(unit) = unit_of(word)
            && let Some(value) = run.take()
        {
            run_label = None;
            let value = if let Some(numerator) = partitive.take() {
                ratio = true;
                numerator / value
            } else {
                value
            };
            if pending_sum && let Some((prev_unit, prev_claimed)) = last_qty.take() {
                pending_sum = false;
                if prev_unit.dimension == unit.dimension {
                    if prev_claimed
                        && let Some(last) = claims.last_mut()
                        && let Ok((converted, _)) = units::convert(&value, &unit, &prev_unit)
                    {
                        last.value += converted;
                        last_qty = Some((prev_unit, true));
                    } else {
                        last_qty = Some((prev_unit, false));
                    }
                    hedged = false;
                    continue;
                }
                // Different named kinds are separate counts, not a type error.
                if !matches!(prev_unit.dimension, Dimension::Named(_))
                    && !matches!(unit.dimension, Dimension::Named(_))
                {
                    dim_errors.push(Finding::DimensionError {
                        section: section.to_string(),
                        sentence: sentence.to_string(),
                        left_unit: prev_unit.name,
                        left_dimension: prev_unit.dimension,
                        right_unit: unit.name,
                        right_dimension: unit.dimension,
                    });
                    hedged = false;
                    continue;
                }
            }
            pending_sum = false;
            let placeable = !ratio
                && !hedged
                && match role {
                    // A declared physical value is a count-style assertion,
                    // read only when its unit kind is named.
                    Some(Role::Part) => !declared,
                    Some(Role::Bound) => !lower_bound,
                    None => false,
                };
            if placeable {
                push_claim(
                    &mut claims,
                    section,
                    sentence,
                    line,
                    unit.clone(),
                    value,
                    role.unwrap_or(Role::Part),
                    subject.clone(),
                    false,
                    declared,
                );
                last_qty = Some((unit, true));
            } else {
                skipped += 1;
                last_qty = Some((unit, false));
            }
            hedged = false;
            continue;
        }
        // A count (`201 binaries`) or a fraction kind (`30/30 exact`) closes
        // the run. A compound (`45-case`) is a count with its kind fused.
        if run.is_none()
            && let Some((value, kind)) = compound(word)
        {
            let unit = units::resolve(&kind);
            push_claim(
                &mut claims,
                section,
                sentence,
                line,
                unit.clone(),
                value,
                Role::Part,
                subject.clone(),
                false,
                true,
            );
            last_qty = Some((unit, true));
            continue;
        }
        if let Some(value) = run.take() {
            let value = if let Some(numerator) = partitive.take() {
                ratio = true;
                numerator / value
            } else {
                value
            };
            let kind = if ratio {
                kind_word(word)
            } else if value.is_integer() {
                count_kind(word)
            } else {
                None
            };
            // `three phases take`: the count labels the subject.
            if !ratio
                && let Some(kind) = &kind
                && let Some(next) = words.get(index + 1)
                && opens_clause(next)
            {
                if let Some(label) = run_label.take() {
                    clause.push(label);
                }
                clause.push(kind.clone());
                run = None;
                ratio = false;
                partitive = None;
                modifiers = 0;
                continue;
            }
            if let Some(kind) = kind {
                let assertion = declared || role.is_none();
                let unit = units::resolve(&kind);
                if !hedged && assertion {
                    push_claim(
                        &mut claims,
                        section,
                        sentence,
                        line,
                        unit.clone(),
                        value,
                        role.unwrap_or(Role::Part),
                        subject.clone(),
                        ratio,
                        assertion,
                    );
                    last_qty = Some((unit, true));
                } else {
                    skipped += 1;
                    last_qty = Some((unit, false));
                }
                ratio = false;
                partitive = None;
                modifiers = 0;
                hedged = false;
                continue;
            }
            // Hold a modifier (`false` in `0 false answers`) for two words.
            if !ratio && partitive.is_none() && modifiers < 2 && is_modifier(word) {
                run = Some(value);
                modifiers += 1;
                continue;
            }
            run = None;
        }
        ratio = false;
        partitive = None;
        modifiers = 0;
        pending_sum = false;
        if PREPOSITIONS.contains(&stem(unmark(word))) {
            subject = None;
            clause.clear();
            continue;
        }
        if let Some(content) = content_word(word) {
            clause.push(content);
            if clause.len() > 8 {
                clause.remove(0);
            }
        }
    }
    if let Some(value) = run.take() {
        let value = if let Some(numerator) = partitive.take() {
            ratio = true;
            numerator / value
        } else {
            value
        };
        if ratio {
            push_claim(
                &mut claims,
                section,
                sentence,
                line,
                units::resolve("ratio"),
                value,
                role.unwrap_or(Role::Part),
                subject,
                true,
                true,
            );
        } else {
            skipped += 1;
        }
    } else if partitive.is_some() {
        skipped += 1;
    }
    (claims, skipped, dim_errors)
}

fn findings(claims: &[Claim]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut bounds: Vec<(Dimension, Vec<usize>)> = Vec::new();
    for (index, claim) in claims.iter().enumerate() {
        // Accruals sum against a physical bound. A named kind is a count, and
        // a declared value is compared directly, never accumulated.
        if claim.role != Role::Bound
            || claim.declared
            || matches!(claim.dimension, Dimension::Named(_))
        {
            continue;
        }
        match bounds
            .iter_mut()
            .find(|(dimension, _)| *dimension == claim.dimension)
        {
            Some((_, list)) => list.push(index),
            None => bounds.push((claim.dimension.clone(), vec![index])),
        }
    }
    for (dimension, list) in bounds {
        if list.len() > 1 {
            out.push(Finding::Unattributed {
                unit: claims[list[0]].unit.clone(),
                bounds: list,
            });
            continue;
        }
        if let Some(overrun) = overrun(claims, list[0], &dimension) {
            out.push(Finding::Overrun(overrun));
        }
    }
    out
}

fn overrun(claims: &[Claim], bound: usize, dimension: &Dimension) -> Option<Overrun> {
    let claim = &claims[bound];
    let target = units::resolve(&claim.unit);
    let parts: Vec<usize> = claims
        .iter()
        .enumerate()
        .filter(|(index, other)| {
            *index != bound
                && other.role == Role::Part
                && !other.declared
                && !matches!(other.dimension, Dimension::Named(_))
                && &other.dimension == dimension
        })
        .map(|(index, _)| index)
        .collect();
    let mut total = Exact::from_integer(0.into());
    for &index in &parts {
        let from = units::resolve(&claims[index].unit);
        if let Ok((value, _)) = units::convert(&claims[index].value, &from, &target) {
            total += value;
        }
    }
    if total <= claim.value {
        return None;
    }
    // A cut is a sentence: removing it must remove every quantity it states.
    let mut groups: Vec<(String, String, Exact)> = Vec::new();
    for &index in &parts {
        let other = &claims[index];
        let from = units::resolve(&other.unit);
        let Ok((value, _)) = units::convert(&other.value, &from, &target) else {
            continue;
        };
        match groups
            .iter_mut()
            .find(|(_, sentence, _)| *sentence == other.sentence)
        {
            Some((_, _, sum)) => *sum += value,
            None => groups.push((other.section.clone(), other.sentence.clone(), value)),
        }
    }
    let cuts = groups
        .into_iter()
        .filter(|(_, sentence, _)| *sentence != claim.sentence)
        .filter(|(_, _, sum)| (&total - sum) <= claim.value)
        .map(|(section, sentence, sum)| Cut {
            section,
            sentence,
            remaining: total.clone() - sum,
        })
        .collect();
    Some(Overrun {
        unit: target.name,
        total,
        limit: claim.value.clone(),
        parts,
        bound,
        cuts,
        subject: None,
        disagreement: None,
    })
}

/// Two assertions of the same quantity for one subject that cannot both hold.
///
/// A comparison needs all of: the same section (the discourse scope), the same
/// subject, the same role, the same fraction status, and the same unit kind.
/// A state-change cue in either sentence makes the pair a revision, not a
/// contradiction. A claim with no stated subject is read but never compared.
fn disagreements(claims: &[Claim]) -> Vec<Finding> {
    struct Group {
        section: String,
        subject: String,
        kind: String,
        ratio: bool,
        role: Role,
        unit: String,
        low: (Exact, usize),
        high: (Exact, usize),
    }
    let mut groups: Vec<Group> = Vec::new();
    for (index, claim) in claims.iter().enumerate() {
        let Some(subject) = claim.subject.as_ref() else {
            continue;
        };
        if state_change(&claim.sentence) {
            continue;
        }
        let kind = match &claim.dimension {
            Dimension::Named(name) => format!("named:{name}"),
            other => format!("{other:?}"),
        };
        let Some(group) = groups.iter_mut().find(|group| {
            group.section == claim.section
                && &group.subject == subject
                && group.kind == kind
                && group.ratio == claim.ratio
                && group.role == claim.role
        }) else {
            groups.push(Group {
                section: claim.section.clone(),
                subject: subject.clone(),
                kind,
                ratio: claim.ratio,
                role: claim.role,
                unit: claim.unit.clone(),
                low: (claim.value.clone(), index),
                high: (claim.value.clone(), index),
            });
            continue;
        };
        let target = units::resolve(&group.unit);
        let from = units::resolve(&claim.unit);
        let Ok((value, _)) = units::convert(&claim.value, &from, &target) else {
            continue;
        };
        if value < group.low.0 {
            group.low = (value, index);
        } else if value > group.high.0 {
            group.high = (value, index);
        }
    }
    groups
        .into_iter()
        .filter(|group| group.low.0 != group.high.0)
        // Two numbers in one sentence are two clauses, and the subject bind is
        // weakest exactly there; a contradiction needs two assertions. This is
        // the same-sentence false shape the contrast gold excluded.
        .filter(|group| claims[group.low.1].sentence != claims[group.high.1].sentence)
        .map(|group| {
            let low = &claims[group.low.1];
            let high = &claims[group.high.1];
            let pair = Disagreement {
                subject: group.subject.clone(),
                unit: group.unit.clone(),
                low: Span {
                    line: low.line,
                    sentence: low.sentence.clone(),
                },
                high: Span {
                    line: high.line,
                    sentence: high.sentence.clone(),
                },
            };
            Finding::Overrun(Overrun {
                unit: group.unit,
                total: group.high.0,
                limit: group.low.0,
                parts: vec![group.high.1],
                bound: group.low.1,
                cuts: Vec::new(),
                subject: Some(group.subject),
                disagreement: Some(pair),
            })
        })
        .collect()
}

fn state_change(sentence: &str) -> bool {
    sentence
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| STATE.contains(&word.to_lowercase().as_str()))
}

/// Headings split the document; without headings a form feed (page break) is
/// the next boundary, so a plain book reports `page N` rather than one
/// nameless section. Each body line keeps its source line so a sentence can
/// carry the line it begins on.
fn sections(text: &str) -> Vec<(String, Vec<(usize, String)>)> {
    let mut out: Vec<(String, Vec<(usize, String)>)> = Vec::new();
    let mut heading = String::from("(preamble)");
    let mut page = 1usize;
    let mut body: Vec<(usize, String)> = Vec::new();
    for (offset, line) in text.lines().enumerate() {
        let number = offset + 1;
        for (part, segment) in line.split('\u{c}').enumerate() {
            if part > 0 {
                if !body.is_empty() {
                    out.push((std::mem::take(&mut heading), std::mem::take(&mut body)));
                }
                page += 1;
                heading = format!("page {page}");
            }
            let trimmed = segment.trim();
            // A page marker is form, not content: keeping it in the body would
            // glue it to the next sentence and make `looks_like_prose` reject
            // the whole sentence (an `=` anywhere rejects the line).
            if trimmed.starts_with("=== page ") && trimmed.ends_with(" ===") {
                continue;
            }
            if trimmed.starts_with("<!--") && trimmed.ends_with("-->") {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix('#') {
                let title = rest.trim_start_matches('#').trim();
                let plausible = !title.is_empty()
                    && title.starts_with(|c: char| c.is_alphanumeric())
                    && !title
                        .chars()
                        .any(|c| matches!(c, '=' | '(' | ')' | '[' | ']' | '¢' | '∫'));
                if plausible {
                    if !body.is_empty() {
                        out.push((std::mem::take(&mut heading), std::mem::take(&mut body)));
                    }
                    heading = title.to_string();
                    continue;
                }
            }
            if trimmed.is_empty() {
                continue;
            }
            body.push((number, trimmed.to_string()));
        }
    }
    if !body.is_empty() {
        out.push((heading, body));
    }
    out
}

const ABBREVIATIONS: &[&str] = &[
    "e.g", "i.e", "etc", "vs", "fig", "sec", "no", "dr", "mr", "ms",
];

/// Sentences in a section, each with the source line it begins on. Lines are
/// joined with a space so a sentence can wrap; the line kept is where the
/// sentence's first word sits.
fn sentences(body: &[(usize, String)]) -> Vec<(String, usize)> {
    let mut chars: Vec<(char, usize)> = Vec::new();
    for (line, text) in body {
        chars.extend(text.chars().map(|c| (c, *line)));
        chars.push((' ', *line));
    }
    let mut out = Vec::new();
    let mut current = String::new();
    let mut start = 0;
    for (index, &(c, line)) in chars.iter().enumerate() {
        if current.trim().is_empty() {
            start = line;
        }
        // A dot inside a token (`9.6`, `prompt-bank.tsv`, `rheo.dev`) does not
        // end a sentence.
        let decimal = c == '.'
            && index > 0
            && index + 1 < chars.len()
            && chars[index - 1].0.is_alphanumeric()
            && chars[index + 1].0.is_alphanumeric();
        let abbreviation = c == '.'
            && current
                .split_whitespace()
                .next_back()
                .map(|last| ABBREVIATIONS.contains(&last.to_lowercase().as_str()))
                .unwrap_or(false);
        if matches!(c, '.' | '!' | '?' | '\n') && !decimal && !abbreviation {
            if !current.trim().is_empty() {
                out.push((current.trim().to_string(), start));
            }
            current.clear();
        } else {
            current.push(c);
        }
    }
    if !current.trim().is_empty() {
        out.push((current.trim().to_string(), start));
    }
    out
}

fn tokens(sentence: &str) -> Vec<String> {
    sentence
        .to_lowercase()
        .replace(',', " , ")
        .replace('+', " + ")
        .split_whitespace()
        .map(|token| {
            token
                .trim_matches(|c: char| {
                    matches!(c, '.' | ';' | ':' | '(' | ')' | '[' | ']' | '"' | '*' | '_')
                })
                .to_string()
        })
        .filter(|token| !token.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overruns(found: &Audit) -> Vec<&Overrun> {
        found
            .findings
            .iter()
            .filter_map(|finding| match finding {
                Finding::Overrun(overrun) => Some(overrun),
                Finding::Unattributed { .. } | Finding::DimensionError { .. } => None,
            })
            .collect()
    }

    #[test]
    fn phases_past_a_deadline_conflict() {
        let text = "# Plan\nThe three phases take 5, 6, and 4 weeks.\n\n# Delivery\nThe project ships in 12 weeks.\n";
        let found = audit(text);
        assert_eq!(found.claims.len(), 2);
        let found_overruns = overruns(&found);
        assert_eq!(found_overruns.len(), 1);
        let overrun = found_overruns[0];
        assert_eq!(overrun.total_text(), "15");
        assert_eq!(overrun.limit_text(), "12");
        assert_eq!(overrun.cuts.len(), 1);
        assert_eq!(overrun.cuts[0].section, "Plan");
        assert_eq!(overrun.conflict(&found.claims).len(), 2);
    }

    #[test]
    fn number_words_are_quantities() {
        let text = "Phase one takes five weeks. Phase two takes six weeks.\nThe project ships in twelve weeks.\n";
        let found = audit(text);
        assert_eq!(found.claims.len(), 3);
        assert!(overruns(&found).is_empty());
    }

    #[test]
    fn a_hedged_part_is_not_summed() {
        let text = "Phase one takes about 5 weeks. Phase two takes 6 weeks.\nThe project ships in 12 weeks.\n";
        let found = audit(text);
        assert_eq!(found.claims.len(), 2);
        assert_eq!(found.skipped, 1);
        assert!(overruns(&found).is_empty());
    }

    #[test]
    fn a_floor_is_not_a_bound() {
        let text = "Phase one takes 9 weeks. Phase two takes 6 weeks.\nThe project ships in at least 12 weeks.\n";
        let found = audit(text);
        assert!(overruns(&found).is_empty());
        assert_eq!(found.skipped, 1);
    }

    #[test]
    fn two_bounds_leave_the_parts_unattributed() {
        let text = "# A\nPhase one takes 5 weeks.\n# B\nPhase two takes 6 weeks.\n# C\nThe audit ships in 4 weeks. The project ships in 12 weeks.\n";
        let found = audit(text);
        assert!(overruns(&found).is_empty());
        assert!(matches!(
            found.findings.as_slice(),
            [Finding::Unattributed { .. }]
        ));
    }

    #[test]
    fn mixed_time_units_convert_before_summing() {
        let text =
            "Phase one takes 10 days. Phase two takes 3 weeks.\nThe project ships in 4 weeks.\n";
        let found = audit(text);
        let found_overruns = overruns(&found);
        assert_eq!(found_overruns.len(), 1);
        assert_eq!(found_overruns[0].total_text(), "31/7");
    }

    #[test]
    fn one_sentence_can_state_a_cost_and_a_budget() {
        let found = audit("Licences cost 3000 dollars and the budget is 2000 dollars.\n");
        assert_eq!(found.claims.len(), 2);
        let found_overruns = overruns(&found);
        assert_eq!(found_overruns.len(), 1);
        assert_eq!(found_overruns[0].total_text(), "3000");
        assert_eq!(found_overruns[0].limit_text(), "2000");
    }

    #[test]
    fn a_single_letter_is_not_cast_to_a_number() {
        let found = audit(
            "Phase one takes a week. Phase two takes 6 weeks.\nThe project ships in 12 weeks.\n",
        );
        assert_eq!(found.claims.len(), 3);
        assert!(overruns(&found).is_empty());
    }

    #[test]
    fn a_named_resource_is_not_a_quantity() {
        let found = audit("Each task takes 2 apples. The project ships in 12 weeks.\n");
        assert_eq!(found.claims.len(), 1);
        assert!(overruns(&found).is_empty());
    }

    #[test]
    fn a_bare_number_is_not_a_quantity_but_a_count_is() {
        let bare = audit("There are 12 of them.\n");
        assert!(bare.claims.is_empty());
        let counted = audit("There are 12 sections and 40 pages.\n");
        assert_eq!(counted.claims.len(), 2);
        assert_eq!(counted.claims[0].unit, "section");
        assert_eq!(counted.claims[1].unit, "page");
    }

    #[test]
    fn an_abbreviation_does_not_end_a_sentence() {
        let text = "Phase one takes 5 weeks, e.g. the design. Phase two takes 6 weeks.\nThe project ships in 12 weeks.\n";
        let found = audit(text);
        assert_eq!(found.claims.len(), 3);
    }

    #[test]
    fn an_equation_line_is_not_a_claim() {
        let found = audit(
            "The form is 12 2 L/ 2 and 3 inches.
The project ships in 12 weeks.
",
        );
        assert_eq!(found.claims.len(), 1);
    }

    #[test]
    fn an_equation_heading_is_not_a_section() {
        let text = "# o= [V @) ds\nPhase one takes 5 weeks.\nThe project ships in 12 weeks.\n";
        let found = audit(text);
        assert_eq!(found.sections, 1);
    }

    #[test]
    fn a_form_feed_becomes_a_page() {
        let text = "Phase one takes 5 weeks.\u{c}The project ships in 12 weeks.\nPhase two takes 6 weeks.\n";
        let found = audit(text);
        assert_eq!(found.sections, 2);
        assert_eq!(found.claims[0].section, "(preamble)");
        assert_eq!(found.claims[1].section, "page 2");
    }

    #[test]
    fn same_dimension_sum_reduces() {
        let text = "# Plan\nThe sprint takes 5 weeks + 3 days.\nThe project ships in 6 weeks.\n";
        let found = audit(text);
        assert!(found.clean(), "expected clean, got {:?}", found.findings);
        assert_eq!(found.claims.len(), 2);
        assert_eq!(found.claims[0].unit, "weeks");
        assert_eq!(found.claims[0].value_text(), "38/7");
    }

    #[test]
    fn mixed_dimension_sum_is_a_type_error() {
        let text = "# Budget\nThe sprint takes 5 weeks + 3 dollars.\n";
        let found = audit(text);
        assert!(found.contradicts());
        assert!(matches!(
            found.findings.as_slice(),
            [Finding::DimensionError {
                section,
                sentence,
                left_dimension: Dimension::Time,
                right_dimension: Dimension::Currency(_),
                ..
            }] if section == "Budget" && sentence.contains("5 weeks + 3 dollars")
        ));
    }

    #[test]
    fn separate_verb_clauses_do_not_mix_dimensions() {
        let text = "# Plan\nPhase one takes 5 weeks and costs 3 dollars.\n";
        let found = audit(text);
        assert!(found.clean(), "unexpected error: {:?}", found.findings);
        assert_eq!(found.claims.len(), 2);
    }

    #[test]
    fn a_count_claim_carries_its_subject_and_span() {
        let text = "# Release\nThe bundle has 201 binaries.\n";
        let found = audit(text);
        assert_eq!(found.claims.len(), 1);
        let claim = &found.claims[0];
        assert_eq!(claim.section, "Release");
        assert_eq!(claim.sentence, "The bundle has 201 binaries");
        assert_eq!(claim.unit, "binary");
        assert_eq!(claim.value_text(), "201");
        assert_eq!(claim.subject.as_deref(), Some("bundle"));
        assert!(!claim.ratio);
    }

    #[test]
    fn a_ratio_claim_carries_its_kind_and_span() {
        let found = audit("The suite is 3763/3763 explained.\n");
        assert_eq!(found.claims.len(), 1);
        let claim = &found.claims[0];
        assert_eq!(claim.unit, "explained");
        assert_eq!(claim.value_text(), "1");
        assert_eq!(claim.subject.as_deref(), Some("suite"));
        assert!(claim.ratio);
        assert!(claim.sentence.contains("3763/3763 explained"));
    }

    #[test]
    fn a_partitive_ratio_is_a_fraction_not_a_count() {
        let found = audit("The suite is 1 of 10 quantities.\n");
        assert_eq!(found.claims.len(), 1);
        let claim = &found.claims[0];
        assert_eq!(claim.unit, "quantity");
        assert_eq!(claim.value_text(), "0.1");
        assert!(claim.ratio);
    }

    #[test]
    fn a_compound_count_names_its_kind() {
        let found = audit("A 45-case bank runs.\n");
        assert_eq!(found.claims.len(), 1);
        assert_eq!(found.claims[0].unit, "case");
        assert_eq!(found.claims[0].value_text(), "45");
        assert!(found.claims[0].sentence.contains("45-case"));
    }

    #[test]
    fn one_subject_with_two_counts_contradicts() {
        let text = "# Release\nThe bundle has 3 binaries.\nThe bundle has 201 binaries.\n";
        let found = audit(text);
        assert!(found.contradicts(), "expected a contradiction");
        let found_overruns = overruns(&found);
        assert_eq!(found_overruns.len(), 1);
        assert_eq!(found_overruns[0].total_text(), "201");
        assert_eq!(found_overruns[0].limit_text(), "3");
        assert_eq!(found_overruns[0].subject.as_deref(), Some("bundle"));
        assert_eq!(found_overruns[0].conflict(&found.claims).len(), 2);
        let pair = found_overruns[0]
            .disagreement
            .as_ref()
            .expect("a pair proof");
        assert_eq!(pair.subject, "bundle");
        assert_eq!(pair.unit, "binary");
        assert_eq!((pair.low.line, pair.high.line), (2, 3));
        assert_ne!(found_overruns[0].total, found_overruns[0].limit);
    }

    #[test]
    fn a_consistent_document_does_not_contradict() {
        let text = "# Release\nThe bundle has 201 binaries.\nThe bundle has 201 binaries.\n";
        let found = audit(text);
        assert!(found.clean(), "expected clean, got {:?}", found.findings);
        assert_eq!(found.claims.len(), 2);
    }

    #[test]
    fn a_state_change_is_not_a_contradiction() {
        let text = "# Release\nThe bundle has 3 binaries.\nThe bundle has 201 binaries now.\n";
        let found = audit(text);
        assert!(found.clean(), "expected clean, got {:?}", found.findings);
    }

    #[test]
    fn different_units_of_one_subject_never_contradict() {
        let found = audit("The bundle has 40 files and 40 binaries.\n");
        assert_eq!(found.claims.len(), 2);
        assert!(found.clean(), "expected clean, got {:?}", found.findings);
        let mixed = audit("The bundle has 40 s and 40 files.\n");
        assert!(mixed.clean(), "expected clean, got {:?}", mixed.findings);
    }

    #[test]
    fn an_unknown_unit_is_skipped_not_guessed() {
        let found = audit("The bundle has 40 quux.\n");
        assert!(found.claims.is_empty());
        assert_eq!(found.skipped, 1);
        assert!(found.clean());
    }

    #[test]
    fn a_range_and_an_open_bound_are_skipped() {
        let found = audit("The build takes 1–2 hours and 70+ languages.\n");
        assert!(found.claims.is_empty(), "{:?}", found.claims);
        assert_eq!(found.skipped, 2);
    }

    #[test]
    fn cut_and_audit_render_their_measurements() {
        let cut = Cut {
            section: "Plan".to_string(),
            sentence: "Phase one takes 5 weeks.".to_string(),
            remaining: rheo_math::exact::parse("6").unwrap(),
        };
        assert_eq!(cut.remaining_text(), "6");
        let clean = audit("# Plan\nThe sprint takes 5 weeks.\n");
        assert!(clean.render().contains("no numeric contradiction"));
        let conflicting = audit("# Budget\nThe sprint takes 5 weeks + 3 dollars.\n");
        assert!(conflicting.render().contains("dimension"));
        let pair = audit("# Release\nThe bundle has 3 binaries.\nThe bundle has 201 binaries.\n");
        let rendered = pair.render();
        assert!(rendered.contains("disagreement: `bundle` states 3 binary and 201 binary"));
        assert!(rendered.contains("line 2:"));
        assert!(rendered.contains("line 3:"));
    }

    #[test]
    fn two_numbers_in_one_sentence_are_not_a_contradiction() {
        // A single sentence with two clauses is where the subject bind is
        // weakest; a contradiction needs two assertions. The French probe
        // (`Le budget est 150 EUR et la réserve est 100 EUR`) bound both to
        // the article `le` and reported a pair citing the same line twice.
        let found = audit("# Budget\n\nLe budget est 150 EUR et la reserve est 100 EUR.\n");
        assert!(
            !found
                .findings
                .iter()
                .any(|finding| matches!(finding, Finding::Overrun(o) if o.disagreement.is_some())),
            "{:?}",
            found.findings
        );
        assert!(!found.render().contains("disagreement:"), "{}", found.render());
    }
}
