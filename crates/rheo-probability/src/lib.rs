//! Exact probability over declared small spaces, plus seeded rolls.
//!
//! A probability is *counted*, not sampled: `2/6 = 1/3` is an exhaustive count
//! over the declared space, and the proof names the counts. A roll is labelled
//! a sample and carries its seed, so it is reproducible and never mistaken for
//! an observation.

pub mod event;
pub mod plugin;
pub mod roll;
pub mod space;

use event::Event;
use rheo_math::{Exact, format_exact, to_f64};
use space::Space;

/// The exact-enumeration cap. A larger space refuses; it is never sampled.
const CAP: u64 = 1_000_000;
const MAX_REPEAT: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probability {
    pub space: String,
    pub notation: String,
    pub event: String,
    pub favorable: u64,
    pub total: u64,
    pub fraction: String,
    pub decimal: String,
    pub percent: String,
    pub proof: String,
    pub examples: Vec<String>,
}

impl Probability {
    pub fn render(&self) -> String {
        let mut out = format!("probability: {} ({})\n", self.fraction, self.percent);
        out.push_str(&format!("decimal: {}\n", self.decimal));
        out.push_str(&format!(
            "space: {} ({} equally likely outcomes)\n",
            self.space, self.total
        ));
        out.push_str(&format!("event: {}\n", self.event));
        out.push_str(&format!(
            "favorable: {} of {}\n",
            self.favorable, self.total
        ));
        out.push_str(&format!("proof: {}\n", self.proof));
        if !self.examples.is_empty() {
            out.push_str(&format!("examples: {}\n", self.examples.join("; ")));
        }
        out.push_str("method: exact enumeration");
        out
    }
}

#[derive(Debug)]
pub enum Outcome {
    Probability(Probability),
    Roll(roll::Roll),
    Rolls(roll::Rolls),
    Refused(String),
    NotMine,
}

pub fn answer(question: &str) -> Outcome {
    match classify(question) {
        Request::Probability {
            space,
            event,
            label,
        } => match probability(&space, &event, label) {
            Ok(probability) => Outcome::Probability(probability),
            Err(reason) => Outcome::Refused(reason),
        },
        Request::Roll {
            space,
            repeat,
            event,
            seed,
        } => {
            let explicit_seed = seed.is_some();
            let seed = seed.unwrap_or_else(roll::entropy_seed);
            if repeat == 1 {
                let mut rolled = roll::roll(&space, seed, explicit_seed);
                if let Some((event, label)) = event {
                    rolled.event = Some((label, event.matches(&rolled.faces)));
                }
                Outcome::Roll(rolled)
            } else {
                let mut rolls = roll::roll_many(&space, seed, explicit_seed, repeat);
                if let Some((event, label)) = event {
                    let hits = rolls
                        .faces
                        .iter()
                        .map(|faces| event.matches(faces))
                        .collect();
                    rolls.event = Some((label, hits));
                }
                Outcome::Rolls(rolls)
            }
        }
        Request::Refused(reason) => Outcome::Refused(reason),
        Request::NotMine => Outcome::NotMine,
    }
}

/// Whether this prompt is a probability or roll request, without counting.
/// The host uses this to carry a session seed into the next roll.
/// Returns `true` when `!matches!(classify(question), Request::NotMine)`.
pub fn recognizes(question: &str) -> bool {
    !matches!(classify(question), Request::NotMine)
}

/// Whether `dice` d `sides` is a space the engine admits. The builder and the
/// CLI share one bounds law: a page cannot carry a space a roll refuses.
/// Returns `true` when `space::valid(space::Kind::Die, dice, sides)`.
pub fn valid_space(dice: u32, sides: u32) -> bool {
    space::valid(space::Kind::Die, dice, sides)
}

enum Request {
    Probability {
        space: Space,
        event: Event,
        label: String,
    },
    Roll {
        space: Space,
        repeat: usize,
        event: Option<(Event, String)>,
        seed: Option<u64>,
    },
    Refused(String),
    NotMine,
}

