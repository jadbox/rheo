//! One evidence ledger and one proof checker.
//!
//! A ledger is a claim, a topological list of rule steps, and the observations
//! those steps cite. There is no application kind: the claim predicate and the
//! rule names say what the proof means. Observations are open source
//! descriptors; a rule pack supplies the semantics and fails closed on an
//! unknown rule.

use crate::canonical::GroundAtom;
use crate::complex::Tier;
use crate::syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

/// An external fact cited by a proof: a gloss, frame, code action, diagnostic,
/// process result, or anything else a rule pack knows how to resolve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub id: String,
    /// Open source scheme, e.g. `process`, `oewn`, `verbnet`, `lsp`.
    pub scheme: String,
    pub subject: String,
    pub span: Option<Span>,
    pub digest: Option<String>,
    pub tier: Tier,
    /// Opaque to the core; the source scheme decides the encoding.
    pub payload: Option<String>,
}

/// The proof a repair carries beyond its green run.
///
/// The first live test is the **revert** seed: the frozen repro must be red
/// before the edit, and red again when the edit is undone. That proves the test
/// observes the changed body, not merely that a failure existed. A later seed
/// may mutate the changed operation; the record has the same shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Witness {
    LiveTest {
        red_before: bool,
        red_digest: String,
        mutant_killed: bool,
        mutant_digest: String,
    },
    /// The repair has no reversible edit (a command candidate), or the test
    /// did not kill the seed. The reason is reported, never hidden.
    Unknown { reason: String },
}

impl Witness {
    /// The observation payload the receipt reads.
    pub fn payload(&self) -> String {
        match self {
            Witness::LiveTest {
                red_before,
                mutant_killed,
                ..
            } => format!("red_before={red_before};mutant_killed={mutant_killed}"),
            Witness::Unknown { reason } => format!("unknown: {reason}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub rule: String,
    pub premises: Vec<usize>,
    pub conclusion: GroundAtom,
    pub observations: Vec<String>,
    pub payload: Option<String>,
    pub tier: Tier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ledger {
    /// Rule-pack semantics this proof is written against, e.g. `repair/v1`.
    pub semantics: String,
    pub claim: GroundAtom,
    pub root: usize,
    pub steps: Vec<Step>,
    pub observations: Vec<Observation>,
}

/// A rule verifier supplied by a domain pack. The core never branches on the
/// application; it dispatches on the rule name and fails closed if absent.
pub trait RuleVerifier: Send + Sync {
    fn rule(&self) -> &str;
    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String>;
}

#[derive(Default)]
pub struct RulePack {
    id: String,
    rules: BTreeMap<String, Box<dyn RuleVerifier>>,
    schemes: BTreeSet<String>,
}

impl RulePack {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            rules: BTreeMap::new(),
            schemes: BTreeSet::new(),
        }
    }

    pub fn allow_scheme(&mut self, scheme: impl Into<String>) {
        self.schemes.insert(scheme.into());
    }

    pub fn add(&mut self, verifier: impl RuleVerifier + 'static) -> Result<(), String> {
        let rule = verifier.rule().to_string();
        if self
            .rules
            .insert(rule.clone(), Box::new(verifier))
            .is_some()
        {
            return Err(format!("duplicate rule `{rule}`"));
        }
        Ok(())
    }

    pub fn verify(&self, ledger: &Ledger) -> Result<(), String> {
        if ledger.semantics != self.id {
            return Err(format!(
                "semantics `{}` does not match rule pack `{}`",
                ledger.semantics, self.id
            ));
        }
        if ledger.steps.is_empty() {
            return Err("empty ledger".to_string());
        }
        if ledger.root >= ledger.steps.len() {
            return Err(format!("root {} is out of range", ledger.root));
        }
        if ledger.steps[ledger.root].conclusion != ledger.claim {
            return Err(format!(
                "root conclusion `{}` does not match claim `{}`",
                ledger.steps[ledger.root].conclusion.key(),
                ledger.claim.key()
            ));
        }

        let mut observations = BTreeSet::new();
        for observation in &ledger.observations {
            if !observations.insert(observation.id.as_str()) {
                return Err(format!("duplicate observation `{}`", observation.id));
            }
        }
        for observation in &ledger.observations {
            if !self.schemes.contains(&observation.scheme) {
                return Err(format!("unknown source scheme `{}`", observation.scheme));
            }
        }
        let mut cited = BTreeSet::new();

        for (index, step) in ledger.steps.iter().enumerate() {
            for premise in &step.premises {
                if *premise >= index {
                    return Err(format!(
                        "step {index} `{}` has a non-earlier premise {premise}",
                        step.rule
                    ));
                }
            }
            for observation in &step.observations {
                if !observations.contains(observation.as_str()) {
                    return Err(format!(
                        "step {index} cites missing observation `{observation}`"
                    ));
                }
                cited.insert(observation.as_str());
            }
            let Some(verifier) = self.rules.get(&step.rule) else {
                return Err(format!("unknown rule `{}`", step.rule));
            };
            verifier
                .verify(step, ledger)
                .map_err(|error| format!("step {index} `{}`: {error}", step.rule))?;
        }

        if let Some(unused) = observations.iter().find(|id| !cited.contains(*id)) {
            return Err(format!("unused observation `{unused}`"));
        }

        let mut reachable = BTreeSet::new();
        let mut stack = vec![ledger.root];
        while let Some(index) = stack.pop() {
            if reachable.insert(index) {
                stack.extend(ledger.steps[index].premises.iter().copied());
            }
        }
        if let Some(unreachable) = (0..ledger.steps.len()).find(|index| !reachable.contains(index))
        {
            return Err(format!("step {unreachable} is unreachable from the root"));
        }
        Ok(())
    }
}

/// A small helper used by rule packs.
pub fn observation<'a>(ledger: &'a Ledger, id: &str) -> Result<&'a Observation, String> {
    ledger
        .observations
        .iter()
        .find(|observation| observation.id == id)
        .ok_or_else(|| format!("missing observation `{id}`"))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    struct FactRule;

