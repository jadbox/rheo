//! R4.1 retrieval measurement.
//!
//! Modes:
//!   truth   evaluate the table and write exact answers to a TSV
//!   table   time the materialized open-query path
//!   bm25    BM25 control over clause text
//!   bfs     term-graph BFS control
//!
//! Each mode is a separate process so `VmHWM` is comparable. The script
//! `scripts/retrieval-bench.sh` runs truth once, then the surviving controls.
//! The lazy slice was measured in R4.1 and deleted; its numbers are in
//! `docs/decisions/0007-retrieval-lazy-falsified.md`.

use rheo_llm::json::Json;
use rheo_llm::retrieval::{BfsIndex, Bm25Index};
use rheo_llm::{
    Answer, Atom, GroundAtom, Knowledge, Term, evaluate_owned, ground, parse_atom, parse_program,
};
use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
struct QuerySpec {
    id: &'static str,
    atom: Atom,
    ground: Option<GroundAtom>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Truth,
    Memory,
    Table,
    Bm25,
    Bfs,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rheo-retrieval: {message}");
            ExitCode::from(3)
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mode = Mode::Table;
    let mut facts = 10_000usize;
    let mut sample_count = 200usize;
    let mut top_k = 256usize;
    let mut depth = 2usize;
    let mut truth_path: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--mode" => {
                let value = args.get(index + 1).ok_or("`--mode` requires a value")?;
                mode = match value.as_str() {
                    "truth" => Mode::Truth,
                    "memory" => Mode::Memory,
                    "table" => Mode::Table,
                    "bm25" => Mode::Bm25,
                    "bfs" => Mode::Bfs,
                    other => return Err(format!("unknown mode `{other}`")),
                };
                index += 2;
            }
            "--facts" => {
                facts = parse_usize(args.get(index + 1), "--facts")?;
                index += 2;
            }
            "--samples" => {
                sample_count = parse_usize(args.get(index + 1), "--samples")?;
                index += 2;
            }
            "--top-k" => {
                top_k = parse_usize(args.get(index + 1), "--top-k")?;
                index += 2;
            }
            "--depth" => {
                depth = parse_usize(args.get(index + 1), "--depth")?;
                index += 2;
            }
            "--truth" => {
                truth_path = Some(
                    args.get(index + 1)
                        .ok_or("`--truth` requires a path")?
                        .clone(),
                );
                index += 2;
            }
            "-h" | "--help" => {
                println!(
                    "usage: rheo-retrieval --mode <truth|memory|table|bm25|bfs> \
                     [--facts N] [--samples N] [--top-k N] [--depth N] [--truth PATH]"
                );
                return Ok(());
            }
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    if facts < 3 || sample_count == 0 || top_k == 0 || depth == 0 {
        return Err("facts must be >=3; samples/top-k/depth must be positive".to_string());
    }

    let input = workload(facts);
    let build_started = Instant::now();
    let program = parse_program(&input).map_err(|error| error.to_string())?;
    let parse_ms = ms(build_started);
    drop(input);
    let queries = queries(facts)?;

    if mode == Mode::Truth {
        let knowledge = evaluate_owned(program)?;
        let build_ms = ms(build_started);
        let path = truth_path.ok_or("truth mode requires `--truth PATH`")?;
        let truth = exact_answers(&knowledge, &queries)?;
        write_truth(&path, &truth)?;
        println!(
            "{}",
            Json::object(vec![
                ("mode", Json::string("truth")),
                ("facts", Json::number(facts)),
                ("queries", Json::number(queries.len())),
                ("truth", Json::string(&path)),
                (
                    "state_hash",
                    Json::string(format!("{:016x}", knowledge.state_hash()))
                ),
                (
                    "proof_hash",
                    Json::string(format!("{:016x}", knowledge.proof_hash()))
                ),
                ("parse_ms", Json::float(parse_ms)),
                ("build_ms", Json::float(build_ms)),
                ("commit", Json::string(git_commit())),
            ])
            .render()
        );
        return Ok(());
    }

    if mode == Mode::Memory {
        let knowledge = evaluate_owned(program)?;
        let build_ms = ms(build_started);
        println!(
            "{}",
            Json::object(vec![
                ("mode", Json::string("memory")),
                ("facts", Json::number(facts)),
                ("parse_ms", Json::float(parse_ms)),
                ("build_ms", Json::float(build_ms)),
                ("peak_rss_kb", Json::number(peak_rss_kb())),
                ("current_rss_kb", Json::number(current_rss_kb())),
                (
                    "state_hash",
                    Json::string(format!("{:016x}", knowledge.state_hash()))
                ),
                (
                    "proof_hash",
                    Json::string(format!("{:016x}", knowledge.proof_hash()))
                ),
                ("complex_facts", Json::number(knowledge.complex.len())),
                ("proof_nodes", Json::number(knowledge.proofs.len())),
                (
                    "command",
                    Json::string(format!("rheo-retrieval {}", args.join(" ")))
                ),
                ("commit", Json::string(git_commit())),
                ("machine", machine_json()),
            ])
            .render()
        );
        return Ok(());
    }

    let truth_path = truth_path.ok_or("measurement modes require `--truth PATH`")?;
    let truth = read_truth(&truth_path)?;

    let build_ms;
    let mut samples_by_query: Vec<Vec<Duration>> = Vec::with_capacity(queries.len());
    let mut exact_counts = Vec::with_capacity(queries.len());
    let mut returned_counts = Vec::with_capacity(queries.len());
    let mut recalls = Vec::with_capacity(queries.len());
    let state_hash;
    let proof_hash;

    match mode {
        Mode::Table => {
            let knowledge = evaluate_owned(program)?;
            build_ms = ms(build_started);
            state_hash = Some(knowledge.state_hash());
            proof_hash = Some(knowledge.proof_hash());
            for query in &queries {
                let expected = truth.get(query.id).cloned().unwrap_or_default();
                exact_counts.push(expected.len());
                let _ = run_table(&knowledge, query);
                let mut query_samples = Vec::with_capacity(sample_count);
                for _ in 0..sample_count {
                    let started = Instant::now();
                    let actual = run_table(&knowledge, query);
                    query_samples.push(started.elapsed());
                    let _ = actual;
                }
                let actual = run_table(&knowledge, query);
                let hit = actual.intersection(&expected).count();
                returned_counts.push(actual.len());
                recalls.push(ratio(hit, expected.len()));
                samples_by_query.push(query_samples);
            }
        }
        Mode::Bm25 => {
            let knowledge = evaluate_owned(program)?;
            let index = Bm25Index::build(&knowledge);
            build_ms = ms(build_started);
            state_hash = Some(knowledge.state_hash());
            proof_hash = Some(knowledge.proof_hash());
            for query in &queries {
                let expected = truth.get(query.id).cloned().unwrap_or_default();
                exact_counts.push(expected.len());
                let _ = run_bm25(&index, query, top_k);
                let mut query_samples = Vec::with_capacity(sample_count);
                for _ in 0..sample_count {
                    let started = Instant::now();
                    let actual = run_bm25(&index, query, top_k);
                    query_samples.push(started.elapsed());
                    let _ = actual;
                }
                let actual = run_bm25(&index, query, top_k);
                let hit = actual.intersection(&expected).count();
                returned_counts.push(actual.len());
                recalls.push(ratio(hit, expected.len()));
                samples_by_query.push(query_samples);
            }
        }
        Mode::Bfs => {
            let knowledge = evaluate_owned(program)?;
            let index = BfsIndex::build(&knowledge)?;
            build_ms = ms(build_started);
            state_hash = Some(knowledge.state_hash());
            proof_hash = Some(knowledge.proof_hash());
            for query in &queries {
                let expected = truth.get(query.id).cloned().unwrap_or_default();
                exact_counts.push(expected.len());
                let _ = run_bfs(&index, query, top_k, depth);
                let mut query_samples = Vec::with_capacity(sample_count);
                for _ in 0..sample_count {
                    let started = Instant::now();
                    let actual = run_bfs(&index, query, top_k, depth);
                    query_samples.push(started.elapsed());
                    let _ = actual;
                }
                let actual = run_bfs(&index, query, top_k, depth);
                let hit = actual.intersection(&expected).count();
                returned_counts.push(actual.len());
                recalls.push(ratio(hit, expected.len()));
                samples_by_query.push(query_samples);
            }
        }
        Mode::Truth | Mode::Memory => return Ok(()),
    }

    let mut all_samples: Vec<Duration> = Vec::new();
    let mut query_json = Vec::new();
    for (index, query) in queries.iter().enumerate() {
        let samples = &mut samples_by_query[index];
        all_samples.extend(samples.iter().copied());
        samples.sort_unstable();
        query_json.push(Json::object(vec![
            ("id", Json::string(query.id)),
            ("exact", Json::number(exact_counts[index])),
            ("returned", Json::number(returned_counts[index])),
            ("recall", Json::float(recalls[index])),
            ("p50_ns", Json::number(percentile(samples, 0.50))),
            ("p95_ns", Json::number(percentile(samples, 0.95))),
            ("p99_ns", Json::number(percentile(samples, 0.99))),
        ]));
    }
    all_samples.sort_unstable();
    let mean_recall = if recalls.is_empty() {
        0.0
    } else {
        recalls.iter().sum::<f64>() / recalls.len() as f64
    };
    let mut fields = vec![
        ("mode", Json::string(mode_name(mode))),
        ("facts", Json::number(facts)),
        ("samples", Json::number(sample_count)),
        ("top_k", Json::number(top_k)),
        ("depth", Json::number(depth)),
        ("parse_ms", Json::float(parse_ms)),
        ("build_ms", Json::float(build_ms)),
        ("peak_rss_kb", Json::number(peak_rss_kb())),
        ("all_p50_ns", Json::number(percentile(&all_samples, 0.50))),
        ("all_p95_ns", Json::number(percentile(&all_samples, 0.95))),
        ("all_p99_ns", Json::number(percentile(&all_samples, 0.99))),
        ("mean_recall", Json::float(mean_recall)),
        ("queries", Json::Array(query_json)),
        ("machine", machine_json()),
        (
            "command",
            Json::string(format!("rheo-retrieval {}", args.join(" "))),
        ),
        ("commit", Json::string(git_commit())),
    ];
    if let Some(state_hash) = state_hash {
        fields.push(("state_hash", Json::string(format!("{state_hash:016x}"))));
    }
    if let Some(proof_hash) = proof_hash {
        fields.push(("proof_hash", Json::string(format!("{proof_hash:016x}"))));
    }
    println!("{}", Json::object(fields).render());
    Ok(())
}

