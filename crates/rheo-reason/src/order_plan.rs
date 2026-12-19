//! Apply a highest connector to a plan as a generated order contract.
//!
//! A connector changes emitted work only when it adds a replayed contract:
//! `apply_connector` emits an `order_contract/2` Horn law and a witness into
//! the plan's learned contributions, so `replay_source` (generated code) and
//! the plan output digest change. A connector whose parents are inactive or
//! already applied is an explicit advisory with equal before/after digests.

use crate::higher_form::HigherForm;
use crate::learned::{LearnedContribution, LearnedReplay, LearnedWitness};
use crate::program_plan::{ProgramPlan, plan_output_digest};
use std::collections::BTreeSet;

use crate::form_spec::{FormCatalog, FormSpec};

/// One active-order application over a normal plan: the plan with emitted
/// contracts, plus causal and advisory connector receipts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderApplication {
    pub baseline_digest: String,
    pub output_digest: String,
    pub applied: Vec<ConnectorApplication>,
    pub advisory: Vec<ConnectorApplication>,
    pub plan: ProgramPlan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectorApplication {
    pub connector: String,
    pub applied: bool,
    pub before_digest: String,
    pub after_digest: String,
    pub witness: String,
    /// The plan with the generated order contract, when `applied` is true.
    pub plan: Option<ProgramPlan>,
}

fn apply_selected(
    current: &mut ProgramPlan,
    connector: &HigherForm,
    applied: &mut Vec<ConnectorApplication>,
    advisory: &mut Vec<ConnectorApplication>,
) -> Result<(), String> {
    let application = apply_connector(current, connector)?;
    if let Some(next) = application.plan.clone() {
        *current = next;
        applied.push(application);
    } else {
        advisory.push(application);
    }
    Ok(())
}

/// Select connectors over the plan's active catalog forms by the order law and
/// apply every causal connector to the plan. The result carries the plan with
/// its emitted `order_contract` contributions; advisory candidates leave it
/// unchanged.
pub fn apply_active_order(
    plan: &ProgramPlan,
    catalog: &FormCatalog,
) -> Result<OrderApplication, String> {
    let baseline_digest = plan_output_digest(plan);
    let mut ids: BTreeSet<String> = plan.participation.active.iter().cloned().collect();
    for matched in crate::form::match_forms(plan) {
        ids.insert(matched.form.name.to_string());
    }
    let active: Vec<FormSpec> = ids
        .iter()
        .filter_map(|id| catalog.find(id).cloned())
        .collect();
    let mut current = plan.clone();
    let mut applied = Vec::new();
    let mut advisory = Vec::new();
    if active.len() >= 2 {
        match crate::order::highest(&active) {
            crate::order::Highest::Found(found) => {
                apply_selected(&mut current, &found.form, &mut applied, &mut advisory)?;
            }
            crate::order::Highest::Frontier(items) => {
                for item in items {
                    apply_selected(&mut current, &item.form, &mut applied, &mut advisory)?;
                }
            }
            crate::order::Highest::Refused(_) => {}
        }
    }
    let output_digest = plan_output_digest(&current);
    Ok(OrderApplication {
        baseline_digest,
        output_digest,
        applied,
        advisory,
        plan: current,
    })
}

