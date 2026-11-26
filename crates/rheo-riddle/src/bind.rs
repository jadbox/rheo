//! Compositional binder: riddle text to schema fields, with byte spans.
//!
//! It separates the goal clause (`I need to <verb> ...`, `To <verb> ...`) from
//! the choice (`Should I use <A> or <B>?`, `Which should I use, <A> or <B>?`,
//! `Should I <A> or <B>?`). Options may be followed by a goal and the goal may
//! precede the question.
//!
//! Every binding is licensed by OEWN. Multiple distinct goals, an unlicensed
//! option, or an unlicensed motion cargo refuse. Nothing is guessed.

use crate::oewn::Oewn;
use regex::Regex;
use std::collections::HashSet;
use std::sync::OnceLock;

const DETERMINERS: &[&str] = &[
    "a", "an", "the", "my", "your", "his", "her", "its", "our", "their", "some", "this", "that",
    "these", "those",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    pub value: String,
    pub span: (usize, usize),
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Tool,
    Motion,
}

#[derive(Debug, Clone)]
pub struct Binding {
    pub family: Family,
    pub kind: Bound,
    pub options: Vec<Bound>,
    pub task: Option<String>,
    pub place: Option<Bound>,
    pub cargo: Option<Bound>,
    pub to: Option<Bound>,
    pub from: Option<Bound>,
    pub vehicle: Option<Bound>,
    pub goal: Option<String>,
    pub liquid: Option<Bound>,
    pub context: Vec<String>,
}

pub fn bind(text: &str, caps: &Oewn) -> Result<Binding, String> {
    let goals = find_goals(text, caps);
    if goals.is_empty() {
        return Err("no `to <verb>` goal".to_string());
    }
    if goals.len() > 1 {
        let names = goals
            .iter()
            .map(|goal| goal.value.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!("multiple goal verbs: {names}"));
    }
    let kind = goals[0].clone();
    let (family, options) = parse_choice(text)?;
    let mut binding = Binding {
        family,
        kind: kind.clone(),
        options,
        task: None,
        place: None,
        cargo: None,
        to: None,
        from: None,
        vehicle: None,
        goal: None,
        liquid: None,
        context: Vec::new(),
    };

    if family == Family::Tool {
        for option in &binding.options {
            if !caps.has_noun(&option.value) {
                return Err(format!("`{}` is not an OEWN noun", option.value));
            }
        }
        binding.task = Some(kind.value.clone());
        binding.place = Some(Bound {
            value: "here".to_string(),
            span: (0, 0),
            text: "default".to_string(),
        });
        binding.liquid = find_liquid(text, &kind.value, kind.span.1, caps);
        binding.context = find_context(text, kind.span.1);
        return Ok(binding);
    }

    let values: HashSet<&str> = binding
        .options
        .iter()
        .map(|option| option.value.as_str())
        .collect();
    if values != HashSet::from(["walk", "drive"]) {
        return Err("motion options are not walk/drive".to_string());
    }
    let Some(take) = take_pattern().captures(text) else {
        return Err("motion form is not `take <cargo> to <place>`".to_string());
    };
    let cargo = strip_np(
        text,
        take.get(1).unwrap().start(),
        take.get(1).unwrap().end(),
    )
    .ok_or("empty cargo")?;
    let place = strip_np(
        text,
        take.get(2).unwrap().start(),
        take.get(2).unwrap().end(),
    )
    .ok_or("empty place")?;
    if caps.is_a(&cargo.value, "vehicle").is_none() {
        return Err(format!("`{}` is not a vehicle by OEWN", cargo.value));
    }
    binding.goal = Some(format!("at__{}__{}", cargo.value, place.value));
    binding.vehicle = Some(Bound {
        value: cargo.value.clone(),
        span: cargo.span,
        text: cargo.text.clone(),
    });
    binding.to = Some(place);
    binding.cargo = Some(cargo);
    binding.from = Some(Bound {
        value: "here".to_string(),
        span: (0, 0),
        text: "default".to_string(),
    });
    Ok(binding)
}