fn classify(question: &str) -> Request {
    let tokens = space::tokenize(question);
    let Some(parsed) = space::parse(&tokens) else {
        // A die/coin token that names a space but fails its bounds is ours and
        // malformed: refuse by name instead of handing the sentence to the
        // document reader (`roll 0d6` once loaded a book and refused there).
        // A bare dimension like `2d`/`3d` without a roll/probability cue is
        // geometry, not a dice space.
        let has_cue = tokens.iter().any(|token| {
            matches!(
                token.as_str(),
                "roll" | "rolls" | "rolled" | "rolling" | "dice" | "die" | "probability"
                    | "chance" | "odds" | "likelihood" | "flip" | "coin"
            )
        });
        if let Some(token) = tokens
            .iter()
            .find(|token| space::names_space(token) && (!token.ends_with('d') || has_cue))
        {
            return Request::Refused(format!(
                "`{token}` is not a roll space: `NdM` needs 1-64 dice and 2-1000000 sides"
            ));
        }
        return Request::NotMine;
    };
    let space = parsed.space;
    let coin = space.all(space::Kind::Coin);
    let notation = space.notation();
    let probability_asked = tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "probability" | "chance" | "odds" | "likelihood" | "likely"
        )
    });
    let roll_asked = tokens.iter().any(|token| {
        matches!(
            token.as_str(),
            "roll"
                | "rolls"
                | "rolled"
                | "rolling"
                | "flip"
                | "flips"
                | "flipped"
                | "flipping"
                | "toss"
                | "tosses"
                | "tossed"
                | "throw"
                | "throws"
                | "threw"
        )
    });
    let imperative_roll = imperative_roll(question, &tokens);
    let canonical = question.split_once(':').is_some_and(|(before, _)| {
        let before = before.to_lowercase();
        parsed
            .masked
            .iter()
            .enumerate()
            .all(|(at, masked)| !*masked || before.contains(&tokens[at]))
    });
    let repeat = match repeat_count(&tokens) {
        Ok(repeat) => repeat,
        Err(reason) => return Request::Refused(reason),
    };
    if probability_asked && repeat > 1 {
        return Request::Refused(
            "a repeated probability needs a distribution; ask one event at a time".to_string(),
        );
    }

    let prob_words = event_words(&tokens, &parsed.masked, false);
    let roll_words = event_words(&tokens, &parsed.masked, true);
    let roll_event = event::parse(&roll_words, space.len(), coin, &notation);
    let event_cue = has_event_cue(&roll_words);
    let take_probability =
        probability_asked || canonical || (!roll_asked && (roll_event.is_ok() || event_cue));

    if take_probability {
        let (event, label) = match event::parse(&prob_words, space.len(), coin, &notation) {
            Ok(parsed_event) => parsed_event,
            Err(_) if !roll_asked && !canonical && !event_cue => return Request::NotMine,
            Err(reason) => return Request::Refused(reason),
        };
        if let Err(reason) = event::validate(&event, &space) {
            return Request::Refused(reason);
        }
        return Request::Probability {
            space,
            event,
            label,
        };
    }

    let bare = event::is_bare(&roll_words);
    if (roll_asked && imperative_roll) || bare {
        // An event the question states must parse: dropping it answered a
        // different question (`roll 2d6 banana` returned a roll and no event).
        let event = match roll_event {
            Ok(event) => Some(event),
            Err(_) if bare => None,
            Err(reason) => return Request::Refused(reason),
        };
        return Request::Roll {
            space,
            repeat,
            event,
            seed: explicit_seed(&tokens),
        };
    }

    Request::NotMine
}

/// Whether the sentence *asks* for a roll rather than mentioning one. A
/// narrative (`The character rolled the dice and lost.`) or a question
/// (`Did the dice roll?`) belongs to the document reader; only an imperative
/// frame owns the sample. The leading words are address and modality, not a
/// domain phrase list.
fn imperative_roll(question: &str, tokens: &[String]) -> bool {
    if question.trim_end().ends_with('?') {
        return false;
    }
    const LEAD: &[&str] = &[
        "please", "now", "just", "quickly", "can", "could", "would", "will", "you", "i", "we",
        "want", "need", "must", "should", "may", "might", "like", "to", "let's", "lets", "us",
        "go", "ahead", "and", "shall",
    ];
    let verb = |token: &str| {
        matches!(
            token,
            "roll" | "rolls" | "flip" | "flips" | "toss" | "tosses" | "throw" | "throws"
        )
    };
    tokens
        .iter()
        .map(String::as_str)
        .find(|token| !LEAD.contains(token))
        .is_some_and(verb)
}

