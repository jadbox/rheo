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

/// A grammatical negation (`not`, `never`, `without`), distinct from a
/// negative *state* (`missing`, `absent`): the schema needs the former, the
/// stance the latter.
fn negated_surface(text: &str) -> bool {
    const CUES: [&str; 5] = ["not", "never", "without", "cannot", "no"];
    text.to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .any(|word| CUES.contains(&word))
}

fn denied(text: &str) -> bool {
    text.to_ascii_lowercase()
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .any(|word| DENY_CUES.contains(&word))
}

/// Split an identifier into its word parts: `SourceSpec` -> `source`,
/// `spec`; `is_some` -> `is`, `some`; `Pages` -> `pages`. A doc names a
/// concept (`source kind`) where the code names a type (`SourceSpec`), so
/// the comparison key is the parts, not the whole spelling.
/// A general derivational stem: `supported` and `supports` share `support`;
/// `titles` and `title` share `title`. Suffixes only — no dictionary, so an
/// unrelated word cannot collide by lookup.
pub fn stem(word: &str) -> String {
    let word = word.to_ascii_lowercase();
    for suffix in ["ing", "ed"] {
        if let Some(stem) = word.strip_suffix(suffix)
            && stem.len() >= 4
            && stem.chars().all(|ch| ch.is_ascii_alphabetic())
        {
            return stem.to_string();
        }
    }
    // A plural in `-es` drops both letters only after a sibilant (`boxes` ->
    // `box`); `titles` and `sources` drop the `-s`.
    if let Some(stem) = word.strip_suffix("es")
        && stem.len() >= 3
        && stem
            .chars()
            .next_back()
            .is_some_and(|ch| matches!(ch, 's' | 'x' | 'z' | 'c' | 'h'))
    {
        return stem.to_string();
    }
    if let Some(stem) = word.strip_suffix('s')
        && stem.len() >= 4
    {
        return stem.to_string();
    }
    word
}

pub fn identifier_parts(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut previous_lower = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            if ch.is_ascii_uppercase() && previous_lower && !current.is_empty() {
                out.push(current.to_ascii_lowercase());
                current.clear();
            }
            current.push(ch);
            previous_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        } else {
            if !current.is_empty() {
                out.push(current.to_ascii_lowercase());
                current.clear();
            }
            previous_lower = false;
        }
    }
    if !current.is_empty() {
        out.push(current.to_ascii_lowercase());
    }
    out.into_iter()
        .filter(|part| part.len() >= 3)
        .map(|part| stem(&part))
        .collect()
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
            || trimmed.contains("none")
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
/// Returns `true` when `doc_tokens.iter().any(|token| body_tokens.iter().any(|body| body == token))`.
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
    // A guard *is* a test whatever its expression: `if support.iter().any(..)`
    // tests `support` even though no listed operator appears.
    let trimmed = line.trim_start();
    if trimmed.starts_with("if ")
        || trimmed.starts_with("else if ")
        || trimmed.starts_with("while ")
        || trimmed.starts_with("match ")
    {
        return true;
    }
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
    // Identifiers split into their word parts: `SourceSpec` tests `source`.
    line.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
        .flat_map(identifier_parts)
        .filter(|word| word.len() >= 4 && word.chars().any(|ch| ch.is_ascii_alphabetic()))
        .collect()
}

/// The identifiers a doc condition names.
fn condition_identifiers(clause: &Clause) -> std::collections::BTreeSet<String> {
    words(&format!("{} {}", clause.subject, clause.predicate))
        .into_iter()
        .filter(|word| word.len() >= 4 && word.chars().any(|ch| ch.is_ascii_alphabetic()))
        .map(|word| stem(&word))
        .collect()
}

/// A paraphrase schema: the grammatical form a condition takes, independent
/// of any project's vocabulary. `X is provided` is a presence test,
/// `X is silent` an absence test, `X has one` a non-emptiness test — the
/// body states the same form with `is_some`/`is_none`/`!is_empty`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schema {
    Presence,
    Absence,
    NonEmpty,
}

