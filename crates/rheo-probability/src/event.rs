//! An event over a space: a predicate on a face, a count of faces, a sum, or
//! all faces being equal, composed with `not`, `and`, and `or`.
//!
//! The grammar is closed: comparison cues, parity, coin names, numeric lists,
//! and count quantifiers. An event the grammar cannot name is refused, never
//! guessed. The label is the mirror of the parse: the same tree reads back.

use crate::space::Space;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Predicate {
    Equal(u32),
    AnyOf(Vec<u32>),
    Even,
    Odd,
    AtLeast(u32),
    AtMost(u32),
    Greater(u32),
    Less(u32),
    Between(u32, u32),
    True,
}

impl Predicate {
    pub fn matches(&self, value: u32) -> bool {
        match self {
            Self::Equal(face) => value == *face,
            Self::AnyOf(faces) => faces.contains(&value),
            Self::Even => value.is_multiple_of(2),
            Self::Odd => value % 2 == 1,
            Self::AtLeast(bound) => value >= *bound,
            Self::AtMost(bound) => value <= *bound,
            Self::Greater(bound) => value > *bound,
            Self::Less(bound) => value < *bound,
            Self::Between(low, high) => (*low..=*high).contains(&value),
            Self::True => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Atom {
    /// One face; only valid when the space has one trial.
    Face(Predicate),
    /// The sum of all faces.
    Sum(Predicate),
    /// Every face equal.
    AllEqual,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Atom(Atom),
    /// How many trials satisfy the face predicate (`exactly`, `at least`, ...).
    Count {
        predicate: Predicate,
        min: usize,
        max: usize,
    },
    Not(Box<Event>),
    And(Box<Event>, Box<Event>),
    Or(Box<Event>, Box<Event>),
}

impl Event {
    pub fn matches(&self, outcome: &[u32]) -> bool {
        match self {
            Self::Atom(Atom::Face(predicate)) => {
                outcome.first().is_some_and(|face| predicate.matches(*face))
            }
            Self::Atom(Atom::Sum(predicate)) => {
                predicate.matches(outcome.iter().copied().sum::<u32>())
            }
            Self::Atom(Atom::AllEqual) => outcome.windows(2).all(|pair| pair[0] == pair[1]),
            Self::Count {
                predicate,
                min,
                max,
            } => {
                let count = outcome
                    .iter()
                    .filter(|face| predicate.matches(**face))
                    .count();
                (*min..=*max).contains(&count)
            }
            Self::Not(inner) => !inner.matches(outcome),
            Self::And(left, right) => left.matches(outcome) && right.matches(outcome),
            Self::Or(left, right) => left.matches(outcome) || right.matches(outcome),
        }
    }

    fn literals(&self, out: &mut Vec<(bool, u32)>) {
        match self {
            Self::Atom(Atom::Face(predicate)) => collect_literals(predicate, false, out),
            Self::Atom(Atom::Sum(predicate)) => collect_literals(predicate, true, out),
            Self::Atom(Atom::AllEqual) => {}
            Self::Count { predicate, .. } => collect_literals(predicate, false, out),
            Self::Not(inner) => inner.literals(out),
            Self::And(left, right) | Self::Or(left, right) => {
                left.literals(out);
                right.literals(out);
            }
        }
    }
}

fn collect_literals(predicate: &Predicate, sum: bool, out: &mut Vec<(bool, u32)>) {
    match predicate {
        Predicate::Equal(value) => out.push((sum, *value)),
        Predicate::AnyOf(values) => {
            for value in values {
                out.push((sum, *value));
            }
        }
        _ => {}
    }
}

/// Refuse a literal face or sum the declared space cannot produce.
pub(crate) fn validate(event: &Event, space: &Space) -> Result<(), String> {
    let face_high = space
        .trials
        .iter()
        .map(|trial| trial.sides)
        .max()
        .unwrap_or(0);
    let sum_low = space.len() as u32;
    let sum_high: u32 = space.trials.iter().map(|trial| trial.sides).sum();
    let mut literals = Vec::new();
    event.literals(&mut literals);
    for (sum, literal) in literals {
        let (low, high) = if sum {
            (sum_low, sum_high)
        } else {
            (1, face_high)
        };
        if literal < low || literal > high {
            return Err(format!("value {literal} is outside {low}..={high}"));
        }
    }
    Ok(())
}

/// True when the prompt is only a space (the event region is empty), so a bare
/// space is a roll. Articles and a roll verb are not content.
pub(crate) fn is_bare(words: &[&str]) -> bool {
    let mut words = meaningful(words);
    while words
        .first()
        .is_some_and(|word| matches!(*word, "and" | "then"))
    {
        words.remove(0);
    }
    words.iter().all(|word| matches!(*word, "a" | "an" | "the"))
}

fn meaningful<'a>(words: &[&'a str]) -> Vec<&'a str> {
    words
        .iter()
        .copied()
        .filter(|word| !FILLER.contains(word))
        .collect()
}

