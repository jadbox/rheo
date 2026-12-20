//! Typed local frames and reading provenance for the first-order reader.
//!
//! The whole argument is prior to its parts: the prepass gathers every local
//! lexical distinction with its span, and each sentence unfolds into readings
//! that name the frames, rules, guards, and ambiguity they used. Open-class
//! words are never supplied from a fixed ontology; only the construction
//! grammar below is built in.

use crate::field::{Cell, CellSpan, Field, Scope, Support};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SemanticRole {
    Class,
    Property,
    Subject,
    Object,
    Agent,
    Patient,
    Theme,
    Recipient,
    Location,
}

impl SemanticRole {
    pub fn code(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Property => "property",
            Self::Subject => "subject",
            Self::Object => "object",
            Self::Agent => "agent",
            Self::Patient => "patient",
            Self::Theme => "theme",
            Self::Recipient => "recipient",
            Self::Location => "location",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RelationDirection {
    Property,
    Active,
    Passive,
    Inverted,
}

impl RelationDirection {
    pub fn code(self) -> &'static str {
        match self {
            Self::Property => "property",
            Self::Active => "active",
            Self::Passive => "passive",
            Self::Inverted => "inverted",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuleId {
    FormulaAtom,
    ClassPhrase,
    PredicatePhrase,
    AttestedNominalPrefix,
    RoleFrame,
    NamedRoleFrame,
    ContainmentFrame,
    ActiveRelation,
    PassiveRelation,
    DativeRelation,
    BoundPronounRelation,
    LightVerbWith,
    PrepositionalRelation,
    RelationAtom,
    ObjectListRelation,
    RelativeObjectClass,
    TitledAppositive,
    NamedAppositive,
    IncludingAppositive,
    NamedListAssertion,
    PossessivePartitive,
    SelectedIntoMembership,
    AlongWithSharing,
    DirectionalNonSameness,
    DirectionalityAxiom,
    CertainQuantifier,
    AttributiveInProperty,
    SubjectGuard,
    ObjectGuard,
    Conditional,
    ConditionalDisjunction,
    DonkeyConditional,
    Quantification,
    ExistentialGenericReading,
    InclusiveExclusiveEither,
    NegationScope,
    BareNumberAmbiguity,
    PassiveBareRole,
    TemporalAdjunct,
    TemporalConditional,
    Copula,
    Modal,
    TruthWrapper,
    Negation,
    Coordination,
    Relation,
}

impl RuleId {
    pub fn code(self) -> &'static str {
        match self {
            Self::FormulaAtom => "rule:formula_atom",
            Self::ClassPhrase => "frame:class_phrase",
            Self::PredicatePhrase => "frame:predicate_phrase",
            Self::AttestedNominalPrefix => "frame:attested_nominal_prefix",
            Self::RoleFrame => "frame:role_frame",
            Self::NamedRoleFrame => "frame:named_role_frame",
            Self::ContainmentFrame => "frame:containment_frame",
            Self::ActiveRelation => "frame:active_relation",
            Self::PassiveRelation => "frame:passive_relation",
            Self::DativeRelation => "frame:dative_relation",
            Self::BoundPronounRelation => "frame:bound_pronoun_relation",
            Self::LightVerbWith => "frame:light_verb_with",
            Self::PrepositionalRelation => "frame:prepositional_relation",
            Self::RelationAtom => "frame:relation_atom",
            Self::ObjectListRelation => "frame:object_list_relation",
            Self::RelativeObjectClass => "rule:relative_object_class",
            Self::TitledAppositive => "rule:titled_appositive",
            Self::NamedAppositive => "rule:named_appositive",
            Self::IncludingAppositive => "rule:including_appositive",
            Self::NamedListAssertion => "rule:named_list_assertion",
            Self::PossessivePartitive => "rule:possessive_partitive",
            Self::SelectedIntoMembership => "rule:selected_into_membership",
            Self::AlongWithSharing => "rule:along_with_sharing",
            Self::DirectionalNonSameness => "rule:directional_non_sameness",
            Self::DirectionalityAxiom => "rule:directional_no_same_place",
            Self::CertainQuantifier => "rule:certain_existential",
            Self::AttributiveInProperty => "rule:attributive_in_property",
            Self::SubjectGuard => "guard:subject_sortal",
            Self::ObjectGuard => "guard:object_sortal",
            Self::Conditional => "rule:conditional",
            Self::ConditionalDisjunction => "rule:conditional_disjunction",
            Self::DonkeyConditional => "rule:donkey_conditional",
            Self::Quantification => "rule:quantification",
            Self::ExistentialGenericReading => "reading:generic_vs_existential",
            Self::InclusiveExclusiveEither => "reading:inclusive_vs_exclusive_either",
            Self::NegationScope => "reading:negation_scope",
            Self::BareNumberAmbiguity => "reading:bare_number_generic_vs_ground",
            Self::PassiveBareRole => "reading:passive_bare_role",
            Self::TemporalAdjunct => "rule:temporal_adjunct",
            Self::TemporalConditional => "rule:temporal_conditional",
            Self::Copula => "rule:copula",
            Self::Modal => "rule:modal",
            Self::TruthWrapper => "rule:truth_wrapper",
            Self::Negation => "rule:negation",
            Self::Coordination => "rule:coordination",
            Self::Relation => "rule:relation",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::FormulaAtom => "atom collected from a parsed formula",
            Self::ClassPhrase => "local class predicate from a nominal phrase",
            Self::PredicatePhrase => "local unary predicate or property",
            Self::AttestedNominalPrefix => "decomposition using a local attested head",
            Self::RoleFrame => "copular role noun projected to a binary relation",
            Self::NamedRoleFrame => "named role/title linked to an object by used-for or with-the",
            Self::ContainmentFrame => "local inclusion/home-to frame projected to city-in relation",
            Self::ActiveRelation => "active binary relation projection",
            Self::PassiveRelation => "passive binary relation projection",
            Self::DativeRelation => "binary dative relation with recipient in key",
            Self::BoundPronounRelation => "object pronoun bound to antecedent variable",
            Self::LightVerbWith => "light-verb relational noun with complement",
            Self::PrepositionalRelation => "verb plus preposition relation",
            Self::RelationAtom => "relation atom from a frame",
            Self::ObjectListRelation => "coordinated objects under one relation",
            Self::RelativeObjectClass => "relative clause inside an object class",
            Self::TitledAppositive => "the <class> the <title> appositive",
            Self::NamedAppositive => "a <class> called <name> appositive",
            Self::IncludingAppositive => "including/such-as object appositive",
            Self::NamedListAssertion => "explicit named list membership",
            Self::PossessivePartitive => "owner possessive partitive guard",
            Self::SelectedIntoMembership => "selected into X implies in X",
            Self::AlongWithSharing => "predicate shared with companion",
            Self::DirectionalNonSameness => "explicit departure/arrival non-sameness",
            Self::DirectionalityAxiom => "paired from/to relation exclusion",
            Self::CertainQuantifier => "certain as existential determiner",
            Self::AttributiveInProperty => "locally attested in-X attributive modifier",
            Self::SubjectGuard => "sortal guard on subject",
            Self::ObjectGuard => "sortal guard on object",
            Self::Conditional => "conditional reading",
            Self::ConditionalDisjunction => "A or, if not, then B conditional-disjunction reading",
            Self::DonkeyConditional => "donkey anaphora conditional reading",
            Self::Quantification => "quantified reading",
            Self::ExistentialGenericReading => "generic and existential alternatives",
            Self::InclusiveExclusiveEither => "inclusive and exclusive either alternatives",
            Self::NegationScope => "wide and narrow negation alternatives",
            Self::BareNumberAmbiguity => "bare number generic and ground alternatives",
            Self::PassiveBareRole => "bare singular passive role alternatives",
            Self::TemporalAdjunct => "temporal adjunct detachment",
            Self::TemporalConditional => "when/whenever conditional projection",
            Self::Copula => "copular projection",
            Self::Modal => "modal auxiliary handling",
            Self::TruthWrapper => "truth wrapper around a proposition",
            Self::Negation => "negation projection",
            Self::Coordination => "coordination projection",
            Self::Relation => "binary relation projection",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbiguityKind {
    EitherInclusiveExclusive,
    IndefiniteGenericExistential,
    NegationScope,
    BareNumberGenericGround,
    PassiveBareRole,
}

impl AmbiguityKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::EitherInclusiveExclusive => RuleId::InclusiveExclusiveEither.code(),
            Self::IndefiniteGenericExistential => RuleId::ExistentialGenericReading.code(),
            Self::NegationScope => RuleId::NegationScope.code(),
            Self::BareNumberGenericGround => RuleId::BareNumberAmbiguity.code(),
            Self::PassiveBareRole => RuleId::PassiveBareRole.code(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrameProvenance {
    pub key: String,
    pub words: Vec<String>,
    pub arity: usize,
    pub roles: Vec<SemanticRole>,
    pub directions: BTreeSet<RelationDirection>,
    pub guards: BTreeSet<String>,
    pub rules: BTreeSet<String>,
    pub spans: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MissingLinkKind {
    QueryOnlyFrame,
    ModelDifference,
}

impl MissingLinkKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::QueryOnlyFrame => "query_only_frame",
            Self::ModelDifference => "model_difference",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MissingLink {
    pub kind: MissingLinkKind,
    pub detail: String,
    pub frame_keys: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingProvenance {
    pub line: Option<usize>,
    pub span: String,
    pub rules: BTreeSet<String>,
    pub frames: BTreeSet<String>,
    pub guards: BTreeSet<String>,
    pub atoms: BTreeSet<String>,
    pub ambiguity: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalFrameLedger {
    frames: BTreeMap<String, FrameProvenance>,
}

impl LocalFrameLedger {
    #[allow(clippy::too_many_arguments)]
    pub fn observe(
        &mut self,
        key: &str,
        words: &[String],
        arity: usize,
        roles: &[SemanticRole],
        direction: RelationDirection,
        guard: Option<&str>,
        rule: RuleId,
        span: &str,
    ) {
        let entry = self
            .frames
            .entry(key.to_string())
            .or_insert_with(|| FrameProvenance {
                key: key.to_string(),
                words: words.to_vec(),
                arity,
                roles: Vec::new(),
                directions: BTreeSet::new(),
                guards: BTreeSet::new(),
                rules: BTreeSet::new(),
                spans: BTreeSet::new(),
            });
        if entry.words.is_empty() {
            entry.words = words.to_vec();
        }
        entry.arity = entry.arity.max(arity);
        for role in roles {
            if !entry.roles.contains(role) {
                entry.roles.push(*role);
            }
        }
        entry.directions.insert(direction);
        if let Some(guard) = guard {
            entry.guards.insert(guard.to_string());
        }
        entry.rules.insert(rule.code().to_string());
        entry.spans.insert(span.to_string());
    }

    pub fn claim_atom(&mut self, key: &str, arity: usize, span: &str) {
        let words = key
            .split_once(':')
            .map(|(_, rest)| rest.split('_').map(str::to_string).collect())
            .unwrap_or_else(|| vec![key.to_string()]);
        self.observe(
            key,
            &words,
            arity,
            &[],
            RelationDirection::Property,
            None,
            RuleId::FormulaAtom,
            span,
        );
    }

    pub fn add_guard(&mut self, key: &str, guard_key: &str, span: &str) {
        if let Some(entry) = self.frames.get_mut(key) {
            entry.guards.insert(guard_key.to_string());
            entry.rules.insert(RuleId::ObjectGuard.code().to_string());
            entry.spans.insert(span.to_string());
        }
    }

    pub fn merge_from(&mut self, other: &Self) {
        for (key, incoming) in &other.frames {
            let entry = self
                .frames
                .entry(key.clone())
                .or_insert_with(|| incoming.clone());
            if entry.words.is_empty() {
                entry.words = incoming.words.clone();
            }
            entry.arity = entry.arity.max(incoming.arity);
            for role in &incoming.roles {
                if !entry.roles.contains(role) {
                    entry.roles.push(*role);
                }
            }
            entry.directions.extend(incoming.directions.iter().copied());
            entry.guards.extend(incoming.guards.iter().cloned());
            entry.rules.extend(incoming.rules.iter().cloned());
            entry.spans.extend(incoming.spans.iter().cloned());
        }
    }

    pub fn frames(&self) -> Vec<FrameProvenance> {
        self.frames.values().cloned().collect()
    }

    /// Rules that causally participated in at least one emitted reading:
    /// reading rules plus rules of frames actually referenced by a reading.
    pub fn active_rules(&self, readings: &[ReadingProvenance]) -> BTreeSet<String> {
        let referenced: BTreeSet<&String> = readings
            .iter()
            .flat_map(|trace| trace.frames.iter())
            .collect();
        let mut out = BTreeSet::new();
        for trace in readings {
            out.extend(trace.rules.iter().cloned());
        }
        for frame in self.frames.values() {
            if referenced.contains(&frame.key) {
                out.extend(frame.rules.iter().cloned());
            }
        }
        out
    }

    pub fn frame(&self, key: &str) -> Option<&FrameProvenance> {
        self.frames.get(key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawFrameKind {
    NamedList,
    PossessivePartitive,
}

#[derive(Clone, Copy, Debug)]
pub struct RawFrameRule {
    pub rule: RuleId,
    pub kind: RawFrameKind,
    pub heading: &'static [&'static str],
    pub marker: &'static str,
    pub description: &'static str,
}

pub const RAW_FRAME_RULES: &[RawFrameRule] = &[
    RawFrameRule {
        rule: RuleId::NamedListAssertion,
        kind: RawFrameKind::NamedList,
        heading: &["a", "list", "of"],
        marker: ":",
        description: "A list of <class>: <names> asserts class membership",
    },
    RawFrameRule {
        rule: RuleId::PossessivePartitive,
        kind: RawFrameKind::PossessivePartitive,
        heading: &["all", "of"],
        marker: "'s ",
        description: "All of <owner>'s <participle> <head> ... asserts a guarded universal",
    },
];

#[derive(Clone, Copy, Debug)]
pub struct PhraseRewriteRule {
    pub rule: RuleId,
    pub trigger: &'static [&'static str],
    pub replacement: &'static str,
    pub description: &'static str,
}

pub const PHRASE_REWRITES: &[PhraseRewriteRule] = &[PhraseRewriteRule {
    rule: RuleId::SelectedIntoMembership,
    trigger: &["selected", "into"],
    replacement: "in",
    description: "selected into X entails membership in X",
}];

#[derive(Clone, Copy, Debug)]
pub struct SentenceWrapperRule {
    pub rule: RuleId,
    pub trigger: &'static [&'static str],
    pub negate: bool,
    pub missing: &'static str,
    pub description: &'static str,
}

pub const SENTENCE_WRAPPERS: &[SentenceWrapperRule] = &[
    SentenceWrapperRule {
        rule: RuleId::TruthWrapper,
        trigger: &["it", "is", "not", "true", "that"],
        negate: true,
        missing: "`not true that` has no clause",
        description: "it is not true that <clause>",
    },
    SentenceWrapperRule {
        rule: RuleId::TruthWrapper,
        trigger: &["it", "is", "not", "the", "case", "that"],
        negate: true,
        missing: "`not the case that` has no clause",
        description: "it is not the case that <clause>",
    },
    SentenceWrapperRule {
        rule: RuleId::TruthWrapper,
        trigger: &["it", "is", "true", "that"],
        negate: false,
        missing: "truth wrapper has no clause",
        description: "it is true that <clause>",
    },
    SentenceWrapperRule {
        rule: RuleId::TruthWrapper,
        trigger: &["it", "is", "false", "that"],
        negate: true,
        missing: "truth wrapper has no clause",
        description: "it is false that <clause>",
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedRewrite {
    pub law: String,
    pub trigger: Vec<String>,
    pub replacement: String,
    pub description: String,
    pub source: CellSpan,
    pub falsifier: String,
}

impl LearnedRewrite {
    pub fn new(
        law: impl Into<String>,
        trigger: &[&str],
        replacement: impl Into<String>,
        description: impl Into<String>,
        source: CellSpan,
        falsifier: impl Into<String>,
    ) -> Self {
        Self {
            law: law.into(),
            trigger: trigger.iter().map(|token| (*token).to_string()).collect(),
            replacement: replacement.into(),
            description: description.into(),
            source,
            falsifier: falsifier.into(),
        }
    }

    /// The proposal cell admitted by the field gate. Path carries law and
    /// trigger; label is the replacement; scope/support carry provenance and
    /// falsifier.
    pub fn cell(&self) -> Cell {
        let mut path = vec!["rewrite".to_string(), self.law.clone()];
        path.extend(self.trigger.iter().cloned());
        let mut support = Support {
            spans: vec![self.source.clone()],
            ..Support::default()
        };
        support.laws.insert(self.law.clone());
        let scope = Scope {
            context: vec![self.description.clone()],
            falsifier: (!self.falsifier.trim().is_empty()).then(|| self.falsifier.clone()),
            ..Scope::default()
        };
        Cell::new(path, self.replacement.clone())
            .with_contact(false)
            .with_scope(scope)
            .with_support(support)
    }

    /// Replace the first whole-phrase occurrence of the trigger in prose.
    pub fn apply_to_text(&self, text: &str) -> Option<String> {
        let needle = self.trigger.join(" ");
        if needle.trim().is_empty() {
            return None;
        }
        let lower = text.to_ascii_lowercase();
        let needle_lower = needle.to_ascii_lowercase();
        let mut search_from = 0usize;
        while let Some(relative) = lower[search_from..].find(&needle_lower) {
            let at = search_from + relative;
            let end = at + needle.len();
            let before_ok = at == 0
                || !text[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|ch| ch.is_alphanumeric());
            let after_ok = end == text.len()
                || !text[end..]
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_alphanumeric());
            if before_ok && after_ok {
                let mut out = String::new();
                out.push_str(&text[..at]);
                out.push_str(&self.replacement);
                out.push_str(&text[end..]);
                return Some(out);
            }
            search_from = at + needle_lower.len().max(1);
        }
        None
    }

    pub fn from_cell(cell: &Cell) -> Option<Self> {
        let path = &cell.path;
        if path.len() < 3 || path[0] != "rewrite" || cell.label.trim().is_empty() {
            return None;
        }
        Some(Self {
            law: path[1].clone(),
            trigger: path[2..].to_vec(),
            replacement: cell.label.clone(),
            description: cell.scope.context.first().cloned().unwrap_or_default(),
            source: cell
                .support
                .spans
                .first()
                .cloned()
                .unwrap_or_else(|| CellSpan::new("unknown", 0)),
            falsifier: cell.scope.falsifier.clone().unwrap_or_default(),
        })
    }

    pub fn from_field(field: &Field) -> Vec<Self> {
        let mut rewrites: Vec<Self> = field
            .cells()
            .filter_map(|(_, cell)| Self::from_cell(cell))
            .collect();
        rewrites.sort_by(|left, right| {
            left.law
                .cmp(&right.law)
                .then_with(|| left.trigger.cmp(&right.trigger))
                .then_with(|| left.replacement.cmp(&right.replacement))
        });
        rewrites
    }
}

/// Apply all admitted rewrite laws from a field in deterministic order. A rule
/// whose phrase is absent is skipped; the caller observes whether text changed.
pub fn apply_learned_rewrites(text: &str, field: &Field) -> Option<String> {
    let mut out = text.to_string();
    let mut changed = false;
    for rule in LearnedRewrite::from_field(field) {
        if let Some(next) = rule.apply_to_text(&out) {
            out = next;
            changed = true;
        }
    }
    changed.then_some(out)
}

pub const RELATIVE_MARKERS: &[&str] = &["who", "which", "that", "whose", "whom"];
pub const OBJECT_RELATIVE_MARKERS: &[&str] = &["who", "which", "that"];

pub struct CompanionRule {
    pub rule: RuleId,
    pub connector: &'static [&'static str],
}

pub const COMPANION_RULES: &[CompanionRule] = &[CompanionRule {
    rule: RuleId::AlongWithSharing,
    connector: &["along", "with"],
}];

#[derive(Clone, Copy, Debug)]
pub struct DisjointnessRule {
    pub rule: RuleId,
    pub required_tokens: &'static [&'static str],
    pub from_token: &'static str,
    pub to_token: &'static str,
    pub description: &'static str,
}

pub const DISJOINTNESS_RULES: &[DisjointnessRule] = &[DisjointnessRule {
    rule: RuleId::DirectionalNonSameness,
    required_tokens: &["departure", "arrival", "not", "same"],
    from_token: "from",
    to_token: "to",
    description: "departure and arrival cannot be the same place; paired from/to relations exclude each other",
}];

pub struct RoleFrameRule {
    pub rule: RuleId,
    pub preposition: &'static str,
    pub subject_first: bool,
    pub description: &'static str,
}

pub const ROLE_FRAME_RULES: &[RoleFrameRule] = &[
    RoleFrameRule {
        rule: RuleId::RoleFrame,
        preposition: "of",
        subject_first: false,
        description: "The <role> of <object> was <name> / <name> was the <role> of <object>",
    },
    RoleFrameRule {
        rule: RuleId::RoleFrame,
        preposition: "for",
        subject_first: true,
        description: "<name> was the <role> for <object> / The <role> for <object> was <name>",
    },
];

pub struct ContainmentRule {
    pub rule: RuleId,
    pub trigger: &'static [&'static str],
    pub relation_words: &'static [&'static str],
    pub remaining_is_first_arg: bool,
    pub list: bool,
    pub description: &'static str,
}

pub const CONTAINMENT_RULES: &[ContainmentRule] = &[
    ContainmentRule {
        rule: RuleId::ContainmentFrame,
        trigger: &["includes", "the", "cities", "of"],
        relation_words: &["city", "in"],
        remaining_is_first_arg: true,
        list: true,
        description: "X includes the cities of A, B, and C",
    },
    ContainmentRule {
        rule: RuleId::ContainmentFrame,
        trigger: &["includes", "the", "city", "of"],
        relation_words: &["city", "in"],
        remaining_is_first_arg: true,
        list: false,
        description: "X includes the city of A",
    },
    ContainmentRule {
        rule: RuleId::ContainmentFrame,
        trigger: &["home", "to", "the", "city", "of"],
        relation_words: &["city", "in"],
        remaining_is_first_arg: true,
        list: false,
        description: "X is home to the city of A",
    },
    ContainmentRule {
        rule: RuleId::ContainmentFrame,
        trigger: &["a", "city", "in"],
        relation_words: &["city", "in"],
        remaining_is_first_arg: false,
        list: false,
        description: "X is a city in Y",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConstructorStage {
    Sentence,
    Predicate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FrameConstructorKind {
    NamedRoleSubject,
    SubjectRole,
    Containment,
    RolePredicate,
}

#[derive(Clone, Copy, Debug)]
pub struct FrameConstructorSpec {
    pub kind: FrameConstructorKind,
    pub stage: ConstructorStage,
    pub rule: RuleId,
    pub name: &'static str,
    pub description: &'static str,
}

pub const FRAME_CONSTRUCTORS: &[FrameConstructorSpec] = &[
    FrameConstructorSpec {
        kind: FrameConstructorKind::NamedRoleSubject,
        stage: ConstructorStage::Sentence,
        rule: RuleId::NamedRoleFrame,
        name: "named_role_subject",
        description: "The <role> <Title> was used for <Object>",
    },
    FrameConstructorSpec {
        kind: FrameConstructorKind::SubjectRole,
        stage: ConstructorStage::Sentence,
        rule: RuleId::RoleFrame,
        name: "subject_role",
        description: "The <role> <prep> <Object> was <Name>",
    },
    FrameConstructorSpec {
        kind: FrameConstructorKind::Containment,
        stage: ConstructorStage::Predicate,
        rule: RuleId::ContainmentFrame,
        name: "containment",
        description: "includes cities / home to city / a city in",
    },
    FrameConstructorSpec {
        kind: FrameConstructorKind::RolePredicate,
        stage: ConstructorStage::Predicate,
        rule: RuleId::RoleFrame,
        name: "role_predicate",
        description: "<Name> was the <role> <prep> <Object>",
    },
];

pub const NAMED_ROLE_LINKS: &[&[&str]] = &[&["used", "for"]];
pub const NAMED_ROLE_ATTRIBUTE: &str = "with";

pub const ATTRIBUTIVE_IN_PREPOSITION: &str = "in";
