//! The probability space: one or more independent, equal-likelihood trials.
//!
//! A trial is a coin (two faces) or a die (`sides` faces); its faces are numbered
//! `1..=sides`, and a coin's face 1 is heads and 2 is tails. A space may mix
//! terms (`1d6 + 1d8`, `2d6 and a coin`). The parser reads a declared lexicon of
//! nouns, number words, and `NdM` notation. A phrase outside that lexicon is not
//! a space: it falls through, it is never guessed.

const MAX_TRIALS: usize = 64;
const MAX_SIDES: u32 = 1_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Coin,
    Die,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trial {
    pub kind: Kind,
    pub sides: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Space {
    pub trials: Vec<Trial>,
}

/// A parsed space plus the token mask of its own description. The event parser
/// reads only the unmasked tokens, so "six" in "a six-sided die" is not also
/// read as the event face.
#[derive(Debug, Clone)]
pub(crate) struct Parsed {
    pub(crate) space: Space,
    pub(crate) masked: Vec<bool>,
}

impl Space {
    pub fn len(&self) -> usize {
        self.trials.len()
    }

    pub fn is_empty(&self) -> bool {
        self.trials.is_empty()
    }

    /// `Some(product)` when the outcome count fits a `u64`.
    pub fn total(&self) -> Option<u64> {
        self.trials.iter().try_fold(1u64, |total, trial| {
            total.checked_mul(u64::from(trial.sides))
        })
    }

    pub fn all(&self, kind: Kind) -> bool {
        !self.trials.is_empty() && self.trials.iter().all(|trial| trial.kind == kind)
    }

    /// `2d6`, `1d6 + 1d8`, `1 coin`, or a mixed description.
    /// Returns the value when `!(right.is_empty() || !right.chars().all(|ch| ch.is_ascii_digit()))`, or `None` otherwise.
    pub fn notation(&self) -> String {
        if self.all(Kind::Die) && self.trials.iter().all(|t| t.sides == self.trials[0].sides) {
            return format!("{}d{}", self.len(), self.trials[0].sides);
        }
        if self.all(Kind::Coin) {
            return match self.len() {
                1 => "1 coin".to_string(),
                count => format!("{count} coins"),
            };
        }
        let mut groups: Vec<(Trial, usize)> = Vec::new();
        for trial in &self.trials {
            match groups.last_mut() {
                Some((last, count)) if last == trial => *count += 1,
                _ => groups.push((*trial, 1)),
            }
        }
        groups
            .iter()
            .map(|(trial, count)| match trial.kind {
                Kind::Die => format!("{count}d{}", trial.sides),
                Kind::Coin => match count {
                    1 => "1 coin".to_string(),
                    count => format!("{count} coins"),
                },
            })
            .collect::<Vec<_>>()
            .join(" + ")
    }

    /// `two six-sided dice`, `one two-sided coin`, ...
    pub fn describe(&self) -> String {
        let count = self.len();
        if self.all(Kind::Coin) {
            return match count {
                1 => "one two-sided coin".to_string(),
                2 => "two two-sided coins".to_string(),
                _ => format!("{count} two-sided coins"),
            };
        }
        if self.all(Kind::Die) && self.trials.iter().all(|t| t.sides == self.trials[0].sides) {
            let sides = side_word(self.trials[0].sides);
            return match count {
                1 => format!("one {sides} die"),
                2 => format!("two {sides} dice"),
                _ => format!("{count} {sides} dice"),
            };
        }
        self.trials
            .iter()
            .map(|trial| match trial.kind {
                Kind::Coin => "a two-sided coin".to_string(),
                Kind::Die => {
                    let word = side_word(trial.sides);
                    format!("{} {word} die", article(&word))
                }
            })
            .collect::<Vec<_>>()
            .join(" + ")
    }

    /// A face's display: `heads`/`tails` in a coin space, otherwise the number.
    pub fn face_label(&self, face: u32) -> String {
        if self.all(Kind::Coin) {
            return match face {
                1 => "heads".to_string(),
                2 => "tails".to_string(),
                other => other.to_string(),
            };
        }
        face.to_string()
    }

    /// `heads + tails` or `3 + 5`.
    pub fn outcome_label(&self, outcome: &[u32]) -> String {
        outcome
            .iter()
            .map(|face| self.face_label(*face))
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

fn uniform(kind: Kind, count: u32, sides: u32) -> Option<Space> {
    if count == 0 || count as usize > MAX_TRIALS || !(2..=MAX_SIDES).contains(&sides) {
        return None;
    }
    // A coin is two faces by definition; "a three-sided coin" is not a coin.
    if kind == Kind::Coin && sides != 2 {
        return None;
    }
    Some(Space {
        trials: vec![Trial { kind, sides }; count as usize],
    })
}

/// Lowercase, split on non-alphanumerics, and merge `twenty one` into `21`.
pub(crate) fn tokenize(question: &str) -> Vec<String> {
    let cleaned: String = question
        .to_lowercase()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '\'' {
                ch
            } else {
                ' '
            }
        })
        .collect();
    let raw: Vec<&str> = cleaned.split_whitespace().collect();
    let mut out = Vec::with_capacity(raw.len());
    let mut at = 0usize;
    while at < raw.len() {
        if at + 1 < raw.len()
            && let (Some(tens), Some(unit)) = (tens_value(raw[at]), unit_value(raw[at + 1]))
        {
            out.push((tens + unit).to_string());
            at += 2;
            continue;
        }
        // `2x3d6` is a repeat and a space; keep the `2x` token for the repeat
        // reader and leave the notation whole.
        if let Some((left, right)) = raw[at].split_once('x')
            && !left.is_empty()
            && left.chars().all(|ch| ch.is_ascii_digit())
            && notation(right).is_some()
        {
            out.push(format!("{left}x"));
            out.push(right.to_string());
            at += 1;
            continue;
        }
        out.push(raw[at].to_string());
        at += 1;
    }
    out
}

/// A digit string, a unit/tens word, or its plural (`sixes`, `6s`).
pub(crate) fn number(text: &str) -> Option<u32> {
    if let Some(value) = base_number(text) {
        return Some(value);
    }
    if let Some(stem) = text.strip_suffix("es")
        && let Some(value) = base_number(stem)
    {
        return Some(value);
    }
    if let Some(stem) = text.strip_suffix('s')
        && let Some(value) = base_number(stem)
    {
        return Some(value);
    }
    None
}

fn base_number(text: &str) -> Option<u32> {
    if !text.is_empty() && text.chars().all(|ch| ch.is_ascii_digit()) {
        return text.parse().ok();
    }
    if text == "zero" {
        return Some(0);
    }
    unit_value(text).or_else(|| tens_value(text))
}

fn unit_value(text: &str) -> Option<u32> {
    Some(match text {
        "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        _ => return None,
    })
}

fn tens_value(text: &str) -> Option<u32> {
    Some(match text {
        "twenty" => 20,
        "thirty" => 30,
        "forty" => 40,
        "fifty" => 50,
        "sixty" => 60,
        "seventy" => 70,
        "eighty" => 80,
        "ninety" => 90,
        _ => return None,
    })
}

fn article(word: &str) -> &'static str {
    if word
        .chars()
        .next()
        .is_some_and(|ch| matches!(ch, 'a' | 'e' | 'i' | 'o' | 'u'))
    {
        "an"
    } else {
        "a"
    }
}