/// The schema a condition states, from its surface form only.
pub fn schema_of(condition: &str) -> Option<Schema> {
    let lower = condition.to_ascii_lowercase();
    let has = |cue: &str| lower.contains(cue);
    let negated = negated_surface(&lower);
    if has("has one") || has("has any") || has("has entries") || has("has a value") {
        // `not has entries` states emptiness, not non-emptiness.
        return Some(if negated { Schema::Absence } else { Schema::NonEmpty });
    }
    let absence_cue = has("silent") || has("missing") || has("absent") || has("empty") || has("not found");
    if absence_cue {
        // Negating an absence states a presence: `not missing` and
        // `not silent` are the value being there.
        return Some(if negated { Schema::Presence } else { Schema::Absence });
    }
    if negated {
        return Some(Schema::Absence);
    }
    if has("provided") || has("present") || has("supplied") || has("given") || has("exists") {
        return Some(Schema::Presence);
    }
    None
}

/// Whether a body line states the same schema. Only presence/absence tests
/// count (`is_some`, `is_none`, emptiness, `None`/`Err` refusals); an effect
/// that happens to contain the identifier is not a schema statement.
/// Returns `true` when `|| lower.contains("get(") || lower.contains("some("); let absence = lower.contains("is_none") || lower.contains("!contains_key") || lower.contains("is_empty") || lower.contains("return none") || lower.contains("return err") || lower.contains("none =>"); // `!toc.is_empty()` puts the binding between `!` and `is_empty`, so the // negation is a property of the line, not of the adjacent tokens. let non_empty = (lower.contains('!') && lower.contains("is_empty")) || lower.contains("len() >") || lower.contains("len() !=") || lower.contains("not empty"); match schema { Schema::Presence => presence && !absence, Schema::Absence => absence && !((lower.contains('!') && lower.contains("is_empty")) || non_empty), Schema::NonEmpty => non_empty, }`.
pub fn schema_grounded(schema: Schema, line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    let presence = lower.contains("is_some")
        || lower.contains("contains_key")
        || lower.contains("is_ok")
        || lower.contains("get(")
        || lower.contains("some(");
    let absence = lower.contains("is_none")
        || lower.contains("!contains_key")
        || lower.contains("is_empty")
        || lower.contains("return none")
        || lower.contains("return err")
        || lower.contains("none =>");
    // `!toc.is_empty()` puts the binding between `!` and `is_empty`, so the
    // negation is a property of the line, not of the adjacent tokens.
    let non_empty = (lower.contains('!') && lower.contains("is_empty"))
        || lower.contains("len() >")
        || lower.contains("len() !=")
        || lower.contains("not empty");
    match schema {
        Schema::Presence => presence && !absence,
        Schema::Absence => absence && !((lower.contains('!') && lower.contains("is_empty")) || non_empty),
        Schema::NonEmpty => non_empty,
    }
}

/// The outcome verb a condition names, when it describes an *effect* rather
/// than a test: `the ledger is rebuilt` -> `rebuild`, `the repair is
/// attempted` -> `attempt`, `they disagree` -> `disagree`. A closed cue
/// class; a condition outside it states no outcome.
/// The base form of an English verb: regular suffixes via `stem`, and a
/// small closed table for the irregular participles that name common effects.
fn base_verb(word: &str) -> String {
    const IRREGULAR: [(&str, &str); 10] = [
        ("rebuilt", "rebuild"),
        ("built", "build"),
        ("written", "write"),
        ("wrote", "write"),
        ("made", "make"),
        ("redone", "redo"),
        ("dropped", "drop"),
        ("merged", "merge"),
        ("applied", "apply"),
        ("retried", "retry"),
    ];
    let lower = word.to_ascii_lowercase();
    for (form, base) in IRREGULAR {
        if lower == form {
            return base.to_string();
        }
    }
    stem(&lower)
}

