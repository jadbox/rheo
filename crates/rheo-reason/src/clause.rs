//! The clause, one lowering for prose and code (2026-12-08).
//!
//! Doc-drift's three refused readers (lexical, structural, stance-aware) all
//! compared surfaces. A doc sentence and a body line meet only when both are
//! lowered to the same clause: a subject, a predicate, a **stance**
//! (affirmed or denied), and a **role** (the guard it tests, the refusal it
//! makes, or the effect it performs). The correspondence is then structural:
//! same stance, compatible role, a shared identifier.

/// Which part of the operation a clause speaks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Guard,
    Refusal,
    Effect,
}

/// Whether the clause affirms or denies its predicate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Affirmed,
    Denied,
}

/// One clause, lowered from either surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clause {
    pub subject: String,
    pub predicate: String,
    pub stance: Stance,
    pub role: Role,
}

const DENY_CUES: [&str; 10] = [
    "not", "never", "without", "missing", "absent", "none", "empty", "cannot", "no", "fails",
];

fn denied(text: &str) -> bool {
    text.to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .any(|word| DENY_CUES.contains(&word))
}

fn words(text: &str) -> Vec<String> {
    text.to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .map(str::to_string)
        .collect()
}

/// Lower one doc condition. Its role is the guard the function tests.
pub fn from_condition(condition: &str) -> Clause {
    let tokens = words(condition);
    let split = tokens
        .iter()
        .position(|token| {
            matches!(
                token.as_str(),
                "is" | "are" | "was" | "were" | "has" | "have" | "can" | "does" | "will"
            )
        })
        .unwrap_or_else(|| tokens.len() / 2);
    Clause {
        subject: tokens[..split].join(" "),
        predicate: tokens[split..].join(" "),
        stance: if denied(condition) {
            Stance::Denied
        } else {
            Stance::Affirmed
        },
        role: Role::Guard,
    }
}

/// Lower one body line: a guard, a refusal, or an effect.
pub fn from_body_line(line: &str) -> Clause {
    let trimmed = line.trim();
    let role = if trimmed.starts_with("return None")
        || trimmed.starts_with("return Err")
        || trimmed.contains("None =>")
    {
        Role::Refusal
    } else if trimmed.starts_with("if ")
        || trimmed.starts_with("else if ")
        || trimmed.starts_with("match ")
        || trimmed.starts_with("while ")
    {
        Role::Guard
    } else {
        Role::Effect
    };
    let tokens = words(trimmed);
    let split = tokens.len() / 2;
    Clause {
        subject: tokens[..split].join(" "),
        predicate: tokens[split..].join(" "),
        stance: if trimmed.contains('!')
            || trimmed.contains("is_none")
            || trimmed.contains("is_empty")
            || trimmed.contains("return None")
            || trimmed.contains("return Err")
            || denied(trimmed)
        {
            Stance::Denied
        } else {
            Stance::Affirmed
        },
        role,
    }
}

/// Do the two clauses speak for the same condition? Same stance, a shared
/// identifier, and a compatible role: a guard meets a guard, and a denial
/// meets a guard or a refusal (a denied condition is what a function
/// refuses).
pub fn corresponds(doc: &Clause, body: &Clause) -> bool {
    if doc.stance != body.stance {
        return false;
    }
    let role_ok = match (doc.role, body.role) {
        (Role::Guard, Role::Guard) => true,
        (_, Role::Refusal) => true,
        _ => false,
    };
    if !role_ok {
        return false;
    }
    // A refusal names no binding (`return None`); a denied condition meets
    // it by stance alone. Every other pair needs a shared identifier.
    if body.role == Role::Refusal && doc.stance == Stance::Denied {
        return true;
    }
    let doc_tokens: Vec<String> = words(&format!("{} {}", doc.subject, doc.predicate))
        .into_iter()
        .filter(|word| word.len() >= 4)
        .collect();
    let body_tokens: Vec<String> = words(&format!("{} {}", body.subject, body.predicate));
    doc_tokens
        .iter()
        .any(|token| body_tokens.iter().any(|body| body == token))
}