fn side_word(sides: u32) -> String {
    match sides {
        2 => "two-sided".to_string(),
        3 => "three-sided".to_string(),
        4 => "four-sided".to_string(),
        5 => "five-sided".to_string(),
        6 => "six-sided".to_string(),
        8 => "eight-sided".to_string(),
        10 => "ten-sided".to_string(),
        12 => "twelve-sided".to_string(),
        20 => "twenty-sided".to_string(),
        other => format!("{other}-sided"),
    }
}

/// `2d6`, `d20`, or `1d6`.
fn notation(token: &str) -> Option<(u32, u32)> {
    let (left, right) = token.split_once('d')?;
    if right.is_empty() || !right.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let sides: u32 = right.parse().ok()?;
    let count = if left.is_empty() {
        1
    } else if left.chars().all(|ch| ch.is_ascii_digit()) {
        left.parse().ok()?
    } else {
        return None;
    };
    Some((count, sides))
}

fn is_trial_start(token: &str) -> bool {
    matches!(token, "coin" | "coins" | "die" | "dice") || notation(token).is_some()
}

/// Whether a space is inside the engine's bounds. One law for the CLI's roll
/// and the builder's page: a page cannot carry a space a roll refuses.
pub(crate) fn valid(kind: Kind, count: u32, sides: u32) -> bool {
    uniform(kind, count, sides).is_some()
}