pub fn outcome_verb(condition: &str) -> Option<String> {
    let lower = condition.to_ascii_lowercase();
    const CUES: [&str; 12] = [
        "is rebuilt", "is attempted", "is written", "is applied", "is retried",
        "is refused", "is re-derived", "is rederived", "is merged", "is dropped",
        "fails", "disagree",
    ];
    for cue in CUES {
        if let Some(at) = lower.find(cue) {
            let tail = &lower[at + cue.len()..];
            let verb = cue.split_whitespace().last().unwrap_or(cue);
            let appended: String = tail
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric())
                .collect();
            return Some(base_verb(&format!("{verb}{appended}")));
        }
    }
    None
}

/// Effect grounding: an outcome claim grounds against an **effect** line
/// that performs its verb (`ledger::rebuild(..)` for `the ledger is rebuilt`),
/// with the same stance. A test line is not an effect.
/// Returns `true` when `lines.iter().any(|line| { let body = from_body_line(line); let stance_ok = doc.stance == body.stance; stance_ok && body.role != Role::Guard && identifier_parts(line).iter().any(|part| part == &verb) })`.
pub fn effect_grounded(doc: &Clause, lines: &[&str]) -> bool {
    let Some(verb) = outcome_verb(&format!("{} {}", doc.subject, doc.predicate)) else {
        return false;
    };
    lines.iter().any(|line| {
        let body = from_body_line(line);
        let stance_ok = doc.stance == body.stance;
        stance_ok
            && body.role != Role::Guard
            && identifier_parts(line).iter().any(|part| part == &verb)
    })
}

/// Relational grounding: the condition is grounded when **any** connected
/// operation states the same schema or binds the same identifier — the
/// caller's guard, the callee's roles, or the fn's own. One law over the
/// whole inquiry; the caller supplies the edge sets.
/// Returns `true` when `!binding_lines_with(doc, edge_lines, pack).is_empty()`.
pub fn grounded_by_any(
    doc: &Clause,
    edge_lines: &[&str],
    pack: &TermPack,
) -> bool {
    let schema = schema_of(&format!("{} {}", doc.subject, doc.predicate));
    if let Some(schema) = schema {
        // A schema must be about the *same* binding: `the cache is present`
        // is not grounded by `policy.is_some()` merely because both are
        // presence tests.
        let identifiers = condition_identifiers(doc);
        if edge_lines.iter().any(|line| {
            schema_grounded(schema, line)
                && identifiers
                    .iter()
                    .any(|word| identifier_parts(line).contains(word))
        }) {
            return true;
        }
    }
    if effect_grounded(doc, edge_lines) {
        return true;
    }
    !binding_lines_with(doc, edge_lines, pack).is_empty()
}

/// A declared term→symbol lexicon: the doc's domain word and the code
/// identifiers that carry it. Data, not a guess: a term that is not declared
/// maps nothing, and the coverage of a sample is published beside precision.
#[derive(Clone, Debug, Default)]
pub struct TermPack {
    pub entries: Vec<(&'static str, Vec<&'static str>)>,
}

