//! A bounded, exact propositional fragment over natural-language arguments.
//!
//! The parser accepts ordinary assertion/factive frames, explicit `either …
//! or …` disjunctions, and conditional frames (`if`, `provided that`, …),
//! preserving the inner clause as an opaque proposition. Entailment is checked
//! by exhaustive SAT over the connected component of the query; it never
//! guesses from an outside fact and returns an error naming the sentence when
//! a clause is outside the fragment.
//!
//! This is a reasoning law, not a benchmark adapter: no entity names or
//! domain words are special.

use crate::abduction::AbductiveProbe;
use crate::argument::ArgumentLexicon;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_FRAME_DEPTH: usize = 32;
const MAX_ATOMS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Truth {
    True,
    False,
    Uncertain,
}

impl Truth {
    pub fn label(self) -> &'static str {
        match self {
            Self::True => "TRUE",
            Self::False => "FALSE",
            Self::Uncertain => "UNCERTAIN",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub truth: Truth,
    pub atoms: usize,
    pub premises: Vec<usize>,
    /// Typed probe for an `Uncertain` verdict; empty when decided.
    pub probes: Vec<AbductiveProbe>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropositionalError {
    pub line: Option<usize>,
    pub sentence: String,
    pub reason: String,
}

impl fmt::Display for PropositionalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(
                formatter,
                "line {line}: {}: `{}`",
                self.reason, self.sentence
            ),
            None => write!(formatter, "{}: `{}`", self.reason, self.sentence),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Formula {
    Atom(String),
    Not(Box<Formula>),
    Or(Vec<Formula>),
    Implies(Box<Formula>, Box<Formula>),
}

/// One parsed disjunction boundary: formula, boundary sides, and the source
/// cuts used by the shared whole-context reading resolver.
type ScoredCandidate = (Formula, String, String);
type DisjunctionCandidates = (Vec<ScoredCandidate>, Option<String>);

impl Formula {
    fn collect_atoms(&self, out: &mut BTreeSet<String>) {
        match self {
            Self::Atom(name) => {
                out.insert(name.clone());
            }
            Self::Not(inner) => inner.collect_atoms(out),
            Self::Or(items) => {
                for item in items {
                    item.collect_atoms(out);
                }
            }
            Self::Implies(left, right) => {
                left.collect_atoms(out);
                right.collect_atoms(out);
            }
        }
    }
}

/// Extract an embedded statement from a truth-value question:
/// `… true, false, or uncertain …: <statement>`. Returns `None` when the
/// question is not this shape.
pub fn truth_query(question: &str) -> Option<String> {
    let lower = question.to_ascii_lowercase();
    let marker = [
        "true, false, or uncertain",
        "true, false or uncertain",
        "true/false/uncertain",
    ]
    .iter()
    .find_map(|marker| lower.find(marker))?;
    let phrase_len = if lower[marker..].starts_with("true, false, or uncertain") {
        "true, false, or uncertain".len()
    } else if lower[marker..].starts_with("true, false or uncertain") {
        "true, false or uncertain".len()
    } else {
        "true/false/uncertain".len()
    };
    let tail = &question[marker + phrase_len..];
    let statement = tail.split_once(':')?.1.trim();
    (!statement.is_empty()).then(|| statement.to_string())
}

/// Split a document into sentences with 1-based line numbers, skipping blank
/// lines and Markdown headings. A period inside a quoted clause does not end
/// the sentence.
pub(crate) fn sentences(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut current = String::new();
        let mut quote: Option<char> = None;
        let chars: Vec<char> = trimmed.chars().collect();
        for (at, ch) in chars.iter().copied().enumerate() {
            if matches!(ch, '\'' | '"') {
                match quote {
                    Some(open) if open == ch => {
                        let previous = at.checked_sub(1).and_then(|i| chars.get(i)).copied();
                        let next = chars.get(at + 1).copied();
                        let after_next = chars.get(at + 2).copied();
                        if !(ch == '\''
                            && (is_contraction(previous, next)
                                || is_split_possessive(next, after_next)))
                        {
                            quote = None;
                        }
                    }
                    None => {
                        let previous = at.checked_sub(1).and_then(|i| chars.get(i)).copied();
                        let next = chars.get(at + 1).copied();
                        let after_next = chars.get(at + 2).copied();
                        let apostrophe = ch == '\''
                            && (previous.is_some_and(|c| c.is_alphanumeric())
                                || is_split_possessive(next, after_next));
                        if !apostrophe {
                            quote = Some(ch);
                        }
                    }
                    _ => {}
                }
            }
            current.push(ch);
            if matches!(ch, '.' | '!' | '?') && quote.is_none() {
                let mut look = at + 1;
                while let Some(next) = chars.get(look)
                    && next.is_whitespace()
                {
                    look += 1;
                }
                let next_significant = chars.get(look).copied();
                let boundary = match next_significant {
                    None => true,
                    Some('.') | Some(',') | Some(':') | Some(';') => false,
                    Some(next) => {
                        next.is_uppercase() || next == '\'' || next == '"' || next == '('
                    }
                } && !(ch == '.' && abbreviation_before(&chars, at));
                if boundary {
                    let sentence = current.trim();
                    if !sentence.is_empty() {
                        out.push((line, sentence.to_string()));
                    }
                    current.clear();
                }
            }
        }
        let tail = current.trim();
        if !tail.is_empty() {
            out.push((line, tail.to_string()));
        }
    }
    out
}

fn abbreviation_before(chars: &[char], at: usize) -> bool {
    let mut start = at;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    let token: String = chars[start..at].iter().collect();
    if token.is_empty() {
        return false;
    }
    let lower = token.to_ascii_lowercase();
    const ABBREVIATIONS: &[&str] = &[
        "no", "mr", "mrs", "ms", "dr", "prof", "sr", "jr", "st", "vs", "etc", "e.g", "i.e", "fig",
        "figs", "vol", "ch", "eq", "approx", "inc", "ltd", "corp", "co", "dept", "est", "al", "cf",
        "u.s", "u.k", "u.n",
    ];
    if ABBREVIATIONS.contains(&lower.as_str()) {
        return true;
    }
    token.chars().count() == 1 && token.chars().all(|ch| ch.is_uppercase())
}

/// Evaluate a truth-value question against a document's premises. The query is
/// the statement extracted by [`truth_query`].
pub fn evaluate_document(text: &str, query: &str) -> Result<Outcome, PropositionalError> {
    let glossary = ArgumentLexicon::from_document(text, query);
    let query_context = glossary.without(query);
    let query_formula =
        parse_formula_with_context(query, &query_context).map_err(|reason| PropositionalError {
            line: None,
            sentence: query.to_string(),
            reason,
        })?;
    let mut premises = Vec::new();
    let mut lines = Vec::new();
    for (line, sentence) in sentences(text) {
        let context = glossary.without(&sentence);
        let formula = parse_formula_with_context(&sentence, &context).map_err(|reason| {
            PropositionalError {
                line: Some(line),
                sentence: sentence.clone(),
                reason,
            }
        })?;
        premises.push(formula);
        lines.push(line);
    }
    if premises.is_empty() {
        return Err(PropositionalError {
            line: None,
            sentence: query.to_string(),
            reason: "no premises to evaluate".to_string(),
        });
    }
    let truth = decide(&premises, &query_formula).map_err(|reason| PropositionalError {
        line: None,
        sentence: query.to_string(),
        reason,
    })?;
    let mut atoms = BTreeSet::new();
    for premise in &premises {
        premise.collect_atoms(&mut atoms);
    }
    query_formula.collect_atoms(&mut atoms);
    let probes = if truth == Truth::Uncertain {
        vec![AbductiveProbe::question(
            query,
            "premises entail neither the statement nor its negation",
            vec![query.to_string()],
            "propositional:uncertain",
        )]
    } else {
        Vec::new()
    };
    Ok(Outcome {
        truth,
        atoms: atoms.len(),
        premises: lines,
        probes,
    })
}

fn decide(premises: &[Formula], query: &Formula) -> Result<Truth, String> {
    let mut all_atoms = BTreeSet::new();
    let mut formula_atoms = Vec::new();
    for formula in premises.iter().chain(std::iter::once(query)) {
        let mut atoms = BTreeSet::new();
        formula.collect_atoms(&mut atoms);
        all_atoms.extend(atoms.iter().cloned());
        formula_atoms.push(atoms);
    }
    if all_atoms.len() > MAX_ATOMS {
        return Err(format!(
            "propositional atom bound exceeded ({} > {MAX_ATOMS})",
            all_atoms.len()
        ));
    }
    // Union atoms that occur in the same clause: unrelated premises cannot
    // constrain the query unless their own component is inconsistent.
    let names: Vec<String> = all_atoms.into_iter().collect();
    let index: BTreeMap<String, usize> = names
        .iter()
        .enumerate()
        .map(|(i, name)| (name.clone(), i))
        .collect();
    let mut parent: Vec<usize> = (0..names.len()).collect();
    fn find(parent: &mut [usize], mut at: usize) -> usize {
        while parent[at] != at {
            parent[at] = parent[parent[at]];
            at = parent[at];
        }
        at
    }
    fn union(parent: &mut [usize], left: usize, right: usize) {
        let left = find(parent, left);
        let right = find(parent, right);
        if left != right {
            parent[right] = left;
        }
    }
    for atoms in &formula_atoms {
        let ids: Vec<usize> = atoms.iter().filter_map(|atom| index.get(atom).copied()).collect();
        for pair in ids.windows(2) {
            union(&mut parent, pair[0], pair[1]);
        }
    }
    let root_of = |parent: &mut [usize], formula_index: usize| -> Option<usize> {
        formula_atoms[formula_index]
            .iter()
            .filter_map(|atom| index.get(atom).copied())
            .map(|at| find(parent, at))
            .next()
    };
    let query_root = root_of(&mut parent, premises.len());
    // Every other component must be satisfiable; an inconsistent premise set
    // entails both a proposition and its negation, so it is not a verdict.
    let mut roots = BTreeSet::new();
    for formula_index in 0..premises.len() {
        if let Some(root) = root_of(&mut parent, formula_index) {
            roots.insert(root);
        }
    }
    for root in roots {
        if Some(root) == query_root {
            continue;
        }
        let component: Vec<&Formula> = premises
            .iter()
            .enumerate()
            .filter(|(at, _)| root_of(&mut parent, *at) == Some(root))
            .map(|(_, formula)| formula)
            .collect();
        if !is_satisfiable(&component, None) {
            return Err("the premises are inconsistent (a separate clause set is unsatisfiable)".to_string());
        }
    }
    let component: Vec<&Formula> = premises
        .iter()
        .enumerate()
        .filter(|(at, _)| root_of(&mut parent, *at) == query_root)
        .map(|(_, formula)| formula)
        .collect();
    if !is_satisfiable(&component, None) {
        return Err("the premises are inconsistent".to_string());
    }
    let not_query_unsat = !is_satisfiable(&component, Some((query, false)));
    let query_unsat = !is_satisfiable(&component, Some((query, true)));
    match (not_query_unsat, query_unsat) {
        (true, false) => Ok(Truth::True),
        (false, true) => Ok(Truth::False),
        (false, false) => Ok(Truth::Uncertain),
        (true, true) => Err("the premises are inconsistent".to_string()),
    }
}

// ---------------------------------------------------------------- SAT

fn is_satisfiable(premises: &[&Formula], query: Option<(&Formula, bool)>) -> bool {
    let mut atom_names = BTreeSet::new();
    for premise in premises {
        premise.collect_atoms(&mut atom_names);
    }
    if let Some((formula, _)) = query {
        formula.collect_atoms(&mut atom_names);
    }
    let names: Vec<String> = atom_names.into_iter().collect();
    if names.len() <= 20 {
        let index: BTreeMap<String, usize> = names
            .iter()
            .enumerate()
            .map(|(i, name)| (name.clone(), i))
            .collect();
        let total = 1u32 << names.len();
        let mut values = vec![false; names.len()];
        for mask in 0..total {
            for (i, value) in values.iter_mut().enumerate() {
                *value = (mask >> i) & 1 == 1;
            }
            if !premises
                .iter()
                .all(|premise| eval_formula(premise, &index, &values))
            {
                continue;
            }
            if let Some((formula, positive)) = query
                && eval_formula(formula, &index, &values) != positive
            {
                continue;
            }
            return true;
        }
        return false;
    }
    let mut atom_vars: BTreeMap<String, i32> = BTreeMap::new();
    for (index, name) in names.into_iter().enumerate() {
        atom_vars.insert(name, (index + 1) as i32);
    }
    let mut clauses: Vec<Vec<i32>> = Vec::new();
    let mut next = atom_vars.len() as i32 + 1;
    for premise in premises {
        let top = encode_formula(premise, &atom_vars, &mut next, &mut clauses);
        clauses.push(vec![top]);
    }
    if let Some((formula, positive)) = query {
        let top = encode_formula(formula, &atom_vars, &mut next, &mut clauses);
        clauses.push(vec![if positive { top } else { -top }]);
    }
    let variables = (next - 1).max(0) as usize;
    let mut assign = vec![0i8; variables + 1];
    sat_solve(&clauses, &mut assign)
}

fn eval_formula(formula: &Formula, atoms: &BTreeMap<String, usize>, values: &[bool]) -> bool {
    match formula {
        Formula::Atom(name) => values[atoms[name]],
        Formula::Not(inner) => !eval_formula(inner, atoms, values),
        Formula::Or(items) => items
            .iter()
            .any(|item| eval_formula(item, atoms, values)),
        Formula::Implies(left, right) => {
            !eval_formula(left, atoms, values) || eval_formula(right, atoms, values)
        }
    }
}

fn encode_formula(
    formula: &Formula,
    atoms: &BTreeMap<String, i32>,
    next: &mut i32,
    clauses: &mut Vec<Vec<i32>>,
) -> i32 {
    let fresh = |next: &mut i32| {
        let var = *next;
        *next += 1;
        var
    };
    match formula {
        Formula::Atom(name) => atoms
            .get(name)
            .copied()
            .unwrap_or_else(|| unreachable!("atom map complete")),
        Formula::Not(inner) => {
            let inner = encode_formula(inner, atoms, next, clauses);
            let var = fresh(next);
            clauses.push(vec![-var, -inner]);
            clauses.push(vec![var, inner]);
            var
        }
        Formula::Or(items) => {
            let child_vars: Vec<i32> = items
                .iter()
                .map(|item| encode_formula(item, atoms, next, clauses))
                .collect();
            let var = fresh(next);
            for child in &child_vars {
                clauses.push(vec![var, -*child]);
            }
            let mut clause = vec![-var];
            clause.extend(child_vars);
            clauses.push(clause);
            var
        }
        Formula::Implies(left, right) => {
            let left = encode_formula(left, atoms, next, clauses);
            let right = encode_formula(right, atoms, next, clauses);
            let var = fresh(next);
            // var <-> (-left or right)
            clauses.push(vec![-var, -left, right]);
            clauses.push(vec![var, left]);
            clauses.push(vec![var, -right]);
            var
        }
    }
}

fn sat_solve(clauses: &[Vec<i32>], assign: &mut [i8]) -> bool {
    loop {
        let mut changed = false;
        for clause in clauses {
            let mut satisfied = false;
            let mut unassigned = None;
            let mut unassigned_count = 0usize;
            for literal in clause {
                let var = literal.unsigned_abs() as usize;
                match assign[var] {
                    0 => {
                        unassigned = Some(*literal);
                        unassigned_count += 1;
                    }
                    value => {
                        let truth = (value > 0) == (*literal > 0);
                        if truth {
                            satisfied = true;
                            break;
                        }
                    }
                }
            }
            if satisfied {
                continue;
            }
            if unassigned_count == 0 {
                return false;
            }
            if unassigned_count == 1 {
                let literal = unassigned.expect("unit literal");
                let var = literal.unsigned_abs() as usize;
                let value = if literal > 0 { 1 } else { -1 };
                if assign[var] != 0 && assign[var] != value {
                    return false;
                }
                if assign[var] == 0 {
                    assign[var] = value;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut chosen = None;
    'clauses: for clause in clauses {
        let mut satisfied = false;
        for literal in clause {
            let var = literal.unsigned_abs() as usize;
            match assign[var] {
                0 => {
                    chosen = Some(var);
                    break 'clauses;
                }
                value if (value > 0) == (*literal > 0) => {
                    satisfied = true;
                    break;
                }
                _ => {}
            }
        }
        let _ = satisfied;
    }
    let Some(var) = chosen else {
        return true;
    };
    for value in [1i8, -1i8] {
        let mut branch = assign.to_vec();
        branch[var] = value;
        if sat_solve(clauses, &mut branch) {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------- parser

fn cleaned(input: &str) -> String {
    let mut text = input.trim().trim_end_matches(['.', '!', '?', ' ']).trim();
    loop {
        let next = strip_matching_quotes(text);
        if next.len() == text.len() {
            break;
        }
        text = next.trim();
    }
    text.to_string()
}

fn strip_matching_quotes(text: &str) -> &str {
    for quote in ['\'', '"'] {
        if text.len() >= 2 && text.starts_with(quote) && text.ends_with(quote) {
            return &text[1..text.len() - 1];
        }
    }
    text
}

fn strip_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let lower = text.to_ascii_lowercase();
    let prefix_lower = prefix.to_ascii_lowercase();
    if lower.starts_with(&prefix_lower) {
        Some(text[prefix.len()..].trim_start())
    } else {
        None
    }
}

fn strip_prefixes<'a>(text: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    prefixes.iter().find_map(|prefix| strip_prefix_ci(text, prefix))
}

fn strip_suffix_ci<'a>(text: &'a str, suffix: &str) -> Option<&'a str> {
    let lower = text.to_ascii_lowercase();
    let suffix_lower = suffix.to_ascii_lowercase();
    if lower.ends_with(&suffix_lower) {
        Some(text[..text.len() - suffix.len()].trim_end())
    } else {
        None
    }
}

fn is_contraction(previous: Option<char>, next: Option<char>) -> bool {
    previous.is_some_and(|ch| ch.is_alphanumeric()) && next.is_some_and(|ch| ch.is_alphanumeric())
}

/// A possessive suffix may be spaced (`children 's toy`); it is still an
/// apostrophe, not a closing or opening quote.
fn is_split_possessive(next: Option<char>, after_next: Option<char>) -> bool {
    next == Some('s') && after_next.is_some_and(|ch| !ch.is_alphanumeric())
}

/// Byte offsets of `needle` in `text`, ignoring quoted clauses and nested
/// brackets. Natural language has no punctuation escape, so this is the one
/// boundary scan shared by conditionals and disjunctions.
fn positions_outside_quotes(text: &str, needle: &str) -> Vec<usize> {
    let lower = text.to_ascii_lowercase();
    let needle_lower = needle.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut quote: Option<char> = None;
    let mut depth = 0i32;
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut at = 0usize;
    while at < chars.len() {
        let (byte_at, ch) = chars[at];
        let previous = at
            .checked_sub(1)
            .and_then(|index| chars.get(index))
            .map(|(_, ch)| *ch);
        let next = chars.get(at + 1).map(|(_, ch)| *ch);
        if matches!(ch, '\'' | '"') {
            match quote {
                Some(open) if open == ch => {
                    let after_next = chars.get(at + 2).map(|(_, ch)| *ch);
                    let apostrophe = ch == '\''
                        && (is_contraction(previous, next)
                            || is_split_possessive(next, after_next));
                    if !apostrophe {
                        quote = None;
                    }
                }
                None => {
                    // A single quote after a word is an apostrophe/possessive
                    // (`dinosaurs' diet`, `it's`, `children 's`), not an
                    // opening quote.
                    let after_next = chars.get(at + 2).map(|(_, ch)| *ch);
                    let apostrophe = ch == '\''
                        && (previous.is_some_and(|ch| ch.is_alphanumeric())
                            || is_split_possessive(next, after_next));
                    if !apostrophe {
                        quote = Some(ch);
                    }
                }
                _ => {}
            }
            at += 1;
            continue;
        }
        if quote.is_none() {
            match ch {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => depth -= 1,
                _ => {}
            }
            if depth <= 0
                && ch == needle_lower.chars().next().unwrap_or('\0')
                && lower[byte_at..].starts_with(&needle_lower)
            {
                out.push(byte_at);
                at += needle_lower.chars().count().max(1);
                continue;
            }
        }
        at += 1;
    }
    out
}

fn split_ci_once<'a>(text: &'a str, delimiter: &str) -> Option<(&'a str, &'a str)> {
    let at = positions_outside_quotes(text, delimiter)
        .into_iter()
        .next()?;
    Some((
        text[..at].trim(),
        text[at + delimiter.len()..].trim(),
    ))
}

fn only_adverbial_then(lower: &str) -> bool {
    let mut rest = lower;
    while let Some(at) = rest.find(" then ") {
        let before = rest[..at].trim_end();
        let previous = before
            .split_whitespace()
            .next_back()
            .unwrap_or("")
            .trim_matches(',');
        let adverbial = matches!(
            previous,
            "is" | "are"
                | "was"
                | "were"
                | "be"
                | "been"
                | "am"
                | "can"
                | "could"
                | "may"
                | "might"
                | "must"
                | "will"
                | "would"
                | "should"
                | "shall"
                | "do"
                | "does"
                | "did"
                | "has"
                | "have"
                | "had"
                | "and"
                | "but"
                | "so"
        );
        if !adverbial {
            return false;
        }
        rest = &rest[at + " then ".len()..];
    }
    true
}

fn canonical_atom(text: &str) -> Result<String, String> {
    let text = cleaned(text);
    let lower = format!(" {} ", text.to_ascii_lowercase());
    let has_if = lower.split_whitespace().any(|word| word == "if");
    if has_if {
        for marker in [", then ", " then "] {
            if lower.contains(marker) {
                return Err("unparsed logical connective in proposition".to_string());
            }
        }
    } else if !only_adverbial_then(&lower) {
        return Err("unparsed logical connective in proposition".to_string());
    }
    for marker in [
        " or either ",
        " it follows that ",
        " it can be inferred that ",
        " it is definitely the case that ",
        " we know that ",
        " we also know that ",
        " does not hold",
        " does not reflect reality",
        " does not correspond with reality",
        " has no merit",
    ] {
        if lower.contains(marker) {
            return Err("unparsed logical connective in proposition".to_string());
        }
    }
    let trimmed = lower.trim();
    if matches!(
        trimmed,
        "the statement" | "the claim" | "the notion" | "the idea"
    ) || trimmed.starts_with("the statement,")
        || trimmed.starts_with("the claim,")
    {
        return Err("incomplete assertion frame in proposition".to_string());
    }
    let words: Vec<String> = text
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '\''))
        .map(|word| word.trim_matches('\''))
        .filter(|word| !word.is_empty())
        .map(|word| word.to_ascii_lowercase())
        .collect();
    if words.is_empty() {
        return Err("empty proposition".to_string());
    }
    Ok(words.join(" "))
}

