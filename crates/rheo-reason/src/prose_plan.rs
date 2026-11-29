//! A plan is a sequence of events, read over the same effect vocabulary the
//! code laws use. A visit is one effect — the traveller, the place, what the
//! visit is for, and its span — and the order the plan declares is a `before`
//! edge, data rather than an inference from adjacency.
//!
//! The simplification is the optimizer's move in prose: two visits to one place
//! merge into one when nothing between them depends on either purchase. The
//! dependency test is declared, not guessed: a step that mentions an item of
//! either visit blocks the merge, and the plan refuses with the blocking step.

use crate::spec::{Effect, Span, Spec};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The place travelled to.
    pub place: String,
    /// What the visit is for; empty for a plain trip.
    pub items: Vec<String>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The plan as effects: one `visit` per step, then one `before` edge per
    /// declared order. This is the whole representation; `Step` is a view.
    pub spec: Spec,
    /// The words that were read, for the claim.
    pub source: String,
}

impl Plan {
    /// Build a plan from its visits. The order is declared: each visit sits
    /// before the next, and the edge says so.
    pub fn from_steps(steps: &[Step], source: &str) -> Plan {
        let mut effects = Vec::new();
        for (index, step) in steps.iter().enumerate() {
            effects.push(Effect {
                kind: "visit",
                subject: format!("visit {index}"),
                relation: step.place.clone(),
                object: step.items.join(", "),
                span: step.span.clone(),
            });
        }
        for index in 1..steps.len() {
            effects.push(Effect {
                kind: "before",
                subject: format!("visit {}", index - 1),
                relation: "before".to_string(),
                object: format!("visit {index}"),
                span: steps[index].span.clone(),
            });
        }
        Plan {
            spec: Spec {
                claim: source.trim().to_string(),
                effects,
            },
            source: source.to_string(),
        }
    }

    /// The visits, in declared order, read back from the effects.
    pub fn steps(&self) -> Vec<Step> {
        self.spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "visit")
            .map(|effect| Step {
                place: effect.relation.clone(),
                items: effect
                    .object
                    .split(", ")
                    .map(str::trim)
                    .filter(|item| !item.is_empty())
                    .map(str::to_string)
                    .collect(),
                span: effect.span.clone(),
            })
            .collect()
    }
}

/// One rewrite that was applied, or one that was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rewrite {
    pub applied: bool,
    pub reason: String,
}

const TRAVEL: &[&str] = &[
    "i am going",
    "i go",
    "go",
    "going",
    "walk",
    "drive",
    "head",
    "return",
];

const PURPOSE: &[&str] = &[" to buy ", " to get ", " to pick up ", " for "];

