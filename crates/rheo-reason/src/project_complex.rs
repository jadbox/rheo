//! Lower a prose claim and a code body into ONE relational complex.
//!
//! The two projections share one `Knowledge` and one `.rhl` pack, with the
//! domains kept disjoint by **sorts**, not by convention:
//!
//! | predicate | meaning | projection |
//! |---|---|---|
//! | `claim_law(claim, condition, value)` | a prose claim's `Law` | prose |
//! | `body_law(body, condition, value)` | a body's `Law` | code |
//! | `supported(claim, body)` | the claim's guard and return are the body's | both |
//! | `is_a(entity, entity)` | a definitional claim | prose |
//!
//! The contract rule joins a `claim` with a `body`; the definitional rule joins
//! an `entity` with an `entity`. The sorts (`claim`, `body`, `condition`,
//! `value`, `entity`) make a cross-domain match a parse error, not a guess: a
//! prose claim cannot enter `body_law`, and an entity cannot enter `supported`.
//!
//! This is a slice, not the whole S0.2: it lowers the `Law` contract and a
//! definitional claim, not the whole call graph or effect set.

use crate::core_ir::{
    Atom, CoreIR, Node, laws_from_spec, signed_modality, signed_polarity, signed_predicate,
    signed_subject,
};
use crate::reason::Knowledge;
use crate::spec::{Spec, claim_effect, condition_key};
use crate::{evaluate, parse_program};
use std::collections::BTreeSet;

/// One signed claim, normalized: the bare subject, the value, the sign, the
/// modality, and the condition that scopes it. The reader may leave the
/// negation on the object (`is` + `not off`), so the sign is read from either
/// side and the value is the bare object.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SignedClaim {
    pub claim: String,
    pub subject: String,
    pub predicate: String,
    pub polarity: String,
    pub modality: String,
    pub condition: String,
}

/// A claim the user declared in the session, not a claim observed in a
/// source. Its citation is the conversation turn; it is never `Observed`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredClaim {
    pub claim: String,
    pub subject: String,
    pub predicate: String,
    pub polarity: String,
    pub modality: String,
    pub condition: String,
    pub turn: usize,
}

/// One `Observed` vs `Declared` contradiction: the two citations are the
/// receipt. The observed claim is a document span; the declared claim is a
/// session turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredContradiction {
    pub observed: SignedClaim,
    pub declared: DeclaredClaim,
}

impl DeclaredContradiction {
    /// The two-citation receipt. There is no third citation and no silent
    /// override: the document span and the session turn are both named.
    pub fn receipt(&self) -> String {
        let declared = if self.declared.polarity == "negative" {
            format!(
                "{} is not {}",
                self.declared.subject, self.declared.predicate
            )
        } else {
            format!("{} is {}", self.declared.subject, self.declared.predicate)
        };
        format!(
            "declared `{declared}` at session turn {} contradicts observed `{}`",
            self.declared.turn, self.observed.claim
        )
    }
}

/// The signed claim a `Spec` states, or `None` when it carries no predicate
/// or has no nameable subject/value. `condition` is
/// [`ComplexProgram::UNCONDITIONAL`] when the spec has no guard.
pub fn signed_claim(spec: &Spec) -> Option<SignedClaim> {
    let claim = claim_effect(spec)?;
    if claim.kind != "predicate" {
        return None;
    }
    let subject = signed_subject(&claim.subject);
    let (object, object_negative) = if let Some(rest) = claim.object.strip_prefix("not ") {
        (rest, true)
    } else if let Some(rest) = claim.object.strip_prefix("never ")
        && !rest.contains(" without ")
    {
        (rest, true)
    } else {
        (claim.object.as_str(), false)
    };
    let predicate = signed_predicate(object);
    if subject.is_empty() || predicate.is_empty() {
        return None;
    }
    let condition = spec
        .effects
        .iter()
        .find(|effect| effect.kind == "guard")
        .map(|guard| condition_key(&guard.subject))
        .unwrap_or_else(|| ComplexProgram::UNCONDITIONAL.to_string());
    Some(SignedClaim {
        claim: format!("{}:{}", claim.span.source, claim.span.line),
        subject,
        predicate,
        polarity: if object_negative {
            "negative"
        } else {
            signed_polarity(&claim.subject, &claim.relation)
        }
        .to_string(),
        modality: signed_modality(&claim.relation),
        condition,
    })
}

/// The identity two claims must share to contradict: the bare subject, the
/// value, and the condition that scopes them.
type ClaimKey<'a> = (&'a str, &'a str, &'a str);

/// A `.rhl` program built from real specs. Facts are deduplicated and sorted,
/// so the program text is deterministic.
#[derive(Default)]
pub struct ComplexProgram {
    facts: BTreeSet<String>,
    /// The functions declared in the pack; a call target is resolved against
    /// this set, so a cross-file callee is a single target.
    functions: BTreeSet<String>,
    /// Calls read from a real body, resolved in program(): a method or an
    /// unknown target is multi_target, a known bare callee is one call.
    raw_calls: Vec<RawCall>,
    /// The next claim citation. A claim id is its source line and its order in
    /// the document, so two claims on one line stay two atoms.
    next_claim: usize,
    /// The signed claims added from `Spec`s, with their final citations.
    signed: Vec<SignedClaim>,
    /// The claims the user declared in the session; a separate tier.
    declared: Vec<DeclaredClaim>,
    /// Declared no-link invariants: (claim, from, to). The proof is the
    /// arch_contradiction rule over the manifest depends_on facts.
    arch_claims: Vec<(String, String, String)>,
    /// Doc/body contract pairs: (doc span, body span, law). The pair is proved
    /// by the contract_pair rule over the guards; the numeric comparison itself
    /// is the contract oracle's `weaker` fact.
    contracts: Vec<(String, String, String)>,
    /// Every crate manifest the walk found. The workspace law is the closed
    /// negation over the declared members.
    crates: Vec<String>,
    /// Declared CPU-only obligations: one claim, its forbidden dependency
    /// names, and the dependencies read from every manifest. The second
    /// architecture rule quantifies the forbidden name.
    cpu_claims: Vec<String>,
    forbidden: BTreeSet<String>,
    dependencies: Vec<(String, String)>,
    /// The declared "every public function must have a test" obligations, each
    /// cited by its guide span.
    test_claims: Vec<String>,
    /// Public functions, keyed by `file:line` (never the bare name), with the
    /// citation a finding prints.
    public_functions: Vec<(String, String)>,
}

struct RawCall {
    caller: String,
    callee: String,
    method: bool,
    source_known: bool,
}

