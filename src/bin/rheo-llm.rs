//! `rheo-llm` CLI.
//!
//! v0.1:
//!   rheo-llm <file.rhl> -p "sign(bob, treaty)"
//!   rheo-llm <file.rhl> -p "unsigned(treaty)" --as-of ch1:p14
//!   rheo-llm <file.rhl> --stats [--json]
//!   rheo-llm <file.rhl>            # answers the `query` lines
//!   rheo-llm audit <file.rhl> [--json]
//!   rheo-llm branch <file.rhl> --assume "<atom>" [--span <src>] -p "<query>"
//!   rheo-llm retract <file.rhl> --span <src> [-p "<query>"] [--audit] [--json]
//!   rheo-llm rheom <file.rhl> [-o <file.rheom>] [--json]
//!   rheo-llm check <file.rheom> [--json]
//!   rheo-llm plan <file.rhl> --goal <name> [--max-depth <n>]
//!   rheo-llm fold <file.rhl> [--predicate <pred>]
//!
//! Exit codes: 0 proven/valid, 1 unknown, 2 contradiction, 3 error.

use rheo_reason::fold::FoldView;
use rheo_reason::json::Json;
use rheo_reason::plan::Catalog;
use rheo_reason::realize::realize_answer;
use rheo_reason::rheom::{parse_rheom, write_rheom};
use rheo_reason::translator::Lexicon;
use rheo_reason::{
    Answer, BranchDelta, GroundAtom, Knowledge, Term, evaluate, ground, parse_atom, parse_program,
};
use std::collections::BTreeMap;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rheo-llm: {message}");
            ExitCode::from(3)
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("audit") => return audit_command(&args[1..]),
        Some("branch") => return branch_command(&args[1..]),
        Some("retract") => return retract_command(&args[1..]),
        Some("rheom") => return rheom_command(&args[1..]),
        Some("check") => return check_command(&args[1..]),
        Some("fold") => return fold_command(&args[1..]),
        Some("plan") => return plan_command(&args[1..]),
        _ => {}
    }
    if args.is_empty() {
        print_help();
        return Ok(ExitCode::SUCCESS);
    }

    let mut path: Option<String> = None;
    let mut query: Option<String> = None;
    let mut as_of_source: Option<String> = None;
    let mut stats = false;
    let mut json = false;
    let mut proof = false;
    let mut say = false;
    let mut lexicon_path: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--help" | "-h" => {
                print_help();
                return Ok(ExitCode::SUCCESS);
            }
            "--stats" => {
                stats = true;
                index += 1;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--proof" => {
                proof = true;
                index += 1;
            }
            "--say" => {
                say = true;
                index += 1;
            }
            "--lexicon" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--lexicon` requires a path".to_string())?;
                lexicon_path = Some(value.clone());
                index += 2;
            }
            "-p" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a query".to_string())?;
                query = Some(value.clone());
                index += 2;
            }
            "--as-of" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--as-of` requires a span".to_string())?;
                as_of_source = Some(value.clone());
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("multiple input files".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }

    if say && json {
        return Err("`--say` supports text output only".to_string());
    }
    let path = path.ok_or_else(|| "missing input file; see --help".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let knowledge = evaluate(&program)?;
    let lexicon = if say {
        let path = lexicon_path
            .as_ref()
            .ok_or_else(|| "`--say` requires `--lexicon <path>`".to_string())?;
        let input = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
        Some(Lexicon::parse(&input).map_err(|error| format!("{path}: {error}"))?)
    } else {
        None
    };
    let as_of = if let Some(source) = &as_of_source {
        program.span_order(source).ok_or_else(|| {
            let known = program
                .spans
                .iter()
                .take(8)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            format!("unknown span `{source}`; known spans: {known}")
        })?
    } else {
        usize::MAX
    };

    let queries: Vec<GroundAtom> = if let Some(query) = query {
        vec![ground_query(&query)?]
    } else {
        let mut out = Vec::with_capacity(program.queries.len());
        for atom in &program.queries {
            if atom.args.iter().any(Term::is_var) {
                return Err("`query` lines must be ground in v0.1".to_string());
            }
            let grounded = ground(atom, &BTreeMap::new())
                .ok_or_else(|| "`query` lines must be ground in v0.1".to_string())?;
            out.push(grounded);
        }
        out
    };

    if json {
        let mut fields = vec![
            ("file", Json::string(&path)),
            (
                "as_of",
                as_of_source.as_ref().map_or(Json::Null, Json::string),
            ),
        ];
        let mut exit = 0u8;
        let mut results = Vec::new();
        for query in &queries {
            let (value, code) = answer_json(&knowledge, query, as_of, proof);
            results.push(value);
            exit = exit.max(code);
        }
        if stats || queries.is_empty() {
            fields.push(("stats", stats_json(&knowledge)));
        }
        if !queries.is_empty() {
            fields.push(("results", Json::Array(results)));
        }
        println!("{}", Json::object(fields).render());
        return Ok(ExitCode::from(exit));
    }

    if stats {
        print_stats(&knowledge);
    }
    if let Some(source) = &as_of_source {
        println!("as of @src(\"{source}\")");
    }

    if queries.is_empty() {
        if !stats {
            print_stats(&knowledge);
        }
        return Ok(ExitCode::SUCCESS);
    }

    let mut exit = 0u8;
    for query in &queries {
        if let Some(lexicon) = &lexicon {
            exit = exit.max(print_sentence(lexicon, &knowledge, query, as_of)?);
        } else {
            exit = exit.max(print_answer(&knowledge, query, as_of));
        }
    }
    Ok(ExitCode::from(exit))
}