/// The unmasked event tokens. A `seed <n>` pair is always removed; repeat
/// words (`5 times`, `twice`, `2x`) are removed for the roll event only.
fn event_words<'a>(tokens: &'a [String], masked: &[bool], strip_repeat: bool) -> Vec<&'a str> {
    let mut words: Vec<&'a str> = Vec::new();
    let mut skip = 0usize;
    for (at, token) in tokens.iter().enumerate() {
        if skip > 0 {
            skip -= 1;
            continue;
        }
        if token == "seed" {
            skip = 1;
            continue;
        }
        if strip_repeat {
            if matches!(token.as_str(), "times" | "time") {
                if words
                    .last()
                    .is_some_and(|word| space::number(word).is_some())
                {
                    words.pop();
                }
                continue;
            }
            if matches!(token.as_str(), "twice" | "thrice" | "once") {
                continue;
            }
            if let Some(stem) = token.strip_suffix('x')
                && !stem.is_empty()
                && stem.chars().all(|ch| ch.is_ascii_digit())
            {
                continue;
            }
        }
        if !masked[at] {
            words.push(token.as_str());
        }
    }
    words
}

fn explicit_seed(tokens: &[String]) -> Option<u64> {
    let at = tokens.iter().rposition(|token| token == "seed")?;
    tokens.get(at + 1)?.parse().ok()
}

fn repeat_count(tokens: &[String]) -> Result<usize, String> {
    for (at, token) in tokens.iter().enumerate() {
        let count = match token.as_str() {
            "once" => Some(1),
            "twice" => Some(2),
            "thrice" => Some(3),
            "times" | "time" => at
                .checked_sub(1)
                .and_then(|before| space::number(&tokens[before])),
            _ => token
                .strip_suffix('x')
                .filter(|stem| !stem.is_empty() && stem.chars().all(|ch| ch.is_ascii_digit()))
                .and_then(|stem| stem.parse().ok()),
        };
        if let Some(count) = count {
            return repeat_bounded(count as usize);
        }
    }
    Ok(1)
}

fn repeat_bounded(count: usize) -> Result<usize, String> {
    if count == 0 {
        return Err("a repeat count must be positive".to_string());
    }
    if count > MAX_REPEAT {
        return Err(format!(
            "a repeat count above {MAX_REPEAT} is outside the exact surface"
        ));
    }
    Ok(count)
}

/// Whether the event region carries any cue the grammar could read. A bare
/// mention of `dice` in a document question does not.
fn has_event_cue(words: &[&str]) -> bool {
    words.iter().any(|word| {
        space::number(word).is_some()
            || matches!(
                *word,
                "even"
                    | "odd"
                    | "heads"
                    | "head"
                    | "tails"
                    | "tail"
                    | "sum"
                    | "total"
                    | "totals"
                    | "doubles"
                    | "double"
                    | "same"
            )
    })
}

pub fn probability(space: &Space, event: &Event, label: String) -> Result<Probability, String> {
    let total = space
        .total()
        .ok_or_else(|| "the declared space is too large to count".to_string())?;
    if total > CAP {
        return Err(format!(
            "the declared space has {total} outcomes; exact enumeration is capped at {CAP}"
        ));
    }
    let (favorable, examples) = tally(space, event, total);

    let ratio = Exact::new(favorable.into(), total.into());
    let fraction = if ratio.is_integer() {
        ratio.to_integer().to_string()
    } else {
        format!("{}/{}", ratio.numer(), ratio.denom())
    };
    let proof = {
        let unreduced = format!("{favorable}/{total}");
        if fraction == unreduced {
            unreduced
        } else {
            format!("{unreduced} = {fraction}")
        }
    };
    Ok(Probability {
        space: space.describe(),
        notation: space.notation(),
        event: label,
        favorable,
        total,
        fraction,
        decimal: decimal(&ratio),
        percent: percent(&ratio),
        proof,
        examples,
    })
}