/// Whether the token *names* a roll space, even when the space is malformed
/// (`0d6`, `2d`, `1d1`). A named-but-invalid space must refuse by name; it must
/// not fall through to the document reader and be answered as prose.
pub(crate) fn names_space(token: &str) -> bool {
    if is_trial_start(token) {
        return true;
    }
    let Some((left, right)) = token.split_once('d') else {
        return false;
    };
    token.matches('d').count() == 1
        && left.chars().all(|ch| ch.is_ascii_digit())
        && right.chars().all(|ch| ch.is_ascii_digit())
        && (!left.is_empty() || !right.is_empty())
}

pub(crate) fn parse(tokens: &[String]) -> Option<Parsed> {
    let mut masked = vec![false; tokens.len()];
    let mut trials = Vec::new();
    // The first token a later trial may read for its own count or sides.
    let mut consumed_until = 0usize;
    let mut at = 0usize;
    while at < tokens.len() {
        if let Some((count, sides)) = notation(&tokens[at]) {
            let space = uniform(Kind::Die, count, sides)?;
            trials.extend(space.trials);
            masked[at] = true;
            consumed_until = at + 1;
            at += 1;
            continue;
        }
        if !matches!(tokens[at].as_str(), "coin" | "coins" | "die" | "dice") {
            at += 1;
            continue;
        }
        let noun = at;
        let kind = if tokens[noun].starts_with("coin") {
            Kind::Coin
        } else {
            Kind::Die
        };
        let next_trial = (noun + 1..tokens.len())
            .find(|&index| is_trial_start(&tokens[index]))
            .unwrap_or(tokens.len());
        let mut consumed_high = noun;

        // `six-sided die` / `six sided dice`.
        let mut sides = None;
        for index in (consumed_until.max(1)..noun).rev() {
            if tokens[index] == "sided"
                && !masked[index]
                && !masked[index - 1]
                && let Some(value) = number(&tokens[index - 1])
            {
                sides = Some(value);
                masked[index] = true;
                masked[index - 1] = true;
                consumed_high = consumed_high.max(index);
                break;
            }
        }

        // `a coin of two sides`, `a die with six sides`, `a die that has 8 sides`.
        if sides.is_none() {
            for index in noun + 1..next_trial {
                if matches!(tokens[index].as_str(), "of" | "with" | "having" | "has")
                    && index + 2 < next_trial
                    && matches!(tokens[index + 2].as_str(), "side" | "sides")
                    && let Some(value) = number(&tokens[index + 1])
                {
                    sides = Some(value);
                    masked[index] = true;
                    masked[index + 1] = true;
                    masked[index + 2] = true;
                    consumed_high = consumed_high.max(index + 2);
                    break;
                }
            }
        }

        let sides = sides.unwrap_or(if kind == Kind::Coin { 2 } else { 6 });

        // The nearest number before the noun that is not part of the sides phrase.
        let mut count = 1;
        for index in (consumed_until..noun).rev() {
            if masked[index] || tokens[index] == "sided" {
                continue;
            }
            if tokens[index] == "a" || tokens[index] == "an" {
                count = 1;
                masked[index] = true;
                consumed_high = consumed_high.max(index);
                break;
            }
            if let Some(value) = number(&tokens[index]) {
                count = value;
                masked[index] = true;
                consumed_high = consumed_high.max(index);
                break;
            }
            if matches!(
                tokens[index].as_str(),
                "and" | "of" | "with" | "having" | "has" | "then"
            ) {
                break;
            }
        }

        masked[noun] = true;
        consumed_high = consumed_high.max(noun);
        let trial = Trial { kind, sides };
        if kind == Kind::Coin && sides != 2 {
            return None;
        }
        if count == 0 || trials.len().checked_add(count as usize)? > MAX_TRIALS {
            return None;
        }
        trials.extend(std::iter::repeat_n(trial, count as usize));
        consumed_until = consumed_high + 1;
        at += 1;
    }

    if trials.is_empty() {
        // `heads`/`tails` names a coin even when the noun is elided:
        // "the probability of flipping heads".
        if tokens
            .iter()
            .any(|token| matches!(token.as_str(), "heads" | "head" | "tails" | "tail"))
        {
            return uniform(Kind::Coin, 1, 2).map(|space| Parsed { space, masked });
        }
        return None;
    }
    Some(Parsed {
        space: Space { trials },
        masked,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_question(question: &str) -> Option<Space> {
        parse(&tokenize(question)).map(|parsed| parsed.space)
    }

    #[test]
    fn reads_dice_notation_and_noun_forms() {
        let space = parse_question("roll 2d6").unwrap();
        assert_eq!(space.len(), 2);
        assert!(space.all(Kind::Die));
        assert_eq!(space.total(), Some(36));

        let space = parse_question("a six sided die").unwrap();
        assert_eq!(space.len(), 1);
        assert_eq!(space.trials[0].sides, 6);

        let space = parse_question("two six-sided dice").unwrap();
        assert_eq!(space.len(), 2);
        assert_eq!(space.trials[0].sides, 6);

        let space = parse_question("a d20").unwrap();
        assert_eq!(space.trials[0].sides, 20);
    }

    #[test]
    fn reads_coins_and_their_sides() {
        let space = parse_question("a coin of two sides").unwrap();
        assert!(space.all(Kind::Coin));
        assert_eq!(space.len(), 1);
        assert_eq!(space.trials[0].sides, 2);

        let space = parse_question("roll three coins").unwrap();
        assert_eq!(space.len(), 3);

        let space = parse_question("a die with six sides").unwrap();
        assert_eq!(space.trials[0].sides, 6);
    }

    #[test]
    fn reads_mixed_spaces() {
        let space = parse_question("1d6 + 1d8").unwrap();
        assert_eq!(space.len(), 2);
        assert_eq!((space.trials[0].sides, space.trials[1].sides), (6, 8));
        assert_eq!(space.notation(), "1d6 + 1d8");
        assert_eq!(space.total(), Some(48));

        let space = parse_question("2d6 and a coin").unwrap();
        assert_eq!(space.len(), 3);
        assert_eq!(space.notation(), "2d6 + 1 coin");

        let space = parse_question("two dice and three coins").unwrap();
        assert_eq!(space.len(), 5);
        assert_eq!(space.notation(), "2d6 + 3 coins");
    }

    #[test]
    fn reads_repeat_notation_into_two_tokens() {
        let tokens = tokenize("roll 2x 3d6");
        assert_eq!(tokens, vec!["roll", "2x", "3d6"]);
        let tokens = tokenize("roll 2x3d6");
        assert_eq!(tokens, vec!["roll", "2x", "3d6"]);
    }

    #[test]
    fn surfaces_are_stable() {
        let space = parse_question("two six-sided dice").unwrap();
        assert_eq!(space.notation(), "2d6");
        assert_eq!(space.describe(), "two six-sided dice");
        assert_eq!(space.outcome_label(&[3, 5]), "3 + 5");

        let space = parse_question("a coin").unwrap();
        assert_eq!(space.notation(), "1 coin");
        assert_eq!(space.face_label(1), "heads");
        assert_eq!(space.outcome_label(&[2]), "tails");
    }
}