fn print_sentence(
    lexicon: &Lexicon,
    knowledge: &Knowledge,
    query: &GroundAtom,
    as_of: usize,
) -> Result<u8, String> {
    match realize_answer(lexicon, knowledge, query, as_of) {
        Ok(Some(sentence)) => {
            println!(
                "{}  [@src(\"{}\"), {}]",
                sentence.text,
                sentence.span,
                sentence.tier.label()
            );
            Ok(0)
        }
        Ok(None) => match knowledge.answer_at(query, as_of) {
            Answer::Unknown { missing } => {
                println!("{}  [unknown]", query.key());
                println!("  missing: {}", missing.key());
                Ok(1)
            }
            Answer::Contradiction { .. } => {
                println!("{}  [contradiction]", query.key());
                Ok(2)
            }
            Answer::Proven { .. } => unreachable!("proven answer produced no sentence"),
        },
        Err(error) => Err(error.to_string()),
    }
}

fn print_answer(knowledge: &Knowledge, query: &GroundAtom, as_of: usize) -> u8 {
    match knowledge.answer_at(query, as_of) {
        Answer::Proven { tier: _, root } => {
            // The proof root already carries the atom, tier, and span.
            print!("{}", knowledge.proofs.render(root));
            0
        }
        Answer::Unknown { missing } => {
            println!("{}  [unknown]", query.key());
            println!("  missing: {}", missing.key());
            1
        }
        Answer::Contradiction { positive, negative } => {
            println!("{}  [contradiction]", query.key());
            println!("  positive:");
            print!("{}", knowledge.proofs.render(positive));
            println!("  negative:");
            print!("{}", knowledge.proofs.render(negative));
            2
        }
    }
}

fn answer_json(knowledge: &Knowledge, query: &GroundAtom, as_of: usize, proof: bool) -> (Json, u8) {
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
            (Json::object(fields), 0)
        }
        Answer::Unknown { missing } => (
            Json::object(vec![
                ("query", Json::string(query.key())),
                ("status", Json::string("unknown")),
                ("missing", Json::string(missing.key())),
            ]),
            1,
        ),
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
            (Json::object(fields), 2)
        }
    }
}