/// Read a plan. The grammar is declared: travel steps and their purposes,
/// separated by commas or `and then`. Anything else refuses by name.
pub fn parse(source: &str) -> Result<Plan, String> {
    let text = source.trim().trim_end_matches('.');
    let mut steps = Vec::new();
    for (line, clause) in clauses(text).into_iter().enumerate() {
        let span = Span {
            source: source.to_string(),
            line: line + 1,
        };
        let lower = clause.to_lowercase();
        let rest = TRAVEL
            .iter()
            .find_map(|cue| lower.strip_prefix(cue))
            .ok_or_else(|| format!("`{clause}` is not a travel step"))?;
        let rest = rest.trim_start();
        // `go home`, `go to the shop`, `go back to the shop`.
        let rest = rest.strip_prefix("back ").unwrap_or(rest);
        let rest = rest.strip_prefix("to ").unwrap_or(rest);
        let rest = rest.strip_prefix("the ").unwrap_or(rest);
        let (place, purpose) = match PURPOSE
            .iter()
            .find_map(|cue| rest.find(cue).map(|at| (at, *cue)))
        {
            Some((at, cue)) => (rest[..at].trim(), Some(rest[at + cue.len()..].trim())),
            None => (rest.trim(), None),
        };
        if place.is_empty() {
            return Err(format!("`{clause}` names no place"));
        }
        let items = purpose
            .map(|purpose| {
                purpose
                    .split(" and ")
                    .flat_map(|item| item.split(", "))
                    .map(|item| item.trim().to_string())
                    .filter(|item| !item.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        steps.push(Step {
            place: place.to_string(),
            items,
            span,
        });
    }
    if steps.is_empty() {
        return Err("a plan needs at least one step".to_string());
    }
    Ok(Plan::from_steps(&steps, source))
}
/// Split on the plan's separators: `, and then`, `and then`, `, then`, `,`.
fn clauses(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text.trim();
    for separator in [", and then ", " and then ", ", then ", ", "] {
        if rest.contains(separator) {
            out.extend(rest.split(separator).map(|part| part.trim().to_string()));
            return out.into_iter().filter(|part| !part.is_empty()).collect();
        }
    }
    out.push(rest.to_string());
    out
}

/// Merge two visits to one place when nothing between them depends on either.
/// The separating travel moves after the merged visit: a round trip becomes one.
pub fn simplify(plan: &Plan) -> (Plan, Vec<Rewrite>) {
    let mut steps = plan.steps();
    let mut rewrites = Vec::new();
    let mut i = 0;
    while i < steps.len() {
        let mut merged = false;
        for j in (i + 2)..steps.len() {
            if steps[i].place != steps[j].place
                || steps[i].items.is_empty()
                || steps[j].items.is_empty()
            {
                continue;
            }
            let between = &steps[i + 1..j];
            match blocker(between, &steps[i].items, &steps[j].items) {
                Some(reason) => rewrites.push(Rewrite {
                    applied: false,
                    reason,
                }),
                None => {
                    let moved = steps[j].items.clone();
                    steps[i].items.extend(moved);
                    // The travel that separated the visits now follows the
                    // merged one; the second visit is gone.
                    let travel: Vec<Step> = steps.drain(i + 1..j).collect();
                    steps.remove(i + 1);
                    steps.extend(travel);
                    rewrites.push(Rewrite {
                        applied: true,
                        reason: format!(
                            "two visits to `{}` merge; the trip between them moves after",
                            steps[i].place
                        ),
                    });
                    merged = true;
                    break;
                }
            }
        }
        if !merged {
            i += 1;
        }
    }
    (Plan::from_steps(&steps, &plan.source), rewrites)
}

/// What blocks a merge: a separating step that is not a plain trip, or one that
/// mentions an item either visit brings. The reason names the step.
fn blocker(between: &[Step], first: &[String], second: &[String]) -> Option<String> {
    if between.len() > 1 {
        return Some(format!(
            "{} steps between the visits; the merge needs one trip",
            between.len()
        ));
    }
    for step in between {
        if !step.items.is_empty() {
            return Some(format!(
                "`{}` uses the visit; the trips cannot be one",
                step.place
            ));
        }
        for item in first.iter().chain(second) {
            if step.place.to_lowercase().contains(&item.to_lowercase()) {
                return Some(format!(
                    "`{}` depends on `{item}`; the merge would lose it",
                    step.place
                ));
            }
        }
    }
    None
}

/// The plan as one sentence: `go to P to buy a and b, then go to Q`.
pub fn render(plan: &Plan) -> String {
    let parts: Vec<String> = plan
        .steps()
        .iter()
        .map(|step| {
            if step.items.is_empty() {
                format!("go to {}", step.place)
            } else {
                format!("go to {} to get {}", step.place, step.items.join(" and "))
            }
        })
        .collect();
    parts.join(", then ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_trip_to_one_place_is_one_visit() {
        let plan = parse(
            "I am going to the grocery store to buy apples, and then go home, and then go back to the grocery store to buy lemons",
        )
        .expect("plan");
        let (simple, rewrites) = simplify(&plan);
        assert_eq!(
            render(&simple),
            "go to grocery store to get apples and lemons, then go to home"
        );
        assert!(rewrites.iter().all(|rewrite| rewrite.applied));
    }

    #[test]
    fn a_trip_that_supplies_the_visit_blocks_the_merge() {
        let plan = parse(
            "I am going to the store to buy apples, and then go home, and then go back to the store to buy lemons",
        )
        .expect("plan");
        // Home is a plain trip in this plan, so the merge is allowed; a trip
        // that names an item is the blocker.
        let (_, rewrites) = simplify(&plan);
        assert!(rewrites.iter().all(|rewrite| rewrite.applied));

        let blocked = parse(
            "I am going to the store to buy apples, and then go to the fridge for apples, and then go back to the store to buy lemons",
        )
        .expect("plan");
        let (simple, rewrites) = simplify(&blocked);
        assert!(rewrites.iter().any(|rewrite| !rewrite.applied));
        assert_eq!(simple.steps().len(), 3);
    }

    #[test]
    fn different_places_do_not_merge() {
        let plan =
            parse("I am going to the store to buy apples, and then go to the market to buy lemons")
                .expect("plan");
        let (simple, _) = simplify(&plan);
        assert_eq!(simple.steps().len(), 2);
    }

    #[test]
    fn a_plan_is_an_effect_sequence_with_declared_before_edges() {
        let plan = parse("I am going to the store to buy apples, and then go home").expect("plan");
        let kinds: Vec<&str> = plan.spec.effects.iter().map(|effect| effect.kind).collect();
        assert_eq!(kinds, ["visit", "visit", "before"]);
        assert_eq!(plan.spec.effects[0].relation, "store");
        assert_eq!(plan.spec.effects[0].object, "apples");
        assert_eq!(plan.spec.effects[2].relation, "before");
        assert_eq!(plan.spec.effects[2].subject, "visit 0");
        assert_eq!(plan.spec.effects[2].object, "visit 1");
    }

    #[test]
    fn the_effects_read_back_to_the_same_visits() {
        let source = "I am going to the shop to buy milk and eggs, and then go home";
        let plan = parse(source).expect("plan");
        assert_eq!(Plan::from_steps(&plan.steps(), source), plan);
    }

    #[test]
    fn a_step_outside_the_grammar_refuses() {
        assert!(parse("the weather is fine").is_err());
    }
}