const POSITIVE_PREFIXES: &[&str] = &[
    "one may reasonably assume that ",
    "there is good reason to believe that ",
    "many people rightly believe that ",
    "it is a simple truth that ",
    "it is rational to believe that ",
    "it is reasonable to believe that ",
    "it is rational to agree that ",
    "it is a fact that ",
    "it is the case that ",
    "it is true that ",
    "it is clear that ",
    "it is fair to say that ",
    "it is definitely the case that ",
    "we can assume that ",
    "we know that ",
    "can be assumed that ",
    "it follows that ",
    "it can be inferred that ",
    "it is definitely true that ",
];

const NEGATIVE_PREFIXES: &[&str] = &[
    "it is not true that ",
    "it is not the case that ",
    "it is false that ",
    "it is untrue that ",
    "it is a common misconception that ",
    "some people mistakenly believe that ",
    "it is wrong that ",
];

const POSITIVE_SUFFIXES: &[&str] = &[
    " can be considered true",
    " can be considered right",
    " is true",
    " holds true",
    " is right",
    " is correct",
    " is valid",
    " is the case",
    " holds",
];

const NEGATIVE_SUFFIXES: &[&str] = &[
    " can be considered false",
    " does not correspond with reality",
    " does not reflect reality",
    " does not hold",
    " is not true",
    " is not the case",
    " is untrue",
    " is incorrect",
    " is false",
    " is wrong",
    " has no merit",
];