fn stats_json(knowledge: &Knowledge) -> Json {
    let stats = &knowledge.stats;
    Json::object(vec![
        ("facts", Json::number(stats.facts)),
        ("observed", Json::number(stats.observed)),
        ("inferred", Json::number(stats.inferred)),
        ("predicted", Json::number(stats.predicted)),
        ("hypothesized", Json::number(stats.hypothesized)),
        ("hypothetical", Json::number(stats.hypothetical)),
        ("rules", Json::number(stats.rules)),
        ("raw_rules", Json::number(stats.raw_rules)),
        ("subsumed_rules", Json::number(stats.subsumed_rules)),
        ("declared_facts", Json::number(stats.declared_facts)),
        ("observed_atoms", Json::number(stats.observed_atoms)),
        ("raw_body_literals", Json::number(stats.raw_body_literals)),
        (
            "canonical_body_literals",
            Json::number(stats.canonical_body_literals),
        ),
        ("propagated_guards", Json::number(stats.propagated_guards)),
        ("join_body_literals", Json::number(stats.join_body_literals)),
        ("join_nodes", Json::number(stats.join_nodes)),
        ("alias_edges", Json::number(stats.alias_edges)),
        ("merged_terms", Json::number(stats.merged_terms)),
        ("iterations", Json::number(stats.iterations)),
        ("term_components", Json::number(stats.term_components)),
        ("elapsed_ms", Json::float(stats.elapsed_ms)),
        (
            "state_hash",
            Json::string(format!("{:016x}", knowledge.state_hash())),
        ),
        (
            "pointwise_hash",
            Json::string(format!("{:016x}", knowledge.pointwise_hash())),
        ),
        (
            "proof_hash",
            Json::string(format!("{:016x}", knowledge.proof_hash())),
        ),
    ])
}

fn branch_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut proof = false;
    let mut path: Option<String> = None;
    let mut assume: Option<String> = None;
    let mut span_label = "branch".to_string();
    let mut query: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo-llm branch <file.rhl> --assume \"<atom>\" \
                     [--span <src>] -p \"<query>\" [--json] [--proof]"
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--proof" => {
                proof = true;
                index += 1;
            }
            "--assume" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--assume` requires a ground atom".to_string())?;
                assume = Some(value.clone());
                index += 2;
            }
            "--span" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--span` requires a source label".to_string())?;
                span_label = value.clone();
                index += 2;
            }
            "-p" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a query".to_string())?;
                query = Some(value.clone());
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`branch` accepts one file".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`branch` requires a file".to_string())?;
    let assume = assume.ok_or_else(|| "`branch` requires `--assume`".to_string())?;
    let query = query.ok_or_else(|| "`branch` requires `-p`".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let base = evaluate(&program)?;
    let atom = ground_query(&assume)?;
    let span = base.fresh_span(span_label.clone());
    let knowledge = base.branch(&BranchDelta::new().assume(atom.clone(), span))?;
    let query = ground_query(&query)?;

    if json {
        let (value, code) = answer_json(&knowledge, &query, usize::MAX, proof);
        println!(
            "{}",
            Json::object(vec![
                ("mode", Json::string("branch")),
                ("file", Json::string(&path)),
                ("assume", Json::string(atom.key())),
                ("span", Json::string(&span_label)),
                (
                    "base_state_hash",
                    Json::string(format!("{:016x}", base.state_hash()))
                ),
                (
                    "branch_state_hash",
                    Json::string(format!("{:016x}", knowledge.state_hash()))
                ),
                (
                    "branch_proof_hash",
                    Json::string(format!("{:016x}", knowledge.proof_hash()))
                ),
                ("results", Json::Array(vec![value])),
            ])
            .render()
        );
        return Ok(ExitCode::from(code));
    }

    println!("branch: assume {} @src(\"{}\")", atom.key(), span_label);
    let code = print_answer(&knowledge, &query, usize::MAX);
    Ok(ExitCode::from(code))
}