impl ComplexProgram {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add the contract projection: every guarded `Law` the claim states and
    /// every guarded `Law` the body states. A `Law` with no guard is a tail
    /// return, not a contract, so it is not a `supported` premise.
    pub fn add_contract(
        &mut self,
        claim_label: &str,
        claim: &Spec,
        body_label: &str,
        body: &Spec,
    ) -> usize {
        let mut added = 0;
        for law in laws_from_spec(claim) {
            if let Some((condition, value)) = law_parts(&law) {
                self.facts.insert(fact(
                    claim_label,
                    "claim_law",
                    &[claim_label, &condition, &value],
                ));
                added += 1;
            }
        }
        for law in laws_from_spec(body) {
            if let Some((condition, value)) = law_parts(&law) {
                self.facts.insert(fact(
                    body_label,
                    "body_law",
                    &[body_label, &condition, &value],
                ));
                added += 1;
            }
        }
        added
    }

    /// Add the definitional projection of one `Spec`: a `predicate` claim whose
    /// relation is `is`/`are` gives `is_a(subject, object)`. The object's head
    /// must be a noun; the test is the caller's lexicon, so the engine never
    /// invents one. A property (`The door is open`) is refused, never admitted
    /// as a definition.
    pub fn add_definition(
        &mut self,
        label: &str,
        spec: &Spec,
        is_noun: &dyn Fn(&str) -> bool,
    ) -> bool {
        let Some(effect) = claim_effect(spec) else {
            return false;
        };
        if effect.kind != "predicate" || !matches!(effect.relation.as_str(), "is" | "are") {
            return false;
        }
        let object_head = effect
            .object
            .split_whitespace()
            .last()
            .unwrap_or("")
            .trim_matches(|ch: char| !ch.is_alphanumeric())
            .to_ascii_lowercase();
        if object_head.is_empty() || !is_noun(&object_head) {
            return false;
        }
        let subject = entity_key(&effect.subject);
        let object = entity_key(&effect.object);
        if subject.is_empty() || object.is_empty() {
            return false;
        }
        self.facts.insert(fact(label, "is_a", &[&subject, &object]));
        true
    }

    /// Whether the body states every guarded `Law` the claim states. This is
    /// the engine path: the claim and the body lower into one `Complex`, and
    /// each claimed `(condition, value)` must prove `supported`.
    pub fn supports(claim_label: &str, claim: &Spec, body_label: &str, body: &Spec) -> bool {
        let mut program = Self::new();
        program.add_contract(claim_label, claim, body_label, body);
        let Ok(knowledge) = program.evaluate() else {
            return false;
        };
        let claimed: Vec<(String, String)> =
            laws_from_spec(claim).iter().filter_map(law_parts).collect();
        !claimed.is_empty()
            && claimed.iter().all(|(condition, value)| {
                matches!(
                    knowledge.answer(&crate::GroundAtom::new(
                        "supported",
                        vec![
                            claim_label.to_string(),
                            body_label.to_string(),
                            condition.clone(),
                            value.clone(),
                        ],
                    )),
                    crate::Answer::Proven { .. }
                )
            })
    }

    /// The one `.rhl` pack: five sorts, four predicates, two rules, then the
    /// The scope of a claim with no When/If guard. A guard is a term like any
    /// other, so an unconditional claim needs a distinguished constant rather
    /// than an empty one; an empty quoted constant is a parse refusal.
    pub const UNCONDITIONAL: &'static str = "unconditional";

    /// A signed claim: quantifier, predicate, polarity, and modality. Two
    /// claims of the same subject and predicate with opposite polarity
    /// contradict.
    /// A crate manifest the walk found.
    pub fn add_crate_manifest(&mut self, name: &str) {
        self.facts
            .insert(fact(name, "crate_manifest", &[name]));
        self.crates.push(name.to_string());
    }

    /// A crate the root workspace declares as a member.
    pub fn add_workspace_member(&mut self, name: &str) {
        self.facts
            .insert(fact(name, "workspace_member", &[name]));
    }

    /// Every crate manifest the workspace does not include. The rule is a
    /// closed negation: an undeclared crate is an orphan, not a guess.
    pub fn workspace_orphans(&self) -> Vec<String> {
        let Ok(knowledge) = self.evaluate() else {
            return Vec::new();
        };
        self.crates
            .iter()
            .filter(|name| {
                matches!(
                    knowledge.answer(&crate::GroundAtom::new(
                        "workspace_orphan",
                        vec![(*name).clone()]
                    )),
                    crate::Answer::Proven { .. }
                )
            })
            .cloned()
            .collect()
    }

    /// One doc guard, one body guard, and the oracle's weaker relation. The
    /// rule joins them; a call that never asserts `weaker` cannot pair.
    pub fn add_contract_guard(&mut self, claim: &str, guard: &str) {
        self.facts.insert(fact(claim, "doc_guard", &[claim, guard]));
    }

    /// A body guard, cited by its source span.
    pub fn add_body_guard(&mut self, body: &str, guard: &str) {
        self.facts.insert(fact(body, "body_guard", &[body, guard]));
    }

    /// The contract oracle's numeric witness: the doc guard is stronger than
    /// the body guard. The rule cannot compute it; the fact is the checker's.
    pub fn add_weaker(&mut self, doc_guard: &str, body_guard: &str) {
        self.facts
            .insert(fact("contract-oracle", "weaker", &[doc_guard, body_guard]));
    }

    /// Add a proven pair: the two guards, the oracle's relation, and the two
    /// spans the contract_pair rule returns.
    pub fn add_contract_pair(
        &mut self,
        doc: &str,
        doc_guard: &str,
        body: &str,
        body_guard: &str,
        law: &str,
    ) {
        self.add_contract_guard(doc, doc_guard);
        self.add_body_guard(body, body_guard);
        self.add_weaker(doc_guard, body_guard);
        self.contracts
            .push((doc.to_string(), body.to_string(), law.to_string()));
    }

    /// Record a pair without the oracle's relation. The contract_pair rule
    /// refuses it; a caller that cannot prove the guards does not get a pair.
    pub fn add_unproved_contract(&mut self, doc: &str, body: &str, law: &str) {
        self.contracts
            .push((doc.to_string(), body.to_string(), law.to_string()));
    }

    /// The contract pairs the one program proves, each with both spans.
    pub fn contract_pairs(&self) -> Vec<(String, String, String)> {
        let Ok(knowledge) = self.evaluate() else {
            return Vec::new();
        };
        self.contracts
            .iter()
            .filter(|(doc, body, _)| {
                matches!(
                    knowledge.answer(&crate::GroundAtom::new(
                        "contract_pair",
                        vec![doc.clone(), body.clone()]
                    )),
                    crate::Answer::Proven { .. }
                )
            })
            .cloned()
            .collect()
    }

