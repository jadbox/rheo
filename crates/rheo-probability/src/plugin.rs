//! The `pre` capability: probability and roll prompts before any ledger.

use crate::{Outcome, Probability, answer};
use plugin_api::{Json, Plugin, PluginAnswer, PreContext, PrePlugin};

/// Exact probability and seeded rolls. Registered before `calc`: a dice or coin
/// prompt is not arithmetic, and `roll 2d6` is not an action.
pub struct ProbabilityPlugin;

impl Plugin for ProbabilityPlugin {
    fn name(&self) -> &'static str {
        "probability"
    }
}

impl PrePlugin for ProbabilityPlugin {
    type Answer = PluginAnswer;

    fn resolve_pre(&self, ctx: &PreContext<'_>) -> Option<PluginAnswer> {
        respond(ctx.question)
    }
}

pub fn respond(question: &str) -> Option<PluginAnswer> {
    match answer(question) {
        Outcome::NotMine => None,
        Outcome::Probability(probability) => Some(PluginAnswer {
            text: probability.render(),
            json: probability_json(&probability).render(),
            exit: 0,
        }),
        Outcome::Roll(roll) => Some(PluginAnswer {
            text: roll.render(),
            json: roll_json(&roll).render(),
            exit: 0,
        }),
        Outcome::Rolls(rolls) => Some(PluginAnswer {
            text: rolls.render(),
            json: rolls_json(&rolls).render(),
            exit: 0,
        }),
        Outcome::Refused(reason) => Some(PluginAnswer {
            text: format!("refused: {reason}"),
            json: Json::object(vec![
                ("status", Json::string("refused")),
                ("kind", Json::string("probability")),
                ("reason", Json::string(&reason)),
            ])
            .render(),
            exit: 1,
        }),
    }
}

fn probability_json(probability: &Probability) -> Json {
    Json::object(vec![
        ("status", Json::string("answer")),
        ("kind", Json::string("probability")),
        ("method", Json::string("exact enumeration")),
        ("space", Json::string(&probability.space)),
        ("notation", Json::string(&probability.notation)),
        ("event", Json::string(&probability.event)),
        ("favorable", Json::number(probability.favorable)),
        ("total", Json::number(probability.total)),
        ("fraction", Json::string(&probability.fraction)),
        ("decimal", Json::string(&probability.decimal)),
        ("percent", Json::string(&probability.percent)),
        ("proof", Json::string(&probability.proof)),
        (
            "examples",
            Json::array(probability.examples.iter().map(Json::string).collect()),
        ),
    ])
}

fn roll_json(roll: &crate::roll::Roll) -> Json {
    let (event, matched) = roll
        .event
        .as_ref()
        .map_or((Json::Null, Json::Null), |(label, hit)| {
            (Json::string(label), Json::bool(*hit))
        });
    Json::object(vec![
        ("status", Json::string("answer")),
        ("kind", Json::string("roll")),
        ("tier", Json::string("sample")),
        ("space", Json::string(roll.space.describe())),
        ("notation", Json::string(roll.notation())),
        (
            "faces",
            Json::array(roll.faces.iter().map(|face| Json::number(*face)).collect()),
        ),
        ("total", Json::number(roll.total())),
        ("seed", Json::number(roll.seed)),
        ("explicit_seed", Json::bool(roll.explicit_seed)),
        ("event", event),
        ("matched", matched),
        (
            "note",
            Json::string("a roll is a sample, not an observation"),
        ),
    ])
}

fn rolls_json(rolls: &crate::roll::Rolls) -> Json {
    let (event, matched) =
        rolls
            .event
            .as_ref()
            .map_or((Json::Null, Json::Null), |(label, hits)| {
                (
                    Json::string(label),
                    Json::array(hits.iter().map(|hit| Json::bool(*hit)).collect()),
                )
            });
    Json::object(vec![
        ("status", Json::string("answer")),
        ("kind", Json::string("roll")),
        ("tier", Json::string("sample")),
        ("space", Json::string(rolls.space.describe())),
        ("notation", Json::string(rolls.notation())),
        ("count", Json::number(rolls.faces.len())),
        (
            "faces",
            Json::array(
                rolls
                    .faces
                    .iter()
                    .map(|faces| {
                        Json::array(faces.iter().map(|face| Json::number(*face)).collect())
                    })
                    .collect(),
            ),
        ),
        (
            "totals",
            Json::array(
                rolls
                    .totals()
                    .iter()
                    .map(|total| Json::number(*total))
                    .collect(),
            ),
        ),
        ("seed", Json::number(rolls.seed)),
        ("explicit_seed", Json::bool(rolls.explicit_seed)),
        ("event", event),
        ("matched", matched),
        (
            "note",
            Json::string("a roll is a sample, not an observation"),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plugin_names_itself_and_answers_a_probability() {
        assert_eq!(ProbabilityPlugin.name(), "probability");
        let answer = respond("What is the chance a six sided die rolls a 1 or 2?").unwrap();
        assert_eq!(answer.exit, 0);
        assert!(answer.text.contains("1/3"), "{}", answer.text);
        assert!(answer.json.contains("\"kind\":\"probability\""));
    }

    #[test]
    fn an_unrelated_prompt_is_not_claimed() {
        assert!(respond("Who wrote this chapter?").is_none());
    }
}