fn audit_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path: Option<String> = None;
    for value in args {
        match value.as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm audit <file.rhl> [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => json = true,
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`audit` accepts one file".to_string());
                }
                path = Some(value.to_string());
            }
        }
    }
    let path = path.ok_or_else(|| "`audit` requires a file".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let knowledge = evaluate(&program)?;
    if let Err(error) = knowledge.proofs.verify() {
        let message = format!("proof audit failed: {error}");
        if json {
            println!(
                "{}",
                Json::object(vec![
                    ("ok", Json::Bool(false)),
                    ("file", Json::string(&path)),
                    ("error", Json::string(message)),
                ])
                .render()
            );
            return Ok(ExitCode::from(3));
        }
        return Err(message);
    }
    let contradictions = knowledge.complex.contradictions();

    if json {
        let contradiction_json = contradictions
            .iter()
            .map(|contradiction| {
                Json::object(vec![
                    ("atom", Json::string(contradiction.atom.key())),
                    ("positive", Json::string(contradiction.positive.to_string())),
                    ("negative", Json::string(contradiction.negative.to_string())),
                ])
            })
            .collect();
        println!(
            "{}",
            Json::object(vec![
                ("ok", Json::Bool(contradictions.is_empty())),
                ("file", Json::string(&path)),
                ("facts", Json::number(knowledge.stats.facts)),
                ("observed", Json::number(knowledge.stats.observed)),
                ("inferred", Json::number(knowledge.stats.inferred)),
                ("predicted", Json::number(knowledge.stats.predicted)),
                ("hypothesized", Json::number(knowledge.stats.hypothesized)),
                ("hypothetical", Json::number(knowledge.stats.hypothetical)),
                ("rules", Json::number(knowledge.stats.rules)),
                ("proof_nodes", Json::number(knowledge.proofs.len())),
                ("aliases", Json::number(knowledge.stats.alias_edges)),
                ("merged_terms", Json::number(knowledge.stats.merged_terms)),
                ("contradictions", Json::Array(contradiction_json)),
            ])
            .render()
        );
        return Ok(if contradictions.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        });
    }

    println!("audit: {path}");
    println!(
        "facts: {} (observed {}, inferred {}, predicted {}, hypothesized {}, hypothetical {})",
        knowledge.stats.facts,
        knowledge.stats.observed,
        knowledge.stats.inferred,
        knowledge.stats.predicted,
        knowledge.stats.hypothesized,
        knowledge.stats.hypothetical
    );
    println!("rules: {}", knowledge.stats.rules);
    println!("proof nodes: {}", knowledge.proofs.len());
    println!("proof verify: ok");
    println!(
        "aliases: {} (merged terms {})",
        knowledge.stats.alias_edges, knowledge.stats.merged_terms
    );
    for alias in knowledge.aliases.edges() {
        println!("alias: {} ~ {}  [{}]", alias.left, alias.right, alias.span);
    }
    println!("contradictions: {}", contradictions.len());
    for contradiction in &contradictions {
        println!(
            "contradiction: {}  positive {}  negative {}",
            contradiction.atom.key(),
            contradiction.positive,
            contradiction.negative
        );
        if let Some(root) = knowledge
            .proofs
            .root(&contradiction.atom, &contradiction.positive)
        {
            print!("{}", knowledge.proofs.render(root));
        }
        if let Some(root) = knowledge
            .proofs
            .root(&contradiction.atom.negated(), &contradiction.negative)
        {
            print!("{}", knowledge.proofs.render(root));
        }
    }

    if contradictions.is_empty() {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::from(2))
    }
}

