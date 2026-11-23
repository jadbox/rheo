//! Exact query projection shared by the CLI and the service.

use crate::Host;
use rheo_reason::json::Json;
use rheo_reason::{Answer, GroundAtom, Knowledge, evaluate, ground, parse_atom, parse_program};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct QueryAnswer {
    pub json: Json,
    pub exit: u8,
}

/// Evaluate a `.rhl` program and answer one ground query.
pub fn query(
    program: &str,
    query: &str,
    as_of: Option<&str>,
    proof: bool,
) -> Result<QueryAnswer, String> {
    let program = parse_program(program).map_err(|error| error.to_string())?;
    let as_of = match as_of {
        Some(source) => Some(
            program
                .span_order(source)
                .ok_or_else(|| format!("unknown span `{source}`"))?,
        ),
        None => None,
    };
    let knowledge = evaluate(&program).map_err(|error| error.to_string())?;
    let atom = parse_atom(query).map_err(|error| error.to_string())?;
    let grounded =
        ground(&atom, &BTreeMap::new()).ok_or_else(|| "query must be ground".to_string())?;
    Ok(answer(&knowledge, &grounded, as_of, proof))
}

/// Project one answer from an already-evaluated closure.
pub fn answer(
    knowledge: &Knowledge,
    query: &GroundAtom,
    as_of: Option<usize>,
    proof: bool,
) -> QueryAnswer {
    let as_of = as_of.unwrap_or(usize::MAX);
    match knowledge.answer_at(query, as_of) {
        Answer::Proven { tier, root } => {
            let mut fields = vec![
                ("query", Json::string(query.key())),
                ("status", Json::string("proven")),
                ("tier", Json::string(tier.label())),
                ("root", Json::number(root)),
            ];
            if proof {
                fields.push(("proof", Json::string(knowledge.proofs.render(root))));
            }
            QueryAnswer {
                json: Json::object(fields),
                exit: 0,
            }
        }
        Answer::Unknown { missing } => QueryAnswer {
            json: Json::object(vec![
                ("query", Json::string(query.key())),
                ("status", Json::string("unknown")),
                ("missing", Json::string(missing.key())),
            ]),
            exit: 1,
        },
        Answer::Contradiction { positive, negative } => {
            let mut fields = vec![
                ("query", Json::string(query.key())),
                ("status", Json::string("contradiction")),
                ("positive", Json::number(positive)),
                ("negative", Json::number(negative)),
            ];
            if proof {
                fields.push((
                    "positive_proof",
                    Json::string(knowledge.proofs.render(positive)),
                ));
                fields.push((
                    "negative_proof",
                    Json::string(knowledge.proofs.render(negative)),
                ));
            }
            QueryAnswer {
                json: Json::object(fields),
                exit: 2,
            }
        }
    }
}

impl Host {
    pub fn query(
        &self,
        program: &str,
        query: &str,
        as_of: Option<&str>,
        proof: bool,
    ) -> Result<QueryAnswer, String> {
        crate::query::query(program, query, as_of, proof)
    }
}
