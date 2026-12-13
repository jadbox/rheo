//! Lexicon-driven translator for the R6 gold set.
//!
//! The reasoner is English-blind. This is a separate stage: surface text maps
//! to ground clauses only through explicit relation, constant, and frame
//! entries. There is no stemming, string similarity, embedding, or language
//! model. An unmapped phrase refuses; it never guesses.
//!
//! A clause always carries a span. The validator rejects undeclared
//! predicates, arity mismatches, non-identifier constants, and unknown
//! subjects. The translator's precision and recall are measured on the gold
//! set; the engine is measured separately on oracle clauses.

use crate::canonical::constant_key;
use crate::complex::Tier;
use std::collections::{BTreeMap, BTreeSet};

/// Why a clause was proposed. A lexicon entry is exact evidence; a
/// definitional proposal must be discharged by the gate at admission.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClauseBasis {
    Lexicon,
    Definitional {
        pred: String,
        constant: String,
        evidence: String,
    },
}

/// One ground clause with its citation and admission provenance.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Clause {
    pub pred: String,
    pub args: Vec<String>,
    pub span: String,
    /// Private: only [`admit`] may promote a candidate to `Observed`.
    tier: Tier,
    /// Private: the basis is fixed when the candidate is proposed.
    basis: ClauseBasis,
}

impl Clause {
    /// An already-admitted clause. The translator uses [`Self::candidate`]
    /// internally for proposals; `admit` is the only path from a candidate to
    /// `Observed` outside this module.
    pub fn admitted(pred: impl Into<String>, args: Vec<String>, span: impl Into<String>) -> Self {
        Self {
            pred: pred.into(),
            args,
            span: span.into(),
            tier: Tier::Observed,
            basis: ClauseBasis::Lexicon,
        }
    }

    fn candidate(
        pred: impl Into<String>,
        args: Vec<String>,
        span: impl Into<String>,
        basis: ClauseBasis,
    ) -> Self {
        Self {
            pred: pred.into(),
            args,
            span: span.into(),
            tier: Tier::Hypothesized,
            basis,
        }
    }

    pub fn tier(&self) -> Tier {
        self.tier
    }

    pub fn basis(&self) -> &ClauseBasis {
        &self.basis
    }

    /// Canonical identity without the span, for precision/recall comparisons.
    pub fn key(&self) -> String {
        format!(
            "{}({})",
            self.pred,
            self.args
                .iter()
                .map(|arg| constant_key(arg))
                .collect::<Vec<_>>()
                .join(",")
        )
    }
}

/// A declared predicate and its argument sorts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PredDef {
    pub sorts: Vec<String>,
}

impl PredDef {
    pub fn new(sorts: &[&str]) -> Self {
        Self {
            sorts: sorts.iter().map(|sort| (*sort).to_string()).collect(),
        }
    }

    pub fn arity(&self) -> usize {
        self.sorts.len()
    }
}

/// The schema the translator is allowed to emit.
#[derive(Debug, Clone, Default)]
pub struct Schema {
    pub preds: BTreeMap<String, PredDef>,
}

impl Schema {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pred(mut self, name: &str, sorts: &[&str]) -> Self {
        self.preds.insert(name.to_string(), PredDef::new(sorts));
        self
    }