    /// A manifest dependency: `from` depends on `to`, cited by the manifest
    /// span. The architecture rule pairs it with a declared no-link.
    pub fn add_depends_on(&mut self, from: &str, to: &str, source: &str) {
        self.facts.insert(fact(source, "depends_on", &[from, to]));
        self.dependencies.push((from.to_string(), to.to_string()));
    }

    /// A normative CPU-only obligation: no manifest may depend on any of
    /// `forbidden`. The claim is the guide span; the name is the premise the
    /// dependency must match.
    pub fn add_cpu_only(&mut self, claim: &str, forbidden: &[&str]) {
        self.facts
            .insert(fact(claim, "declares_cpu_only", &[claim]));
        self.cpu_claims.push(claim.to_string());
        for name in forbidden {
            self.facts
                .insert(fact(claim, "forbidden_dependency", &[name]));
            self.forbidden.insert(name.to_string());
        }
    }

    /// A normative test obligation: every public function must have a test.
    /// The claim is the guide span; the rule is the closed-world check against
    /// the functions a test reaches.
    pub fn add_test_required(&mut self, claim: &str) {
        self.facts
            .insert(fact(claim, "declares_test_required", &[claim]));
        self.test_claims.push(claim.to_string());
    }

    /// A public function, keyed by `file:line` so a same-name pair in two files
    /// stays two functions. `cite` is the span a finding prints.
    pub fn add_public_function(&mut self, key: &str, cite: &str) {
        self.facts
            .insert(fact(cite, "public_function", &[key, cite]));
        self.public_functions
            .push((key.to_string(), cite.to_string()));
    }

    /// A public function a test reaches. The key must match its
    /// `public_function`; absence is the closed-world refusal that proves a
    /// missing test.
    pub fn add_tested(&mut self, key: &str) {
        self.facts.insert(fact(key, "tested", &[key]));
    }