fn workload(facts: usize) -> String {
    let mut input = String::from("pred edge(agent, agent).\npred two_hop(agent, agent).\n");
    for i in 0..facts {
        input.push_str(&format!("fact @src(\"s{i}\") edge(n{i}, n{}).\n", i + 1));
    }
    input.push_str("rule @src(\"r\") two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).\n");
    input
}

fn queries(facts: usize) -> Result<Vec<QuerySpec>, String> {
    let mid = facts / 2;
    let mut out = Vec::new();
    for (id, text) in [
        ("selective_head", "two_hop(n0, ?z)".to_string()),
        ("selective_mid", format!("two_hop(n{mid}, ?z)")),
        ("broad", "two_hop(?x, ?z)".to_string()),
        ("point", "two_hop(n0, n2)".to_string()),
        ("edge_mid", format!("edge(n{mid}, ?y)")),
    ] {
        let atom = parse_atom(&text).map_err(|error| error.to_string())?;
        let ground = ground(&atom, &BTreeMap::new());
        out.push(QuerySpec { id, atom, ground });
    }
    Ok(out)
}

fn exact_answers(
    knowledge: &Knowledge,
    queries: &[QuerySpec],
) -> Result<BTreeMap<&'static str, BTreeSet<String>>, String> {
    let mut out = BTreeMap::new();
    for query in queries {
        let mut keys = BTreeSet::new();
        if let Some(atom) = &query.ground {
            if let Answer::Proven { .. } = knowledge.answer(atom) {
                keys.insert(atom.key());
            }
        } else {
            for matched in knowledge.query(&query.atom)? {
                keys.insert(matched.atom.key());
            }
        }
        out.insert(query.id, keys);
    }
    Ok(out)
}