fn strip_claim_frame(text: &str) -> Option<(String, bool)> {
    let prefixes = [
        "the statement that states ",
        "the statement that ",
        "the statement, ",
        "the statement ",
        "the claim that ",
        "the claim, ",
        "the claim ",
        "the notion that ",
        "the idea that ",
    ];
    for prefix in prefixes {
        let Some(rest) = strip_prefix_ci(text, prefix) else {
            continue;
        };
        for (suffixes, negative) in [(POSITIVE_SUFFIXES, false), (NEGATIVE_SUFFIXES, true)] {
            for suffix in suffixes {
                if let Some(inner) = strip_suffix_ci(rest, suffix) {
                    let inner = inner.trim().trim_end_matches(',').trim();
                    if !inner.is_empty() {
                        return Some((inner.to_string(), negative));
                    }
                }
            }
        }
    }
    None
}

fn strip_quoted_claim(text: &str) -> Option<(String, bool)> {
    let text = text.trim();
    let quote = text.chars().next()?;
    if !matches!(quote, '\'' | '"') {
        return None;
    }
    for (suffixes, negative) in [(POSITIVE_SUFFIXES, false), (NEGATIVE_SUFFIXES, true)] {
        for suffix in suffixes {
            let Some(before_suffix) = strip_suffix_ci(text, suffix) else {
                continue;
            };
            let quoted = before_suffix.trim_end();
            if quoted.len() >= 2 && quoted.starts_with(quote) && quoted.ends_with(quote) {
                let inner = &quoted[quote.len_utf8()..quoted.len() - quote.len_utf8()];
                if !inner.trim().is_empty() {
                    return Some((inner.to_string(), negative));
                }
            }
        }
    }
    None
}