pub fn same_binding(left: &Binding, right: &Binding) -> bool {
    if left.family != right.family || left.kind.value != right.kind.value {
        return false;
    }
    let mut left_options: Vec<&str> = left
        .options
        .iter()
        .map(|option| option.value.as_str())
        .collect();
    let mut right_options: Vec<&str> = right
        .options
        .iter()
        .map(|option| option.value.as_str())
        .collect();
    left_options.sort();
    right_options.sort();
    if left_options != right_options {
        return false;
    }
    left.cargo.as_ref().map(|bound| bound.value.as_str())
        == right.cargo.as_ref().map(|bound| bound.value.as_str())
        && left.to.as_ref().map(|bound| bound.value.as_str())
            == right.to.as_ref().map(|bound| bound.value.as_str())
        && left.vehicle.as_ref().map(|bound| bound.value.as_str())
            == right.vehicle.as_ref().map(|bound| bound.value.as_str())
        && left.liquid.is_some() == right.liquid.is_some()
}

pub fn report(binding: &Binding) -> String {
    let span = |bound: &Bound| format!("{}@{}-{}", bound.text, bound.span.0, bound.span.1);
    let family = match binding.family {
        Family::Tool => "tool",
        Family::Motion => "motion",
    };
    let mut parts = vec![family.to_string(), format!("kind={}", span(&binding.kind))];
    parts.extend(
        binding
            .options
            .iter()
            .map(|option| format!("opt={}", span(option))),
    );
    for (name, value) in [
        ("cargo", &binding.cargo),
        ("to", &binding.to),
        ("vehicle", &binding.vehicle),
        ("liquid", &binding.liquid),
    ] {
        if let Some(value) = value {
            parts.push(format!("{name}={}", span(value)));
        }
    }
    parts.join("  ")
}

fn find_goals(text: &str, caps: &Oewn) -> Vec<Bound> {
    let ts = tokens(text);
    let mut goals = Vec::new();
    let mut seen = HashSet::new();
    for index in 0..ts.len() {
        let marker = ts[index].0.to_lowercase();
        if marker != "to" && marker != "for" {
            continue;
        }
        if index + 1 >= ts.len() {
            continue;
        }
        let candidate = &ts[index + 1];
        if DETERMINERS.contains(&candidate.0.to_lowercase().as_str()) {
            continue;
        }
        let Some(lemma) = caps.lemma_of(&candidate.0) else {
            continue;
        };
        add_goal(&mut goals, &mut seen, lemma, candidate);
        let mut cursor = index + 1;
        while let Some(connective) = ts.get(cursor + 1) {
            if !matches!(connective.0.to_lowercase().as_str(), "and" | "or") {
                break;
            }
            let Some(next) = ts.get(cursor + 2) else {
                break;
            };
            let Some(lemma) = caps.lemma_of(&next.0) else {
                break;
            };
            add_goal(&mut goals, &mut seen, lemma, next);
            cursor += 2;
        }
    }
    goals
}

fn add_goal(
    goals: &mut Vec<Bound>,
    seen: &mut HashSet<String>,
    lemma: String,
    token: &(String, usize, usize),
) {
    if seen.insert(lemma.clone()) {
        goals.push(Bound {
            value: lemma,
            span: (token.1, token.2),
            text: token.0.clone(),
        });
    }
}

fn option_has_list(text: &str, start: usize, end: usize) -> bool {
    let raw = text.get(start..end).unwrap_or("").to_lowercase();
    let Some(index) = raw.find(',') else {
        return false;
    };
    let rest = raw[index + 1..].trim_start();
    !rest.is_empty() && !rest.starts_with("to ")
}

fn parse_choice(text: &str) -> Result<(Family, Vec<Bound>), String> {
    for (pattern, family) in [
        (choice_which_to(), Family::Tool),
        (choice_which_for(), Family::Tool),
        (choice_which(), Family::Tool),
        (choice_use(), Family::Tool),
    ] {
        let Some(captures) = pattern.captures(text) else {
            continue;
        };
        if text[captures.get(0).map(|m| m.start()).unwrap_or(0)
            ..captures.get(0).map(|m| m.end()).unwrap_or(0)]
            .to_lowercase()
            .matches(" or ")
            .count()
            != 1
        {
            return Err("choice must offer exactly two options".to_string());
        }
        let mut options = Vec::new();
        for group in 1..=2 {
            let Some(capture) = captures.get(group) else {
                return Err("empty option".to_string());
            };
            if option_has_list(text, capture.start(), capture.end()) {
                return Err("choice must offer exactly two options".to_string());
            }
            options.push(strip_option(text, capture.start(), capture.end()).ok_or("empty option")?);
        }
        return Ok((family, options));
    }
    let Some(captures) = choice_verb().captures(text) else {
        return Err("no choice form".to_string());
    };
    if text[captures.get(0).map(|m| m.start()).unwrap_or(0)
        ..captures.get(0).map(|m| m.end()).unwrap_or(0)]
        .to_lowercase()
        .matches(" or ")
        .count()
        != 1
    {
        return Err("choice must offer exactly two options".to_string());
    }
    let mut options = Vec::new();
    for group in 1..=2 {
        let Some(capture) = captures.get(group) else {
            return Err("empty option".to_string());
        };
        if option_has_list(text, capture.start(), capture.end()) {
            return Err("choice must offer exactly two options".to_string());
        }
        options.push(strip_option(text, capture.start(), capture.end()).ok_or("empty option")?);
    }
    Ok((Family::Motion, options))
}