    /// The predicates used by the HTML5 gold set.
    pub fn html5() -> Self {
        Self::new()
            .pred("element", &["element"])
            .pred("category", &["element", "category"])
            .pred("context", &["element", "context"])
            .pred("content", &["element", "content"])
            .pred("attr", &["element", "attribute"])
            .pred("interactive_element", &["element"])
            .pred("contains", &["element", "element"])
            .pred("descendant_contains", &["element", "element"])
            .pred("violates", &["element", "element"])
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Relation {
    pub label: String,
    pub pred: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Constant {
    pub pred: String,
    pub surface: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Frame {
    pub pred: String,
    pub template: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Definition {
    pub id: String,
    pub pred: String,
    pub statement: String,
    pub span: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mapping {
    pub definition: String,
    pub surface: String,
    pub pred: String,
}

/// An explicit lexicon. Lookup is exact; duplicates are an error, not a vote.
#[derive(Debug, Clone, Default)]
pub struct Lexicon {
    pub relations: Vec<Relation>,
    pub constants: Vec<Constant>,
    pub frames: Vec<Frame>,
    pub elements: BTreeSet<String>,
    pub definitions: Vec<Definition>,
    pub mappings: Vec<Mapping>,
}

impl Lexicon {
    /// Parse the line-oriented `.lex` format.
    pub fn parse(input: &str) -> Result<Self, String> {
        let mut lexicon = Self::default();
        for (index, raw) in input.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let line_no = index + 1;
            let (keyword, rest) = split_keyword(line);
            match keyword {
                "relation" => {
                    let (label, rest) = take_quoted(rest).map_err(|e| format!("{line_no}: {e}"))?;
                    let pred = rest.trim();
                    if pred.is_empty() || pred.split_whitespace().count() != 1 {
                        return Err(format!("{line_no}: relation needs a predicate"));
                    }
                    lexicon.relations.push(Relation {
                        label: normalize(label),
                        pred: pred.to_string(),
                    });
                }
                "constant" => {
                    let (pred, rest) = split_keyword(rest);
                    let (surface, rest) =
                        take_quoted(rest).map_err(|e| format!("{line_no}: {e}"))?;
                    let value = rest.trim();
                    if pred.is_empty() || value.is_empty() || value.split_whitespace().count() != 1
                    {
                        return Err(format!(
                            "{line_no}: constant needs predicate, surface, value"
                        ));
                    }
                    lexicon.constants.push(Constant {
                        pred: pred.to_string(),
                        surface: normalize(surface),
                        value: value.to_string(),
                    });
                }
                "frame" => {
                    let (pred, rest) = split_keyword(rest);
                    let (template, _) = take_quoted(rest).map_err(|e| format!("{line_no}: {e}"))?;
                    let template = normalize(template);
                    if pred.is_empty() {
                        return Err(format!("{line_no}: frame needs a predicate"));
                    }
                    if !valid_template(&template) {
                        return Err(format!(
                            "{line_no}: frame needs exactly {{subject}} and {{value}} slots"
                        ));
                    }
                    lexicon.frames.push(Frame {
                        pred: pred.to_string(),
                        template,
                    });
                }
                "element" => {
                    let (name, rest) = split_keyword(rest);
                    if name.is_empty() || !rest.trim().is_empty() {
                        return Err(format!("{line_no}: element needs one name"));
                    }
                    lexicon.elements.insert(name.to_string());
                }
                "definition" => {
                    let (id, rest) = split_keyword(rest);
                    let (pred, rest) = split_keyword(rest);
                    let (statement, rest) =
                        take_quoted(rest).map_err(|e| format!("{line_no}: {e}"))?;
                    let span = rest.trim();
                    if id.is_empty() || pred.is_empty() || span.is_empty() {
                        return Err(format!(
                            "{line_no}: definition needs id, predicate, statement, span"
                        ));
                    }
                    lexicon.definitions.push(Definition {
                        id: id.to_string(),
                        pred: pred.to_string(),
                        statement: statement.to_string(),
                        span: span.to_string(),
                    });
                }
                "mapping" => {
                    let (definition, rest) = split_keyword(rest);
                    let (surface, rest) =
                        take_quoted(rest).map_err(|e| format!("{line_no}: {e}"))?;
                    let pred = rest.trim();
                    if definition.is_empty() || pred.is_empty() {
                        return Err(format!(
                            "{line_no}: mapping needs definition, surface, predicate"
                        ));
                    }
                    lexicon.mappings.push(Mapping {
                        definition: definition.to_string(),
                        surface: normalize(surface),
                        pred: pred.to_string(),
                    });
                }
                other => return Err(format!("{line_no}: unknown directive `{other}`")),
            }
        }
        lexicon.validate().map_err(|e| format!("lexicon: {e}"))?;
        Ok(lexicon)
    }

    fn validate(&self) -> Result<(), String> {
        for relation in &self.relations {
            if self
                .relations
                .iter()
                .filter(|other| other.label == relation.label)
                .count()
                > 1
            {
                return Err(format!("duplicate relation label `{}`", relation.label));
            }
        }
        for element in &self.elements {
            if !is_ident(element) {
                return Err(format!("invalid element name `{element}`"));
            }
        }
        for definition in &self.definitions {
            if self
                .definitions
                .iter()
                .filter(|other| other.id == definition.id)
                .count()
                > 1
            {
                return Err(format!("duplicate definition id `{}`", definition.id));
            }
        }
        for mapping in &self.mappings {
            if self
                .mappings
                .iter()
                .filter(|other| {
                    other.definition == mapping.definition && other.surface == mapping.surface
                })
                .count()
                > 1
            {
                return Err(format!(
                    "duplicate mapping for `{}` under `{}`",
                    mapping.surface, mapping.definition
                ));
            }
        }
        Ok(())
    }

    /// Look up the predicate for a (definition, surface) pair.
    pub fn relation_for(&self, definition: &str, surface: &str) -> Option<&str> {
        let surface = normalize(surface);
        self.mappings
            .iter()
            .find(|mapping| mapping.definition == definition && mapping.surface == surface)
            .map(|mapping| mapping.pred.as_str())
    }

    pub fn definition(&self, id: &str) -> Option<&Definition> {
        self.definitions
            .iter()
            .find(|definition| definition.id == id)
    }

    fn constants_for(&self, pred: &str, surface: &str) -> Vec<&str> {
        let mut values = self
            .constants
            .iter()
            .filter(|constant| constant.pred == pred && constant.surface == surface)
            .map(|constant| constant.value.as_str())
            .collect::<Vec<_>>();
        values.sort_unstable();
        values.dedup();
        values
    }

    fn relation_label(&self, text: &str) -> Vec<&Relation> {
        self.relations
            .iter()
            .filter(|relation| text.starts_with(&format!("{}:", relation.label)))
            .collect()
    }
}

/// A definitional gate: the `(predicate, constant)` values attested in the
/// source's definitional fields. A proposal is accepted only when it is in this
/// table; the evidence string names the element and page.
#[derive(Debug, Clone, Default)]
pub struct DefinitionalGate {
    values: BTreeMap<(String, String), String>,
}

impl DefinitionalGate {
    /// Parse the TSV emitted by `scripts/build-html5-definitional-vocab.py`.
    /// Comments and the header are ignored; duplicates keep the first evidence.
    pub fn parse(input: &str) -> Result<Self, String> {
        let mut values = BTreeMap::new();
        for (index, raw) in input.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = line.split('\t').collect();
            if fields.len() != 4 {
                return Err(format!(
                    "definitional gate line {}: expected predicate, constant, surface, evidence",
                    index + 1
                ));
            }
            let (pred, constant, _surface, evidence) = (fields[0], fields[1], fields[2], fields[3]);
            if !is_ident(pred) || !is_ident(constant) || evidence.is_empty() {
                return Err(format!(
                    "definitional gate line {}: invalid predicate, constant, or evidence",
                    index + 1
                ));
            }
            values
                .entry((pred.to_string(), constant.to_string()))
                .or_insert_with(|| evidence.to_string());
        }
        if values.is_empty() {
            return Err("definitional gate is empty".to_string());
        }
        Ok(Self { values })
    }

    pub fn supports(&self, pred: &str, constant: &str) -> bool {
        self.values
            .contains_key(&(pred.to_string(), constant.to_string()))
    }

    /// Every attested `(predicate, constant)` pair, sorted. Diagnostics only;
    /// admission still goes through `supports`.
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.values
            .keys()
            .map(|(predicate, constant)| (predicate.as_str(), constant.as_str()))
    }

    pub fn evidence(&self, pred: &str, constant: &str) -> Option<&str> {
        self.values
            .get(&(pred.to_string(), constant.to_string()))
            .map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// A definition discovered in a document: `X is Y`, `X means Y`, or
/// `X refers to Y`. The predicate is declared by the caller; the right-hand
/// side is the value the gate will attest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredDefinition {
    pub predicate: String,
    pub constant: String,
    pub surface: String,
    pub evidence: String,
}

/// A declared cue table: the surface cue selects the predicate. This is not
/// inference by similarity; it is the same explicit mapping the lexicon uses.
#[derive(Debug, Clone, Default)]
pub struct DefinitionCues {
    /// `(cue, predicate)`, longest cue first.
    cues: Vec<(String, String)>,
}

impl DefinitionCues {
    /// Parse `cue<TAB>predicate` lines. The longest cue wins, so
    /// `is defined as` is tried before `is`.
    pub fn parse(input: &str) -> Result<Self, String> {
        let mut cues = Vec::new();
        for (index, raw) in input.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (cue, predicate) = line.split_once('\t').ok_or_else(|| {
                format!(
                    "definition cue line {}: expected `cue<TAB>predicate`",
                    index + 1
                )
            })?;
            let cue = cue.trim().to_lowercase();
            let predicate = predicate.trim();
            if cue.is_empty() || !is_ident(predicate) {
                return Err(format!(
                    "definition cue line {}: empty cue or invalid predicate",
                    index + 1
                ));
            }
            cues.push((format!(" {cue} "), predicate.to_string()));
        }
        cues.sort_by_key(|(cue, _)| std::cmp::Reverse(cue.len()));
        cues.dedup_by(|left, right| left.0 == right.0);
        if cues.is_empty() {
            return Err("definition cue table is empty".to_string());
        }
        Ok(Self { cues })
    }

    /// The predicate, left side, and right side for the longest matching cue.
    pub fn infer(&self, sentence: &str) -> Option<(String, String, String)> {
        let lower = sentence.to_lowercase();
        self.cues.iter().find_map(|(cue, predicate)| {
            let (left, right) = lower.split_once(cue.as_str())?;
            let left = left.trim();
            let right = right.trim();
            (!left.is_empty() && !right.is_empty())
                .then(|| (predicate.clone(), left.to_string(), right.to_string()))
        })
    }

    pub fn len(&self) -> usize {
        self.cues.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cues.is_empty()
    }
}

/// Discover a definition and infer its predicate from the declared cue table.
pub fn discover_definition_with_cues(
    sentence: &str,
    cues: &DefinitionCues,
    evidence: &str,
) -> Option<DiscoveredDefinition> {
    let (predicate, _, value) = cues.infer(sentence)?;
    let surface = value.trim_end_matches(['.', ';']).trim().to_string();
    let constant = propose_constant(&surface)?;
    Some(DiscoveredDefinition {
        predicate,
        constant,
        surface,
        evidence: evidence.to_string(),
    })
}

/// A value synonym discovered in a document: `X means Y` licenses `Y` as a
/// surface for the canonical value `X` under a declared predicate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredSynonym {
    pub predicate: String,
    pub surface: String,
    pub value: String,
    pub evidence: String,
}

/// Why an automatic value-synonym discovery refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SynonymRefusal {
    NoCue,
    InvalidValue(String),
    UnknownValue(String),
    Ambiguous(String, Vec<String>),
}

/// Discover `X means Y` and infer the predicate from the lexicon: `X` must be a
/// value under exactly one predicate. No value, several predicates, or no cue
/// refuses rather than selecting.
pub fn discover_value_synonym_auto(
    sentence: &str,
    lexicon: &Lexicon,
    evidence: &str,
) -> Result<DiscoveredSynonym, SynonymRefusal> {
    let (left, right) = split_synonym(sentence).ok_or(SynonymRefusal::NoCue)?;
    let value = propose_constant(definition_subject(left))
        .ok_or_else(|| SynonymRefusal::InvalidValue(left.trim().to_string()))?;
    let surface = definition_surface(right);
    if surface.is_empty() {
        return Err(SynonymRefusal::InvalidValue(right.trim().to_string()));
    }
    let predicates = lexicon.predicates_for_value(&value);
    match predicates.as_slice() {
        [] => Err(SynonymRefusal::UnknownValue(value)),
        [predicate] => Ok(DiscoveredSynonym {
            predicate: predicate.to_string(),
            surface,
            value,
            evidence: evidence.to_string(),
        }),
        many => Err(SynonymRefusal::Ambiguous(
            value,
            many.iter().map(|predicate| predicate.to_string()).collect(),
        )),
    }
}

pub fn discover_value_synonym(
    sentence: &str,
    predicate: &str,
    evidence: &str,
) -> Option<DiscoveredSynonym> {
    let (left, right) = split_synonym(sentence)?;
    let value = propose_constant(definition_subject(left))?;
    let surface = definition_surface(right);
    if surface.is_empty() || !is_ident(predicate) {
        return None;
    }
    Some(DiscoveredSynonym {
        predicate: predicate.to_string(),
        surface,
        value,
        evidence: evidence.to_string(),
    })
}

/// The subject of a definition, past any article frame:
/// `the basic root of the word implicit` -> `implicit`.
fn definition_subject(left: &str) -> &str {
    let left = left.trim();
    let lower = left.to_ascii_lowercase();
    for frame in [
        "the basic root of the word ",
        "basic root of the word ",
        "the root of the word ",
        "the word ",
        "the term ",
        "the name ",
    ] {
        if lower.starts_with(frame) {
            return left[frame.len()..].trim();
        }
    }
    left
}

/// The defined surface: everything before the first sentence break, with
/// quotes stripped. `‘enfolded’. So in some sense` -> `enfolded`.
fn definition_surface(right: &str) -> String {
    let end = right.find(['.', ';']).unwrap_or(right.len());
    right[..end]
        .trim()
        .trim_matches(['\'', '"', '‘', '’', '“', '”'])
        .trim()
        .to_lowercase()
}

fn split_synonym(sentence: &str) -> Option<(&str, &str)> {
    for cue in [" means ", " is called ", " refers to "] {
        if let Some((left, right)) = sentence.split_once(cue) {
            let left = left.trim();
            let right = right.trim();
            if !left.is_empty() && !right.is_empty() {
                return Some((left, right));
            }
        }
    }
    None
}

impl Lexicon {
    /// Every predicate under which `value` is already a canonical constant.
    pub fn predicates_for_value(&self, value: &str) -> Vec<&str> {
        let mut predicates: BTreeSet<&str> = BTreeSet::new();
        for constant in &self.constants {
            if constant.value == value {
                predicates.insert(constant.pred.as_str());
            }
        }
        predicates.into_iter().collect()
    }