impl TermPack {
    /// The starter pack for this workspace's docs: the concepts that recur
    /// in doc conditions and the symbols that carry them.
    pub fn workspace() -> Self {
        Self {
            entries: vec![
                ("source kind", vec!["source", "spec"]),
                ("document", vec!["source", "path"]),
                ("ledger", vec!["index", "manifest"]),
                ("policy", vec!["sandbox"]),
                ("arithmetic", vec!["calc"]),
                ("optimization", vec!["optimized"]),
                ("answer label", vec!["label", "support"]),
                ("obligations", vec!["guard"]),
                ("folds", vec!["fold"]),
                ("rule", vec!["rule"]),
                ("verdict", vec!["verdict"]),
                ("claim", vec!["claim"]),
                // Each entry is justified by the symbol it names, not by a
                // labelled pair: `ground` is `canonical::ground`,
                // `hash` is `canonical::fnv1a64`, `support` is the support
                // profile, `witness` a proof witness, `budget` the LSP/phase
                // budget. A term with no owning symbol stays out.
                ("ground", vec!["ground"]),
                ("hash", vec!["fnv", "hash"]),
                ("support", vec!["support"]),
                ("witness", vec!["witness"]),
                ("span", vec!["span"]),
                ("session", vec!["session"]),
                ("cache", vec!["cache", "ledger"]),
                ("token", vec!["token"]),
                ("page", vec!["page"]),
                ("segment", vec!["segment"]),
                ("budget", vec!["budget"]),
                ("profile", vec!["profile"]),
                ("entries", vec!["entry"]),
                ("document", vec!["source", "path"]),
                ("stale", vec!["drift", "stale"]),
            ],
        }
    }

    /// The symbol parts a clause's terms declare, appended to its own
    /// identifiers for matching.
    pub fn expand(&self, clause: &Clause) -> Vec<String> {
        let text = format!("{} {}", clause.subject, clause.predicate);
        let mut out = Vec::new();
        for (term, symbols) in &self.entries {
            if text.contains(term) {
                out.extend(symbols.iter().map(|symbol| symbol.to_string()));
            }
        }
        out
    }
}

/// Dataflow binding: the condition binds to a line that **tests** one of its
/// identifiers (or a declared symbol for one of its terms), with a compatible
/// stance. Returns every line that binds, so the caller can refuse an
/// ambiguity rather than pick one.
pub fn binding_lines_with(doc: &Clause, lines: &[&str], pack: &TermPack) -> Vec<usize> {
    let mut identifiers = condition_identifiers(doc);
    identifiers.extend(pack.expand(doc));
    // Precision gate: one shared identifier is a coincidence too often. A
    // line binds when it shares **two** identifiers, or one plus a matching
    // paraphrase schema.
    let schema = schema_of(&format!("{} {}", doc.subject, doc.predicate));
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| {
            let body = from_body_line(line);
            let stance_ok = doc.stance == body.stance
                || (body.role == Role::Refusal && doc.stance == Stance::Denied)
                || (body.role == Role::Guard && doc.stance == Stance::Affirmed);
            let tested = tested_identifiers(line);
            let shared = identifiers.iter().filter(|word| tested.contains(*word)).count();
            stance_ok
                && (shared >= 2
                    || (shared == 1
                        && schema.is_some_and(|schema| schema_grounded(schema, line))))
        })
        .map(|(index, _)| index)
        .collect()
}