fn write_truth(path: &str, truth: &BTreeMap<&'static str, BTreeSet<String>>) -> Result<(), String> {
    let mut out = String::new();
    for (id, keys) in truth {
        for key in keys {
            out.push_str(id);
            out.push('\t');
            out.push_str(key);
            out.push('\n');
        }
    }
    std::fs::write(path, out).map_err(|error| format!("{path}: {error}"))
}

fn read_truth(path: &str) -> Result<BTreeMap<String, BTreeSet<String>>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (line_no, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let (id, key) = line
            .split_once('\t')
            .ok_or_else(|| format!("{path}:{}: expected id<TAB>atom", line_no + 1))?;
        out.entry(id.to_string())
            .or_default()
            .insert(key.to_string());
    }
    Ok(out)
}

fn run_table(knowledge: &Knowledge, query: &QuerySpec) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    if let Some(atom) = &query.ground {
        if let Answer::Proven { .. } = knowledge.answer(atom) {
            keys.insert(atom.key());
        }
    } else if let Ok(matches) = knowledge.query(&query.atom) {
        for matched in matches {
            keys.insert(matched.atom.key());
        }
    }
    keys
}

fn run_bm25(index: &Bm25Index, query: &QuerySpec, top_k: usize) -> BTreeSet<String> {
    filter_matches(index.search(&query.atom, top_k), query)
}

