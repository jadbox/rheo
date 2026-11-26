//! Riddle rule pack for the shared evidence ledger.
//!
//! The core ledger knows only claim, steps, and observations. This pack names
//! the riddle rules and verifies their shape. The plan itself is still verified
//! by `rheo_reason::plan`; the ledger is the shared evidence record.

use crate::planner::{Item, Rendered};
use rheo_reason::canonical::GroundAtom;
use rheo_reason::complex::Tier;
use rheo_reason::evidence::{observation, Ledger, Observation, RulePack, RuleVerifier, Step};
use rheo_reason::plan::Plan;
use rheo_reason::syntax::Span;

pub fn check(item: &Item, rendered: &Rendered, plan: &Plan) -> Result<Ledger, String> {
    let ledger = build(item, rendered, plan);
    pack()?.verify(&ledger)?;
    Ok(ledger)
}

pub fn pack() -> Result<RulePack, String> {
    let mut pack = RulePack::new("riddle/v1");
    pack.allow_scheme("oewn");
    pack.allow_scheme("verbnet");
    pack.allow_scheme("plan");
    pack.add(PlanStep)?;
    pack.add(PlanComplete)?;
    Ok(pack)
}

pub fn build(item: &Item, rendered: &Rendered, plan: &Plan) -> Ledger {
    let mut observations = Vec::new();
    let mut steps = Vec::new();
    let mut warrants = Vec::new();

    if let Some(capability) = &rendered.info.capability {
        let span = item
            .spans
            .as_ref()
            .map(|spans| Span::new(format!("text:{}-{}", spans.kind.0, spans.kind.1)));
        observations.push(Observation {
            id: "capability".to_string(),
            scheme: "oewn".to_string(),
            subject: capability.sense.clone(),
            span: span.clone(),
            digest: None,
            tier: Tier::Observed,
            payload: Some(capability.gloss.clone()),
        });
        warrants.push("capability".to_string());
        if let Some(effect) = capability.effect {
            if let Some(frame) = effect.frame() {
                observations.push(Observation {
                    id: "frame".to_string(),
                    scheme: "verbnet".to_string(),
                    subject: format!("{}#{}", frame.class, frame.primary),
                    span: None,
                    digest: None,
                    tier: Tier::Observed,
                    payload: Some(effect.axiom().to_string()),
                });
                warrants.push("frame".to_string());
            }
        }
    }
    if let Some(vehicle) = &rendered.info.vehicle {
        observations.push(Observation {
            id: "vehicle".to_string(),
            scheme: "oewn".to_string(),
            subject: vehicle.clone(),
            span: None,
            digest: None,
            tier: Tier::Observed,
            payload: None,
        });
        warrants.push("vehicle".to_string());
    }

    for (index, step) in plan.steps.iter().enumerate() {
        let id = format!("plan-{index}");
        observations.push(Observation {
            id: id.clone(),
            scheme: "plan".to_string(),
            subject: step.action.clone(),
            span: Some(Span::new(step.span.clone())),
            digest: None,
            tier: Tier::Inferred,
            payload: Some(step.command.clone()),
        });
        steps.push(Step {
            rule: "plan_step".to_string(),
            premises: if index == 0 {
                Vec::new()
            } else {
                vec![index - 1]
            },
            conclusion: GroundAtom::new("does", vec![step.action.clone()]),
            observations: vec![id],
            payload: Some(step.command.clone()),
            tier: Tier::Inferred,
        });
    }

    let premises = (0..steps.len()).collect();
    let claim = GroundAtom::new("reaches", vec![rendered.goal.clone()]);
    steps.push(Step {
        rule: "plan_complete".to_string(),
        premises,
        conclusion: claim.clone(),
        observations: warrants,
        payload: None,
        tier: Tier::Inferred,
    });
    let root = steps.len() - 1;
    Ledger {
        semantics: "riddle/v1".to_string(),
        claim,
        root,
        steps,
        observations,
    }
}

struct PlanStep;

impl RuleVerifier for PlanStep {
    fn rule(&self) -> &str {
        "plan_step"
    }

    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
        if step.conclusion.pred != "does" || step.conclusion.args.len() != 1 {
            return Err("plan_step needs does(action)".to_string());
        }
        if step.tier != Tier::Inferred {
            return Err("plan_step must be inferred".to_string());
        }
        if step.payload.as_deref().unwrap_or("").is_empty() {
            return Err("plan_step needs a command".to_string());
        }
        let observation = observation(ledger, &step.observations[0])?;
        if observation.scheme != "plan" {
            return Err("plan_step needs a plan observation".to_string());
        }
        Ok(())
    }
}

struct PlanComplete;

impl RuleVerifier for PlanComplete {
    fn rule(&self) -> &str {
        "plan_complete"
    }

    fn verify(&self, step: &Step, ledger: &Ledger) -> Result<(), String> {
        if step.conclusion.pred != "reaches" || step.conclusion.args.len() != 1 {
            return Err("plan_complete needs reaches(goal)".to_string());
        }
        if step.premises.is_empty() {
            return Err("plan_complete needs at least one step".to_string());
        }
        for premise in &step.premises {
            if ledger.steps[*premise].rule != "plan_step" {
                return Err("plan_complete premise is not a plan_step".to_string());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::{Info, Rendered, Scenario};
    use rheo_reason::plan::PlanStep;

    fn item() -> Item {
        Item {
            id: "r1".to_string(),
            text: "use a broom".to_string(),
            scenario: Scenario::Tool {
                kind: "broom".to_string(),
                task: "sweep".to_string(),
                place: "here".to_string(),
                liquid: false,
            },
            options: vec!["broom".to_string()],
            answer: "broom".to_string(),
            spans: None,
            context: Vec::new(),
        }
    }

    fn rendered() -> Rendered {
        Rendered {
            catalog: String::new(),
            info: Info {
                capability: None,
                vehicle: None,
            },
            goal: "target".to_string(),
        }
    }

    fn plan() -> Plan {
        Plan {
            goal: "target".to_string(),
            steps: vec![PlanStep {
                action: "sweep".to_string(),
                command: "sweep --now".to_string(),
                requires: Vec::new(),
                creates: Vec::new(),
                deletes: Vec::new(),
                span: "text:0-4".to_string(),
            }],
        }
    }

    #[test]
    fn pack_verifies_a_built_ledger() {
        let pack = pack().expect("pack");
        let ledger = build(&item(), &rendered(), &plan());
        assert_eq!(ledger.semantics, "riddle/v1");
        assert_eq!(ledger.claim.pred, "reaches");
        assert!(pack.verify(&ledger).is_ok());
    }

    #[test]
    fn check_builds_and_verifies_the_plan() {
        let ledger = check(&item(), &rendered(), &plan()).expect("check");
        assert_eq!(ledger.steps.len(), 2);
        assert_eq!(ledger.root, 1);
    }
}