fn parse_formula_with_context(input: &str, context: &ArgumentLexicon) -> Result<Formula, String> {
    parse_formula_depth(input, 0, context)
}

fn parse_formula_depth(
    input: &str,
    depth: usize,
    context: &ArgumentLexicon,
) -> Result<Formula, String> {
    if depth > MAX_FRAME_DEPTH {
        return Err("frame nesting bound exceeded".to_string());
    }
    let text = cleaned(input);
    if text.is_empty() {
        return Err("empty proposition".to_string());
    }
    if let Some(rest) = strip_prefixes(&text, POSITIVE_PREFIXES) {
        return parse_formula_depth(rest, depth + 1, context);
    }
    if let Some(rest) = strip_prefixes(&text, NEGATIVE_PREFIXES) {
        return Ok(Formula::Not(Box::new(parse_formula_depth(rest, depth + 1, context)?)));
    }
    if let Some(rest) = strip_prefix_ci(&text, "those that suggest ") {
        for (suffix, negative) in [(" are right", false), (" are wrong", true)] {
            if let Some(inner) = strip_suffix_ci(rest, suffix) {
                let inner = parse_formula_depth(inner, depth + 1, context)?;
                return Ok(if negative {
                    Formula::Not(Box::new(inner))
                } else {
                    inner
                });
            }
        }
    }
    if let Some(rest) = strip_prefix_ci(&text, "those who suggest ") {
        for (suffix, negative) in [(" are right", false), (" are wrong", true)] {
            if let Some(inner) = strip_suffix_ci(rest, suffix) {
                let inner = parse_formula_depth(inner, depth + 1, context)?;
                return Ok(if negative {
                    Formula::Not(Box::new(inner))
                } else {
                    inner
                });
            }
        }
    }
    if let Some((inner, negative)) = strip_claim_frame(&text)
        .or_else(|| strip_quoted_claim(&text))
    {
        let inner = parse_formula_depth(&inner, depth + 1, context)?;
        return Ok(if negative {
            Formula::Not(Box::new(inner))
        } else {
            inner
        });
    }
    if let Some(formula) = parse_conditional(&text, depth, context)? {
        return Ok(formula);
    }
    if let Some(formula) = parse_disjunction(&text, depth, context)? {
        return Ok(formula);
    }
    if let Some(positive) = strip_inline_negation(&text) {
        return Ok(Formula::Not(Box::new(Formula::Atom(canonical_atom(
            &positive,
        )?))));
    }
    Ok(Formula::Atom(canonical_atom(&text)?))
}