fn retract_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut proof = false;
    let mut audit = false;
    let mut path: Option<String> = None;
    let mut span: Option<String> = None;
    let mut query: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!(
                    "usage: rheo-llm retract <file.rhl> --span <src> \
                     [-p \"<query>\"] [--audit] [--json] [--proof]"
                );
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "--proof" => {
                proof = true;
                index += 1;
            }
            "--audit" => {
                audit = true;
                index += 1;
            }
            "--span" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--span` requires a source label".to_string())?;
                span = Some(value.clone());
                index += 2;
            }
            "-p" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-p` requires a query".to_string())?;
                query = Some(value.clone());
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`retract` accepts one file".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`retract` requires a file".to_string())?;
    let span = span.ok_or_else(|| "`retract` requires `--span`".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let mut knowledge = evaluate(&program)?;
    let retraction = knowledge.retract_span(&span)?;
    let query = query.map(|query| ground_query(&query)).transpose()?;
    let contradictions = if audit {
        knowledge
            .proofs
            .verify()
            .map_err(|error| format!("proof audit failed: {error}"))?;
        knowledge.complex.contradictions().len()
    } else {
        0
    };
    let audit_code = if audit && contradictions > 0 { 2 } else { 0 };

    if json {
        let mut fields = vec![
            ("ok", Json::Bool(true)),
            ("file", Json::string(&path)),
            ("span", Json::string(&span)),
            ("retracted", Json::number(retraction.retracted)),
            (
                "affected_predicates",
                Json::Array(
                    retraction
                        .affected_predicates
                        .iter()
                        .map(Json::string)
                        .collect(),
                ),
            ),
            (
                "deleted_inferred",
                Json::number(retraction.deleted_inferred),
            ),
            ("facts", Json::number(knowledge.stats.facts)),
            ("observed", Json::number(knowledge.stats.observed)),
            ("inferred", Json::number(knowledge.stats.inferred)),
            ("predicted", Json::number(knowledge.stats.predicted)),
            ("hypothesized", Json::number(knowledge.stats.hypothesized)),
            ("hypothetical", Json::number(knowledge.stats.hypothetical)),
            (
                "state_hash",
                Json::string(format!("{:016x}", knowledge.state_hash())),
            ),
            (
                "pointwise_hash",
                Json::string(format!("{:016x}", knowledge.pointwise_hash())),
            ),
            ("elapsed_ms", Json::float(retraction.elapsed_ms)),
        ];
        if audit {
            fields.push(("proof_verify", Json::Bool(true)));
            fields.push(("contradictions", Json::number(contradictions)));
        }
        let mut code = audit_code;
        if let Some(query) = &query {
            let (value, answer_code) = answer_json(&knowledge, query, usize::MAX, proof);
            fields.push(("results", Json::Array(vec![value])));
            code = answer_code;
        }
        println!("{}", Json::object(fields).render());
        return Ok(ExitCode::from(code));
    }

    println!("retract: {path} @src(\"{span}\")");
    println!("retracted: {}", retraction.retracted);
    println!(
        "affected predicates: {}",
        retraction.affected_predicates.join(", ")
    );
    println!("deleted inferred: {}", retraction.deleted_inferred);
    println!(
        "facts: {} (observed {}, inferred {}, predicted {}, hypothesized {}, hypothetical {})",
        knowledge.stats.facts,
        knowledge.stats.observed,
        knowledge.stats.inferred,
        knowledge.stats.predicted,
        knowledge.stats.hypothesized,
        knowledge.stats.hypothetical
    );
    println!("state hash: {:016x}", knowledge.state_hash());
    println!("pointwise hash: {:016x}", knowledge.pointwise_hash());
    println!("retraction: {:.2} ms", retraction.elapsed_ms);
    if audit {
        println!("proof verify: ok");
        println!("contradictions: {contradictions}");
    }
    let code = query
        .as_ref()
        .map(|query| print_answer(&knowledge, query, usize::MAX))
        .unwrap_or(audit_code);
    Ok(ExitCode::from(code.max(audit_code)))
}