/// Whether a body line *tests* a binding: it carries a test operator or a
/// predicate call, so a mere effect (`facts.insert(..)`) does not count.
fn is_test(line: &str) -> bool {
    const TESTS: [&str; 14] = [
        "==", "!=", "<=", ">=", " > ", " < ", "matches!", "contains", "starts_with",
        "ends_with", "is_some", "is_none", "is_empty", "return None",
    ];
    TESTS.iter().any(|token| line.contains(token))
}

/// The identifiers a line tests.
fn tested_identifiers(line: &str) -> std::collections::BTreeSet<String> {
    if !is_test(line) {
        return std::collections::BTreeSet::new();
    }
    words(line)
        .into_iter()
        .filter(|word| word.len() >= 4 && word.chars().any(|ch| ch.is_ascii_alphabetic()))
        .collect()
}

/// The identifiers a doc condition names.
fn condition_identifiers(clause: &Clause) -> std::collections::BTreeSet<String> {
    words(&format!("{} {}", clause.subject, clause.predicate))
        .into_iter()
        .filter(|word| word.len() >= 4 && word.chars().any(|ch| ch.is_ascii_alphabetic()))
        .collect()
}

/// Dataflow binding: the condition binds to a line that **tests** one of its
/// identifiers, with a compatible stance. Returns every line that binds, so
/// the caller can refuse an ambiguity rather than pick one.
pub fn binding_lines(doc: &Clause, lines: &[&str]) -> Vec<usize> {
    let identifiers = condition_identifiers(doc);
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| {
            let body = from_body_line(line);
            let stance_ok = doc.stance == body.stance
                || (body.role == Role::Refusal && doc.stance == Stance::Denied)
                || (body.role == Role::Guard && doc.stance == Stance::Affirmed);
            let tested = tested_identifiers(line);
            stance_ok && identifiers.iter().any(|word| tested.contains(word))
        })
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_doc_condition_meets_the_guard_that_tests_it() {
        let doc = from_condition("the sources are provided");
        let guard = from_body_line("if sources.is_some() {");
        assert_eq!(doc.stance, Stance::Affirmed);
        assert!(corresponds(&doc, &guard), "{doc:?} {guard:?}");
    }

    #[test]
    fn a_denial_meets_the_refusal_it_names() {
        let doc = from_condition("the ledger is missing");
        let refusal = from_body_line("return None;");
        assert_eq!(doc.stance, Stance::Denied);
        assert!(corresponds(&doc, &refusal), "{doc:?} {refusal:?}");
    }

    #[test]
    fn a_negation_mutant_dies() {
        let doc = from_condition("the sources are provided");
        let negated = from_condition("the sources are not provided");
        let guard = from_body_line("if sources.is_some() {");
        assert!(corresponds(&doc, &guard));
        assert!(!corresponds(&negated, &guard), "stance must gate the match");
    }

    #[test]
    fn a_condition_binds_only_a_line_that_tests_its_identifier() {
        let doc = from_condition("the sources are provided");
        let lines = ["if sources.is_some() {", "facts.insert(sources, value);"];
        let binds = binding_lines(&doc, &lines);
        assert_eq!(binds, vec![0], "the effect line does not test the binding");
        // Two testers is an ambiguity the caller must refuse.
        let two = ["if sources.is_some() {", "if !sources.is_empty() {"];
        assert_eq!(binding_lines(&doc, &two).len(), 2);
        // A negated condition binds neither affirmed test.
        let negated = from_condition("the sources are not provided");
        assert!(binding_lines(&negated, &lines).is_empty());
    }

    #[test]
    fn a_subject_swap_dies() {
        let doc = from_condition("the sources are provided");
        let swapped = from_condition("the ledger is provided");
        let guard = from_body_line("if sources.is_some() {");
        assert!(!corresponds(&swapped, &guard), "a shared identifier is required");
    }
}