/// Binding with no declared lexicon (the plain dataflow rule).
pub fn binding_lines(doc: &Clause, lines: &[&str]) -> Vec<usize> {
    binding_lines_with(doc, lines, &TermPack::default())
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
        let two = ["if sources.is_some() {", "if sources.contains_key(key) {"];
        assert_eq!(binding_lines(&doc, &two).len(), 2);
        // A negated condition binds neither affirmed test.
        let negated = from_condition("the sources are not provided");
        assert!(binding_lines(&negated, &lines).is_empty());
    }

    #[test]
    fn a_paraphrase_schema_meets_the_same_form_in_code() {
        let present = from_condition("the cache is present");
        assert_eq!(schema_of("the cache is present"), Some(Schema::Presence));
        assert!(grounded_by_any(&present, &["if cache.is_some() {"], &TermPack::default()));
        let silent = from_condition("the ledger is silent");
        assert_eq!(schema_of("the ledger is silent"), Some(Schema::Absence));
        assert!(grounded_by_any(&silent, &["if ledger.is_none() {"], &TermPack::default()));
        let has_one = from_condition("the titles has one");
        assert_eq!(schema_of("the title has one"), Some(Schema::NonEmpty));
        assert!(grounded_by_any(&has_one, &["if !titles.is_empty() {"], &TermPack::default()));
        // Mutants: the negation flips the schema, and an effect is not a test.
        let negated = from_condition("the cache is not present");
        assert_eq!(schema_of("the cache is not present"), Some(Schema::Absence));
        assert!(!grounded_by_any(&negated, &["if cache.is_some() {"], &TermPack::default()));
        assert!(!grounded_by_any(&present, &["cache.insert(value);"], &TermPack::default()));
    }

    #[test]
    fn an_outcome_claim_grounds_against_the_effect_that_performs_it() {
        let doc = from_condition("the ledger is rebuilt");
        assert_eq!(outcome_verb("the ledger is rebuilt").as_deref(), Some("rebuild"));
        let lines = ["ledger::rebuild(path)?;"];
        assert!(grounded_by_any(&doc, &lines, &TermPack::default()));
        // A test line is not the effect, and a negation is not the outcome.
        assert!(!effect_grounded(&doc, &["if path.is_some() {"]));
        let negated = from_condition("the ledger is not rebuilt");
        assert!(!effect_grounded(&negated, &lines));
        // An outcome outside the cue class states no effect.
        let vague = from_condition("the ledger is blue");
        assert!(outcome_verb("the ledger is blue").is_none());
        assert!(!effect_grounded(&vague, &lines));
    }

    #[test]
    fn a_derivational_stem_meets_its_own_spelling() {
        assert_eq!(stem("supported"), "support");
        assert_eq!(stem("titles"), "title");
        assert_eq!(stem("boxes"), "box");
        // Stemming alone does not bind: the precision gate needs two shared
        // identifiers, or one plus a schema. `support` is one, with no
        // schema, so it refuses — the stricter law, stated here.
        let one = from_condition("one row is supported");
        let lines = ["if support.iter().any(|supported| *supported) {"];
        assert!(binding_lines(&one, &lines).is_empty(), "one identifier alone is a coincidence");
        let two = from_condition("the support column is supported");
        let lines = ["if support.iter().any(|supported| *supported) && column.len() > 0 {"];
        assert_eq!(binding_lines(&two, &lines), vec![0], "two shared stems bind");
    }

    #[test]
    fn a_declared_term_binds_the_symbol_it_names() {
        let pack = TermPack::workspace();
        let doc = from_condition("the sentence names a source kind but not its document");
        let lines = ["matches!(self, SourceSpec::Pages { path: None, .. })"];
        assert_eq!(binding_lines_with(&doc, &lines, &pack), vec![0]);
        // The same sentence against an undeclared symbol binds nothing.
        let lines = ["matches!(self, Zebra::Quux { alpha: None, .. })"];
        assert!(binding_lines_with(&doc, &lines, &pack).is_empty());
    }

    #[test]
    fn a_type_name_tests_the_concept_it_names() {
        // `source kind` (doc) and `SourceSpec::Pages` (code) share `source`
        // only when the identifier is split by case — one shared part, which
        // the precision gate refuses without a schema. The declared pack adds
        // `spec`, giving the second part that binds.
        let doc = from_condition("the sentence names a source kind but not its document");
        let lines = ["matches!(self, SourceSpec::Pages { path: None, .. })"];
        assert!(binding_lines(&doc, &lines).is_empty(), "one part is a coincidence");
        let pack = TermPack::workspace();
        assert_eq!(binding_lines_with(&doc, &lines, &pack), vec![0]);
        let swapped = from_condition("the sentence names a ledger kind");
        assert!(binding_lines_with(&swapped, &lines, &pack).is_empty());
    }

    #[test]
    fn a_subject_swap_dies() {
        let swapped = from_condition("the ledger is provided");
        let guard = from_body_line("if sources.is_some() {");
        assert!(!corresponds(&swapped, &guard), "a shared identifier is required");
    }
}