    impl RuleVerifier for FactRule {
        fn rule(&self) -> &str {
            "fact"
        }

        fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
            if step.conclusion.pred != "fact" {
                return Err("fact rule needs a fact conclusion".to_string());
            }
            observation(ledger, &step.observations[0])?;
            Ok(())
        }
    }

    fn ledger() -> Ledger {
        let observation = Observation {
            id: "o1".to_string(),
            scheme: "test".to_string(),
            subject: "source".to_string(),
            span: Some(Span::new("test:1")),
            digest: Some("abc".to_string()),
            tier: Tier::Observed,
            payload: None,
        };
        let step = Step {
            rule: "fact".to_string(),
            premises: Vec::new(),
            conclusion: GroundAtom::new("fact", vec!["a".to_string()]),
            observations: vec!["o1".to_string()],
            payload: None,
            tier: Tier::Inferred,
        };
        Ledger {
            semantics: "test/v1".to_string(),
            claim: step.conclusion.clone(),
            root: 0,
            steps: vec![step],
            observations: vec![observation],
        }
    }

    #[test]
    fn a_valid_ledger_passes() {
        let mut pack = RulePack::new("test/v1");
        pack.allow_scheme("test");
        pack.add(FactRule).expect("rule");
        pack.verify(&ledger()).expect("ledger");
    }

    struct FasterRule;

    impl RuleVerifier for FasterRule {
        fn rule(&self) -> &str {
            "faster"
        }

        fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
            observation(ledger, &step.observations[0])?;
            let payload = step.payload.as_deref().unwrap_or_default();
            let pair = |key: &str| {
                payload
                    .split(',')
                    .find_map(|part| part.strip_prefix(key))
                    .and_then(|value| value.parse::<u64>().ok())
            };
            let candidate = pair("candidate=").ok_or("missing candidate")?;
            let baseline = pair("baseline=").ok_or("missing baseline")?;
            if candidate < baseline {
                Ok(())
            } else {
                Err("candidate is not faster".to_string())
            }
        }
    }

    #[test]
    fn one_schema_checks_language_and_optimization() {
        let mut language = RulePack::new("test/v1");
        language.allow_scheme("test");
        language.add(FactRule).expect("language rule");
        let language_ledger = ledger();
        language.verify(&language_ledger).expect("language ledger");

        let bench = Observation {
            id: "bench".to_string(),
            scheme: "bench".to_string(),
            subject: "candidate".to_string(),
            span: Some(Span::new("bench:1")),
            digest: Some("def".to_string()),
            tier: Tier::Observed,
            payload: None,
        };
        let step = Step {
            rule: "faster".to_string(),
            premises: Vec::new(),
            conclusion: GroundAtom::new("faster", vec!["candidate".to_string()]),
            observations: vec!["bench".to_string()],
            payload: Some("candidate=90,baseline=100".to_string()),
            tier: Tier::Observed,
        };
        let optimization = Ledger {
            semantics: "optimization/v1".to_string(),
            claim: step.conclusion.clone(),
            root: 0,
            steps: vec![step],
            observations: vec![bench],
        };
        let mut pack = RulePack::new("optimization/v1");
        pack.allow_scheme("bench");
        pack.add(FasterRule).expect("optimization rule");
        pack.verify(&optimization).expect("optimization ledger");

        let mut slower = optimization.clone();
        slower.steps[0].payload = Some("candidate=110,baseline=100".to_string());
        assert!(pack.verify(&slower).is_err());
    }

    #[test]
    fn a_tampered_claim_fails() {
        let mut pack = RulePack::new("test/v1");
        pack.allow_scheme("test");
        pack.add(FactRule).expect("rule");
        let mut ledger = ledger();
        ledger.claim = GroundAtom::new("fact", vec!["b".to_string()]);
        assert!(pack.verify(&ledger).is_err());
    }

    #[test]
    fn an_unknown_rule_fails() {
        let mut ledger = ledger();
        ledger.steps[0].rule = "other".to_string();
        let mut pack = RulePack::new("test/v1");
        pack.allow_scheme("test");
        assert!(pack.verify(&ledger).is_err());
    }

    #[test]
    fn an_unused_observation_fails() {
        let mut pack = RulePack::new("test/v1");
        pack.allow_scheme("test");
        pack.add(FactRule).expect("rule");
        let mut ledger = ledger();
        ledger.observations.push(Observation {
            id: "extra".to_string(),
            scheme: "test".to_string(),
            subject: "extra".to_string(),
            span: None,
            digest: None,
            tier: Tier::Observed,
            payload: None,
        });
        assert!(pack.verify(&ledger).is_err());
    }

    #[test]
    fn an_unreachable_step_fails() {
        let mut pack = RulePack::new("test/v1");
        pack.allow_scheme("test");
        pack.add(FactRule).expect("rule");
        let mut ledger = ledger();
        ledger.steps.push(Step {
            rule: "fact".to_string(),
            premises: Vec::new(),
            conclusion: GroundAtom::new("fact", vec!["b".to_string()]),
            observations: vec!["o1".to_string()],
            payload: None,
            tier: Tier::Inferred,
        });
        assert!(pack.verify(&ledger).is_err());
    }

    #[test]
    fn an_unknown_scheme_fails() {
        let mut pack = RulePack::new("test/v1");
        pack.allow_scheme("test");
        pack.add(FactRule).expect("rule");
        let mut ledger = ledger();
        ledger.observations[0].scheme = "nonsense".to_string();
        assert!(pack.verify(&ledger).is_err());
    }

    #[test]
    fn a_semantics_mismatch_fails() {
        let mut pack = RulePack::new("test/v1");
        pack.allow_scheme("test");
        pack.add(FactRule).expect("rule");
        let mut ledger = ledger();
        ledger.semantics = "other/v1".to_string();
        assert!(pack.verify(&ledger).is_err());
    }

    #[test]
    fn a_missing_observation_fails() {
        let mut pack = RulePack::new("test/v1");
        pack.allow_scheme("test");
        pack.add(FactRule).expect("rule");
        let mut ledger = ledger();
        ledger.observations.clear();
        assert!(pack.verify(&ledger).is_err());
    }
}