/// Lower ordinary English inline negation on an atomic clause (after
/// conditionals and disjunctions have been parsed):
/// - `the token is not valid` -> `the token is valid`
/// - `tests do not pass` -> `tests pass`
///
/// Only applies when the positive form is exact without morphological guessing.
fn strip_inline_negation(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    for (neg, pos) in [
        (" is not ", " is "),
        (" are not ", " are "),
        (" was not ", " was "),
        (" were not ", " were "),
        (" will not ", " will "),
        (" shall not ", " shall "),
        (" must not ", " must "),
        (" may not ", " may "),
        (" cannot ", " can "),
        (" can not ", " can "),
        (" do not ", " "),
    ] {
        if let Some(at) = lower.find(neg) {
            let left = text[..at].trim_end();
            let right = text[at + neg.len()..].trim_start();
            if !left.is_empty() && !right.is_empty() {
                return Some(format!("{left}{pos}{right}"));
            }
        }
    }
    None
}

fn starts_consequent_frame(text: &str) -> bool {
    let text = text.trim_start();
    text.starts_with('\'')
        || text.starts_with('"')
        || strip_prefixes(text, POSITIVE_PREFIXES).is_some()
        || strip_prefixes(text, NEGATIVE_PREFIXES).is_some()
        || strip_prefix_ci(text, "those that suggest ").is_some()
        || strip_prefix_ci(text, "those who suggest ").is_some()
        || strip_claim_frame(text).is_some()
        || ["the statement", "the claim", "the notion", "the idea"]
            .iter()
            .any(|prefix| strip_prefix_ci(text, prefix).is_some())
}

