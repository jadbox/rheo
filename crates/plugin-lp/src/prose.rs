//! Numeric consistency over prose.
//!
//! Two sentence shapes do all the work: a **part** states a quantity that
//! accrues ("phase two takes 6 weeks"), and a **bound** limits the total ("the
//! project ships in 12 weeks"). Parts in one dimension are converted to the
//! bound's unit and summed; if the sum exceeds the bound, the document
//! contradicts itself and the sentences that carry the numbers are the
//! conflict.
//!
//! Reading is one forward pass over a sentence. A role verb sets the role of
//! the numbers that follow it, a run of numbers separated by commas or `and`
//! shares one unit and sums, and the unit ends the run. That is the whole
//! grammar; everything it cannot place is counted as skipped rather than
//! guessed:
//!
//! - a number with no dimension (`3 apples`) is not a quantity;
//! - a lower bound (`at least 12 weeks`) cannot be overrun, so it is not a bound;
//! - a hedged part (`about 5 weeks`) has no exact value, so it is not summed;
//! - two upper bounds in one dimension leave the parts unattributable, and the
//!   audit says so instead of assigning them to both.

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
    pub unit: String,
    pub dimension: Dimension,
    pub value: Exact,
    pub role: Role,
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

    /// A real overrun, as opposed to an unattributed bound.
    pub fn contradicts(&self) -> bool {
        self.findings
            .iter()
            .any(|finding| matches!(finding, Finding::Overrun(_)))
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
                Finding::Overrun(overrun) => {
                    out.push_str(&format!(
                        "contradiction: {} {} exceeds {} {}\n",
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
        for sentence in sentences(&body) {
            if !looks_like_prose(&sentence) {
                continue;
            }
            let words = tokens(&sentence);
            let lower = bound_is_lower(&words);
            let (claims, skipped) = read(&words, &sentence, &section, lower);
            found.claims.extend(claims);
            found.skipped += skipped;
        }
    }
    found.findings = findings(&found.claims);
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
        if word
            .chars()
            .any(|c| matches!(c, '=' | '(' | ')' | '[' | ']' | '{' | '}' | '∫' | '∑' | '√' | '^' | '~' | '≈'))
        {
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

fn unit_of(word: &str) -> Option<units::Unit> {
    let unit = units::resolve(word);
    (!matches!(unit.dimension, Dimension::Named(_))).then_some(unit)
}

/// One forward pass: role verbs set the role, numbers accumulate into a run,
/// and a unit closes the run.
fn read(
    words: &[String],
    sentence: &str,
    section: &str,
    lower_bound: bool,
) -> (Vec<Claim>, usize) {
    let mut claims = Vec::new();
    let mut skipped = 0;
    let mut role: Option<Role> = None;
    let mut run: Option<Exact> = None;
    let mut hedged = false;
    for (index, word) in words.iter().enumerate() {
        if let Some(value) = number(word) {
            run = Some(match run {
                Some(sum) => sum + value,
                None => value,
            });
            continue;
        }
        if matches!(word.as_str(), "," | "and" | "&") {
            continue;
        }
        if HEDGE.contains(&word.as_str()) {
            hedged = true;
            continue;
        }
        if let Some(found) = classify(word) {
            // A verb opens a new clause: a number before it belongs to the
            // previous one (`phase one` is a label, not a quantity).
            run = None;
            role = Some(found);
            continue;
        }
        // `a week` is one week when the next word is a unit.
        if matches!(word.as_str(), "a" | "an")
            && role.is_some()
            && words.get(index + 1).and_then(|next| unit_of(next)).is_some()
        {
            run = Some(Exact::from_integer(1.into()));
            continue;
        }
        let Some(unit) = unit_of(word) else {
            // Any other word closes the run: `12 sections` is not a quantity.
            run = None;
            continue;
        };
        let Some(value) = run.take() else { continue };
        let placeable = match role {
            Some(Role::Part) => !hedged,
            Some(Role::Bound) => !lower_bound,
            None => false,
        };
        if placeable {
            claims.push(Claim {
                section: section.to_string(),
                sentence: sentence.to_string(),
                unit: unit.name.clone(),
                dimension: unit.dimension.clone(),
                value,
                role: role.unwrap_or(Role::Part),
            });
        } else {
            skipped += 1;
        }
        hedged = false;
    }
    if run.is_some() {
        skipped += 1;
    }
    (claims, skipped)
}

fn findings(claims: &[Claim]) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut bounds: Vec<(Dimension, Vec<usize>)> = Vec::new();
    for (index, claim) in claims.iter().enumerate() {
        if claim.role != Role::Bound {
            continue;
        }
        match bounds.iter_mut().find(|(dimension, _)| *dimension == claim.dimension) {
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
            *index != bound && other.role == Role::Part && &other.dimension == dimension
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
    })
}

/// Headings split the document; the body of each section is joined so a
/// sentence can wrap across lines.
/// Headings split the document; without headings a form feed (page break) is
/// the next boundary, so a plain book reports `page N` rather than one
/// nameless section. The body of each section is joined so a sentence can wrap.
fn sections(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut heading = String::from("(preamble)");
    let mut page = 1usize;
    let mut body = String::new();
    for line in text.lines() {
        for (part, segment) in line.split('\u{c}').enumerate() {
            if part > 0 {
                if !body.trim().is_empty() {
                    out.push((std::mem::take(&mut heading), std::mem::take(&mut body)));
                }
                page += 1;
                heading = format!("page {page}");
            }
            let trimmed = segment.trim();
            if let Some(rest) = trimmed.strip_prefix('#') {
                let title = rest.trim_start_matches('#').trim();
                let plausible = !title.is_empty()
                    && title.starts_with(|c: char| c.is_alphanumeric())
                    && !title
                        .chars()
                        .any(|c| matches!(c, '=' | '(' | ')' | '[' | ']' | '¢' | '∫'));
                if plausible {
                    if !body.trim().is_empty() {
                        out.push((std::mem::take(&mut heading), std::mem::take(&mut body)));
                    }
                    heading = title.to_string();
                    continue;
                }
            }
            if trimmed.is_empty() {
                continue;
            }
            body.push_str(trimmed);
            body.push(' ');
        }
    }
    if !body.trim().is_empty() {
        out.push((heading, body));
    }
    out
}

const ABBREVIATIONS: &[&str] = &["e.g", "i.e", "etc", "vs", "fig", "sec", "no", "dr", "mr", "ms"];

fn sentences(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut current = String::new();
    for (index, &c) in chars.iter().enumerate() {
        let decimal = c == '.'
            && index > 0
            && index + 1 < chars.len()
            && chars[index - 1].is_ascii_digit()
            && chars[index + 1].is_ascii_digit();
        let abbreviation = c == '.'
            && current
                .split_whitespace()
                .next_back()
                .map(|last| ABBREVIATIONS.contains(&last.to_lowercase().as_str()))
                .unwrap_or(false);
        if matches!(c, '.' | '!' | '?' | '\n') && !decimal && !abbreviation {
            if !current.trim().is_empty() {
                out.push(current.trim().to_string());
            }
            current.clear();
        } else {
            current.push(c);
        }
    }
    if !current.trim().is_empty() {
        out.push(current.trim().to_string());
    }
    out
}

fn tokens(sentence: &str) -> Vec<String> {
    sentence
        .to_lowercase()
        .replace(',', " , ")
        .split_whitespace()
        .map(|token| {
            token
                .trim_matches(|c: char| matches!(c, '.' | ';' | ':' | '(' | ')' | '[' | ']' | '"'))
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
                Finding::Unattributed { .. } => None,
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
        let text = "Phase one takes 10 days. Phase two takes 3 weeks.\nThe project ships in 4 weeks.\n";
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
        let found = audit("Phase one takes a week. Phase two takes 6 weeks.\nThe project ships in 12 weeks.\n");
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
    fn a_number_without_a_unit_is_not_a_quantity() {
        let found = audit("There are 12 sections and 40 pages.\n");
        assert!(found.claims.is_empty());
        assert_eq!(found.skipped, 0);
    }

    #[test]
    fn an_abbreviation_does_not_end_a_sentence() {
        let text = "Phase one takes 5 weeks, e.g. the design. Phase two takes 6 weeks.\nThe project ships in 12 weeks.\n";
        let found = audit(text);
        assert_eq!(found.claims.len(), 3);
    }

    #[test]
    fn an_equation_line_is_not_a_claim() {
        let found = audit("The form is 12 2 L/ 2 and 3 inches.
The project ships in 12 weeks.
");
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
}