    /// Every public function an obligation names with no test that reaches it.
    /// The proof is `evaluate`, not a scan: the rule joins the obligation, the
    /// function, and the closed `tested` refusal at the same `file:line` key.
    pub fn missing_tests(&self) -> Vec<(String, String, String)> {
        let Ok(knowledge) = self.evaluate() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for claim in &self.test_claims {
            for (key, cite) in &self.public_functions {
                let query = crate::GroundAtom::new(
                    "missing_test",
                    vec![claim.clone(), key.clone(), cite.clone()],
                );
                if matches!(knowledge.answer(&query), crate::Answer::Proven { .. }) {
                    out.push((claim.clone(), key.clone(), cite.clone()));
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Every declared no-link the manifest does not (yet) contradict, with the
    /// premise that would make it a contradiction. The premise is derived from
    /// the architecture rule body by `abduce_unknown`, not supplied.
    pub fn arch_hypotheses(&self) -> Vec<(String, String, String, Vec<crate::GroundAtom>)> {
        let Ok(knowledge) = self.evaluate() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (claim, from, to) in &self.arch_claims {
            let query = crate::GroundAtom::new(
                "arch_contradiction",
                vec![claim.clone(), from.clone(), to.clone()],
            );
            if matches!(knowledge.answer(&query), crate::Answer::Unknown { .. })
                && let Ok(crate::Abduction::Found { missing, .. }) =
                    knowledge.abduce_unknown(&query, 2)
            {
                out.push((claim.clone(), from.clone(), to.clone(), missing));
            }
        }
        out
    }

    /// A declared no-link invariant from the normative prose, cited by its
    /// span. It is a claim, not a fact about the world.
    pub fn add_no_link(&mut self, claim: &str, from: &str, to: &str) {
        self.facts
            .insert(fact(claim, "declares_no_link", &[claim, from, to]));
        self.arch_claims
            .push((claim.to_string(), from.to_string(), to.to_string()));
    }

    /// Every declared architectural contradiction, each with the prose
    /// citation and the dependency. The proof is `evaluate`, not a scan: the
    /// no-link rule binds both ends, the CPU-only rule binds the dependency
    /// against a closed forbidden set.
    pub fn arch_contradictions(&self) -> Vec<(String, String, String)> {
        let Ok(knowledge) = self.evaluate() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let proven = |claim: &str, from: &str, to: &str| {
            matches!(
                knowledge.answer(&crate::GroundAtom::new(
                    "arch_contradiction",
                    vec![claim.to_string(), from.to_string(), to.to_string()]
                )),
                crate::Answer::Proven { .. }
            )
        };
        for (claim, from, to) in &self.arch_claims {
            if proven(claim, from, to) {
                out.push((claim.clone(), from.clone(), to.clone()));
            }
        }
        for claim in &self.cpu_claims {
            for (from, to) in &self.dependencies {
                if self.forbidden.contains(to) && proven(claim, from, to) {
                    out.push((claim.clone(), from.clone(), to.clone()));
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    pub fn add_signed_claim(
        &mut self,
        claim: &str,
        subject: &str,
        predicate: &str,
        polarity: &str,
        modality: &str,
    ) {
        self.add_signed_claim_in(
            claim,
            subject,
            predicate,
            polarity,
            modality,
            Self::UNCONDITIONAL,
        );
    }

    /// A signed claim scoped by a When/If condition. Two opposite claims
    /// contradict only under the same condition.
    pub fn add_signed_claim_in(
        &mut self,
        claim: &str,
        subject: &str,
        predicate: &str,
        polarity: &str,
        modality: &str,
        condition: &str,
    ) {
        self.facts.insert(fact(
            claim,
            "signed",
            &[claim, subject, predicate, polarity, modality, condition],
        ));
        // One register: a signed claim added at any level is visible to
        // `contradictions()`, not only to a direct query.
        self.signed.push(SignedClaim {
            claim: claim.to_string(),
            subject: subject.to_string(),
            predicate: predicate.to_string(),
            polarity: polarity.to_string(),
            modality: modality.to_string(),
            condition: condition.to_string(),
        });
    }

    /// Add a claim the user declared in the session. It is a separate tier:
    /// the `declared` relation and the `declared-contradiction` rule pair it
    /// with an observed `signed` claim; it is never inserted into `signed`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_declared_claim(
        &mut self,
        claim: &str,
        subject: &str,
        predicate: &str,
        polarity: &str,
        modality: &str,
        condition: &str,
        turn: usize,
    ) {
        let turn_text = turn.to_string();
        self.facts.insert(fact(
            claim,
            "declared",
            &[
                claim,
                subject,
                predicate,
                polarity,
                modality,
                condition,
                &turn_text,
            ],
        ));
        self.declared.push(DeclaredClaim {
            claim: claim.to_string(),
            subject: subject.to_string(),
            predicate: predicate.to_string(),
            polarity: polarity.to_string(),
            modality: modality.to_string(),
            condition: condition.to_string(),
            turn,
        });
    }

    /// Every observed/declared contradiction the pack proves. The pair is
    /// evaluated once; a different condition, predicate, or modality is not a
    /// contradiction. The receipt carries both citations.
    pub fn declared_contradictions(&self) -> Vec<DeclaredContradiction> {
        let Ok(knowledge) = self.evaluate() else {
            return Vec::new();
        };
        type ContradictionGroups<'a> = std::collections::BTreeMap<
            (&'a str, &'a str, &'a str),
            (Vec<&'a SignedClaim>, Vec<&'a DeclaredClaim>),
        >;
        let mut groups: ContradictionGroups<'_> = std::collections::BTreeMap::new();
        for claim in &self.signed {
            groups
                .entry((&claim.subject, &claim.predicate, &claim.condition))
                .or_default()
                .0
                .push(claim);
        }
        for claim in &self.declared {
            groups
                .entry((&claim.subject, &claim.predicate, &claim.condition))
                .or_default()
                .1
                .push(claim);
        }
        let mut out = Vec::new();
        for (observed, declared) in groups.values() {
            for a in observed {
                for b in declared {
                    if a.polarity == b.polarity || a.modality != b.modality {
                        continue;
                    }
                    if matches!(
                        knowledge.answer(&crate::GroundAtom::new(
                            "declared_contradiction",
                            vec![a.claim.clone(), b.claim.clone()]
                        )),
                        crate::Answer::Proven { .. }
                    ) {
                        out.push(DeclaredContradiction {
                            observed: (*a).clone(),
                            declared: (*b).clone(),
                        });
                    }
                }
            }
        }
        out.sort_by(|left, right| {
            (&left.observed.claim, &left.declared.claim)
                .cmp(&(&right.observed.claim, &right.declared.claim))
        });
        out
    }

    /// Add the signed claim a `Spec` states. `false` when the spec states no
    /// predicate claim or has no nameable subject/value.
    /// Returns `true` when `!(signed_claim(spec).is_some())`.
    pub fn add_signed_spec(&mut self, spec: &Spec) -> bool {
        let Some(mut claim) = signed_claim(spec) else {
            return false;
        };
        claim.claim = format!("{}:{}", claim.claim, self.next_claim);
        self.next_claim += 1;
        self.add_signed_claim_in(
            &claim.claim,
            &claim.subject,
            &claim.predicate,
            &claim.polarity,
            &claim.modality,
            &claim.condition,
        );
        true
    }

    /// The contradicting pairs the pack proves: every positive/negative pair
    /// of the same subject, value, and condition. The pack is evaluated once,
    /// so a pair is `Proven`, never a guess; a pair under different conditions
    /// or a different value is not a contradiction.
    pub fn contradictions(&self) -> Vec<(String, String)> {
        let Ok(knowledge) = self.evaluate() else {
            return Vec::new();
        };
        let mut groups: std::collections::BTreeMap<ClaimKey, Vec<&SignedClaim>> =
            std::collections::BTreeMap::new();
        for claim in &self.signed {
            groups
                .entry((&claim.subject, &claim.predicate, &claim.condition))
                .or_default()
                .push(claim);
        }
        let mut out = Vec::new();
        for group in groups.values() {
            for a in group.iter().filter(|claim| claim.polarity != "negative") {
                for b in group.iter().filter(|claim| claim.polarity == "negative") {
                    if matches!(
                        knowledge.answer(&crate::GroundAtom::new(
                            "contradicts",
                            vec![a.claim.clone(), b.claim.clone()]
                        )),
                        crate::Answer::Proven { .. }
                    ) {
                        out.push((a.claim.clone(), b.claim.clone()));
                    }
                }
            }
        }
        out
    }

    /// The signed claims in the pack, each with its condition: the count a
    /// document projects, not a guess.
    pub fn signed_claims(&self) -> usize {
        self.signed.len()
    }

    /// One direct call. The caller has a single known target.
    pub fn add_call(&mut self, caller: &str, callee: &str) {
        self.facts.insert(fact(caller, "calls", &[caller, callee]));
    }

    /// A body's own panic site: a direct witness, not an inference.
    pub fn add_direct_panic(&mut self, function: &str) {
        self.facts
            .insert(fact(function, "direct_panics", &[function]));
    }

    /// A body that writes: an assignment, a mutating receiver call, or an
    /// unknown call. The positive direction is conservative: a false match
    /// makes a function impure, never pure.
    pub fn add_direct_mutation(&mut self, function: &str) {
        self.facts
            .insert(fact(function, "direct_mutates", &[function]));
    }

    /// A call with an unknown or method target: it is not evidence for the
    /// caller's panic, so the caller is refused rather than over-claimed.
    pub fn add_multi_target(&mut self, caller: &str) {
        self.facts.insert(fact(caller, "multi_target", &[caller]));
    }

    /// Read one real function's panic site and calls from its source. A bare
    /// call to a function defined in the same source is one target; a method,
    /// a path call, or an unknown name marks the caller multi-target.
    pub fn add_function_facts(&mut self, source: &str, name: &str) -> usize {
        self.functions.insert(name.to_string());
        let mut added = 0;
        if let Some((facts, _line)) = crate::contract::body_facts(source, name)
            && facts.panic_site
        {
            self.add_direct_panic(name);
            added += 1;
        }
        if let Some(at) = source.find(&format!("fn {name}"))
            && let Some(body) = crate::contract::body_of(source, at)
            && body_mutates(body)
        {
            self.add_direct_mutation(name);
            added += 1;
        }
        for (callee, method) in callees(source, name) {
            let source_known = source.contains(&format!("fn {callee}("));
            self.raw_calls.push(RawCall {
                caller: name.to_string(),
                callee,
                method,
                source_known,
            });
            added += 1;
        }
        added
    }

    /// facts. The sorts are the domain boundary.
    pub fn program(&self) -> String {
        let mut out = String::from(
            "sort claim.\nsort body.\nsort condition.\nsort value.\nsort entity.\nsort function.\nsort crate.\n\
             pred claim_law(claim, condition, value).\n\
             pred body_law(body, condition, value).\n\
             pred supported(claim, body, condition, value).\n\
             pred is_a(entity, entity).\n\
             pred calls(function, function).\n\
             pred direct_panics(function).\n\
             pred direct_mutates(function).\n\
             pred multi_target(function).\n\
             pred panics(function).\n\
             pred function(function).\n\
             pred impure(function).\n\
             pred pure(function).\n\
             pred signed(claim, entity, entity, value, value, value).\n             pred declared(claim, entity, entity, value, value, value, value).\n             pred declared_contradiction(claim, claim).\n\
             pred depends_on(crate, crate).\n             pred declares_no_link(claim, crate, crate).\n             pred declares_cpu_only(claim).\n             pred forbidden_dependency(crate).\n             pred arch_contradiction(claim, crate, crate).\n             pred contradicts(claim, claim).\n             pred declares_test_required(claim).\n             pred public_function(value, value).\n             pred tested(value).\n             pred missing_test(claim, value, value).\n\
             pred crate_manifest(crate).\n             pred workspace_member(crate).\n             pred workspace_orphan(crate).\n             pred doc_guard(claim, value).\n             pred body_guard(claim, value).\n             pred weaker(value, value).\n             pred contract_pair(claim, claim).\n             closed multi_target/1.\n             closed workspace_member/1.\n\
             closed impure/1.\n\
             closed tested/1.\n\
             rule @src(\"contract\") supported(?c, ?b, ?g, ?v) :- claim_law(?c, ?g, ?v), body_law(?b, ?g, ?v).\n\
             rule @src(\"definitional-chain\") is_a(?x, ?z) :- is_a(?x, ?y), is_a(?y, ?z).\n\
             rule @src(\"panics-direct\") panics(?f) :- direct_panics(?f).\n\
             rule @src(\"panics-callee\") panics(?f) :- calls(?f, ?g), panics(?g), !multi_target(?f).\n\
             rule @src(\"impure-direct\") impure(?f) :- direct_mutates(?f).\n\
             rule @src(\"impure-callee\") impure(?f) :- calls(?f, ?g), impure(?g).\n\
             rule @src(\"impure-unknown\") impure(?f) :- multi_target(?f).\n\
             rule @src(\"pure\") pure(?f) :- function(?f), !impure(?f).\n\
             rule @src(\"missing-test\") missing_test(?c, ?k, ?v) :- declares_test_required(?c), public_function(?k, ?v), !tested(?k).\n\
             rule @src(\"contradiction\") contradicts(?a, ?b) :- signed(?a, ?s, ?p, \"positive\", ?m, ?c), signed(?b, ?s, ?p, \"negative\", ?m, ?c).\n             rule @src(\"declared-contradiction\") declared_contradiction(?a, ?b) :- signed(?a, ?s, ?p, \"positive\", ?m, ?c), declared(?b, ?s, ?p, \"negative\", ?m, ?c, ?t).\n             rule @src(\"declared-contradiction\") declared_contradiction(?a, ?b) :- signed(?a, ?s, ?p, \"negative\", ?m, ?c), declared(?b, ?s, ?p, \"positive\", ?m, ?c, ?t).\n             rule @src(\"architecture\") arch_contradiction(?c, ?x, ?y) :- declares_no_link(?c, ?x, ?y), depends_on(?x, ?y).\n             rule @src(\"architecture-cpu\") arch_contradiction(?c, ?x, ?y) :- declares_cpu_only(?c), depends_on(?x, ?y), forbidden_dependency(?y).\n             rule @src(\"contract-pair\") contract_pair(?d, ?b) :- doc_guard(?d, ?g), body_guard(?b, ?h), weaker(?g, ?h).\n             rule @src(\"workspace-membership\") workspace_orphan(?c) :- crate_manifest(?c), !workspace_member(?c).\n",
        );
        let mut facts = self.facts.clone();
        for function in &self.functions {
            facts.insert(fact(function, "function", &[function]));
        }
        for call in &self.raw_calls {
            let known = call.source_known || self.functions.contains(&call.callee);
            if call.method || !known {
                facts.insert(fact(&call.caller, "multi_target", &[&call.caller]));
            } else {
                facts.insert(fact(&call.caller, "calls", &[&call.caller, &call.callee]));
            }
        }
        for fact in &facts {
            out.push_str(fact);
            out.push('\n');
        }
        out
    }

    /// Parse and evaluate the pack. One `Knowledge` holds both projections.
    pub fn evaluate(&self) -> Result<Knowledge, String> {
        let program = parse_program(&self.program()).map_err(|error| error.to_string())?;
        evaluate(&program).map_err(|error| error.to_string())
    }
}

/// The guarded `Law`'s `(condition, value)`. A law with no guard is a tail
/// return; it is not a contract premise.
fn law_parts(law: &CoreIR) -> Option<(String, String)> {
    let Node::Law(law) = &law.node else {
        return None;
    };
    let guard = law.guard.as_ref()?;
    Some((
        crate::spec::condition_key(&atom_text(&guard.node)),
        atom_text(&law.body.node),
    ))
}

fn atom_text(node: &Node) -> String {
    match node {
        Node::Atom(Atom::Lit(text)) => text.clone(),
        Node::App { op, args } => format!(
            "{op}({})",
            args.iter()
                .map(|arg| atom_text(&arg.node))
                .collect::<Vec<_>>()
                .join(",")
        ),
        _ => String::new(),
    }
}

/// A definitional entity key: lowercase, no leading article, no fence or
/// trailing punctuation. `A dog` and `the dog` are the same entity.
fn entity_key(text: &str) -> String {
    let text = text
        .trim()
        .trim_matches('`')
        .trim_end_matches(['.', ',', ';'])
        .to_ascii_lowercase();
    let mut words = text.split_whitespace();
    let first = words.next().unwrap_or("");
    if matches!(first, "a" | "an" | "the") {
        words.collect::<Vec<_>>().join(" ")
    } else {
        std::iter::once(first)
            .chain(words)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The bare calls in a function body, as (name, is_method_or_path). A macro
/// is not a call; a keyword is not a callee.
/// A body that writes: an assignment, a mutating receiver call, or a block
/// that cannot be read. A false match makes a function impure, which is the
/// safe direction: `pure` is only claimed when no write is seen.
fn body_mutates(body: &str) -> bool {
    const CALLS: [&str; 10] = [
        ".push(",
        ".insert(",
        ".remove(",
        ".pop(",
        ".clear(",
        ".extend(",
        ".sort_by",
        ".sort_unstable",
        ".retain(",
        ".truncate(",
    ];
    body.contains(" = ")
        || body.contains("+=")
        || body.contains("-=")
        || CALLS.iter().any(|call| body.contains(call))
}

fn callees(source: &str, name: &str) -> Vec<(String, bool)> {
    let Some(at) = source.find(&format!("fn {name}")) else {
        return Vec::new();
    };
    let Some(body) = crate::contract::body_of(source, at) else {
        return Vec::new();
    };
    let chars: Vec<char> = body.chars().collect();
    let keywords = [
        "if",
        "for",
        "while",
        "match",
        "return",
        "some",
        "none",
        "ok",
        "err",
        "assert",
        "assert_eq",
        "assert_ne",
        "panic",
        "vec",
        "format",
    ];
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < chars.len() {
        if !(chars[index].is_ascii_alphabetic() || chars[index] == '_') {
            index += 1;
            continue;
        }
        let start = index;
        while index < chars.len() && (chars[index].is_ascii_alphanumeric() || chars[index] == '_') {
            index += 1;
        }
        let word: String = chars[start..index].iter().collect();
        let after = chars.get(index).copied();
        let before = start.checked_sub(1).and_then(|at| chars.get(at)).copied();
        let method = matches!(before, Some('.') | Some(':'));
        let keyword = keywords.contains(&word.as_str())
            || word.chars().next().is_some_and(char::is_uppercase);
        if after == Some('(') && !keyword {
            out.push((word, method));
        }
    }
    out
}

/// The dependency names and 1-based line numbers in a Cargo manifest's
/// dependency tables. A line-based read of `[dependencies]`,
/// `[dev-dependencies]`, `[build-dependencies]`, and their target forms.
pub fn manifest_dependencies(manifest: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut in_deps = false;
    for (index, line) in manifest.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_deps = trimmed.contains("dependencies");
            continue;
        }
        if !in_deps || trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, _)) = trimmed.split_once('=') else {
            continue;
        };
        let key = key.trim().trim_matches('"').to_string();
        if !key.is_empty() {
            out.push((key, index + 1));
        }
    }
    out
}

fn fact(source: &str, pred: &str, args: &[&str]) -> String {
    let args = args
        .iter()
        .map(|arg| format!("{arg:?}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("fact @src({:?}) {pred}({args}).", source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::{Effect, Span, project_state_claim};

    fn retif(condition: &str, value: &str) -> Spec {
        Spec {
            claim: String::new(),
            effects: vec![Effect {
                kind: "retif",
                subject: condition.to_string(),
                relation: "then".to_string(),
                object: value.to_string(),
                declaration: String::new(),
                form: String::new(),
                binders: String::new(),
                span: Span {
                    source: "body.rs".to_string(),
                    line: 2,
                },
            }],
        }
    }


    #[test]
    fn a_contract_pair_needs_both_guards_and_the_oracle() {
        let mut program = ComplexProgram::new();
        program.add_contract_pair(
            "doc.rs:1",
            "energy >= 1.8",
            "src.rs:2",
            "energy >= 1.75",
            "guard",
        );
        assert_eq!(
            program.contract_pairs(),
            vec![(
                "doc.rs:1".to_string(),
                "src.rs:2".to_string(),
                "guard".to_string()
            )]
        );

        // The guards alone are not a proof: the oracle's weaker fact is
        // missing, so the rule refuses the pair.
        let mut unproved = ComplexProgram::new();
        unproved.add_contract_guard("doc.rs:1", "energy >= 1.8");
        unproved.add_body_guard("src.rs:2", "energy >= 1.75");
        unproved.add_unproved_contract("doc.rs:1", "src.rs:2", "guard");
        assert!(unproved.contract_pairs().is_empty());

        // An oracle for one guard does not prove a different body guard.
        let mut mismatch = ComplexProgram::new();
        mismatch.add_weaker("energy >= 1.8", "energy >= 1.75");
        mismatch.add_contract_guard("doc.rs:1", "energy >= 1.8");
        mismatch.add_body_guard("src.rs:3", "energy >= 1.80");
        mismatch.add_unproved_contract("doc.rs:1", "src.rs:3", "guard");
        assert!(mismatch.contract_pairs().is_empty());
    }


    #[test]
    fn a_crate_outside_the_workspace_is_an_orphan() {
        let mut program = ComplexProgram::new();
        program.add_crate_manifest("a");
        program.add_crate_manifest("b");
        program.add_workspace_member("a");
        assert_eq!(program.workspace_orphans(), vec!["b".to_string()]);
        let mut empty = ComplexProgram::new();
        empty.add_workspace_member("a");
        assert!(empty.workspace_orphans().is_empty());
    }

    #[test]
    fn one_pack_holds_a_contract_and_a_chain() {
        let claim = project_state_claim("claim", "returns `None` when `x` is empty").unwrap();
        let body = retif("x.is_empty()", "None");
        let mut program = ComplexProgram::new();
        assert_eq!(
            program.add_contract("doc:1", &claim, "lib.rs:first", &body),
            2
        );
        let dog =
            crate::spec::project_claim("doc:2", "A dog is a mammal.", 2, &|word| word == "is")
                .unwrap();
        let mammal =
            crate::spec::project_claim("doc:3", "A mammal is an animal.", 3, &|word| word == "is")
                .unwrap();
        let noun = |word: &str| matches!(word, "mammal" | "animal");
        assert!(program.add_definition("doc:2", &dog, &noun));
        assert!(program.add_definition("doc:3", &mammal, &noun));
        let knowledge = program.evaluate().expect("one complex");

        let supported = crate::GroundAtom::new(
            "supported",
            vec![
                "doc:1".to_string(),
                "lib.rs:first".to_string(),
                "xempty".to_string(),
                "None".to_string(),
            ],
        );
        assert!(
            matches!(knowledge.answer(&supported), crate::Answer::Proven { .. }),
            "the claim and the body are one contract"
        );
        let chain = crate::GroundAtom::new("is_a", vec!["dog".to_string(), "animal".to_string()]);
        assert!(matches!(
            knowledge.answer(&chain),
            crate::Answer::Proven { .. }
        ));
        // A cross-domain ask is not derived: no `body_law` names an entity.
        let leak = crate::GroundAtom::new(
            "supported",
            vec![
                "doc:1".to_string(),
                "animal".to_string(),
                "xempty".to_string(),
                "None".to_string(),
            ],
        );
        assert!(matches!(
            knowledge.answer(&leak),
            crate::Answer::Unknown { .. }
        ));
    }

    #[test]
    fn signed_claim_handles_never_negation_without_breaking_necessary_condition() {
        let neg = Spec {
            claim: "The cache is never mutable.".to_string(),
            effects: vec![Effect {
                kind: "predicate",
                subject: "The cache".to_string(),
                relation: "is".to_string(),
                object: "never mutable".to_string(),
                declaration: String::new(),
                form: "claim".to_string(),
                binders: String::new(),
                span: Span {
                    source: "doc".to_string(),
                    line: 2,
                },
            }],
        };
        let signed = signed_claim(&neg).expect("signed");
        assert_eq!(signed.predicate, "mutable");
        assert_eq!(signed.polarity, "negative");

        let necessary = Spec {
            claim: "A clause is never asserted without a span.".to_string(),
            effects: vec![Effect {
                kind: "predicate",
                subject: "A clause".to_string(),
                relation: "is".to_string(),
                object: "never asserted without a span".to_string(),
                declaration: String::new(),
                form: "claim".to_string(),
                binders: String::new(),
                span: Span {
                    source: "doc".to_string(),
                    line: 3,
                },
            }],
        };
        let signed_nec = signed_claim(&necessary).expect("signed nec");
        assert_eq!(signed_nec.polarity, "positive");
    }

    #[test]
    fn supports_requires_every_claimed_law() {
        let claim = project_state_claim("claim", "returns `None` when `x` is empty").unwrap();
        let body = retif("x.is_empty()", "None");
        assert!(ComplexProgram::supports("claim", &claim, "body", &body));
        let wrong = retif("x.is_empty()", "0");
        assert!(!ComplexProgram::supports("claim", &claim, "body", &wrong));
        let other_guard = retif("x.is_full()", "None");
        assert!(!ComplexProgram::supports(
            "claim",
            &claim,
            "body",
            &other_guard
        ));
    }

    #[test]
    fn the_panics_fixpoint_matches_the_contract() {
        let source = "fn checked(x: u32) -> u32 {\n    assert!(x != 0);\n    x\n}\npub fn half(x: u32) -> u32 {\n    checked(x) / 2\n}\n";
        assert_eq!(
            crate::contract::check_in_file(
                "# Panics\n\nPanics if `x` is zero.",
                source,
                "half",
                "doc:1"
            ),
            crate::contract::Verdict::Satisfied,
            "the contract oracle resolves the callee"
        );
        let mut program = ComplexProgram::new();
        program.add_function_facts(source, "checked");
        program.add_function_facts(source, "half");
        let is = |word: &str| word == "is";
        let dog = crate::spec::project_claim("doc:2", "A dog is a mammal.", 2, &is).unwrap();
        let mammal = crate::spec::project_claim("doc:3", "A mammal is an animal.", 3, &is).unwrap();
        let noun = |word: &str| matches!(word, "mammal" | "animal");
        program.add_definition("doc:2", &dog, &noun);
        program.add_definition("doc:3", &mammal, &noun);
        let knowledge = program.evaluate().expect("one complex");
        assert!(matches!(
            knowledge.answer(&crate::GroundAtom::new("panics", vec!["half".to_string()])),
            crate::Answer::Proven { .. }
        ));
        assert!(matches!(
            knowledge.answer(&crate::GroundAtom::new(
                "panics",
                vec!["checked".to_string()]
            )),
            crate::Answer::Proven { .. }
        ));
        assert!(matches!(
            knowledge.answer(&crate::GroundAtom::new(
                "is_a",
                vec!["dog".to_string(), "animal".to_string()]
            )),
            crate::Answer::Proven { .. }
        ));
        // A quiet leaf is not proven.
        let pure = "pub fn quiet(x: u32) -> u32 {\n    x\n}\n";
        let mut quiet = ComplexProgram::new();
        quiet.add_function_facts(pure, "quiet");
        let quiet = quiet.evaluate().expect("one complex");
        assert!(matches!(
            quiet.answer(&crate::GroundAtom::new("panics", vec!["quiet".to_string()])),
            crate::Answer::Unknown { .. }
        ));
    }

    #[test]
    fn a_spec_enters_the_pack_with_its_condition() {
        let spec = crate::spec::project_claim(
            "doc",
            "When the tank is full, the pump is off.",
            1,
            &|word| matches!(word, "is" | "are"),
        )
        .expect("guarded claim");
        let opposite = crate::spec::project_claim(
            "doc",
            "When the tank is full, the pump is not off.",
            2,
            &|word| matches!(word, "is" | "are"),
        )
        .expect("guarded negative");
        let elsewhere = crate::spec::project_claim(
            "doc",
            "When the tank is empty, the pump is not off.",
            3,
            &|word| matches!(word, "is" | "are"),
        )
        .expect("another condition");
        let mut program = ComplexProgram::new();
        assert!(program.add_signed_spec(&spec));
        assert!(program.add_signed_spec(&opposite));
        assert!(program.add_signed_spec(&elsewhere));
        // The same guard: opposite polarity is the one proven contradiction.
        assert_eq!(
            program.contradictions(),
            vec![("doc:1:0".to_string(), "doc:2:1".to_string())]
        );
        // The claim is the matrix clause, not `When the tank`.
        let signed = signed_claim(&spec).expect("signed");
        assert_eq!(signed.subject, "pump");
        assert_eq!(signed.predicate, "off");
        assert_eq!(signed.condition, condition_key("When the tank is full"));
    }

    #[test]
    fn a_condition_scopes_the_signed_contradiction() {
        let mut program = ComplexProgram::new();
        program.add_signed_claim_in("doc:1", "men", "mortal", "positive", "is", "x is empty");
        program.add_signed_claim_in("doc:2", "men", "mortal", "negative", "is", "x is empty");
        program.add_signed_claim_in("doc:3", "men", "mortal", "negative", "is", "x is full");
        let knowledge = program.evaluate().expect("one complex");
        assert!(matches!(
            knowledge.answer(&crate::GroundAtom::new(
                "contradicts",
                vec!["doc:1".to_string(), "doc:2".to_string()]
            )),
            crate::Answer::Proven { .. }
        ));
        assert!(matches!(
            knowledge.answer(&crate::GroundAtom::new(
                "contradicts",
                vec!["doc:1".to_string(), "doc:3".to_string()]
            )),
            crate::Answer::Unknown { .. }
        ));
    }

    #[test]
    fn two_signed_claims_contradict() {
        let mut program = ComplexProgram::new();
        program.add_signed_claim("doc:1", "men", "mortal", "positive", "is");
        program.add_signed_claim("doc:2", "men", "mortal", "negative", "is");
        program.add_signed_claim("doc:3", "men", "wise", "negative", "is");
        let knowledge = program.evaluate().expect("one complex");
        assert!(matches!(
            knowledge.answer(&crate::GroundAtom::new(
                "contradicts",
                vec!["doc:1".to_string(), "doc:2".to_string()]
            )),
            crate::Answer::Proven { .. }
        ));
        assert!(matches!(
            knowledge.answer(&crate::GroundAtom::new(
                "contradicts",
                vec!["doc:1".to_string(), "doc:3".to_string()]
            )),
            crate::Answer::Unknown { .. }
        ));
    }

    #[test]
    fn a_pure_callee_makes_its_caller_pure_and_a_write_stops_it() {
        let leaf = "fn pure_leaf(x: u32) -> u32 {\n    x\n}\n";
        let half = "fn pure_half(x: u32) -> u32 {\n    pure_leaf(x) / 2\n}\n";
        let mut program = ComplexProgram::new();
        program.add_function_facts(leaf, "pure_leaf");
        program.add_function_facts(half, "pure_half");
        let knowledge = program.evaluate().expect("one complex");
        for name in ["pure_leaf", "pure_half"] {
            assert!(
                matches!(
                    knowledge.answer(&crate::GroundAtom::new("pure", vec![name.to_string()])),
                    crate::Answer::Proven { .. }
                ),
                "{name} is not pure"
            );
        }
        // A write in a callee makes the caller impure through the call.
        let writer = "fn writer(x: u32) -> usize {\n    let mut v = Vec::new();\n    v.push(x);\n    v.len()\n}\n";
        let caller = "fn caller(x: u32) -> usize {\n    writer(x)\n}\n";
        let mut program = ComplexProgram::new();
        program.add_function_facts(writer, "writer");
        program.add_function_facts(caller, "caller");
        let knowledge = program.evaluate().expect("one complex");
        for name in ["writer", "caller"] {
            assert!(
                matches!(
                    knowledge.answer(&crate::GroundAtom::new("impure", vec![name.to_string()])),
                    crate::Answer::Proven { .. }
                ),
                "{name} is not impure"
            );
            assert!(
                matches!(
                    knowledge.answer(&crate::GroundAtom::new("pure", vec![name.to_string()])),
                    crate::Answer::Unknown { .. }
                ),
                "{name} is claimed pure"
            );
        }
    }

    #[test]
    fn a_cross_file_panic_propagates_in_the_pack() {
        let callee = "fn checked(x: u32) -> u32 {\n    assert!(x != 0);\n    x\n}\n";
        let caller = "fn half(x: u32) -> u32 {\n    checked(x) / 2\n}\n";
        assert!(
            matches!(
                crate::contract::check_in_file(
                    "# Panics\n\nPanics if x is zero.",
                    caller,
                    "half",
                    "doc:1"
                ),
                crate::contract::Verdict::Refused(_)
            ),
            "the single-file oracle cannot see the callee"
        );
        let mut program = ComplexProgram::new();
        program.add_function_facts(callee, "checked");
        program.add_function_facts(caller, "half");
        let knowledge = program.evaluate().expect("one complex");
        for name in ["checked", "half"] {
            assert!(
                matches!(
                    knowledge.answer(&crate::GroundAtom::new("panics", vec![name.to_string()])),
                    crate::Answer::Proven { .. }
                ),
                "{name}"
            );
        }
        let quiet = "fn quiet(x: u32) -> u32 {\n    x\n}\n";
        let caller2 = "fn half2(x: u32) -> u32 {\n    quiet(x) / 2\n}\n";
        let mut program = ComplexProgram::new();
        program.add_function_facts(quiet, "quiet");
        program.add_function_facts(caller2, "half2");
        let knowledge = program.evaluate().expect("one complex");
        assert!(matches!(
            knowledge.answer(&crate::GroundAtom::new("panics", vec!["half2".to_string()])),
            crate::Answer::Unknown { .. }
        ));
    }

    #[test]
    fn a_method_target_is_not_panic_evidence() {
        let source = "fn checked(x: u32) -> u32 {\n    assert!(x != 0);\n    x\n}\npub fn half(x: u32) -> u32 {\n    x.checked()\n}\n";
        let mut program = ComplexProgram::new();
        program.add_function_facts(source, "checked");
        program.add_function_facts(source, "half");
        let knowledge = program.evaluate().expect("one complex");
        assert!(matches!(
            knowledge.answer(&crate::GroundAtom::new("panics", vec!["half".to_string()])),
            crate::Answer::Unknown { .. }
        ));
    }

    #[test]
    fn a_property_is_not_a_definition() {
        let door = crate::spec::project_claim("doc", "The door is open.", 1, &|word| word == "is")
            .unwrap();
        let mut program = ComplexProgram::new();
        assert!(!program.add_definition("doc", &door, &|_| false));
        assert!(!program.program().contains("fact @src(\"doc\") is_a("));
        let noun = |word: &str| word == "open";
        assert!(program.add_definition("doc", &door, &noun));
        assert!(program.program().contains("is_a(\"door\", \"open\")"));
    }

    #[test]
    fn an_untested_public_function_proves_missing_test() {
        let claim = "docs/whitepaper.md:731";
        let key = "crates/demo/src/lib.rs:3";
        let mut program = ComplexProgram::new();
        program.add_test_required(claim);
        program.add_public_function(key, key);
        assert_eq!(
            program.missing_tests(),
            vec![(claim.to_string(), key.to_string(), key.to_string())]
        );
        let knowledge = program.evaluate().expect("one complex");
        assert!(matches!(
            knowledge.answer(&crate::GroundAtom::new(
                "missing_test",
                vec![claim.to_string(), key.to_string(), key.to_string()]
            )),
            crate::Answer::Proven { .. }
        ));
        // A test reaches the key: the closed `tested` refusal flips the proof.
        program.add_tested(key);
        assert!(program.missing_tests().is_empty());
        let knowledge = program.evaluate().expect("one complex");
        assert!(matches!(
            knowledge.answer(&crate::GroundAtom::new(
                "missing_test",
                vec![claim.to_string(), key.to_string(), key.to_string()]
            )),
            crate::Answer::Unknown { .. }
        ));
    }

    #[test]
    fn a_same_name_pair_in_two_files_is_not_cleared_by_one_test() {
        let claim = "docs/whitepaper.md:731";
        let mut program = ComplexProgram::new();
        program.add_test_required(claim);
        // Both functions are named `get`; only the file:line key distinguishes
        // them, so one test must not clear the other.
        program.add_public_function("a.rs:3", "a.rs:3 get");
        program.add_public_function("b.rs:3", "b.rs:3 get");
        program.add_tested("a.rs:3");
        assert_eq!(
            program.missing_tests(),
            vec![(
                claim.to_string(),
                "b.rs:3".to_string(),
                "b.rs:3 get".to_string()
            )]
        );
    }
    #[test]
    fn an_observed_claim_and_a_declared_claim_make_a_two_citation_receipt() {
        let mut program = ComplexProgram::default();
        program.add_signed_claim(
            "book:p1:1",
            "door",
            "open",
            "positive",
            "is",
        );
        program.add_declared_claim(
            "session:3",
            "door",
            "open",
            "negative",
            "is",
            ComplexProgram::UNCONDITIONAL,
            3,
        );
        let pairs = program.declared_contradictions();
        assert_eq!(pairs.len(), 1, "{pairs:?}");
        let receipt = pairs[0].receipt();
        assert!(receipt.contains("observed `book:p1:1`"), "{receipt}");
        assert!(receipt.contains("declared `door is not open`"), "{receipt}");
        assert!(receipt.contains("session turn 3"), "{receipt}");
        assert!(!receipt.contains("session:3"), "{receipt}");

        // A different modality is not the same claim.
        let mut modal = ComplexProgram::default();
        modal.add_signed_claim(
            "book:p1:1",
            "door",
            "open",
            "positive",
            "is",
        );
        modal.add_declared_claim(
            "session:3",
            "door",
            "open",
            "negative",
            "must",
            ComplexProgram::UNCONDITIONAL,
            3,
        );
        assert!(modal.declared_contradictions().is_empty());
    }


}
