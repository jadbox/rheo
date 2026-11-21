//! Reproducible scale benchmark.
//!
//! Emits one JSON object with the machine, command, deterministic hashes, and
//! parse/closure/query percentiles. The workload is fixed:
//!
//!   edge(n{i}, n{i+1}) for i in 0..facts
//!   two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z)
//!
//! Usage: rheo-bench [--facts N] [--samples N]

use rheo_reason::json::Json;
use rheo_reason::measure::{git_commit, machine_json, percentile};
use rheo_reason::{evaluate_owned, parse_atom, parse_program};
use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rheo-bench: {message}");
            ExitCode::from(3)
        }
    }
}

fn run() -> Result<(), String> {
    let mut facts = 10_000usize;
    let mut samples = 1_000usize;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--facts" => {
                facts = args
                    .get(index + 1)
                    .ok_or("`--facts` requires a number")?
                    .parse()
                    .map_err(|_| "`--facts` requires a number")?;
                index += 2;
            }
            "--samples" => {
                samples = args
                    .get(index + 1)
                    .ok_or("`--samples` requires a number")?
                    .parse()
                    .map_err(|_| "`--samples` requires a number")?;
                index += 2;
            }
            "-h" | "--help" => {
                println!("usage: rheo-bench [--facts N] [--samples N]");
                return Ok(());
            }
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    if facts == 0 || samples == 0 {
        return Err("--facts and --samples must be positive".to_string());
    }

    let mut input = String::from("pred edge(agent, agent).\npred two_hop(agent, agent).\n");
    for i in 0..facts {
        input.push_str(&format!("fact @src(\"s{i}\") edge(n{i}, n{}).\n", i + 1));
    }
    input.push_str("rule @src(\"r\") two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).\n");

    let parse_started = Instant::now();
    let program = parse_program(&input).map_err(|error| error.to_string())?;
    let parse_ms = parse_started.elapsed().as_secs_f64() * 1000.0;
    drop(input);
    let knowledge = evaluate_owned(program)?;
    let closure_ms = knowledge.stats.elapsed_ms;

    let open = parse_atom("two_hop(n0, ?z)").map_err(|error| error.to_string())?;
    let point = rheo_reason::GroundAtom::new("two_hop", vec!["n0".to_string(), "n2".to_string()]);

    let mut open_samples = Vec::with_capacity(samples);
    for _ in 0..samples {
        let started = Instant::now();
        let matches = knowledge.query(&open)?;
        open_samples.push(started.elapsed());
        if matches.len() != 1 {
            return Err(format!("expected one open match, got {}", matches.len()));
        }
    }
    let mut point_samples = Vec::with_capacity(samples);
    for _ in 0..samples {
        let started = Instant::now();
        let answer = knowledge.answer(&point);
        point_samples.push(started.elapsed());
        if !matches!(answer, rheo_reason::Answer::Proven { .. }) {
            return Err("point query did not prove".to_string());
        }
    }
    open_samples.sort_unstable();
    point_samples.sort_unstable();

    let report = Json::object(vec![
        (
            "command",
            Json::string(format!("rheo-bench {}", args.join(" "))),
        ),
        ("commit", Json::string(git_commit())),
        ("facts", Json::number(facts)),
        ("observed", Json::number(knowledge.stats.observed)),
        ("inferred", Json::number(knowledge.stats.inferred)),
        ("proof_nodes", Json::number(knowledge.proofs.len())),
        ("parse_ms", Json::float(parse_ms)),
        ("closure_ms", Json::float(closure_ms)),
        ("samples", Json::number(samples)),
        ("open_p50_ns", Json::number(percentile(&open_samples, 0.50))),
        ("open_p95_ns", Json::number(percentile(&open_samples, 0.95))),
        ("open_p99_ns", Json::number(percentile(&open_samples, 0.99))),
        (
            "point_p50_ns",
            Json::number(percentile(&point_samples, 0.50)),
        ),
        (
            "point_p95_ns",
            Json::number(percentile(&point_samples, 0.95)),
        ),
        (
            "point_p99_ns",
            Json::number(percentile(&point_samples, 0.99)),
        ),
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
        ("machine", machine_json()),
    ]);
    println!("{}", report.render());
    Ok(())
}