fn rheom_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path: Option<String> = None;
    let mut output: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm rheom <file.rhl> [-o <file.rheom>] [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => {
                json = true;
                index += 1;
            }
            "-o" | "--output" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-o` requires a path".to_string())?;
                output = Some(value.clone());
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`rheom` accepts one input file".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`rheom` requires a file".to_string())?;
    if json && output.is_none() {
        return Err("`rheom --json` requires `-o`".to_string());
    }
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let knowledge = evaluate(&program)?;
    let encoded = write_rheom(&knowledge)?;
    if let Some(output) = output {
        std::fs::write(&output, &encoded).map_err(|error| format!("{output}: {error}"))?;
        if json {
            println!(
                "{}",
                Json::object(vec![
                    ("ok", Json::Bool(true)),
                    ("file", Json::string(&path)),
                    ("output", Json::string(&output)),
                    ("bytes", Json::number(encoded.len())),
                    ("facts", Json::number(knowledge.stats.facts)),
                    ("proof_nodes", Json::number(knowledge.proofs.len())),
                    (
                        "state_hash",
                        Json::string(format!("{:016x}", knowledge.state_hash()))
                    ),
                    (
                        "proof_hash",
                        Json::string(format!("{:016x}", knowledge.proof_hash()))
                    ),
                ])
                .render()
            );
        } else {
            println!(
                "rheom: {path} -> {output} ({} bytes, {} facts, {} proof nodes)",
                encoded.len(),
                knowledge.stats.facts,
                knowledge.proofs.len()
            );
        }
        return Ok(ExitCode::SUCCESS);
    }
    print!("{encoded}");
    Ok(ExitCode::SUCCESS)
}

fn plan_command(args: &[String]) -> Result<ExitCode, String> {
    let mut path: Option<String> = None;
    let mut goal: Option<String> = None;
    let mut max_depth = 6usize;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm plan <file.rhl> --goal <name> [--max-depth <n>]");
                return Ok(ExitCode::SUCCESS);
            }
            "--goal" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--goal` requires a name".to_string())?;
                goal = Some(value.clone());
                index += 2;
            }
            "--max-depth" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--max-depth` requires a number".to_string())?;
                max_depth = value
                    .parse()
                    .map_err(|_| "`--max-depth` requires a number".to_string())?;
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`plan` accepts one input file".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`plan` requires a file".to_string())?;
    let goal = goal.ok_or_else(|| "`plan` requires `--goal`".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let knowledge = evaluate(&program)?;
    let catalog = Catalog::from_knowledge(&knowledge).map_err(|error| error.to_string())?;
    let plan = catalog
        .plan(&goal, max_depth)
        .map_err(|error| error.to_string())?;
    print!("{}", plan.render());
    Ok(ExitCode::SUCCESS)
}

fn fold_command(args: &[String]) -> Result<ExitCode, String> {
    let mut path: Option<String> = None;
    let mut predicate: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm fold <file.rhl> [--predicate <pred>]");
                return Ok(ExitCode::SUCCESS);
            }
            "--predicate" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--predicate` requires a name".to_string())?;
                predicate = Some(value.clone());
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`fold` accepts one input file".to_string());
                }
                path = Some(value.to_string());
                index += 1;
            }
        }
    }
    let path = path.ok_or_else(|| "`fold` requires a file".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let knowledge = evaluate(&program)?;
    let view = FoldView::build(&knowledge).map_err(|error| error.to_string())?;
    match predicate {
        Some(predicate) => {
            let cut = view
                .cut_by_predicate(&knowledge, &predicate)
                .map_err(|error| error.to_string())?;
            print!("{}", cut.render());
        }
        None => print!("{}", view.render()),
    }
    Ok(ExitCode::SUCCESS)
}