fn parse_conditional(
    text: &str,
    depth: usize,
    context: &ArgumentLexicon,
) -> Result<Option<Formula>, String> {
    let frame = |condition: &str, consequent: &str| -> Result<Formula, String> {
        let condition = parse_formula_depth(condition, depth + 1, context)?;
        let consequent = parse_formula_depth(consequent, depth + 1, context)?;
        Ok(Formula::Implies(
            Box::new(condition),
            Box::new(consequent),
        ))
    };
    let unique = |mut results: Vec<Formula>| -> Result<Option<Formula>, String> {
        if results.is_empty() {
            return Ok(None);
        }
        let first = results.remove(0);
        if results.iter().any(|other| *other != first) {
            return Err("ambiguous conditional boundary".to_string());
        }
        Ok(Some(first))
    };
    if let Some(rest) = strip_prefix_ci(text, "if ") {
        let mut cuts: Vec<(usize, usize)> = Vec::new();
        for at in positions_outside_quotes(rest, ", then ") {
            cuts.push((at, ", then ".len()));
        }
        for at in positions_outside_quotes(rest, " then ") {
            if at == 0 || rest.as_bytes().get(at - 1) != Some(&b',') {
                cuts.push((at, " then ".len()));
            }
        }
        let mut valid = Vec::new();
        let mut fallback: Option<String> = None;
        for (at, length) in cuts {
            let condition = rest[..at].trim();
            let consequent = rest[at + length..].trim();
            let consequent = strip_prefix_ci(consequent, "then ").unwrap_or(consequent);
            match frame(condition, consequent) {
                Ok(formula) => valid.push(formula),
                Err(error) => {
                    fallback.get_or_insert(error);
                }
            }
        }
        if let Some(formula) = unique(valid)? {
            return Ok(Some(formula));
        }
        // Fallback for ordinary English comma-conditional without `then`:
        // `If the cache is stale, reads hit the primary database.`
        // Keeps the same uniqueness/ambiguity discipline as `so long as`.
        let mut comma_valid = Vec::new();
        for at in positions_outside_quotes(rest, ", ") {
            let condition = rest[..at].trim();
            let consequent = rest[at + 2..].trim();
            if !condition.is_empty()
                && !consequent.is_empty()
                && let Ok(formula) = frame(condition, consequent)
            {
                comma_valid.push(formula);
            }
        }
        if let Some(formula) = unique(comma_valid)? {
            return Ok(Some(formula));
        }
        return Err(fallback.unwrap_or_else(|| "conditional `if` has no `then` boundary".to_string()));
    }
    // `Unless B, A` -> `¬B → A`
    if let Some(rest) = strip_prefix_ci(text, "unless ") {
        let mut valid = Vec::new();
        for at in positions_outside_quotes(rest, ", ") {
            let exception = rest[..at].trim();
            let consequent = rest[at + 2..].trim();
            if !exception.is_empty()
                && !consequent.is_empty()
                && let Ok(exc) = parse_formula_depth(exception, depth + 1, context)
                && let Ok(cons) = parse_formula_depth(consequent, depth + 1, context)
            {
                valid.push(Formula::Implies(Box::new(Formula::Not(Box::new(exc))), Box::new(cons)));
            }
        }
        if let Some(formula) = unique(valid)? {
            return Ok(Some(formula));
        }
    }
    // `A only if B` -> `A → B`
    if let Some((consequent, condition)) = split_ci_once(text, " only if ")
        && !consequent.is_empty()
        && !condition.is_empty()
    {
        return frame(consequent, condition).map(Some);
    }
    // `A unless B` -> `¬B → A`
    if let Some((main, exception)) = split_ci_once(text, " unless ")
        && !main.is_empty()
        && !exception.is_empty()
    {
        let main_formula = parse_formula_depth(main, depth + 1, context)?;
        let exc_formula = parse_formula_depth(exception, depth + 1, context)?;
        return Ok(Some(Formula::Implies(
            Box::new(Formula::Not(Box::new(exc_formula))),
            Box::new(main_formula),
        )));
    }
    let fixed: &[(&str, &str)] = &[
        ("provided that ", ", we know that "),
        ("provided ", ", we know that "),
        ("should it be the case that ", ", it follows that "),
        ("given that ", ", it can be inferred that "),
        ("on the condition that ", ", it is definitely the case that "),
        ("assuming that ", ", we know that "),
        ("assuming ", ", we know that "),
        ("once we know that ", ", we also know that "),
        ("once we know ", ", we also know that "),
        ("when ", ", it follows that "),
        ("if it is true that ", ", it follows that "),
    ];
    for (prefix, marker) in fixed {
        if let Some(rest) = strip_prefix_ci(text, prefix)
            && let Some((condition, consequent)) = split_ci_once(rest, marker)
        {
            let condition = if *prefix == "when " {
                strip_suffix_ci(condition, " is true").unwrap_or(condition)
            } else {
                condition
            };
            return frame(condition, consequent).map(Some);
        }
    }
    let comma_frames: &[(&str, &str)] = &[
        ("whenever it is true that ", ""),
        ("whenever ", " is true, the following statement is also true: "),
        ("so long as ", ""),
    ];
    for (prefix, forced_marker) in comma_frames {
        let Some(rest) = strip_prefix_ci(text, prefix) else {
            continue;
        };
        if !forced_marker.is_empty() {
            if let Some((condition, consequent)) = split_ci_once(rest, forced_marker) {
                let condition = strip_suffix_ci(condition, " is true").unwrap_or(condition);
                return frame(condition, consequent).map(Some);
            }
            continue;
        }
        let cuts: Vec<usize> = positions_outside_quotes(rest, ", ");
        let mut valid = Vec::new();
        let mut cued = Vec::new();
        for at in cuts.into_iter().rev() {
            let condition = rest[..at].trim();
            let consequent = rest[at + 2..].trim();
            let condition = strip_suffix_ci(condition, " is true").unwrap_or(condition);
            if let Ok(formula) = frame(condition, consequent) {
                if starts_consequent_frame(consequent) {
                    cued.push(formula.clone());
                }
                valid.push(formula);
            }
        }
        if let Some(formula) = unique(cued)? {
            return Ok(Some(formula));
        }
        if let Some(formula) = unique(valid)? {
            return Ok(Some(formula));
        }
    }
    let trailing: &[(&str, &str, &str)] = &[
        ("whenever ", " is true, the statement ", " is also true"),
    ];
    for (prefix, marker, suffix) in trailing {
        let Some(rest) = strip_prefix_ci(text, prefix) else {
            continue;
        };
        if let Some((condition, mut consequent)) = split_ci_once(rest, marker) {
            if !suffix.is_empty() {
                if let Some(inner) = strip_suffix_ci(consequent, suffix) {
                    consequent = inner;
                } else {
                    continue;
                }
            }
            if !condition.is_empty() && !consequent.is_empty() {
                return frame(condition, consequent).map(Some);
            }
        }
    }
    Ok(None)
}

fn matching_correlative_or(text: &str) -> Option<usize> {
    let eithers: Vec<usize> = positions_outside_quotes(text, "either ")
        .into_iter()
        .filter(|at| {
            text[..*at]
                .chars()
                .next_back()
                .is_none_or(|ch| !ch.is_alphanumeric())
        })
        .collect();
    let ors = positions_outside_quotes(text, " or ");
    let mut depth = 0usize;
    let mut either_index = 0usize;
    let mut or_index = 0usize;
    while either_index < eithers.len() || or_index < ors.len() {
        let next_either = eithers.get(either_index).copied();
        let next_or = ors.get(or_index).copied();
        match (next_either, next_or) {
            (Some(either), Some(or)) if either < or => {
                depth += 1;
                either_index += 1;
            }
            (Some(_), None) => {
                depth += 1;
                either_index += 1;
            }
            (_, Some(or)) => {
                if depth == 0 {
                    return Some(or);
                }
                depth -= 1;
                or_index += 1;
            }
            (None, None) => break,
        }
    }
    None
}

