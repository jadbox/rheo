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
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "visit",
                subject: format!("visit {index}"),
                relation: step.place.clone(),
                object: step.items.join(", "),
                span: step.span.clone(),
            });
        }
        for (index, step) in steps.iter().enumerate().skip(1) {
            effects.push(Effect {
                form: String::new(),
                binders: String::new(),
                declaration: String::new(),
                kind: "before",
                subject: format!("visit {}", index - 1),
                // The chain is the reading order. A surface `before` upgrades
                // one edge to a promise the merge may not break.
                relation: "next".to_string(),
                object: format!("visit {index}"),
                span: step.span.clone(),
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

    /// The visits, in declared order, read back from the effects. The order is
    /// the `before` chain, not the order the effects happen to sit in, so the
    /// edge is the fact and a reordered file reads the same plan.
    pub fn steps(&self) -> Vec<Step> {
        let visits: Vec<&Effect> = self
            .spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "visit")
            .collect();
        let mut ordered: Vec<&Effect> = Vec::new();
        let mut current = visits
            .iter()
            .find(|visit| {
                !self
                    .spec
                    .effects
                    .iter()
                    .any(|edge| edge.kind == "before" && edge.object == visit.subject)
            })
            .copied();
        while let Some(visit) = current {
            ordered.push(visit);
            current = self
                .spec
                .effects
                .iter()
                .find(|edge| edge.kind == "before" && edge.subject == visit.subject)
                .and_then(|edge| {
                    visits
                        .iter()
                        .find(|visit| visit.subject == edge.object)
                        .copied()
                });
        }
        // A broken or cyclic chain is not a plan: fall back to the effects'
        // own order rather than invent one.
        if ordered.len() != visits.len() {
            ordered = visits;
        }
        ordered.iter().map(|effect| step_of(effect)).collect()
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
    let clauses = clauses(text);
    let mut declared: Vec<usize> = Vec::new();
    for (line, (clause, before_next)) in clauses.iter().enumerate() {
        if *before_next {
            declared.push(line);
        }
        let clause = clause.as_str();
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
    let mut plan = Plan::from_steps(&steps, source);
    // The surface declared these pairs: upgrade the chain edge to a promise.
    for pair in declared {
        let subject = format!("visit {pair}");
        let object = format!("visit {}", pair + 1);
        if let Some(edge) =
            plan.spec.effects.iter_mut().find(|edge| {
                edge.kind == "before" && edge.subject == subject && edge.object == object
            })
        {
            edge.relation = "before".to_string();
        }
    }
    Ok(plan)
}
/// Split on the plan separators: ", and then", "and then", ", then",
/// " before ", ", ". Each clause carries whether the surface declared that
/// it comes before the next one: `before` names an order the plan must keep.
fn clauses(text: &str) -> Vec<(String, bool)> {
    const SEPARATORS: &[&str] = &[", and then ", " and then ", ", then ", " before ", ", "];
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let found = SEPARATORS
            .iter()
            .filter_map(|separator| rest.find(separator).map(|at| (at, *separator)))
            .min_by_key(|(at, _)| *at);
        let Some((at, separator)) = found else {
            break;
        };
        let clause = rest[..at].trim();
        if !clause.is_empty() {
            out.push((clause.to_string(), separator == " before "));
        }
        rest = rest[at + separator.len()..].trim();
    }
    if !rest.is_empty() {
        out.push((rest.to_string(), false));
    }
    out
}

/// Merge two visits to one place when nothing between them depends on either.
/// The rewrite runs on the effects: the merged visit's object absorbs the
/// second's items, the second visit is removed, and the `before` chain is
/// re-derived from the visits that remain.
pub fn simplify(plan: &Plan) -> (Plan, Vec<Rewrite>) {
    let mut effects = plan.spec.effects.clone();
    let mut rewrites = Vec::new();
    let mut at = 0usize;
    while at < effects.len() {
        if effects[at].kind != "visit" {
            at += 1;
            continue;
        }
        let first = items(&effects[at]);
        let here = effects[at].relation.clone();
        let later: Vec<usize> = (at + 1..effects.len())
            .filter(|index| effects[*index].kind == "visit")
            .collect();
        let mut merged = false;
        for (position, index) in later.iter().enumerate() {
            let second = items(&effects[*index]);
            if effects[*index].relation != here || first.is_empty() || second.is_empty() {
                continue;
            }
            // A declared `before` into the second visit is a promise the
            // merge would break: something must happen first, and the merge
            // would run the visit before it.
            if let Some(edge) = effects.iter().find(|edge| {
                edge.kind == "before"
                    && edge.relation == "before"
                    && edge.object == effects[*index].subject
            }) {
                let before = effects
                    .iter()
                    .find(|visit| visit.kind == "visit" && visit.subject == edge.subject)
                    .map(|visit| visit.relation.clone())
                    .unwrap_or_else(|| edge.subject.clone());
                rewrites.push(Rewrite {
                    applied: false,
                    reason: format!(
                        "`{before}` must come before `{}`; the merge would reorder it",
                        effects[*index].relation
                    ),
                });
                continue;
            }
            let between: Vec<&Effect> = later[..position]
                .iter()
                .map(|index| &effects[*index])
                .collect();
            match blocker(&between, &first, &second) {
                Some(reason) => rewrites.push(Rewrite {
                    applied: false,
                    reason,
                }),
                None => {
                    // The same item bought twice is one item: the surface
                    // does not repeat a purchase, and neither does the merge.
                    let mut moved = first.clone();
                    for item in &second {
                        if !moved
                            .iter()
                            .any(|kept| crate::code_source::mentions(item, kept))
                        {
                            moved.push(item.clone());
                        }
                    }
                    effects[at].object = moved.join(", ");
                    // The travel that separated the visits now follows the
                    // merged one; the second visit is gone.
                    effects.remove(*index);
                    rewrites.push(Rewrite {
                        applied: true,
                        reason: format!(
                            "two visits to `{here}` merge; the trip between them moves after"
                        ),
                    });
                    merged = true;
                    break;
                }
            }
        }
        if !merged {
            at += 1;
        }
    }
    let steps: Vec<Step> = effects
        .iter()
        .filter(|effect| effect.kind == "visit")
        .map(step_of)
        .collect();
    (Plan::from_steps(&steps, &plan.source), rewrites)
}

/// What a visit is for: the object's items.
fn items(effect: &Effect) -> Vec<String> {
    effect
        .object
        .split(", ")
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

/// A visit effect as the view the renderer and the laws read.
fn step_of(effect: &Effect) -> Step {
    Step {
        place: effect.relation.clone(),
        items: items(effect),
        span: effect.span.clone(),
    }
}

/// What blocks a merge: a separating step that is not a plain trip, or one that
/// mentions an item either visit brings. The reason names the step.
fn blocker(between: &[&Effect], first: &[String], second: &[String]) -> Option<String> {
    if between.len() > 1 {
        return Some(format!(
            "{} steps between the visits; the merge needs one trip",
            between.len()
        ));
    }
    for step in between {
        let place = &step.relation;
        // A trip between the visits is harmless unless it brings something a
        // visit names: that is the declared supplies relation, not a guess
        // from the place's spelling. A trip with nothing to bring is a plain
        // trip, and merging past it loses nothing.
        for supplied in items(step) {
            let needed = first
                .iter()
                .chain(second)
                .any(|wanted| crate::code_source::mentions(&supplied, wanted));
            if needed {
                return Some(format!(
                    "`{place}` supplies `{supplied}`; the merge would lose it"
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
    fn a_declared_before_refuses_the_merge_it_would_reorder() {
        // The bank must happen before the second visit; merging runs the visit
        // first, so the promise would be broken.
        let plan = parse(
            "I am going to the store to buy apples, and then go home, and then go to the bank before I go back to the store to buy lemons",
        )
        .expect("plan");
        let (simple, rewrites) = simplify(&plan);
        assert!(
            rewrites
                .iter()
                .any(|rewrite| !rewrite.applied && rewrite.reason.contains("must come before")),
            "{rewrites:?}"
        );
        assert_eq!(simple.steps().len(), 4);
    }

    #[test]
    fn a_middle_trip_that_supplies_nothing_needed_does_not_block() {
        // The garage brings a ladder, and no visit names one: a plain supply
        // is not a dependency, and the merge moves past it.
        let plan = parse(
            "I am going to the store to buy paint, and then go to the garage to get a ladder, and then go back to the store to buy paint",
        )
        .expect("plan");
        let (simple, rewrites) = simplify(&plan);
        assert!(rewrites.iter().all(|rewrite| rewrite.applied));
        assert_eq!(simple.steps().len(), 2);
        assert_eq!(
            render(&simple),
            "go to store to get paint, then go to garage to get a ladder"
        );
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
        assert_eq!(plan.spec.effects[2].relation, "next");
        assert_eq!(plan.spec.effects[2].subject, "visit 0");
        assert_eq!(plan.spec.effects[2].object, "visit 1");
    }

    #[test]
    fn the_before_chain_carries_the_order() {
        let source = "I am going to the shop to buy milk, and then go home";
        let mut plan = parse(source).expect("plan");
        plan.spec.effects.reverse();
        let steps = plan.steps();
        assert_eq!(steps[0].place, "shop");
        assert_eq!(steps[1].place, "home");
    }

    #[test]
    fn a_merge_re_derives_one_edge_per_visit() {
        let plan = parse(
            "I am going to the store to buy apples, and then go home, and then go back to the store to buy lemons",
        )
        .expect("plan");
        let (simple, _) = simplify(&plan);
        let visits = simple
            .spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "visit")
            .count();
        let edges = simple
            .spec
            .effects
            .iter()
            .filter(|effect| effect.kind == "before")
            .count();
        assert_eq!(visits, 2);
        assert_eq!(edges, 1);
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