const FILLER: &[&str] = &[
    "what",
    "is",
    "are",
    "was",
    "were",
    "does",
    "do",
    "did",
    "will",
    "would",
    "can",
    "could",
    "should",
    "probability",
    "chance",
    "odds",
    "likelihood",
    "likely",
    "that",
    "then",
    "it",
    "there",
    "result",
    "results",
    "outcome",
    "outcomes",
    "roll",
    "rolls",
    "rolled",
    "rolling",
    "flip",
    "flips",
    "flipped",
    "flipping",
    "toss",
    "tosses",
    "tossed",
    "tossing",
    "throw",
    "throws",
    "threw",
    "throwing",
    "land",
    "lands",
    "landed",
    "landing",
    "get",
    "gets",
    "getting",
    "got",
    "gotten",
    "show",
    "shows",
    "showed",
    "showing",
    "come",
    "comes",
    "coming",
    "on",
    "in",
    "for",
    "with",
    "by",
    "as",
    "from",
    "when",
    "if",
    "fair",
    "standard",
    "regular",
    "times",
    "time",
];

pub(crate) fn parse(
    words: &[&str],
    trials: usize,
    coin: bool,
    notation: &str,
) -> Result<(Event, String), String> {
    let mut filtered = meaningful(words);
    while filtered
        .first()
        .is_some_and(|word| matches!(*word, "and" | "then"))
    {
        filtered.remove(0);
    }
    if filtered.is_empty() {
        return Err(no_event_error(notation));
    }
    let mut parser = Parser {
        words: &filtered,
        pos: 0,
        trials,
        coin,
        notation,
    };
    let (event, label) = parser.parse_or()?;
    if parser.pos < filtered.len() {
        return Err(format!(
            "unparsed event text `{}`\n{try_lines}",
            filtered[parser.pos..].join(" "),
            try_lines = suggestions(notation),
        ));
    }
    Ok((event, label))
}

struct Parser<'a> {
    words: &'a [&'a str],
    pos: usize,
    trials: usize,
    coin: bool,
    notation: &'a str,
}