fn parse_disjunction(
    text: &str,
    depth: usize,
    context: &ArgumentLexicon,
) -> Result<Option<Formula>, String> {
    let disjoin = |left: &str, right: &str| -> Result<Formula, String> {
        Ok(Formula::Or(vec![
            parse_formula_depth(left, depth + 1, context)?,
            parse_formula_depth(right, depth + 1, context)?,
        ]))
    };
    let collect = |rest: &str, marker: &str| -> Result<DisjunctionCandidates, String> {
        let positions = positions_outside_quotes(rest, marker);
        if positions.is_empty() {
            return Err(format!("disjunction has no `{marker}` boundary"));
        }
        let mut valid = Vec::new();
        let mut fallback: Option<String> = None;
        for at in positions {
            let left = rest[..at].trim();
            let right = rest[at + marker.len()..].trim();
            if left.is_empty() || right.is_empty() {
                fallback.get_or_insert_with(|| "empty disjunct".to_string());
                continue;
            }
            match disjoin(left, right) {
                Ok(formula) => {
                    valid.push((formula, left.to_string(), right.to_string()));
                }
                Err(error) => {
                    fallback.get_or_insert(error);
                }
            }
        }
        Ok((valid, fallback))
    };
    let resolve_scored = |valid: &[ScoredCandidate]| -> Option<Formula> {
        let cuts: Vec<crate::reading::CandidateCut> = valid
            .iter()
            .enumerate()
            .map(|(index, (formula, left, right))| {
                crate::reading::CandidateCut::new(format!("cut-{index}"), format!("{formula:?}"))
                    .requiring(&[left.as_str(), right.as_str()])
            })
            .collect();
        match crate::reading::resolve_candidates_with_lexicon(&cuts, context) {
            crate::reading::ReadingResolution::Chosen(chosen) => valid
                .iter()
                .find(|(formula, left, right)| {
                    format!("{formula:?}") == chosen.key
                        && *left == chosen.required[0]
                        && *right == chosen.required[1]
                })
                .map(|(formula, _, _)| formula.clone())
                .or_else(|| {
                    valid
                        .iter()
                        .find(|(formula, _, _)| format!("{formula:?}") == chosen.key)
                        .map(|(formula, _, _)| formula.clone())
                }),
            crate::reading::ReadingResolution::Frontier(_)
            | crate::reading::ReadingResolution::Refused(_) => None,
        }
    };
    let resolve_unique = |mut valid: Vec<ScoredCandidate>| -> Result<Option<Formula>, String> {
        if valid.is_empty() {
            return Ok(None);
        }
        let first = valid.remove(0).0;
        if valid.iter().any(|(other, _, _)| *other != first) {
            return Err("ambiguous disjunction boundary".to_string());
        }
        Ok(Some(first))
    };
    let candidate = |rest: &str, marker: &str| -> Result<Option<Formula>, String> {
        let (valid, fallback) = collect(rest, marker)?;
        if let Some(formula) = resolve_scored(&valid) {
            return Ok(Some(formula));
        }
        if let Some(formula) = resolve_unique(valid)? {
            return Ok(Some(formula));
        }
        Err(fallback.unwrap_or_else(|| "no disjunct boundary".to_string()))
    };
    if let Some(rest) = strip_prefix_ci(text, "either one or both of these statements are true: ") {
        return candidate(rest, ", or ");
    }
    if let Some(rest) = strip_prefix_ci(text, "at least one of two things is true: ") {
        return candidate(rest, ", or ");
    }
    if let Some(rest) = strip_prefix_ci(text, "either ") {
        let (valid, fallback) = collect(rest, " or ")?;
        if let Some(formula) = resolve_scored(&valid) {
            return Ok(Some(formula));
        }
        if let Some(at) = matching_correlative_or(rest) {
            let left = rest[..at].trim();
            let right = rest[at + " or ".len()..].trim();
            if !left.is_empty()
                && !right.is_empty()
                && let Ok(formula) = disjoin(left, right)
            {
                return Ok(Some(formula));
            }
        }
        if let Some(formula) = resolve_unique(valid)? {
            return Ok(Some(formula));
        }
        return Err(fallback.unwrap_or_else(|| "no disjunct boundary".to_string()));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truth_query_extracts_the_embedded_statement() {
        let question = "Based only on the premises, is this statement true, false, or uncertain: The lamp is on.";
        assert_eq!(truth_query(question).as_deref(), Some("The lamp is on."));
        assert_eq!(truth_query("What is the lamp?"), None);
    }

    #[test]
    fn factive_frames_and_reductio_entail_the_statement() {
        let text = "One may reasonably assume that if the statement that 'the lamp is on' is incorrect, then the door is open.\nProvided that the statement that 'the lamp is on' is incorrect, we know that some people mistakenly believe that the door is open.";
        let outcome = evaluate_document(text, "Those that suggest the lamp is on are right.").unwrap();
        assert_eq!(outcome.truth, Truth::True);
        assert_eq!(outcome.premises, vec![1, 2]);
    }

    #[test]
    fn modus_tollens_refutes_the_query() {
        let text = "It is a fact that if it is raining, then the ground is wet.\nIt is not true that the ground is wet.";
        let outcome = evaluate_document(text, "It is raining.").unwrap();
        assert_eq!(outcome.truth, Truth::False);
    }

    #[test]
    fn missing_premise_is_uncertain() {
        let text = "If it is raining, then the ground is wet.";
        let outcome = evaluate_document(text, "It is raining.").unwrap();
        assert_eq!(outcome.truth, Truth::Uncertain);
    }

    #[test]
    fn full_clause_disjunction_with_negation_derives_the_other_side() {
        let text = "Either the door is locked or the window is open.\nIt is not true that the door is locked.";
        let outcome = evaluate_document(text, "The window is open.").unwrap();
        assert_eq!(outcome.truth, Truth::True);
    }

    #[test]
    fn nested_disjunction_with_negated_branch_is_uncertain() {
        let text = "At least one of two things is true: either the lamp is on or the door is open, or either the window is open or the bell rings.\nThe claim that either the lamp is on or the door is open has no merit.";
        let outcome = evaluate_document(
            text,
            "It is a fact that either the window is open or the alarm sounds.",
        )
        .unwrap();
        assert_eq!(outcome.truth, Truth::Uncertain);
    }

    #[test]
    fn disjunction_with_quoted_consequent_conditionals_refutes_negation() {
        let text = "There is good reason to believe that either a feature is a dimension or exposure therapy is a method.\nWhenever it is true that a feature is a dimension, 'the door is locked' is true.\nOne may reasonably assume that if exposure therapy is a method, then the door is locked.";
        let outcome = evaluate_document(
            text,
            "The claim that the door is locked has no merit.",
        )
        .unwrap();
        assert_eq!(outcome.truth, Truth::False, "{outcome:?}");
    }

    #[test]
    fn nested_conditionals_try_each_then_boundary() {
        let text = "One may reasonably assume that if if the lamp is on, then the door is open, then the bell rings.\nWhen the lamp is on is true, it follows that the door is open.";
        let outcome = evaluate_document(text, "The bell rings.").unwrap();
        assert_eq!(outcome.truth, Truth::True);
    }

    #[test]
    fn conditional_with_nested_if_antecedent_is_parsed() {
        let text = "Whenever it is true that if the lamp is on, then the door is open, 'the bell rings' is true.\nThe claim that the bell rings does not correspond with reality.";
        let outcome = evaluate_document(text, "The claim that the lamp is on is true.").unwrap();
        assert_eq!(outcome.truth, Truth::True);
    }

    #[test]
    fn nested_either_disjunction_selects_the_unique_valid_boundary() {
        let text = "It is a fact that either if the lamp is on, then the door is open or either the window is open or the bell rings.\nIt is not the case that the lamp is on.";
        let outcome = evaluate_document(text, "The window is open or the bell rings.").unwrap();
        assert_eq!(outcome.truth, Truth::Uncertain);
    }


    #[test]
    fn embedded_either_phrase_is_an_atom_not_a_disjunction() {
        let text = "When if the lamp is on, then the door opens when the bell rings is true, it follows that the window is open.\nIf the lamp is on, then the door opens when the bell rings.";
        let outcome = evaluate_document(text, "The window is open.").unwrap();
        assert_eq!(outcome.truth, Truth::True);
        let text = "The claim that the bell is either ringing, buzzing or silent is true.";
        let outcome = evaluate_document(text, "The bell is either ringing, buzzing or silent.").unwrap();
        assert_eq!(outcome.truth, Truth::True);
    }

    #[test]
    fn possessive_apostrophe_does_not_hide_conditional_marker() {
        let text = "When dinosaurs' diet is known is true, it follows that if it rains, then the ground is wet.\nDinosaurs' diet is known.";
        let outcome =
            evaluate_document(text, "If it rains then the ground is wet.").expect("conditional");
        assert_eq!(outcome.truth, Truth::True);
    }

    #[test]
    fn comma_conditional_prefers_quoted_consequent_over_condition_lists() {
        let text = "Whenever it is true that gems include garnet, pyroxene, and organic stones, 'the lamp is on' is true.\nGems include garnet, pyroxene, and organic stones.";
        let outcome = evaluate_document(text, "The lamp is on.").expect("quoted consequent");
        assert_eq!(outcome.truth, Truth::True);
    }

    #[test]
    fn correlative_either_matches_outer_or_across_nested_either() {
        let text = "It is a fact that either either the lamp is on or the door is open or the window is open.\nThe claim that either the lamp is on or the door is open has no merit.";
        let outcome = evaluate_document(text, "The window is open.").expect("nested either");
        assert_eq!(outcome.truth, Truth::True);
    }

    #[test]
    fn nested_quoted_claim_consequent_parses_without_quote_collision() {
        let text = "Whenever it is true that it rains, 'if the ground is wet, then the statement 'the door is open' can be considered false' is true.\nIt rains.\nThe ground is wet.";
        let outcome = evaluate_document(text, "The door is open.").expect("nested quoted claim");
        assert_eq!(outcome.truth, Truth::False);
    }

    #[test]
    fn content_adverb_then_is_not_a_conditional_leftover() {
        let text = "Provided that nonpotable substances can then enter the potable water system, we know that atheists often use a similar argument to undermine theism.";
        let outcome = evaluate_document(
            text,
            "Atheists often use a similar argument to undermine theism.",
        )
        .expect("can then");
        assert_eq!(outcome.truth, Truth::Uncertain);
        let text = "Provided that natural buttermilk is dried and then sold to pancake companies, we know that atheists often use a similar argument to undermine theism.";
        let outcome = evaluate_document(
            text,
            "Atheists often use a similar argument to undermine theism.",
        )
        .expect("and then");
        assert_eq!(outcome.truth, Truth::Uncertain);
    }

    #[test]
    fn sentence_boundaries_keep_internal_periods_before_lowercase_or_punctuation() {
        let parts = sentences("The a. cost is high. Next is one.");
        assert_eq!(parts.len(), 2, "{parts:?}");
        assert!(parts[0].1.contains("a. cost"), "{parts:?}");
        let parts = sentences("Provided that the lamp is on. , we know that the door is open.");
        assert_eq!(parts.len(), 1, "{parts:?}");
    }

    #[test]
    fn whole_argument_glossary_resolves_ambiguous_disjunction() {
        let text = "Either either acids corrode metal or oxygen deficiency causes subnormal or ill health or grasshoppers have shells.\nThose that suggest either acids corrode metal or oxygen deficiency causes subnormal or ill health are wrong.";
        let outcome = evaluate_document(text, "Grasshoppers have shells.").expect("glossary");
        assert_eq!(outcome.truth, Truth::True);
        let text = "We know that either money funds invest in short-term IOUs issued by corporations, banks or government agencies or time units can be seconds, weeks, or years.\nProvided that money funds invest in short-term IOUs issued by corporations, banks or government agencies, we know that female polar bears enter dens.\nShould it be the case that time units can be seconds, weeks, or years, it follows that female polar bears enter dens.";
        let outcome =
            evaluate_document(text, "Female polar bears enter dens.").expect("glossary list");
        assert_eq!(outcome.truth, Truth::True);
    }

    #[test]
    fn spaced_possessive_inside_quotes_preserves_outer_frame_boundary() {
        let text = "Given that the notion that 'either the lamp is on or the children 's toy is here' is untrue, it can be inferred that the door is open.\nIt is not true that either the lamp is on or the children 's toy is here.";
        let outcome = evaluate_document(text, "The door is open.").expect("spaced possessive");
        assert_eq!(outcome.truth, Truth::True);
        let parts = sentences("Given that 'the children 's toy is here. Next' is true.");
        assert_eq!(parts.len(), 1, "{parts:?}");
    }

    #[test]
    fn glossary_prefers_longer_attested_clause_over_short_fragment() {
        let context = ArgumentLexicon::from_sentences([
            "Those that suggest either the lamp is on or the door is open are wrong.",
            "The claim that the window is open is false.",
            "The switch was released.",
        ]);
        let text = "at least one of two things is true: either the lamp is on or the door is open, or either the window is open or the bell rings if the switch is pulled, pressed, or released";
        let formula = parse_formula_with_context(text, &context).expect("long attested side wins");
        let expected = Formula::Or(vec![
            Formula::Or(vec![
                Formula::Atom("the lamp is on".to_string()),
                Formula::Atom("the door is open".to_string()),
            ]),
            Formula::Or(vec![
                Formula::Atom("the window is open".to_string()),
                Formula::Atom(
                    "the bell rings if the switch is pulled pressed or released".to_string(),
                ),
            ]),
        ]);
        assert_eq!(formula, expected);
    }

    #[test]
    fn outside_the_fragment_is_a_named_error() {
        let error = evaluate_document("If it is raining.", "It is raining.").unwrap_err();
        assert!(error.to_string().contains("then"), "{error}");
    }

    #[test]
    fn multihop_comma_conditional_chain_entails_conclusion() {
        let doc = "If the cache is stale, reads hit the primary database. \
                   If reads hit the primary database, latency rises. \
                   If latency rises, the alert fires. \
                   The cache is stale.";
        let outcome = evaluate_document(doc, "The alert fires.").expect("entailed");
        assert_eq!(outcome.truth, Truth::True);
    }

    #[test]
    fn only_if_and_unless_evaluate_exactly() {
        let doc = "Deploy proceeds only if tests pass. Tests do not pass.";
        let outcome = evaluate_document(doc, "Deploy proceeds.").expect("only if");
        assert_eq!(outcome.truth, Truth::False);

        let doc = "Access is denied unless the token is valid. The token is not valid.";
        let outcome = evaluate_document(doc, "Access is denied.").expect("unless");
        assert_eq!(outcome.truth, Truth::True);

        let doc = "Unless approval is revoked, the rule remains active. Approval is not revoked.";
        let outcome =
            evaluate_document(doc, "The rule remains active.").expect("leading unless");
        assert_eq!(outcome.truth, Truth::True);
    }
}