    /// The canonical value for an exact `(predicate, surface)` pair.
    pub fn constant_for(&self, predicate: &str, surface: &str) -> Option<&str> {
        let surface = normalize(surface);
        self.constants
            .iter()
            .find(|constant| constant.pred == predicate && constant.surface == surface)
            .map(|constant| constant.value.as_str())
    }

    /// Add a value synonym discovered in a document: `surface -> value` under
    /// `predicate`. A surface already mapped to a different value refuses.
    pub fn add_constant_synonym(
        &mut self,
        predicate: &str,
        surface: &str,
        value: &str,
    ) -> Result<(), String> {
        if !is_ident(predicate) || !is_ident(value) {
            return Err("synonym predicate and value must be identifiers".to_string());
        }
        let surface = normalize(surface);
        if surface.is_empty() {
            return Err("synonym surface is empty".to_string());
        }
        if let Some(existing) = self
            .constants
            .iter()
            .find(|constant| constant.pred == predicate && constant.surface == surface)
        {
            return if existing.value == value {
                Ok(())
            } else {
                Err(format!(
                    "`{surface}` already maps to `{}` for `{predicate}`",
                    existing.value
                ))
            };
        }
        self.constants.push(Constant {
            pred: predicate.to_string(),
            surface,
            value: value.to_string(),
        });
        Ok(())
    }
}

/// Parse one declarative definition sentence. The cue is explicit; there is no
/// similarity or model. Returns `None` when `split_definition` is `None`
/// or `propose_constant` is `None`. That is, when the sentence has no
/// definition cue or the value is not an identifier.
pub fn discover_definition(
    sentence: &str,
    predicate: &str,
    evidence: &str,
) -> Option<DiscoveredDefinition> {
    let (_, value) = split_definition(sentence)?;
    let surface = value.trim().trim_end_matches(['.', ';']).trim().to_string();
    let constant = propose_constant(&surface)?;
    is_ident(predicate).then_some(DiscoveredDefinition {
        predicate: predicate.to_string(),
        constant,
        surface,
        evidence: evidence.to_string(),
    })
}

fn split_definition(sentence: &str) -> Option<(&str, &str)> {
    for cue in [
        " refers to ",
        " is defined as ",
        " means ",
        " is a ",
        " is an ",
        " are ",
        " is ",
    ] {
        if let Some((left, right)) = sentence.split_once(cue) {
            let left = left.trim();
            let right = right.trim();
            if !left.is_empty() && !right.is_empty() {
                return Some((left, right));
            }
        }
    }
    None
}

impl DefinitionalGate {
    /// Build a gate from a document's labeled definitional fields, using the
    /// lexicon's relation labels as the cue table. This is the offline
    /// derivation the HTML5 gate script performs, in Rust and at runtime.
    /// Category and context fields are recognized; a value that does not fit
    /// the declared shape is skipped, never guessed.
    pub fn from_labeled_text(text: &str, lexicon: &Lexicon) -> Result<Self, String> {
        let mut values = BTreeMap::new();
        let lines: Vec<&str> = text.lines().collect();
        let mut page = 1usize;
        let mut index = 0usize;
        while index < lines.len() {
            let line = lines[index];
            page += line.matches('\u{c}').count();
            let lower = line.trim().to_lowercase();
            for relation in &lexicon.relations {
                if lower != format!("{}:", relation.label) {
                    continue;
                }
                let mut value = String::new();
                let mut quoted = false;
                let mut cursor = index + 1;
                while cursor < lines.len() {
                    let next = lines[cursor].trim();
                    if next.is_empty() {
                        break;
                    }
                    if next.ends_with(':') && next.split_whitespace().count() <= 4 {
                        break;
                    }
                    if next.starts_with("Usage") || next.starts_with("Attributes") {
                        break;
                    }
                    if next.contains(['"', '\u{201c}', '\u{201d}']) {
                        quoted = true;
                    }
                    // Heal a PDF line wrap: `form-as-` + `sociated` is
                    // `form-associated`, not `form-as- sociated`.
                    if value.ends_with('-')
                        && next
                            .chars()
                            .next()
                            .is_some_and(|ch| ch.is_ascii_lowercase())
                    {
                        value.pop();
                        value.push_str(next);
                    } else {
                        if !value.is_empty() {
                            value.push(' ');
                        }
                        value.push_str(next);
                    }
                    cursor += 1;
                }
                let value = value.trim();
                if quoted || value.is_empty() {
                    continue;
                }
                for part in value.split(',') {
                    let part = part.trim();
                    if part.is_empty()
                        || part.contains(['"', '(', ')', ';', '\u{201c}', '\u{201d}'])
                    {
                        continue;
                    }
                    let valid = match relation.pred.as_str() {
                        "category" => valid_category(part),
                        "context" => valid_context(part),
                        _ => false,
                    };
                    if !valid {
                        continue;
                    }
                    let constant = if relation.pred == "context" {
                        context_constant(part)
                    } else {
                        propose_constant(part)
                    };
                    if let Some(constant) = constant {
                        values
                            .entry((relation.pred.clone(), constant))
                            .or_insert_with(|| format!("html5:p{page}:{}", relation.label));
                    }
                }
            }
            index += 1;
        }
        if values.is_empty() {
            return Err("no labeled definitions found".to_string());
        }
        Ok(Self { values })
    }