fn run_bfs(index: &BfsIndex, query: &QuerySpec, top_k: usize, depth: usize) -> BTreeSet<String> {
    filter_matches(index.search(&query.atom, top_k, depth), query)
}

fn filter_matches(candidates: Vec<GroundAtom>, query: &QuerySpec) -> BTreeSet<String> {
    candidates
        .into_iter()
        .filter(|fact| matches_query(&query.atom, fact))
        .map(|fact| fact.key())
        .collect()
}

fn matches_query(atom: &Atom, fact: &GroundAtom) -> bool {
    if atom.negated != fact.negated || atom.pred != fact.pred || atom.args.len() != fact.args.len()
    {
        return false;
    }
    let mut binding: BTreeMap<&str, &str> = BTreeMap::new();
    for (term, value) in atom.args.iter().zip(&fact.args) {
        match term {
            Term::Const(name) => {
                if name != value {
                    return false;
                }
            }
            Term::Var(name) => match binding.get(name.as_str()) {
                Some(existing) if *existing != value => return false,
                Some(_) => {}
                None => {
                    binding.insert(name, value);
                }
            },
        }
    }
    true
}

fn ratio(hit: usize, total: usize) -> f64 {
    if total == 0 {
        1.0
    } else {
        hit as f64 / total as f64
    }
}

fn percentile(samples: &[Duration], p: f64) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    let index = ((samples.len() - 1) as f64 * p).round() as usize;
    samples[index].as_nanos() as u64
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Truth => "truth",
        Mode::Memory => "memory",
        Mode::Table => "table",
        Mode::Bm25 => "bm25",
        Mode::Bfs => "bfs",
    }
}

fn parse_usize(value: Option<&String>, flag: &str) -> Result<usize, String> {
    value
        .ok_or_else(|| format!("`{flag}` requires a number"))?
        .parse()
        .map_err(|_| format!("`{flag}` requires a number"))
}

fn ms(started: Instant) -> f64 {
    started.elapsed().as_secs_f64() * 1000.0
}

fn peak_rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("VmHWM:"))
                .and_then(|line| line.split_whitespace().next())
                .and_then(|kb| kb.parse().ok())
        })
        .unwrap_or(0)
}

fn current_rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("VmRSS:"))
                .and_then(|line| line.split_whitespace().next())
                .and_then(|kb| kb.parse().ok())
        })
        .unwrap_or(0)
}

fn machine_json() -> Json {
    Json::object(vec![
        ("os", Json::string(std::env::consts::OS)),
        ("arch", Json::string(std::env::consts::ARCH)),
        ("cpu", Json::string(cpu_model())),
        ("ram_gb", Json::float(ram_gb())),
        ("rustc", Json::string(rustc_version())),
    ])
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
