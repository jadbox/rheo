//! Numeric consistency over prose.
//!
//! Two sentence shapes do all the work: a **part** states a quantity that
//! accrues ("phase two takes 6 weeks"), and a **deadline** bounds the total
//! ("the project ships in 12 weeks"). Parts in the same dimension are
//! converted to the deadline's unit and summed; if the sum exceeds the bound,
//! the document contradicts itself and the sentences that carry the numbers
//! are the conflict.
//!
//! A quantity's role comes from the nearest verb before it, so one sentence can
//! state a cost and a budget at once. Everything else is ignored on purpose: a
//! number with no dimension ("3 apples") is not a quantity, and a sentence with
//! no accrual or deadline verb states nothing this check can use. Ignoring is
//! not guessing: the audit reports how many quantities it did read.

use rheo_math::exact::{Exact, format_exact};
use rheo_math::units::{self, Dimension};

const ACCRUAL: &[&str] = &[
    "take", "requir", "need", "last", "spend", "cost", "use", "consum",
];
const DEADLINE: &[&str] = &[
    "ship", "deliver", "complet", "finish", "deadline", "due", "launch", "releas", "budget", "cap",
    "limit",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// A quantity that adds to the total.
    Part,
    /// A bound the total must not exceed.
    Deadline,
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
    pub deadline: usize,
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
        for &index in self.parts.iter().chain(std::iter::once(&self.deadline)) {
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

#[derive(Debug, Clone, Default)]
pub struct Audit {
    pub sections: usize,
    pub claims: Vec<Claim>,
    pub overruns: Vec<Overrun>,
}

impl Audit {
    pub fn render(&self) -> String {
        let mut out = format!(
            "checked {} quantities across {} sections\n",
            self.claims.len(),
            self.sections
        );
        if self.overruns.is_empty() {
            out.push_str("no numeric contradiction\n");
            return out;
        }
        for overrun in &self.overruns {
            out.push_str(&format!(
                "contradiction: {} {} exceeds {} {}\n",
                overrun.total_text(),
                overrun.unit,
                overrun.limit_text(),
                overrun.unit
            ));
            for claim in overrun.conflict(&self.claims) {
                out.push_str(&format!("  §{:<20} {}\n", claim.section, claim.sentence));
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
        out
    }
}

/// Read a document's numeric claims and report the ones that cannot all hold.
pub fn audit(text: &str) -> Audit {
    let mut found = Audit::default();
    for (section, body) in sections(text) {
        found.sections += 1;
        for sentence in sentences(&body) {
            let words = tokens(&sentence);
            for (value, unit, at) in quantities(&words) {
                let resolved = units::resolve(&unit);
                if matches!(resolved.dimension, Dimension::Named(_)) {
                    continue;
                }
                let Some(role) = role_before(&words, at) else {
                    continue;
                };
                found.claims.push(Claim {
                    section: section.clone(),
                    sentence: sentence.clone(),
                    unit: resolved.name.clone(),
                    dimension: resolved.dimension.clone(),
                    value,
                    role,
                });
            }
        }
    }
    found.overruns = overruns(&found.claims);
    found
}

fn stem(word: &str) -> &str {
    word.trim_matches(|c: char| !c.is_alphanumeric())
}

/// The role comes from the nearest verb before the quantity, so
/// "licences cost 3000 dollars and the budget is 2000 dollars" yields one part
/// and one bound.
fn role_before(words: &[String], at: usize) -> Option<Role> {
    for word in words[..at].iter().rev() {
        let word = stem(word);
        if DEADLINE.iter().any(|prefix| word.starts_with(prefix)) {
            return Some(Role::Deadline);
        }
        if ACCRUAL.iter().any(|prefix| word.starts_with(prefix)) {
            return Some(Role::Part);
        }
    }
    None
}

/// Headings split the document; the body of each section is joined so a
/// sentence can wrap across lines.
fn sections(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut heading = String::from("(preamble)");
    let mut body = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix('#') {
            if !body.trim().is_empty() {
                out.push((heading.clone(), std::mem::take(&mut body)));
            }
            heading = rest.trim_start_matches('#').trim().to_string();
            continue;
        }
        if trimmed.is_empty() {
            continue;
        }
        body.push_str(trimmed);
        body.push(' ');
    }
    if !body.trim().is_empty() {
        out.push((heading, body));
    }
    out
}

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
        if matches!(c, '.' | '!' | '?' | '\n') && !decimal {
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

fn number(token: &str) -> Option<Exact> {
    if !token.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    rheo_math::exact::parse(token).ok()
}

/// Every `(value, unit, position)` a sentence states. Adjacent numbers joined
/// by a comma or `and` share one unit and sum, so `5, 6, and 4 weeks` is one
/// quantity positioned at the first number.
fn quantities(words: &[String]) -> Vec<(Exact, String, usize)> {
    let mut out = Vec::new();
    let mut index = 0;
    while index < words.len() {
        let Some(first) = number(&words[index]) else {
            index += 1;
            continue;
        };
        let at = index;
        let mut value = first;
        let mut last = index;
        loop {
            let mut next = last + 1;
            while next < words.len() && matches!(words[next].as_str(), "," | "and" | "&") {
                next += 1;
            }
            if next == last + 1 {
                break;
            }
            match words.get(next).and_then(|word| number(word)) {
                Some(more) => {
                    value += more;
                    last = next;
                }
                None => break,
            }
        }
        if let Some(unit) = words.get(last + 1) {
            out.push((value, unit.clone(), at));
        }
        index = last + 2;
    }
    out
}

fn overruns(claims: &[Claim]) -> Vec<Overrun> {
    let mut out = Vec::new();
    for (deadline, claim) in claims.iter().enumerate() {
        if claim.role != Role::Deadline {
            continue;
        }
        let target = units::resolve(&claim.unit);
        let parts: Vec<usize> = claims
            .iter()
            .enumerate()
            .filter(|(index, other)| {
                *index != deadline && other.role == Role::Part && other.dimension == claim.dimension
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
            continue;
        }
        // A cut is a sentence: removing it must remove every quantity it states.
        let mut groups: Vec<(String, String, Exact)> = Vec::new();
        for &index in &parts {
            let other = &claims[index];
            let from = units::resolve(&other.unit);
            let Ok((value, _)) = units::convert(&other.value, &from, &target) else {
                continue;
            };
            match groups.iter_mut().find(|(_, sentence, _)| *sentence == other.sentence) {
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
        out.push(Overrun {
            unit: target.name,
            total,
            limit: claim.value.clone(),
            parts,
            deadline,
            cuts,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phases_past_a_deadline_conflict() {
        let text = "# Plan\nThe three phases take 5, 6, and 4 weeks.\n\n# Delivery\nThe project ships in 12 weeks.\n";
        let found = audit(text);
        assert_eq!(found.claims.len(), 2);
        assert_eq!(found.overruns.len(), 1);
        let overrun = &found.overruns[0];
        assert_eq!(overrun.total_text(), "15");
        assert_eq!(overrun.limit_text(), "12");
        assert_eq!(overrun.cuts.len(), 1);
        assert_eq!(overrun.cuts[0].section, "Plan");
        assert_eq!(overrun.conflict(&found.claims).len(), 2);
    }

    #[test]
    fn phases_inside_a_deadline_are_quiet() {
        let text = "# Plan\nPhase one takes 5 weeks. Phase two takes 6 weeks.\n\n# Delivery\nThe project ships in 12 weeks.\n";
        let found = audit(text);
        assert_eq!(found.claims.len(), 3);
        assert!(found.overruns.is_empty());
    }

    #[test]
    fn mixed_time_units_convert_before_summing() {
        let text = "Phase one takes 10 days. Phase two takes 3 weeks.\nThe project ships in 4 weeks.\n";
        let found = audit(text);
        assert_eq!(found.overruns.len(), 1);
        assert_eq!(found.overruns[0].total_text(), "31/7");
    }

    #[test]
    fn one_sentence_can_state_a_cost_and_a_budget() {
        let found = audit("Licences cost 3000 dollars and the budget is 2000 dollars.\n");
        assert_eq!(found.claims.len(), 2);
        assert_eq!(found.overruns.len(), 1);
        assert_eq!(found.overruns[0].total_text(), "3000");
        assert_eq!(found.overruns[0].limit_text(), "2000");
    }

    #[test]
    fn a_named_resource_is_not_a_quantity() {
        let found = audit("Each task takes 2 apples. The project ships in 12 weeks.\n");
        assert_eq!(found.claims.len(), 1);
        assert!(found.overruns.is_empty());
    }

    #[test]
    fn a_number_without_a_purpose_is_ignored() {
        let found = audit("There are 12 sections and 40 pages.\n");
        assert!(found.claims.is_empty());
    }
}