fn strip_option(text: &str, start: usize, end: usize) -> Option<Bound> {
    let raw = text.get(start..end)?;
    let mut cut = raw.len();
    let lower = raw.to_lowercase();
    for marker in [",", " to ", " for "] {
        if let Some(index) = lower.find(marker) {
            cut = cut.min(index);
        }
    }
    strip_np(text, start, start + cut)
}

fn strip_np(text: &str, start: usize, end: usize) -> Option<Bound> {
    let raw = text.get(start..end)?;
    let local = tokens(raw);
    let words: Vec<(String, usize, usize)> = local
        .into_iter()
        .map(|(word, s, e)| (word, start + s, start + e))
        .collect();
    let mut index = 0;
    while index < words.len() && DETERMINERS.contains(&words[index].0.to_lowercase().as_str()) {
        index += 1;
    }
    let kept: Vec<&(String, usize, usize)> = words[index..]
        .iter()
        .filter(|(word, _, _)| !matches!(word.as_str(), "." | "," | "?" | "!"))
        .collect();
    if kept.is_empty() {
        return None;
    }
    let value = kept
        .iter()
        .map(|(word, _, _)| word.to_lowercase())
        .filter(|word| {
            !DETERMINERS.contains(&word.as_str())
                && word.chars().any(|character| character.is_alphanumeric())
        })
        .collect::<Vec<_>>()
        .join("_");
    if value.is_empty() {
        return None;
    }
    Some(Bound {
        value,
        span: (kept[0].1, kept.last()?.2),
        text: kept
            .iter()
            .map(|(word, _, _)| word.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    })
}

fn find_context(text: &str, goal_end: usize) -> Vec<String> {
    let mut context = Vec::new();
    for (word, start, _) in tokens(text) {
        if start < goal_end {
            continue;
        }
        let lower = word.to_lowercase();
        if matches!(word.as_str(), "." | "?" | "!" | "," | ";")
            || matches!(lower.as_str(), "should" | "which" | "would" | "could")
        {
            break;
        }
        if lower.len() < 3
            || DETERMINERS.contains(&lower.as_str())
            || matches!(
                lower.as_str(),
                "to" | "for"
                    | "in"
                    | "on"
                    | "at"
                    | "of"
                    | "with"
                    | "and"
                    | "or"
                    | "the"
                    | "a"
                    | "an"
                    | "from"
                    | "into"
                    | "over"
                    | "up"
                    | "down"
                    | "it"
                    | "them"
                    | "this"
                    | "that"
            )
        {
            continue;
        }
        if !context.contains(&lower) {
            context.push(lower);
        }
    }
    context
}

fn find_liquid(text: &str, kind: &str, goal_end: usize, caps: &Oewn) -> Option<Bound> {
    if !matches!(kind, "carry" | "hold" | "contain") {
        return None;
    }
    for (word, start, end) in tokens(text) {
        if start < goal_end {
            continue;
        }
        if matches!(word.as_str(), "." | "?" | "!" | ",") {
            break;
        }
        if caps.liquid(&word.to_lowercase()).is_some() {
            return Some(Bound {
                value: "true".to_string(),
                span: (start, end),
                text: word,
            });
        }
    }
    None
}

fn tokens(text: &str) -> Vec<(String, usize, usize)> {
    token_pattern()
        .find_iter(text)
        .map(|token| (token.as_str().to_string(), token.start(), token.end()))
        .collect()
}

fn token_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(r"[A-Za-z]+(?:[-'][A-Za-z]+)*|\d+|[.,?!]").expect("token pattern")
    })
}

fn choice_which_to() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(r"(?i)which\s+should\s+i\s+use\s+to\s+[^,]+,\s+(.+?)\s+or\s+(.+?)\s*\?")
            .expect("choice which to")
    })
}