impl<'a> Parser<'a> {
    fn at(&self, index: usize) -> Option<&'a str> {
        self.words.get(index).copied()
    }

    fn peek(&self) -> Option<&'a str> {
        self.at(self.pos)
    }

    fn skip_articles(&self, mut index: usize) -> usize {
        while matches!(self.at(index), Some("a") | Some("an") | Some("the")) {
            index += 1;
        }
        index
    }

    /// Articles and a leading preposition may precede a cue (`the probability
    /// of rolling a sum`); they are not part of the cue.
    fn cue_index(&self, mut index: usize) -> usize {
        while matches!(
            self.at(index),
            Some("a" | "an" | "the" | "of" | "for" | "on" | "in")
        ) {
            index += 1;
        }
        index
    }

    fn parse_or(&mut self) -> Result<(Event, String), String> {
        let (mut event, mut label) = self.parse_and()?;
        while self.peek() == Some("or") {
            self.pos += 1;
            let (right, right_label) = self.parse_and()?;
            label = format!("{label} or {right_label}");
            event = Event::Or(Box::new(event), Box::new(right));
        }
        Ok((event, label))
    }

    fn parse_and(&mut self) -> Result<(Event, String), String> {
        let (mut event, mut label) = self.parse_unary()?;
        while self.peek() == Some("and") {
            self.pos += 1;
            let (right, right_label) = self.parse_unary()?;
            label = format!("{label} and {right_label}");
            event = Event::And(Box::new(event), Box::new(right));
        }
        Ok((event, label))
    }

    fn parse_unary(&mut self) -> Result<(Event, String), String> {
        let cue = self.cue_index(self.pos);
        if self.at(cue) == Some("not") {
            self.pos = cue + 1;
            if self.face_start(self.pos) {
                let (predicate, face, _core) = self.parse_face()?;
                if self.trials > 1 {
                    let label = format!("no {} shows {face}", self.singular_noun());
                    return Ok((
                        Event::Count {
                            predicate,
                            min: 0,
                            max: 0,
                        },
                        label,
                    ));
                }
                return Ok((
                    Event::Not(Box::new(Event::Atom(Atom::Face(predicate)))),
                    format!("not {face}"),
                ));
            }
            let (inner, label) = self.parse_unary()?;
            return Ok((Event::Not(Box::new(inner)), format!("not ({label})")));
        }
        if let Some((quantifier, cue_len)) = self.quantifier(cue) {
            self.pos = cue + cue_len;
            let (predicate, face, _core) = self.parse_face()?;
            let label = count_label(&quantifier, &face, self.coin);
            let (min, max) = quantifier.bounds(self.trials);
            return Ok((
                Event::Count {
                    predicate,
                    min,
                    max,
                },
                label,
            ));
        }
        self.parse_atom()
    }

    fn parse_atom(&mut self) -> Result<(Event, String), String> {
        let cue = self.cue_index(self.pos);
        if matches!(self.at(cue), Some("sum" | "total" | "totals")) {
            self.pos = cue + 1;
            let (predicate, label) = self.parse_sum()?;
            return Ok((Event::Atom(Atom::Sum(predicate)), label));
        }
        if matches!(
            self.at(cue),
            Some("doubles" | "double" | "same" | "matching")
        ) {
            self.pos = cue + 1;
            while matches!(
                self.peek(),
                Some("number" | "numbers" | "face" | "faces" | "value" | "values")
            ) {
                self.pos += 1;
            }
            return Ok((
                Event::Atom(Atom::AllEqual),
                "all trials show the same face".to_string(),
            ));
        }
        let (predicate, face, core) = self.parse_face()?;
        if self.trials == 1 {
            Ok((Event::Atom(Atom::Face(predicate)), face))
        } else {
            Err(ambiguous_error(self.notation, &face, &core))
        }
    }

    fn parse_face(&mut self) -> Result<(Predicate, String, String), String> {
        let start = self.pos;
        while self.pos < self.words.len() {
            let word = self.words[self.pos];
            if word == "or" {
                if self.list_continues(self.pos + 1) || self.suffix_continues(self.pos + 1) {
                    self.pos += 1;
                    continue;
                }
                break;
            }
            if word == "and" {
                // A range cue owns its `and`: `between 2 and 4` is one
                // predicate, not a conjunction of two faces. Splitting it made
                // the face path answer `0` for a range it could not read.
                let range = self.words[start..self.pos]
                    .iter()
                    .any(|word| *word == "between");
                if self.suffix_continues(self.pos + 1)
                    || (range && self.list_continues(self.pos + 1))
                {
                    self.pos += 1;
                    continue;
                }
                break;
            }
            self.pos += 1;
        }
        let slice = &self.words[start..self.pos];
        parse_predicate(slice).ok_or_else(|| no_event_error(self.notation))
    }

    fn parse_sum(&mut self) -> Result<(Predicate, String), String> {
        while matches!(self.peek(), Some("of" | "is" | "equals" | "to" | "the")) {
            self.pos += 1;
        }
        let start = self.pos;
        while self.pos < self.words.len() {
            let word = self.words[self.pos];
            if word == "and" || word == "or" {
                if self.sum_continues(self.pos + 1) {
                    self.pos += 1;
                    continue;
                }
                break;
            }
            self.pos += 1;
        }
        let slice = &self.words[start..self.pos];
        let (predicate, _face, _core) = parse_predicate(slice).ok_or_else(|| {
            format!(
                "the question names a sum but no value\n{}",
                suggestions(self.notation)
            )
        })?;
        let label = sum_label(&predicate);
        Ok((predicate, label))
    }

    fn list_continues(&self, index: usize) -> bool {
        let index = self.skip_articles(index);
        self.at(index).and_then(crate::space::number).is_some()
    }

    fn suffix_continues(&self, index: usize) -> bool {
        let index = self.skip_articles(index);
        matches!(
            self.at(index),
            Some(
                "more"
                    | "less"
                    | "fewer"
                    | "greater"
                    | "higher"
                    | "lower"
                    | "above"
                    | "below"
                    | "under"
                    | "up"
            )
        )
    }

    fn sum_continues(&self, index: usize) -> bool {
        let index = self.skip_articles(index);
        self.at(index).and_then(crate::space::number).is_some()
    }

    fn face_start(&self, index: usize) -> bool {
        let index = self.skip_articles(index);
        let Some(word) = self.at(index) else {
            return false;
        };
        crate::space::number(word).is_some()
            || matches!(word, "even" | "odd" | "heads" | "head" | "tails" | "tail")
            || (matches!(word, "one" | "either" | "any")
                && matches!(self.at(index + 1), Some("side" | "sides")))
    }

    fn plural_face_at(&self, index: usize) -> bool {
        let index = self.skip_articles(index);
        match self.at(index) {
            Some("heads" | "tails") => true,
            Some(word) => word.ends_with('s') && crate::space::number(word).is_some(),
            None => false,
        }
    }

    fn number_at(&self, index: usize) -> Option<u32> {
        self.at(index).and_then(crate::space::number)
    }

    fn quantifier(&self, pos: usize) -> Option<(Quantifier, usize)> {
        let word = self.at(pos)?;
        if matches!(word, "all" | "every" | "each" | "both") {
            return Some((Quantifier::All, 1));
        }
        if matches!(word, "any" | "some") && !matches!(self.at(pos + 1), Some("side" | "sides")) {
            return Some((Quantifier::Any, 1));
        }
        if word == "none" {
            return Some((Quantifier::None, 1));
        }
        if let Some((cue, bound, cue_len)) = self.comparison(pos) {
            if self.plural_face_at(pos + cue_len) {
                return Some((cue.quantifier(bound as usize), cue_len));
            }
            if cue == Cue::AtLeast && bound == 1 && self.face_start(pos + cue_len) {
                return Some((Quantifier::AtLeast(1), cue_len));
            }
            return None;
        }
        if word == "exactly"
            && let Some(bound) = self.number_at(pos + 1)
        {
            if self.plural_face_at(pos + 2) {
                return Some((Quantifier::Exact(bound as usize), 2));
            }
            if bound == 1 && self.face_start(pos + 2) {
                return Some((Quantifier::Exact(1), 2));
            }
            return None;
        }
        if word == "no" && self.face_start(pos + 1) {
            return Some((Quantifier::None, 1));
        }
        // `3 or more sixes`, `3 or fewer sixes`.
        if let Some(bound) = self.number_at(pos)
            && matches!(self.at(pos + 1), Some("or" | "and"))
            && let Some(direction) = self.at(pos + 2)
        {
            if matches!(direction, "more" | "greater" | "higher") && self.plural_face_at(pos + 3) {
                return Some((Quantifier::AtLeast(bound as usize), 3));
            }
            if matches!(direction, "less" | "fewer" | "lower") && self.plural_face_at(pos + 3) {
                return Some((Quantifier::AtMost(bound as usize), 3));
            }
        }
        None
    }

    fn comparison(&self, pos: usize) -> Option<(Cue, u32, usize)> {
        let a = self.at(pos)?;
        let b = self.at(pos + 1);
        match (a, b) {
            ("at", Some("least")) => self.number_at(pos + 2).map(|k| (Cue::AtLeast, k, 3)),
            ("at", Some("most")) => self.number_at(pos + 2).map(|k| (Cue::AtMost, k, 3)),
            ("more", Some("than")) => self.number_at(pos + 2).map(|k| (Cue::MoreThan, k, 3)),
            ("less", Some("than")) => self.number_at(pos + 2).map(|k| (Cue::LessThan, k, 3)),
            ("no", Some("fewer")) if self.at(pos + 2) == Some("than") => {
                self.number_at(pos + 3).map(|k| (Cue::AtLeast, k, 4))
            }
            ("no", Some("more")) if self.at(pos + 2) == Some("than") => {
                self.number_at(pos + 3).map(|k| (Cue::AtMost, k, 4))
            }
            ("not", Some("less")) if self.at(pos + 2) == Some("than") => {
                self.number_at(pos + 3).map(|k| (Cue::AtLeast, k, 4))
            }
            ("not", Some("more")) if self.at(pos + 2) == Some("than") => {
                self.number_at(pos + 3).map(|k| (Cue::AtMost, k, 4))
            }
            ("minimum", Some("of")) => self.number_at(pos + 2).map(|k| (Cue::AtLeast, k, 3)),
            ("maximum", Some("of")) => self.number_at(pos + 2).map(|k| (Cue::AtMost, k, 3)),
            _ => None,
        }
    }

    fn singular_noun(&self) -> &'static str {
        if self.coin { "coin" } else { "die" }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cue {
    AtLeast,
    AtMost,
    MoreThan,
    LessThan,
}