fn tally(space: &Space, event: &Event, total: u64) -> (u64, Vec<String>) {
    let mut outcome: Vec<u32> = space.trials.iter().map(|_| 1).collect();
    let mut favorable = 0u64;
    let mut examples = Vec::new();
    for _ in 0..total {
        if event.matches(&outcome) {
            favorable += 1;
            if examples.len() < 12 {
                examples.push(space.outcome_label(&outcome));
            }
        }
        for at in (0..outcome.len()).rev() {
            outcome[at] += 1;
            if outcome[at] <= space.trials[at].sides {
                break;
            }
            outcome[at] = 1;
        }
    }
    (favorable, examples)
}

fn decimal(value: &Exact) -> String {
    let exact = format_exact(value);
    if !exact.contains('/') {
        return exact;
    }
    trim(format!("{:.6}", to_f64(value)))
}

fn percent(value: &Exact) -> String {
    format!("{}%", trim(format!("{:.2}", to_f64(value) * 100.0)))
}

fn trim(mut text: String) -> String {
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn probability_of(question: &str) -> Probability {
        match answer(question) {
            Outcome::Probability(probability) => probability,
            other => panic!("expected a probability, got {other:?}"),
        }
    }

    #[test]
    fn a_coin_flips_one_side() {
        let probability =
            probability_of("What is the probability that a coin of two sides flips one side?");
        assert_eq!(probability.favorable, 1);
        assert_eq!(probability.total, 2);
        assert_eq!(probability.fraction, "1/2");
        assert_eq!(probability.percent, "50%");
    }

    #[test]
    fn a_six_sided_die_rolls_a_one_or_two() {
        let probability = probability_of("What is the chance a six sided die roles a 1 or 2?");
        assert_eq!(probability.favorable, 2);
        assert_eq!(probability.total, 6);
        assert_eq!(probability.fraction, "1/3");
        assert_eq!(probability.percent, "33.33%");
    }

    #[test]
    fn a_sum_and_doubles_are_counted() {
        let probability = probability_of("What is the probability of rolling a sum of 7 with 2d6?");
        assert_eq!(probability.fraction, "1/6");

        let probability = probability_of("What is the chance two dice are doubles?");
        assert_eq!(probability.fraction, "1/6");
    }

    #[test]
    fn a_narrative_roll_is_not_a_sample_request() {
        for question in [
            "The character rolled the dice and lost.",
            "Did the dice roll in the game?",
            "How many times did the coin flip?",
        ] {
            assert!(matches!(answer(question), Outcome::NotMine), "{question}");
        }
    }

    #[test]
    fn a_between_range_is_one_predicate() {
        // The face path split `between 2 and 4` at `and`, read the face `2`,
        // and answered `0` with a proof. One range is one predicate.
        let probability =
            probability_of("what is the probability of rolling between 2 and 4 on a d6");
        assert_eq!(probability.fraction, "1/2");
    }

    #[test]
    fn a_named_but_malformed_space_refuses() {
        for question in ["roll 0d6", "roll 2d", "roll 1d1", "roll 100d100"] {
            assert!(
                matches!(answer(question), Outcome::Refused(_)),
                "{question}"
            );
        }
    }

    #[test]
    fn a_stated_event_must_parse() {
        // `roll 2d6 banana` once dropped the event and answered the roll.
        assert!(matches!(answer("roll 2d6 banana"), Outcome::Refused(_)));
    }

    #[test]
    fn a_roll_is_reproducible_and_a_non_random_question_falls_through() {
        let Outcome::Roll(first) = answer("roll 2d6 seed 42") else {
            panic!("expected a roll");
        };
        let Outcome::Roll(second) = answer("roll 2d6 seed 42") else {
            panic!("expected a roll");
        };
        assert_eq!(first.faces, second.faces);
        assert!(matches!(
            answer("What is the capital of France?"),
            Outcome::NotMine
        ));
    }

    #[test]
    fn a_space_beyond_the_cap_refuses() {
        let space = Space {
            trials: (0..9)
                .map(|_| space::Trial {
                    kind: space::Kind::Die,
                    sides: 100,
                })
                .collect(),
        };
        let event = Event::Atom(event::Atom::AllEqual);
        let error = probability(&space, &event, "all equal".to_string()).unwrap_err();
        assert!(error.contains("capped"), "{error}");
    }
}
