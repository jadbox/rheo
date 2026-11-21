//! Reproducible scale benchmark.
//!
//! Emits one JSON object with the machine, command, deterministic hashes, and
//! parse/closure/query percentiles. The workload is fixed:
//!
//!   edge(n{i}, n{i+1}) for i in 0..facts
//!   two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z)
//!
//! Usage: rheo-bench [--facts N] [--samples N]

use rheo_llm::json::Json;
use rheo_llm::{evaluate_owned, parse_atom, parse_program};
use std::process::ExitCode;
use std::time::{Duration, Instant};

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
    let point = rheo_llm::GroundAtom::new("two_hop", vec!["n0".to_string(), "n2".to_string()]);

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
        if !matches!(answer, rheo_llm::Answer::Proven { .. }) {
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
        (
            "machine",
            Json::object(vec![
                ("os", Json::string(std::env::consts::OS)),
                ("arch", Json::string(std::env::consts::ARCH)),
                ("cpu", Json::string(cpu_model())),
                ("ram_gb", Json::float(ram_gb())),
                ("rustc", Json::string(rustc_version())),
            ]),
        ),
    ]);
    println!("{}", report.render());
    Ok(())
}

fn percentile(samples: &[Duration], p: f64) -> u64 {
    let index = ((samples.len().saturating_sub(1)) as f64 * p).round() as usize;
    samples[index].as_nanos() as u64
}

fn cpu_model() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("model name"))
                .and_then(|line| line.split_once(':'))
                .map(|(_, value)| value.trim().to_string())
        })
        .unwrap_or_else(|| "unknown".to_string())
}

fn ram_gb() -> f64 {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("MemTotal:"))
                .and_then(|line| line.split_whitespace().next())
                .and_then(|kb| kb.parse::<f64>().ok())
        })
        .map_or(0.0, |kb| kb / 1024.0 / 1024.0)
}

fn git_commit() -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|commit| commit.trim().to_string())
        .filter(|commit| !commit.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

fn rustc_version() -> String {
    std::process::Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|version| version.trim().to_string())
        .filter(|version| !version.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}