impl Cue {
    fn quantifier(self, bound: usize) -> Quantifier {
        match self {
            Self::AtLeast => Quantifier::AtLeast(bound),
            Self::AtMost => Quantifier::AtMost(bound),
            Self::MoreThan => Quantifier::MoreThan(bound),
            Self::LessThan => Quantifier::LessThan(bound),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quantifier {
    Exact(usize),
    AtLeast(usize),
    AtMost(usize),
    MoreThan(usize),
    LessThan(usize),
    All,
    Any,
    None,
}

impl Quantifier {
    fn bounds(self, trials: usize) -> (usize, usize) {
        match self {
            Self::Exact(count) => (count, count),
            Self::AtLeast(count) => (count, trials),
            Self::AtMost(count) => (0, count.min(trials)),
            Self::MoreThan(count) => (count.saturating_add(1), trials),
            Self::LessThan(count) => (0, count.saturating_sub(1)),
            Self::All => (trials, trials),
            Self::Any => (1, trials),
            Self::None => (0, 0),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Exact(_) => "exactly",
            Self::AtLeast(_) | Self::Any => "at least",
            Self::AtMost(_) => "at most",
            Self::MoreThan(_) => "more than",
            Self::LessThan(_) => "fewer than",
            Self::All => "every",
            Self::None => "no",
        }
    }

    fn bound(self) -> Option<usize> {
        match self {
            Self::Exact(count)
            | Self::AtLeast(count)
            | Self::AtMost(count)
            | Self::MoreThan(count)
            | Self::LessThan(count) => Some(count),
            Self::All | Self::Any | Self::None => None,
        }
    }
}

fn count_label(quantifier: &Quantifier, face: &str, coin: bool) -> String {
    let singular = if coin { "coin" } else { "die" };
    let plural = if coin { "coins" } else { "dice" };
    if *quantifier == Quantifier::All {
        return format!("every {singular} shows {face}");
    }
    if *quantifier == Quantifier::Any {
        return format!("at least one {singular} shows {face}");
    }
    if *quantifier == Quantifier::None {
        return format!("no {singular} shows {face}");
    }
    let count = quantifier.bound().unwrap_or(0);
    let noun = if count == 1 { singular } else { plural };
    let verb = if count == 1 { "shows" } else { "show" };
    format!("{} {count} {noun} {verb} {face}", quantifier.label())
}

fn ambiguous_error(notation: &str, face: &str, core: &str) -> String {
    format!(
        "the event is ambiguous for several trials: say sum, a count, or all\n  try: {notation}: sum {core}\n       {notation}: at least one {core}\n       {notation}: all {core}\n  face: {face}"
    )
}

fn no_event_error(notation: &str) -> String {
    format!(
        "the question states no recognizable event\n{}",
        suggestions(notation)
    )
}

fn suggestions(notation: &str) -> String {
    format!(
        "  try: {notation}: sum 7\n       {notation}: at least one 6\n       {notation}: doubles"
    )
}

fn find_seq(words: &[&str], sequence: &[&str]) -> Option<usize> {
    if sequence.is_empty() || words.len() < sequence.len() {
        return None;
    }
    (0..=words.len() - sequence.len()).find(|&at| &words[at..at + sequence.len()] == sequence)
}

fn first_cue(words: &[&str], cues: &[&[&str]]) -> Option<usize> {
    cues.iter().filter_map(|cue| find_seq(words, cue)).min()
}

fn number_token(word: &str) -> Option<u32> {
    crate::space::number(word)
}

fn next_number(words: &[&str], from: usize) -> Option<u32> {
    words
        .get(from..)?
        .iter()
        .find_map(|word| number_token(word))
}

/// `(predicate, face phrase, sum core)`: the face reads with an article
/// (`a 1 or a 2`), the core reads inside a sum (`a sum of 1 or 2`).
type Phrase = (Predicate, String, String);

fn parse_predicate(words: &[&str]) -> Option<Phrase> {
    if find_seq(words, &["either", "side"]).is_some()
        || find_seq(words, &["any", "side"]).is_some()
        || find_seq(words, &["either", "of", "the", "sides"]).is_some()
    {
        return Some((
            Predicate::True,
            "either side".to_string(),
            "either side".to_string(),
        ));
    }
    if find_seq(words, &["one", "side"]).is_some()
        || find_seq(words, &["a", "side"]).is_some()
        || find_seq(words, &["one", "of", "the", "sides"]).is_some()
    {
        return Some((Predicate::Equal(1), "one side".to_string(), "1".to_string()));
    }
    let heads = words.iter().any(|word| matches!(*word, "heads" | "head"));
    let tails = words.iter().any(|word| matches!(*word, "tails" | "tail"));
    if heads && tails {
        return Some((
            Predicate::True,
            "either side".to_string(),
            "either side".to_string(),
        ));
    }
    if heads {
        return Some((Predicate::Equal(1), "heads".to_string(), "1".to_string()));
    }
    if tails {
        return Some((Predicate::Equal(2), "tails".to_string(), "2".to_string()));
    }
    let even = words.contains(&"even");
    let odd = words.contains(&"odd");
    if even && odd {
        return Some((
            Predicate::True,
            "an even or odd number".to_string(),
            "an even or odd number".to_string(),
        ));
    }
    if even {
        return Some((
            Predicate::Even,
            "an even number".to_string(),
            "an even number".to_string(),
        ));
    }
    if odd {
        return Some((
            Predicate::Odd,
            "an odd number".to_string(),
            "an odd number".to_string(),
        ));
    }

    if let Some(at) = first_cue(words, &[&["between"]]) {
        let numbers: Vec<u32> = words
            .iter()
            .skip(at + 1)
            .filter_map(|word| number_token(word))
            .collect();
        if numbers.len() >= 2 {
            let (low, high) = (numbers[0], numbers[1]);
            let label = format!("between {low} and {high}");
            return Some((Predicate::Between(low, high), label.clone(), label));
        }
        // A range cue with no second bound is not a value: falling through
        // would read `between 2` as the face `2` and answer a different
        // question.
        return None;
    }

    if let Some(at) = first_cue(
        words,
        &[
            &["at", "least"],
            &["no", "less", "than"],
            &["not", "less", "than"],
            &["no", "fewer", "than"],
            &["minimum", "of"],
            &["minimum"],
        ],
    ) && let Some(bound) = next_number(words, at + 1)
    {
        let label = format!("at least {bound}");
        return Some((Predicate::AtLeast(bound), label.clone(), label));
    }

    if let Some(at) = first_cue(
        words,
        &[
            &["at", "most"],
            &["no", "more", "than"],
            &["not", "more", "than"],
            &["no", "greater", "than"],
            &["not", "greater", "than"],
            &["maximum", "of"],
            &["maximum"],
            &["up", "to"],
        ],
    ) && let Some(bound) = next_number(words, at + 1)
    {
        let label = format!("at most {bound}");
        return Some((Predicate::AtMost(bound), label.clone(), label));
    }

    if let Some(at) = first_cue(
        words,
        &[
            &["or", "less"],
            &["or", "fewer"],
            &["or", "lower"],
            &["and", "below"],
            &["and", "under"],
        ],
    ) && let Some(bound) = words[..at].iter().rev().find_map(|word| number_token(word))
    {
        let label = format!("at most {bound}");
        return Some((Predicate::AtMost(bound), label.clone(), label));
    }

    if let Some(at) = first_cue(
        words,
        &[
            &["or", "more"],
            &["or", "greater"],
            &["or", "higher"],
            &["and", "above"],
            &["and", "up"],
        ],
    ) && let Some(bound) = words[..at].iter().rev().find_map(|word| number_token(word))
    {
        let label = format!("at least {bound}");
        return Some((Predicate::AtLeast(bound), label.clone(), label));
    }

    if let Some(at) = first_cue(
        words,
        &[
            &["less", "than"],
            &["fewer", "than"],
            &["lower", "than"],
            &["under"],
            &["below"],
        ],
    ) && let Some(bound) = next_number(words, at + 1)
    {
        let label = format!("less than {bound}");
        return Some((Predicate::Less(bound), label.clone(), label));
    }

    if let Some(at) = first_cue(
        words,
        &[
            &["greater", "than"],
            &["more", "than"],
            &["higher", "than"],
            &["bigger", "than"],
            &["above"],
            &["over"],
        ],
    ) && let Some(bound) = next_number(words, at + 1)
    {
        let label = format!("greater than {bound}");
        return Some((Predicate::Greater(bound), label.clone(), label));
    }

    let numbers: Vec<u32> = words.iter().filter_map(|word| number_token(word)).collect();
    match numbers.as_slice() {
        [] => None,
        [value] => Some((
            Predicate::Equal(*value),
            format!("a {value}"),
            value.to_string(),
        )),
        _ => {
            let mut unique = Vec::new();
            for value in numbers {
                if !unique.contains(&value) {
                    unique.push(value);
                }
            }
            let face = unique
                .iter()
                .map(|value| format!("a {value}"))
                .collect::<Vec<_>>()
                .join(" or ");
            let core = unique
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(" or ");
            Some((Predicate::AnyOf(unique), face, core))
        }
    }
}

fn sum_label(predicate: &Predicate) -> String {
    match predicate {
        Predicate::Equal(value) => format!("a sum of {value}"),
        Predicate::AnyOf(values) => format!(
            "a sum of {}",
            values
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(" or ")
        ),
        Predicate::Even => "an even sum".to_string(),
        Predicate::Odd => "an odd sum".to_string(),
        Predicate::AtLeast(bound) => format!("a sum of at least {bound}"),
        Predicate::AtMost(bound) => format!("a sum of at most {bound}"),
        Predicate::Greater(bound) => format!("a sum greater than {bound}"),
        Predicate::Less(bound) => format!("a sum less than {bound}"),
        Predicate::Between(low, high) => format!("a sum between {low} and {high}"),
        Predicate::True => "any sum".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::{self, Kind, Trial};

    fn events(question: &str, trials: usize, coin: bool) -> Result<(Event, String), String> {
        let tokens = space::tokenize(question);
        let parsed = space::parse(&tokens).expect("space");
        let words: Vec<&str> = tokens
            .iter()
            .enumerate()
            .filter(|(at, _)| !parsed.masked[*at])
            .map(|(_, word)| word.as_str())
            .collect();
        parse(&words, trials, coin, &parsed.space.notation())
    }

    #[test]
    fn reads_face_lists_and_parity() {
        let (event, _) = events("a six sided die rolls a 1 or 2", 1, false).unwrap();
        assert!(event.matches(&[1]));
        assert!(event.matches(&[2]));
        assert!(!event.matches(&[3]));

        let (event, _) = events("a six sided die rolls an even number", 1, false).unwrap();
        assert!(event.matches(&[4]));
        assert!(!event.matches(&[5]));
    }

    #[test]
    fn reads_counts_sum_and_doubles() {
        let (event, _) = events("three coins show exactly two heads", 3, true).unwrap();
        assert!(event.matches(&[1, 1, 2]));
        assert!(!event.matches(&[1, 2, 2]));

        let (event, _) = events("5d6 show at least three sixes", 5, false).unwrap();
        assert!(event.matches(&[6, 6, 6, 1, 2]));
        assert!(!event.matches(&[6, 6, 1, 2, 3]));

        let (event, _) = events("two dice show a sum of 7", 2, false).unwrap();
        assert!(event.matches(&[3, 4]));
        assert!(event.matches(&[4, 3]));
        assert!(!event.matches(&[1, 2]));

        let (event, _) = events("two dice are doubles", 2, false).unwrap();
        assert!(event.matches(&[3, 3]));
        assert!(!event.matches(&[3, 4]));
    }

    #[test]
    fn reads_boolean_composition() {
        let (event, _) = events("two dice are doubles or a sum of 7", 2, false).unwrap();
        assert!(event.matches(&[3, 3]));
        assert!(event.matches(&[3, 4]));
        assert!(!event.matches(&[1, 2]));

        let (event, _) = events("two dice are not doubles", 2, false).unwrap();
        assert!(event.matches(&[3, 4]));
        assert!(!event.matches(&[3, 3]));

        let (event, _) = events("two dice show no 6", 2, false).unwrap();
        assert!(event.matches(&[1, 2]));
        assert!(!event.matches(&[6, 2]));
    }

    #[test]
    fn several_trials_without_a_scope_refuse() {
        let error = events("two dice show a 1 or 2", 2, false).unwrap_err();
        assert!(error.contains("ambiguous"), "{error}");
        assert!(error.contains("try:"), "{error}");
    }

    #[test]
    fn reads_comparisons_and_suffix_ranges() {
        for (question, expected) in [
            ("a six sided die rolls at least a 4", vec![[4], [5], [6]]),
            ("a six sided die rolls 3 or less", vec![[1], [2], [3]]),
            ("a six sided die rolls 5 or more", vec![[5], [6]]),
            ("a six sided die rolls no fewer than 4", vec![[4], [5], [6]]),
            ("a six sided die rolls no greater than 2", vec![[1], [2]]),
        ] {
            let (event, _) = events(question, 1, false).unwrap();
            for face in 1..=6 {
                assert_eq!(
                    event.matches(&[face]),
                    expected.iter().any(|set| set.contains(&face)),
                    "{question}: {face}"
                );
            }
        }
    }

    #[test]
    fn validates_the_declared_range() {
        let space = Space {
            trials: vec![Trial {
                kind: Kind::Die,
                sides: 6,
            }],
        };
        let (event, _) = events("a six sided die rolls a 9", 1, false).unwrap();
        assert!(validate(&event, &space).is_err());
    }
}