/// Apply one highest connector to a plan. The connector must cover active
/// parent forms, be in scope, and the plan must have a matched core form for
/// the contract fact. Any precondition failure is advisory, not a guessed
/// change.
pub fn apply_connector(
    plan: &ProgramPlan,
    connector: &HigherForm,
) -> Result<ConnectorApplication, String> {
    if connector.is_vacuous() || !connector.scope_conflicts.is_empty() {
        return Err(format!("order connector `{}` is unusable", connector.id));
    }
    let before = plan_output_digest(plan);
    let not_applied = |reason: String| ConnectorApplication {
        connector: connector.id.clone(),
        applied: false,
        before_digest: before.clone(),
        after_digest: before.clone(),
        witness: reason,
        plan: None,
    };
    let active_parents: Vec<String> = connector
        .parents
        .keys()
        .filter(|parent| {
            plan.participation
                .active
                .iter()
                .any(|active| active == *parent)
        })
        .cloned()
        .collect();
    if active_parents.is_empty() {
        return Ok(not_applied(
            "no covered parent form is active in the plan".to_string(),
        ));
    }
    if crate::form::highest_form(plan).is_none() {
        return Ok(not_applied(
            "plan has no matched core form for an order contract".to_string(),
        ));
    }
    if let Some(exclude) = connector.scope.excludes.iter().find(|exclude| {
        let token = exclude.trim().to_ascii_lowercase();
        !token.is_empty()
            && (plan
                .participation
                .active
                .iter()
                .any(|form| form.eq_ignore_ascii_case(&token))
                || plan
                    .components
                    .iter()
                    .any(|component| component.obligation.to_ascii_lowercase().contains(&token)))
    }) {
        return Ok(not_applied(format!("connector scope excludes `{exclude}`")));
    }
    if plan
        .learned
        .iter()
        .any(|contribution| contribution.scheme == "order" && contribution.form == connector.id)
    {
        return Ok(not_applied(
            "order contract already emitted for this connector".to_string(),
        ));
    }

    let rule = format!(
        "order_contract(program,{}) :- has_valid_form(program).",
        connector.id
    );
    let derived = format!("order_contract(program,{})", connector.id);
    let sources: Vec<String> = connector
        .parents
        .values()
        .flat_map(|parent| parent.provenance.sources.iter().cloned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .take(4)
        .collect();
    let sources = if sources.is_empty() {
        vec!["order:derived".to_string()]
    } else {
        sources
    };
    let contribution = LearnedContribution {
        scheme: "order".to_string(),
        form: connector.id.clone(),
        obligation: format!(
            "order connector `{}` joins {} covered parent forms",
            connector.id,
            connector.parents.len()
        ),
        sources,
        replay: Some(LearnedReplay {
            rule,
            derived,
            runtime: false,
        }),
        witness: None,
    };
    let mut applied = plan.clone();
    applied.learned.push(contribution);
    let after = plan_output_digest(&applied);
    if after == before {
        return Err(format!(
            "order connector `{}`: application did not change output digest",
            connector.id
        ));
    }
    if let Some(last) = applied.learned.last_mut() {
        last.witness = Some(LearnedWitness {
            scope: "test",
            before: before.clone(),
            after: after.clone(),
        });
    }
    Ok(ConnectorApplication {
        connector: connector.id.clone(),
        applied: true,
        before_digest: before,
        after_digest: after,
        witness: format!(
            "emits order_contract(program,{}) and learned_law_replay test",
            connector.id
        ),
        plan: Some(applied),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::form_spec::{FormBody, FormCatalog, FormScheme, FormSpec, FormTier};
    use crate::higher_form::anti_unify;
    use crate::learned::{LearnedContext, replay_source};
    use crate::order::Highest;
    use crate::program_plan::{plan_fingerprint, plan_program_with_learned};

    #[test]
    fn applying_a_highest_connector_emits_a_replayed_order_contract() {
        let catalog = FormCatalog::from_context(&LearnedContext::default());
        let game = catalog.find("game_loop").expect("game_loop").clone();
        let maze = catalog.find("maze").expect("maze").clone();
        let connector = match crate::order::highest(&[game, maze]) {
            Highest::Found(found) => found.form,
            other => panic!("expected a connector, got {other:?}"),
        };
        let plan = plan_program_with_learned(
            "a 12x12 maze where a player moves with arrow keys and avoids walls",
            &LearnedContext::default(),
        )
        .expect("plan");
        let applied = apply_connector(&plan, &connector).expect("apply");
        assert!(applied.applied, "{}", applied.witness);
        assert_ne!(applied.before_digest, applied.after_digest);
        assert_ne!(applied.before_digest, plan_fingerprint(&plan));
        let applied_plan = applied.plan.expect("applied plan");
        let replay = replay_source(&applied_plan).expect("replay source");
        assert!(replay.contains(&format!("order_contract(program,{})", connector.id)));
        assert_ne!(replay_source(&plan), Some(replay));
        assert!(
            applied_plan
                .learned
                .iter()
                .any(|contribution| contribution.scheme == "order"
                    && contribution.form == connector.id
                    && contribution.is_causal())
        );
        let before = applied.before_digest.clone();
        let again = apply_connector(&applied_plan, &connector).expect("second apply");
        assert!(!again.applied);
        assert_eq!(again.before_digest, again.after_digest);
        assert_eq!(again.before_digest, applied.after_digest);
        assert_ne!(again.before_digest, before);
    }

    #[test]
    fn active_order_applies_connectors_to_a_normal_plan() {
        let learned = LearnedContext::default();
        let plan = plan_program_with_learned(
            "a 20x20 maze with ghosts, pellets, walls, score, and arrows",
            &learned,
        )
        .expect("plan");
        let catalog = FormCatalog::from_context(&learned);
        let application = apply_active_order(&plan, &catalog).expect("active order");
        assert!(
            !application.applied.is_empty(),
            "active forms: {:?}; components: {:?}; advisory: {:?}",
            plan.participation.active,
            plan.components
                .iter()
                .map(|component| component.kind.label())
                .collect::<Vec<_>>(),
            application
                .advisory
                .iter()
                .map(|item| &item.witness)
                .collect::<Vec<_>>()
        );
        assert_ne!(application.baseline_digest, application.output_digest);
        let replay = replay_source(&application.plan).expect("order replay");
        for applied in &application.applied {
            assert!(replay.contains(&format!("order_contract(program,{})", applied.connector)));
        }
    }

    #[test]
    fn a_connector_over_inactive_parents_is_advisory() {
        let plan = plan_program_with_learned(
            "a 12x12 maze where a player moves with arrow keys and avoids walls",
            &LearnedContext::default(),
        )
        .expect("plan");
        let mut left = FormSpec::new(
            "inactive_a",
            FormScheme::Operation,
            FormBody::Kinetic,
            FormTier::Builtin,
        );
        left.effects = vec!["shared".to_string()];
        let mut right = left.clone();
        right.id = "inactive_b".to_string();
        right.obligations = vec!["different".to_string()];
        let connector = anti_unify(&left, &right, "unused_order");
        let result = apply_connector(&plan, &connector).expect("advisory");
        assert!(!result.applied);
        assert_eq!(result.before_digest, result.after_digest);
        assert!(result.plan.is_none());
        assert!(result.witness.contains("active"), "{}", result.witness);
    }
}
