//! Exact query projection shared by the CLI and the service.

use crate::Host;
use rheo_reason::json::Json;
use rheo_reason::{
    Answer, Atom, GroundAtom, Knowledge, Program, evaluate, ground, parse_atom, parse_program,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub struct QueryAnswer {
    pub json: Json,
    pub exit: u8,
}

/// One parsed and evaluated program. The CLI uses it for multiple queries and
/// statistics; the service uses the one-shot `Host::query` convenience.
pub struct QuerySession {
    program: Program,
    knowledge: Knowledge,
}

impl QuerySession {
    pub fn program(&self) -> &Program {
        &self.program
    }

    pub fn knowledge(&self) -> &Knowledge {
        &self.knowledge
    }

    pub fn queries(&self) -> &[Atom] {
        &self.program.queries
    }

    pub fn span_order(&self, source: &str) -> Option<usize> {
        self.program.span_order(source)
    }

    pub fn answer(&self, query: &GroundAtom, as_of: Option<usize>, proof: bool) -> QueryAnswer {
        answer(&self.knowledge, query, as_of, proof)
    }
}

/// Parse and evaluate a labeled program.
pub fn load(source: &str, label: &str) -> Result<QuerySession, String> {
    let program = parse_program(source).map_err(|error| format!("{label}: {error}"))?;
    let knowledge = evaluate(&program).map_err(|error| format!("{label}: {error}"))?;
    Ok(QuerySession { program, knowledge })
}

impl Host {
    pub fn load(&self, source: &str, label: &str) -> Result<QuerySession, String> {
        load(source, label)
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str =
        "sort thing.\npred parent(thing).\nfact @src(\"p1\") parent(a).\nquery parent(a).\n";

    #[test]
    fn a_program_loads_and_answers_a_ground_query() {
        let session = load(PROGRAM, "probe.rhl").expect("load");
        assert_eq!(session.program().queries.len(), 1);
        assert_eq!(session.queries().len(), 1);
        assert!(session.knowledge().complex.contradictions().is_empty());
        assert_eq!(session.span_order("p1"), Some(0));
        assert_eq!(session.span_order("absent"), None);
        let atom = parse_atom("parent(a)").expect("atom");
        let ground_atom = ground(&atom, &BTreeMap::new()).expect("ground");
        let proven = session.answer(&ground_atom, None, true);
        assert_eq!(proven.exit, 0);
        let rendered = proven.json.render();
        assert!(rendered.contains("\"status\":\"proven\""), "{rendered}");

        let missing = session.answer(
            &GroundAtom::new("parent", vec!["b".to_string()]),
            None,
            false,
        );
        assert_eq!(missing.exit, 1);
        let rendered = missing.json.render();
        assert!(rendered.contains("\"status\":\"unknown\""), "{rendered}");
    }

    #[test]
    fn the_one_shot_query_and_host_wrapper_agree() {
        let proven = query(PROGRAM, "parent(a)", None, false).expect("query");
        assert_eq!(proven.exit, 0);
        let as_of = query(PROGRAM, "parent(a)", Some("p1"), false).expect("as of");
        assert_eq!(as_of.exit, 0);
        assert!(query(PROGRAM, "parent(a)", Some("absent"), false).is_err());
        assert!(query(PROGRAM, "parent(?x)", None, false).is_err());
        assert!(query(PROGRAM, "parent(a)", None, false).is_ok());

        let root = std::env::temp_dir().join(format!("rheo-host-query-{}", std::process::id()));
        let host = crate::Host::new(crate::HostOptions {
            root,
            cache_dir: std::env::temp_dir().join("cache"),
            pdf_script: std::path::PathBuf::from("pdf.sh"),
            library: false,
        });
        let session = host.load(PROGRAM, "host.rhl").expect("host load");
        assert_eq!(session.queries().len(), 1);
        let answer = host
            .query(PROGRAM, "parent(a)", None, false)
            .expect("host query");
        assert_eq!(answer.exit, 0);
    }
}
