//! `rheo-llm` CLI.
//!
//! v0.1:
//!   rheo-llm <file.rhl> -p "sign(bob, treaty)"
//!   rheo-llm <file.rhl> -p "unsigned(treaty)" --as-of ch1:p14
//!   rheo-llm <file.rhl> --stats
//!   rheo-llm <file.rhl>            # answers the `query` lines
//!
//! Exit codes: 0 proven, 1 unknown, 2 contradiction, 3 error.

use rheo_llm::{Answer, GroundAtom, Knowledge, Term, evaluate, ground, parse_atom, parse_program};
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
    if args.first().map(String::as_str) == Some("audit") {
        return audit_command(&args[1..]);
    }
    if args.first().map(String::as_str) == Some("retract") {
        return retract_command(&args[1..]);
    }
    if args.is_empty() {
        print_help();
        return Ok(ExitCode::SUCCESS);
    }

    let mut path: Option<String> = None;
    let mut query: Option<String> = None;
    let mut as_of_source: Option<String> = None;
    let mut stats = false;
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

    let path = path.ok_or_else(|| "missing input file; see --help".to_string())?;
    let input = std::fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let knowledge = evaluate(&program)?;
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

    if stats {
        print_stats(&knowledge);
    }
    if let Some(source) = &as_of_source {
        println!("as of @src(\"{source}\")");
    }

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

    if queries.is_empty() {
        if !stats {
            print_stats(&knowledge);
        }
        return Ok(ExitCode::SUCCESS);
    }

    let mut exit = 0u8;
    for query in &queries {
        match knowledge.answer_at(query, as_of) {
            Answer::Proven { tier: _, root } => {
                // The proof root already carries the atom, tier, and span.
                print!("{}", knowledge.proofs.render(root));
            }
            Answer::Unknown { missing } => {
                println!("{}  [unknown]", query.key());
                println!("  missing: {}", missing.key());
                exit = exit.max(1);
            }
            Answer::Contradiction { positive, negative } => {
                println!("{}  [contradiction]", query.key());
                println!("  positive:");
                print!("{}", knowledge.proofs.render(positive));
                println!("  negative:");
                print!("{}", knowledge.proofs.render(negative));
                exit = exit.max(2);
            }
        }
    }
    Ok(ExitCode::from(exit))
}

fn audit_command(args: &[String]) -> Result<ExitCode, String> {
    if args.iter().any(|value| value == "-h" || value == "--help") {
        println!("usage: rheo-llm audit <file.rhl>");
        return Ok(ExitCode::SUCCESS);
    }
    let path = args
        .first()
        .ok_or_else(|| "`audit` requires a file".to_string())?;
    if args.len() > 1 {
        return Err("`audit` accepts one file".to_string());
    }
    let input = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let program = parse_program(&input).map_err(|error| format!("{path}: {error}"))?;
    let knowledge = evaluate(&program)?;
    knowledge
        .proofs
        .verify()
        .map_err(|error| format!("proof audit failed: {error}"))?;
    let contradictions = knowledge.complex.contradictions();

    println!("audit: {path}");
    println!(
        "facts: {} (observed {}, inferred {}, predicted {})",
        knowledge.stats.facts,
        knowledge.stats.observed,
        knowledge.stats.inferred,
        knowledge.stats.predicted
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
    if args.iter().any(|value| value == "-h" || value == "--help") {
        println!("usage: rheo-llm retract <file.rhl> --span <src>");
        return Ok(ExitCode::SUCCESS);
    }
    let mut path: Option<String> = None;
    let mut span: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--span" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`--span` requires a source label".to_string())?;
                span = Some(value.clone());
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

    println!("retract: {path} @src(\"{span}\")");
    println!("retracted: {}", retraction.retracted);
    println!(
        "affected predicates: {}",
        retraction.affected_predicates.join(", ")
    );
    println!("deleted inferred: {}", retraction.deleted_inferred);
    println!(
        "facts: {} (observed {}, inferred {}, predicted {})",
        knowledge.stats.facts,
        knowledge.stats.observed,
        knowledge.stats.inferred,
        knowledge.stats.predicted
    );
    println!("state hash: {:016x}", knowledge.state_hash());
    println!("pointwise hash: {:016x}", knowledge.pointwise_hash());
    println!("retraction: {:.2} ms", retraction.elapsed_ms);
    Ok(ExitCode::SUCCESS)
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
        "facts: {} (observed {}, inferred {}, predicted {})",
        stats.facts, stats.observed, stats.inferred, stats.predicted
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
    println!("term components: {}", stats.term_components);
    println!("elapsed: {:.2} ms", stats.elapsed_ms);
    println!("state hash: {:016x}", knowledge.state_hash());
    println!("pointwise hash: {:016x}", knowledge.pointwise_hash());
    println!("proof hash: {:016x}", knowledge.proof_hash());
}

fn print_help() {
    println!(
        "rheo-llm — exact, provenance-native reasoning over a discourse complex\n\
         \n\
         Usage:\n\
           rheo-llm <file.rhl> -p \"<ground query>\"\n\
           rheo-llm <file.rhl> --stats\n\
           rheo-llm <file.rhl>\n\
           rheo-llm audit <file.rhl>\n\
           rheo-llm retract <file.rhl> --span <src>\n\
         \n\
         Options:\n\
           -p <query>     answer one ground query\n\
           --as-of <span> answer at a discourse span\n\
           --stats        print fact, rule, timing, and hash counts\n\
           -h, --help     show this help\n\
         \n\
         Exit codes: 0 proven, 1 unknown, 2 contradiction, 3 error."
    );
}