fn choice_which_for() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(r"(?i)which\s+should\s+i\s+use\s+for\s+[^,]+,\s+(.+?)\s+or\s+(.+?)\s*\?")
            .expect("choice which for")
    })
}

fn choice_which() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(r"(?i)which\s+should\s+i\s+use,?\s+(.+?)\s+or\s+(.+?)\s*\?")
            .expect("choice which")
    })
}

fn choice_use() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(r"(?i)should\s+i\s+use\s+(.+?)\s+or\s+(.+?)\s*\?").expect("choice use")
    })
}

fn choice_verb() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(r"(?i)should\s+i\s+(.+?)\s+or\s+(.+?)\s*\?").expect("choice verb")
    })
}

fn take_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(r"(?i)\bto\s+take\s+(.+?)\s+to\s+(.+?)[,.;!?]").expect("take pattern")
    })
}

#[cfg(test)]
mod tests {
    use super::{bind, report, same_binding, Binding, Bound, Family};
    use crate::oewn::Oewn;
    use std::path::PathBuf;

    fn oewn() -> Option<Oewn> {
        let directory =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/oewn-2025");
        if !directory.exists() {
            eprintln!("skip: OEWN 2025 data absent");
            return None;
        }
        Some(Oewn::load(&directory).expect("OEWN"))
    }

    #[test]
    fn goal_first_and_goal_last_bind_the_same() {
        let Some(oewn) = oewn() else { return };
        let first = bind(
            "Which should I use, a paintbrush or a knife, to cut a loaf of bread?",
            &oewn,
        )
        .expect("goal last");
        let last = bind(
            "Should I use a knife or a paintbrush to cut a loaf of bread?",
            &oewn,
        )
        .expect("goal first");
        assert_eq!(first.family, Family::Tool);
        assert_eq!(first.kind.value, "cut");
        assert!(same_binding(&first, &last));
    }

    #[test]
    fn a_goal_before_the_options_binds() {
        let Some(oewn) = oewn() else { return };
        let binding = bind(
            "Which should I use to cut bread, a knife or a spoon?",
            &oewn,
        )
        .expect("bind");
        assert_eq!(binding.kind.value, "cut");
        assert_eq!(binding.options.len(), 2);
    }

    #[test]
    fn object_context_is_carried() {
        let Some(oewn) = oewn() else { return };
        let binding = bind(
            "I want to clean a bottle. Should I use a bottlebrush or a toothbrush?",
            &oewn,
        )
        .expect("bind");
        assert!(binding.context.contains(&"bottle".to_string()));
    }

    #[test]
    fn a_for_goal_binds() {
        let Some(oewn) = oewn() else { return };
        for text in [
            "Should I use a knife or a spoon for cutting bread?",
            "Which should I use for cutting bread, a knife or a spoon?",
        ] {
            let binding = bind(text, &oewn).expect("bind");
            assert_eq!(binding.kind.value, "cut", "{text}");
            assert_eq!(binding.options.len(), 2);
        }
    }

    #[test]
    fn an_unlicensed_option_refuses() {
        let Some(oewn) = oewn() else { return };
        assert!(bind(
            "I want to cut bread. Should I use a knife or quickly?",
            &oewn
        )
        .is_err());
    }

    #[test]
    fn a_third_option_refuses() {
        let Some(oewn) = oewn() else { return };
        assert!(bind(
            "I want to cut bread. Should I use a knife, a spoon, or a fork?",
            &oewn
        )
        .is_err());
    }

    #[test]
    fn multiple_goal_verbs_refuse() {
        let Some(oewn) = oewn() else { return };
        assert!(bind(
            "I want to cut and peel the bread. Should I use a knife or a spoon?",
            &oewn
        )
        .is_err());
    }

    #[test]
    fn a_binding_report_cites_every_bound_span() {
        let bound = |value: &str, text: &str, span: (usize, usize)| Bound {
            value: value.to_string(),
            text: text.to_string(),
            span,
        };
        let binding = Binding {
            family: Family::Tool,
            kind: bound("broom", "broom", (4, 9)),
            options: vec![bound("broom", "broom", (4, 9))],
            task: Some("sweep".to_string()),
            place: None,
            cargo: Some(bound("water", "water", (12, 17))),
            to: None,
            from: None,
            vehicle: None,
            goal: None,
            liquid: None,
            context: Vec::new(),
        };
        assert_eq!(
            report(&binding),
            "tool  kind=broom@4-9  opt=broom@4-9  cargo=water@12-17"
        );
    }
}