    /// Build a gate from document-declared definitions. Duplicates keep the
    /// first evidence; an empty set is refused, never treated as "allow all".
    pub fn from_discovered(
        definitions: impl IntoIterator<Item = DiscoveredDefinition>,
    ) -> Result<Self, String> {
        let mut values = BTreeMap::new();
        for definition in definitions {
            if !is_ident(&definition.predicate)
                || !is_ident(&definition.constant)
                || definition.evidence.is_empty()
            {
                return Err(
                    "discovered definition has an invalid predicate, constant, or evidence"
                        .to_string(),
                );
            }
            values
                .entry((definition.predicate, definition.constant))
                .or_insert(definition.evidence);
        }
        if values.is_empty() {
            return Err("discovered definition gate is empty".to_string());
        }
        Ok(Self { values })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefusalReason {
    MissingSpan,
    MissingSubject,
    UnknownSubject(String),
    UndefinedRelation(String),
    UnknownConstant {
        pred: String,
        value: String,
    },
    GateRefused {
        pred: String,
        constant: String,
    },
    Ambiguous {
        key: String,
        options: Vec<String>,
    },
    UndeclaredPredicate(String),
    ArityMismatch {
        pred: String,
        expected: usize,
        got: usize,
    },
    InvalidConstant(String),
    Unsupported(String),
}

impl RefusalReason {
    pub fn label(&self) -> &'static str {
        match self {
            Self::MissingSpan => "missing_span",
            Self::MissingSubject => "missing_subject",
            Self::UnknownSubject(_) => "unknown_subject",
            Self::UndefinedRelation(_) => "undefined_relation",
            Self::UnknownConstant { .. } => "unknown_constant",
            Self::GateRefused { .. } => "gate_refused",
            Self::Ambiguous { .. } => "ambiguous",
            Self::UndeclaredPredicate(_) => "undeclared_predicate",
            Self::ArityMismatch { .. } => "arity_mismatch",
            Self::InvalidConstant(_) => "invalid_constant",
            Self::Unsupported(_) => "unsupported",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Translation {
    Clauses(Vec<Clause>),
    /// Candidate clauses, all `Hypothesized`, awaiting admission.
    Candidates(Vec<Clause>),
    Ambiguous {
        span: String,
        options: Vec<String>,
    },
    Refusal {
        span: String,
        reason: RefusalReason,
    },
}

impl Translation {
    pub fn clauses(&self) -> Option<&[Clause]> {
        match self {
            Self::Clauses(clauses) => Some(clauses),
            _ => None,
        }
    }

    pub fn candidates(&self) -> Option<&[Clause]> {
        match self {
            Self::Candidates(clauses) => Some(clauses),
            _ => None,
        }
    }

    pub fn is_refusal(&self) -> bool {
        matches!(self, Self::Refusal { .. })
    }

    pub fn is_ambiguous(&self) -> bool {
        matches!(self, Self::Ambiguous { .. })
    }

    pub fn span(&self) -> Option<&str> {
        match self {
            Self::Clauses(clauses) | Self::Candidates(clauses) => {
                clauses.first().map(|clause| clause.span.as_str())
            }
            Self::Ambiguous { span, .. } | Self::Refusal { span, .. } => Some(span),
        }
    }
}

/// Translate one surface statement and admit its lexicon clauses.
///
/// `subject` is the section subject for a labeled book field such as
/// `Categories: ...`; paraphrase frames carry their own subject and pass
/// `None`.
pub fn translate(
    schema: &Schema,
    lexicon: &Lexicon,
    subject: Option<&str>,
    text: &str,
    span: &str,
) -> Translation {
    let candidates = Context::closed(schema, lexicon).translate(subject, text, span);
    admit(schema, lexicon, None, candidates)
}

/// Translate without admitting: every clause is `Hypothesized` and carries its
/// basis. Direct lexicon matches are already evidence; definitional proposals
/// remain obligations for [`admit`].
pub fn translate_candidates(
    schema: &Schema,
    lexicon: &Lexicon,
    subject: Option<&str>,
    text: &str,
    span: &str,
) -> Translation {
    Context::closed(schema, lexicon).translate(subject, text, span)
}

/// Translate with a definitional gate and admit accepted clauses as
/// `Observed`. An unknown surface value is proposed only when the gate attests
/// the `(predicate, constant)` pair.
pub fn translate_open(
    schema: &Schema,
    lexicon: &Lexicon,
    gate: &DefinitionalGate,
    subject: Option<&str>,
    text: &str,
    span: &str,
) -> Translation {
    let candidates = Context::gated(
        schema,
        lexicon,
        gate,
        &|_, surface| propose_constant(surface),
        true,
    )
    .translate(subject, text, span);
    admit(schema, lexicon, Some(gate), candidates)
}

/// Candidate form of [`translate_open`]. A proposal becomes a
/// `Definitional` candidate even when the gate does not support it; `admit`
/// then refuses it.
pub fn translate_open_candidates(
    schema: &Schema,
    lexicon: &Lexicon,
    gate: &DefinitionalGate,
    subject: Option<&str>,
    text: &str,
    span: &str,
) -> Translation {
    Context::gated(
        schema,
        lexicon,
        gate,
        &|_, surface| propose_constant(surface),
        false,
    )
    .translate(subject, text, span)
}

/// Translate with a caller-supplied proposer and admit accepted clauses.
pub fn translate_with_proposer(
    schema: &Schema,
    lexicon: &Lexicon,
    gate: &DefinitionalGate,
    propose: &dyn Fn(&str, &str) -> Option<String>,
    subject: Option<&str>,
    text: &str,
    span: &str,
) -> Translation {
    let candidates =
        Context::gated(schema, lexicon, gate, propose, true).translate(subject, text, span);
    admit(schema, lexicon, Some(gate), candidates)
}

/// Candidate form of [`translate_with_proposer`]. The proposer supplies a
/// value; the gate is discharged later by [`admit`].
pub fn translate_with_proposer_candidates(
    schema: &Schema,
    lexicon: &Lexicon,
    gate: &DefinitionalGate,
    propose: &dyn Fn(&str, &str) -> Option<String>,
    subject: Option<&str>,
    text: &str,
    span: &str,
) -> Translation {
    Context::gated(schema, lexicon, gate, propose, false).translate(subject, text, span)
}

/// Admit candidate clauses. Lexicon candidates are exact evidence. A
/// `Definitional` candidate is admitted only when the gate attests its
/// `(predicate, constant)` pair; otherwise the translation refuses.
pub fn admit(
    schema: &Schema,
    lexicon: &Lexicon,
    gate: Option<&DefinitionalGate>,
    translation: Translation,
) -> Translation {
    let Translation::Candidates(candidates) = translation else {
        return translation;
    };
    let mut admitted = BTreeSet::new();
    for mut clause in candidates {
        if let Err(reason) = validate_clause(schema, lexicon, &clause) {
            return Translation::Refusal {
                span: clause.span,
                reason,
            };
        }
        if let ClauseBasis::Definitional {
            pred,
            constant,
            evidence,
        } = &clause.basis
        {
            let supported = gate.is_some_and(|gate| gate.supports(pred, constant));
            if !supported || evidence.is_empty() {
                return Translation::Refusal {
                    span: clause.span,
                    reason: RefusalReason::GateRefused {
                        pred: pred.clone(),
                        constant: constant.clone(),
                    },
                };
            }
        }
        clause.tier = Tier::Observed;
        admitted.insert(clause);
    }
    if admitted.is_empty() {
        return Translation::Refusal {
            span: String::new(),
            reason: RefusalReason::Unsupported("no admitted clauses".to_string()),
        };
    }
    Translation::Clauses(admitted.into_iter().collect())
}

struct Context<'a> {
    schema: &'a Schema,
    lexicon: &'a Lexicon,
    gate: Option<&'a DefinitionalGate>,
    propose: &'a dyn Fn(&str, &str) -> Option<String>,
    enforce_gate: bool,
}

impl<'a> Context<'a> {
    fn closed(schema: &'a Schema, lexicon: &'a Lexicon) -> Self {
        Self {
            schema,
            lexicon,
            gate: None,
            propose: &|_, _| None,
            enforce_gate: false,
        }
    }

    fn gated(
        schema: &'a Schema,
        lexicon: &'a Lexicon,
        gate: &'a DefinitionalGate,
        propose: &'a dyn Fn(&str, &str) -> Option<String>,
        enforce_gate: bool,
    ) -> Self {
        Self {
            schema,
            lexicon,
            gate: Some(gate),
            propose,
            enforce_gate,
        }
    }

    fn translate(&self, subject: Option<&str>, text: &str, span: &str) -> Translation {
        if span.trim().is_empty() {
            return Translation::Refusal {
                span: span.to_string(),
                reason: RefusalReason::MissingSpan,
            };
        }
        let text = normalize(text);
        if text.is_empty() {
            return Translation::Refusal {
                span: span.to_string(),
                reason: RefusalReason::UndefinedRelation(text),
            };
        }
        let relations = self.lexicon.relation_label(&text);
        if !relations.is_empty() {
            return translate_labeled(self, subject, &text, span, &relations);
        }
        translate_frames(self, &text, span)
    }
}

fn translate_labeled(
    context: &Context<'_>,
    subject: Option<&str>,
    text: &str,
    span: &str,
    relations: &[&Relation],
) -> Translation {
    if relations.len() > 1 {
        return Translation::Ambiguous {
            span: span.to_string(),
            options: relations
                .iter()
                .map(|relation| relation.pred.clone())
                .collect(),
        };
    }
    let relation = relations[0];
    let Some(subject) = subject.map(normalize) else {
        return Translation::Refusal {
            span: span.to_string(),
            reason: RefusalReason::MissingSubject,
        };
    };
    if !context.lexicon.elements.contains(&subject) || !is_ident(&subject) {
        return Translation::Refusal {
            span: span.to_string(),
            reason: RefusalReason::UnknownSubject(subject),
        };
    }
    let prefix = format!("{}:", relation.label);
    let rest = text[prefix.len()..].trim();
    let values = split_values(rest);
    if values.is_empty() {
        return Translation::Refusal {
            span: span.to_string(),
            reason: RefusalReason::Unsupported("empty relation value".to_string()),
        };
    }

    let mut clauses = BTreeSet::new();
    for value in values {
        match choose_constant(context, &relation.pred, &value) {
            Ok(ConstantChoice::One { value, basis }) => {
                let clause = Clause::candidate(
                    relation.pred.clone(),
                    vec![subject.clone(), value],
                    span,
                    basis,
                );
                if let Err(reason) = validate_clause(context.schema, context.lexicon, &clause) {
                    return Translation::Refusal {
                        span: span.to_string(),
                        reason,
                    };
                }
                clauses.insert(clause);
            }
            Ok(ConstantChoice::Many(options)) => {
                return Translation::Ambiguous {
                    span: span.to_string(),
                    options,
                };
            }
            Err(reason) => {
                return Translation::Refusal {
                    span: span.to_string(),
                    reason,
                };
            }
        }
    }
    Translation::Candidates(clauses.into_iter().collect())
}

fn translate_frames(context: &Context<'_>, text: &str, span: &str) -> Translation {
    let mut clauses = BTreeSet::new();
    let mut matched_frame = false;
    let mut unknown: Option<RefusalReason> = None;
    for frame in &context.lexicon.frames {
        let Some(parts) = parse_template(&frame.template) else {
            continue;
        };
        let Some((subject, value)) = match_template(&parts, text) else {
            continue;
        };
        matched_frame = true;
        if !context.lexicon.elements.contains(&subject) || !is_ident(&subject) {
            continue;
        }
        match choose_constant(context, &frame.pred, &value) {
            Ok(ConstantChoice::One { value, basis }) => {
                let clause = Clause::candidate(
                    frame.pred.clone(),
                    vec![subject.clone(), value],
                    span,
                    basis,
                );
                if let Err(reason) = validate_clause(context.schema, context.lexicon, &clause) {
                    return Translation::Refusal {
                        span: span.to_string(),
                        reason,
                    };
                }
                clauses.insert(clause);
            }
            Ok(ConstantChoice::Many(options)) => {
                return Translation::Ambiguous {
                    span: span.to_string(),
                    options,
                };
            }
            Err(reason) => unknown = Some(reason),
        }
    }

    if clauses.is_empty() {
        let reason = if let Some(reason) = unknown {
            reason
        } else if matched_frame {
            RefusalReason::UnknownSubject(text.to_string())
        } else {
            RefusalReason::UndefinedRelation(text.to_string())
        };
        return Translation::Refusal {
            span: span.to_string(),
            reason,
        };
    }
    if clauses.len() > 1 {
        return Translation::Ambiguous {
            span: span.to_string(),
            options: clauses.iter().map(|clause| clause.key()).collect(),
        };
    }
    Translation::Candidates(clauses.into_iter().collect())
}

enum ConstantChoice {
    One { value: String, basis: ClauseBasis },
    Many(Vec<String>),
}

/// Exact lexicon first. On a miss, deterministic normalization proposes a
/// constant and the definitional gate decides; a proposal is never a vote.
fn choose_constant(
    context: &Context<'_>,
    pred: &str,
    value: &str,
) -> Result<ConstantChoice, RefusalReason> {
    let candidates = context.lexicon.constants_for(pred, value);
    match candidates.as_slice() {
        [] => {
            if let Some(gate) = context.gate
                && let Some(candidate) = (context.propose)(pred, value)
            {
                if context.enforce_gate && !gate.supports(pred, &candidate) {
                    return Err(RefusalReason::UnknownConstant {
                        pred: pred.to_string(),
                        value: value.to_string(),
                    });
                }
                return Ok(ConstantChoice::One {
                    value: candidate.clone(),
                    basis: ClauseBasis::Definitional {
                        pred: pred.to_string(),
                        constant: candidate.clone(),
                        evidence: gate
                            .evidence(pred, &candidate)
                            .unwrap_or_default()
                            .to_string(),
                    },
                });
            }
            Err(RefusalReason::UnknownConstant {
                pred: pred.to_string(),
                value: value.to_string(),
            })
        }
        [one] => Ok(ConstantChoice::One {
            value: (*one).to_string(),
            basis: ClauseBasis::Lexicon,
        }),
        many => Ok(ConstantChoice::Many(
            many.iter().map(|value| (*value).to_string()).collect(),
        )),
    }
}

fn validate_clause(
    schema: &Schema,
    lexicon: &Lexicon,
    clause: &Clause,
) -> Result<(), RefusalReason> {
    let Some(pred) = schema.preds.get(&clause.pred) else {
        return Err(RefusalReason::UndeclaredPredicate(clause.pred.clone()));
    };
    if pred.arity() != clause.args.len() {
        return Err(RefusalReason::ArityMismatch {
            pred: clause.pred.clone(),
            expected: pred.arity(),
            got: clause.args.len(),
        });
    }
    for arg in &clause.args {
        if !is_ident(arg) {
            return Err(RefusalReason::InvalidConstant(arg.clone()));
        }
    }
    if let Some(subject) = clause.args.first()
        && !lexicon.elements.contains(subject)
    {
        return Err(RefusalReason::UnknownSubject(subject.clone()));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Literal(String),
    Subject,
    Value,
}

fn valid_template(template: &str) -> bool {
    parse_template(template).is_some_and(|parts| {
        parts.iter().any(|part| matches!(part, Part::Subject))
            && parts.iter().any(|part| matches!(part, Part::Value))
    })
}

fn parse_template(template: &str) -> Option<Vec<Part>> {
    let mut parts = Vec::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        if start > 0 {
            parts.push(Part::Literal(rest[..start].to_string()));
        }
        let end = rest[start..].find('}')? + start;
        let slot = &rest[start + 1..end];
        parts.push(match slot {
            "subject" => Part::Subject,
            "value" => Part::Value,
            _ => return None,
        });
        rest = &rest[end + 1..];
    }
    if !rest.is_empty() {
        parts.push(Part::Literal(rest.to_string()));
    }
    Some(parts)
}

fn match_template(parts: &[Part], text: &str) -> Option<(String, String)> {
    let mut position = 0;
    let mut subject = None;
    let mut value = None;
    for (index, part) in parts.iter().enumerate() {
        match part {
            Part::Literal(literal) => {
                if !text[position..].starts_with(literal) {
                    return None;
                }
                position += literal.len();
            }
            Part::Subject | Part::Value => {
                let next_literal = parts[index + 1..].iter().find_map(|part| match part {
                    Part::Literal(literal) => Some(literal.as_str()),
                    _ => None,
                });
                let captured = if let Some(literal) = next_literal {
                    let offset = text[position..].find(literal)?;
                    let captured = &text[position..position + offset];
                    position += offset;
                    captured
                } else {
                    let captured = &text[position..];
                    position = text.len();
                    captured
                };
                let captured = captured.trim();
                if captured.is_empty() {
                    return None;
                }
                match part {
                    Part::Subject => subject = Some(captured.to_string()),
                    Part::Value => value = Some(captured.to_string()),
                    Part::Literal(_) => unreachable!(),
                }
            }
        }
    }
    if position != text.len() {
        return None;
    }
    Some((subject?, value?))
}

fn split_keyword(line: &str) -> (&str, &str) {
    let line = line.trim();
    match line.find(char::is_whitespace) {
        Some(index) => (&line[..index], line[index..].trim()),
        None => (line, ""),
    }
}

fn take_quoted(input: &str) -> Result<(&str, &str), String> {
    let input = input.trim_start();
    let Some(rest) = input.strip_prefix('"') else {
        return Err("expected a quoted string".to_string());
    };
    let Some(end) = rest.find('"') else {
        return Err("unterminated quoted string".to_string());
    };
    Ok((&rest[..end], rest[end + 1..].trim_start()))
}

/// Lowercase, straighten quotes, collapse whitespace, and drop a final period.
pub fn normalize(input: &str) -> String {
    let mut text = input
        .replace(['\u{2018}', '\u{2019}'], "'")
        .replace(['\u{201c}', '\u{201d}'], "\"")
        .to_lowercase();
    text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text = text.trim_end_matches(['.', '?', '!']).trim().to_string();
    text
}

/// Split a labeled value on commas and semicolons outside quotes.
fn split_values(input: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    for ch in input.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                current.push(ch);
            }
            ',' | ';' if !quoted => {
                push_value(&mut values, &mut current);
            }
            _ => current.push(ch),
        }
    }
    push_value(&mut values, &mut current);
    values
}

fn push_value(values: &mut Vec<String>, current: &mut String) {
    let mut value = current.trim().trim_matches('"').trim().to_string();
    if let Some(rest) = value.strip_prefix("and ") {
        value = rest.trim().to_string();
    }
    if !value.is_empty() {
        values.push(value);
    }
    current.clear();
}

/// Deterministic proposal for a definitional surface value.
///
/// It lowers case, turns `Where X is expected` into `X_expected`, `or` into
/// `_or_`, and every other separator into `_`. It never uses a corpus, a
/// similarity score, or a model. The gate still has to accept the result.
pub fn propose_constant(surface: &str) -> Option<String> {
    let mut value = normalize(surface);
    if let Some(rest) = value.strip_prefix("where ")
        && let Some(rest) = rest.strip_suffix(" is expected")
    {
        value = format!("{rest} expected");
    }
    value = value.replace(" or ", "_or_");
    let mut candidate = String::with_capacity(value.len());
    let mut separator = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            candidate.push(ch);
            separator = false;
        } else if !separator {
            candidate.push('_');
            separator = true;
        }
    }
    let candidate = candidate.trim_matches('_').to_string();
    is_ident(&candidate).then_some(candidate)
}