fn check_command(args: &[String]) -> Result<ExitCode, String> {
    let mut json = false;
    let mut path: Option<String> = None;
    for value in args {
        match value.as_str() {
            "-h" | "--help" => {
                println!("usage: rheo-llm check <file.rheom> [--json]");
                return Ok(ExitCode::SUCCESS);
            }
            "--json" => json = true,
            value if value.starts_with('-') => {
                return Err(format!("unknown option `{value}`"));
            }
            value => {
                if path.is_some() {
                    return Err("`check` accepts one file".to_string());
                }
                path = Some(value.to_string());
            }
        }
    }
    let path = path.ok_or_else(|| "`check` requires a file".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    match parse_rheom(&input) {
        Ok(rheom) => match rheom.verify() {
            Ok(()) => {
                if json {
                    println!(
                        "{}",
                        Json::object(vec![
                            ("ok", Json::Bool(true)),
                            ("file", Json::string(&path)),
                            ("facts", Json::number(rheom.knowledge.stats.facts)),
                            ("proof_nodes", Json::number(rheom.knowledge.proofs.len())),
                            (
                                "state_hash",
                                Json::string(format!("{:016x}", rheom.state_hash))
                            ),
                            (
                                "pointwise_hash",
                                Json::string(format!("{:016x}", rheom.pointwise_hash))
                            ),
                            (
                                "proof_hash",
                                Json::string(format!("{:016x}", rheom.proof_hash))
                            ),
                        ])
                        .render()
                    );
                } else {
                    println!("check: {path}");
                    println!("format: {}", rheo_reason::rheom::FORMAT);
                    println!("facts: {}", rheom.knowledge.stats.facts);
                    println!("proof nodes: {}", rheom.knowledge.proofs.len());
                    println!("state hash: {:016x}", rheom.state_hash);
                    println!("pointwise hash: {:016x}", rheom.pointwise_hash);
                    println!("proof hash: {:016x}", rheom.proof_hash);
                    println!("proof verify: ok");
                    println!("certificate: ok");
                }
                Ok(ExitCode::SUCCESS)
            }
            Err(error) => {
                if json {
                    println!(
                        "{}",
                        Json::object(vec![
                            ("ok", Json::Bool(false)),
                            ("file", Json::string(&path)),
                            ("error", Json::string(error)),
                        ])
                        .render()
                    );
                } else {
                    eprintln!("check: {error}");
                }
                Ok(ExitCode::from(3))
            }
        },
        Err(error) => {
            if json {
                println!(
                    "{}",
                    Json::object(vec![
                        ("ok", Json::Bool(false)),
                        ("file", Json::string(&path)),
                        ("error", Json::string(error)),
                    ])
                    .render()
                );
            } else {
                eprintln!("check: {error}");
            }
            Ok(ExitCode::from(3))
        }
    }
}

fn ground_query(input: &str) -> Result<GroundAtom, String> {
    let atom = parse_atom(input).map_err(|error| error.to_string())?;
    if atom.args.iter().any(Term::is_var) {
        return Err("query must be ground in v0.1".to_string());
    }
    ground(&atom, &BTreeMap::new()).ok_or_else(|| "query must be ground in v0.1".to_string())
}

fn print_stats(knowledge: &Knowledge) {
    let stats = &knowledge.stats;
    println!(
        "facts: {} (observed {}, inferred {}, predicted {}, hypothesized {}, hypothetical {})",
        stats.facts,
        stats.observed,
        stats.inferred,
        stats.predicted,
        stats.hypothesized,
        stats.hypothetical
    );
    println!(
        "rules: {} (raw {}, subsumed {})",
        stats.rules, stats.raw_rules, stats.subsumed_rules
    );
    println!(
        "body literals: {} (raw {})",
        stats.canonical_body_literals, stats.raw_body_literals
    );
    println!(
        "declared facts: {} (observed atoms {})",
        stats.declared_facts, stats.observed_atoms
    );
    println!(
        "aliases: {} (merged terms {})",
        stats.alias_edges, stats.merged_terms
    );
    println!(
        "compaction: {:.2}x (fact {:.2}x, rule {:.2}x, body {:.2}x)",
        stats.clause_reduction(),
        stats.fact_reduction(),
        stats.rule_reduction(),
        stats.body_reduction()
    );
    println!("iterations: {}", stats.iterations);
    println!(
        "join plan: {} guards, {} residual literals, {} nodes",
        stats.propagated_guards, stats.join_body_literals, stats.join_nodes
    );
    println!("term components: {}", stats.term_components);
    println!("elapsed: {:.2} ms", stats.elapsed_ms);
    println!("state hash: {:016x}", knowledge.state_hash());
    println!("pointwise hash: {:016x}", knowledge.pointwise_hash());
    println!("proof hash: {:016x}", knowledge.proof_hash());
}

fn print_help() {
    print!(
        r#"rheo-llm — exact, provenance-native reasoning over a discourse complex

Usage:
  rheo-llm <file.rhl> -p "<ground query>" [--json] [--proof]
  rheo-llm <file.rhl> --stats [--json]
  rheo-llm <file.rhl>
  rheo-llm audit <file.rhl> [--json]
  rheo-llm branch <file.rhl> --assume "<atom>" [--span <src>] -p "<query>"
  rheo-llm retract <file.rhl> --span <src> [-p "<query>"] [--audit] [--json]
  rheo-llm rheom <file.rhl> [-o <file.rheom>] [--json]
  rheo-llm check <file.rheom> [--json]
  rheo-llm plan <file.rhl> --goal <name> [--max-depth <n>]
  rheo-llm fold <file.rhl> [--predicate <pred>]

Options:
  -p <query>     answer one ground query
  --as-of <span> answer at a discourse span
  --stats        print fact, rule, timing, and hash counts
  --json         machine-readable output
  --proof        include rendered proofs in JSON output
  --say          emit a cited sentence from a proven atom
  --lexicon      phrase lexicon for --say
  --predicate    fold view: select a head predicate
  --goal         plan goal name
  --max-depth    plan search bound
  --assume       branch assumption (ground atom)
  --span         source label for the assumption or retraction
  -o <path>      write the .rheom snapshot
  -h, --help     show this help

Exit codes: 0 proven/valid, 1 unknown, 2 contradiction, 3 error.
"#
    );
}