/// `Where flow content is expected` becomes `flow_content_expected`, the
/// constant shape the gate uses.
fn context_constant(value: &str) -> Option<String> {
    let lower = value.to_lowercase();
    let inner = lower.strip_prefix("where ")?.strip_suffix(" is expected")?;
    propose_constant(&format!("{inner} expected"))
}

fn valid_category(value: &str) -> bool {
    let lower = value.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    if words.is_empty() || words.len() > 3 {
        return false;
    }
    if matches!(
        words[0],
        "then"
            | "unless"
            | "if"
            | "when"
            | "where"
            | "but"
            | "and"
            | "or"
            | "except"
            | "with"
            | "without"
            | "for"
            | "in"
            | "as"
    ) {
        return false;
    }
    lower
        .chars()
        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == ' ' || ch == '-')
}

fn valid_context(value: &str) -> bool {
    let lower = value.to_lowercase();
    lower.starts_with("where ") && lower.ends_with(" is expected")
}

/// A conservative `.rhl` constant: lowercase letter first, then alphanumerics
/// or underscores. No spaces, punctuation, or variables.
/// Returns `true` when `first.is_ascii_lowercase() && chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')`.
pub fn is_ident(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && chars.all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_')
}

/// Render clauses as a `.rhl` body, one per line.
pub fn render(clauses: &[Clause]) -> String {
    clauses
        .iter()
        .map(|clause| {
            format!(
                "{}({}).",
                clause.pred,
                clause
                    .args
                    .iter()
                    .map(|arg| constant_key(arg))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(all(test, feature = "derived-lexicons"))]
mod tests {
    use super::*;

    const LEXICON: &str = include_str!("../../../corpora/lexicon/html5.lex");

    fn lexicon() -> Lexicon {
        Lexicon::parse(LEXICON).unwrap()
    }

    #[test]
    fn labeled_field_translates_exactly() {
        let schema = Schema::html5();
        let lexicon = lexicon();
        let translation = translate(
            &schema,
            &lexicon,
            Some("a"),
            "Categories: Flow content, phrasing content, interactive content, palpable content",
            "html5:p15",
        );
        let clauses = translation.clauses().unwrap();
        assert_eq!(clauses.len(), 4);
        assert!(clauses.iter().all(|clause| clause.span == "html5:p15"));
        assert_eq!(
            clauses.iter().map(Clause::key).collect::<BTreeSet<_>>(),
            BTreeSet::from([
                "category(a,flow_content)".to_string(),
                "category(a,interactive_content)".to_string(),
                "category(a,palpable_content)".to_string(),
                "category(a,phrasing_content)".to_string(),
            ])
        );
    }

    #[test]
    fn a_qualifier_refuses_instead_of_dropping_it() {
        let schema = Schema::html5();
        let lexicon = lexicon();
        let translation = translate(
            &schema,
            &lexicon,
            Some("a"),
            "Permitted content: Transparent, but may not contain other interactive elements",
            "html5:p15",
        );
        assert!(translation.is_refusal(), "{translation:?}");
    }

    #[test]
    fn a_paraphrase_reaches_the_same_clause() {
        let schema = Schema::html5();
        let lexicon = lexicon();
        let translation = translate(
            &schema,
            &lexicon,
            None,
            "The a element is flow content.",
            "html5:p15",
        );
        assert_eq!(
            translation.clauses().unwrap(),
            &[Clause::admitted(
                "category",
                vec!["a".to_string(), "flow_content".to_string()],
                "html5:p15"
            )]
        );
    }

    #[test]
    fn an_undefined_term_refuses() {
        let schema = Schema::html5();
        let lexicon = lexicon();
        let translation = translate(
            &schema,
            &lexicon,
            None,
            "The a element is luminous.",
            "html5:p15",
        );
        assert!(translation.is_refusal(), "{translation:?}");
    }

    #[test]
    fn definitions_change_the_predicate_for_the_same_surface() {
        let lexicon = lexicon();
        assert_eq!(
            lexicon.relation_for("direct", "contained in"),
            Some("contains")
        );
        assert_eq!(
            lexicon.relation_for("transitive", "contained in"),
            Some("descendant_contains")
        );
    }

    #[test]
    fn duplicate_definition_mappings_are_rejected() {
        let input = r#"
            definition direct contains "direct" html5:p15
            definition transitive descendant_contains "transitive" html5:p15
            mapping direct "contained in" contains
            mapping direct "contained in" descendant_contains
        "#;
        assert!(Lexicon::parse(input).is_err());
    }

    #[test]
    fn a_duplicate_constant_is_ambiguous() {
        let schema = Schema::html5();
        let mut lexicon = lexicon();
        lexicon.constants.push(Constant {
            pred: "category".to_string(),
            surface: "flow content".to_string(),
            value: "other_flow".to_string(),
        });
        let translation = translate(
            &schema,
            &lexicon,
            Some("a"),
            "Categories: Flow content",
            "html5:p15",
        );
        assert!(translation.is_ambiguous(), "{translation:?}");
    }

    #[test]
    fn translation_projections_and_lexicon_lookups() {
        let clause = Clause::admitted("p", vec!["a".to_string()], "p1");
        assert_eq!(clause.tier(), Tier::Observed);
        let rendered = render(std::slice::from_ref(&clause));
        assert_eq!(rendered, "p(a).");
        let candidates = Translation::Candidates(vec![clause.clone()]);
        assert_eq!(candidates.candidates().map(<[Clause]>::len), Some(1));
        assert_eq!(candidates.span(), Some("p1"));
        let refusal = Translation::Refusal {
            span: "p2".to_string(),
            reason: RefusalReason::MissingSpan,
        };
        assert!(refusal.is_refusal());
        assert_eq!(refusal.span(), Some("p2"));
        assert_eq!(RefusalReason::MissingSpan.label(), "missing_span");
        assert_eq!(
            RefusalReason::UnknownSubject("x".to_string()).label(),
            "unknown_subject"
        );

        let gate = DefinitionalGate::parse("is_a\ttantra\tcontinuum\tevidence\n").expect("gate");
        assert!(gate.supports("is_a", "tantra"));
        assert_eq!(gate.pairs().count(), 1);
        let lexicon = Lexicon::default();
        assert!(lexicon.definition("absent").is_none());
    }
}
