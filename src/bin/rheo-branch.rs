//! R3.2 trigger measurement: the cost of the functional branch snapshot and the
//! lazy branch view.
//!
//! Builds one base, keeps N branches alive, and reports live/peak RSS plus
//! per-branch latency. Run each count in a separate process so allocator reuse
//! does not hide the marginal cost; `scripts/branch-bench.sh` does that.
//!
//! `snapshot` is the current materialized branch (`Knowledge::branch`).
//! `view` is `BranchView`: it holds only the delta until a query touches an
//! affected predicate. `label(n0)` is the unaffected fast-path probe.
//! `snapshot-affected` queries an affected fact on every fully materialized
//! branch; `view-affected` uses the shared assumption overlay. The pair
//! measures the R3.2b page-sharing win and checks exact hashes.

use rheo_reason::json::Json;
use rheo_reason::measure::{current_rss_kb, git_commit, machine_json, peak_rss_kb, percentile};
use rheo_reason::{
    Answer, BranchDelta, BranchView, GroundAtom, Knowledge, Span, Tier, evaluate_owned,
    parse_program,
};
use std::process::ExitCode;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Assume,
    Retract,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Snapshot,
    View,
    SnapshotAffected,
    ViewAffected,
}

struct Outcome {
    samples: Vec<Duration>,
    queries: Vec<Duration>,
    materialize: Duration,
    total_rss: u64,
    materialized_rss: u64,
    materialize_kb: u64,
    peak_rss: u64,
    last_state_hash: u64,
    last_proof_hash: u64,
    last_facts: usize,
    last_proof_nodes: usize,
    check: String,
    check_tier: String,
    materialized: usize,
    shared: usize,
    fast_path_queries: usize,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("rheo-branch: {message}");
            ExitCode::from(3)
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut facts = 10_000usize;
    let mut branches = 10usize;
    let mut kind = Kind::Assume;
    let mut mode = Mode::Snapshot;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--facts" => {
                facts = parse_usize(args.get(index + 1), "--facts")?;
                index += 2;
            }
            "--branches" => {
                branches = parse_usize(args.get(index + 1), "--branches")?;
                index += 2;
            }
            "--kind" => {
                kind = match args.get(index + 1).map(String::as_str) {
                    Some("assume") => Kind::Assume,
                    Some("retract") => Kind::Retract,
                    Some(other) => return Err(format!("unknown kind `{other}`")),
                    None => return Err("`--kind` requires assume or retract".to_string()),
                };
                index += 2;
            }
            "--mode" => {
                mode =
                    match args.get(index + 1).map(String::as_str) {
                        Some("snapshot") => Mode::Snapshot,
                        Some("view") => Mode::View,
                        Some("snapshot-affected") => Mode::SnapshotAffected,
                        Some("view-affected") => Mode::ViewAffected,
                        Some(other) => return Err(format!("unknown mode `{other}`")),
                        None => return Err(
                            "`--mode` requires snapshot, view, snapshot-affected, or view-affected"
                                .to_string(),
                        ),
                    };
                index += 2;
            }
            "-h" | "--help" => {
                println!(
                    "usage: rheo-branch [--facts N] [--branches N] \
                     [--kind assume|retract] [--mode snapshot|view|\
                     snapshot-affected|view-affected]"
                );
                return Ok(());
            }
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    if facts < 3 {
        return Err("facts must be >= 3".to_string());
    }
    if branches > facts {
        return Err("branches must be <= facts".to_string());
    }

    let input = workload(facts);
    let program = parse_program(&input).map_err(|error| error.to_string())?;
    drop(input);
    let base = evaluate_owned(program)?;
    let base_rss = current_rss_kb();
    let base_peak = peak_rss_kb();
    let base_facts = base.complex.len();
    let base_proofs = base.proofs.len();
    let base_state = base.state_hash();
    let base_proof = base.proof_hash();

    let outcome = match mode {
        Mode::Snapshot => snapshot(&base, kind, branches)?,
        Mode::View => view(&base, kind, branches)?,
        Mode::SnapshotAffected => snapshot_affected(&base, kind, branches)?,
        Mode::ViewAffected => view_affected(&base, kind, branches)?,
    };
    let marginal = if branches == 0 {
        0
    } else {
        outcome.total_rss.saturating_sub(base_rss) / branches as u64
    };

    let report = Json::object(vec![
        (
            "command",
            Json::string(format!("rheo-branch {}", args.join(" "))),
        ),
        ("commit", Json::string(git_commit())),
        (
            "kind",
            Json::string(match kind {
                Kind::Assume => "assume",
                Kind::Retract => "retract",
            }),
        ),
        (
            "mode",
            Json::string(match mode {
                Mode::Snapshot => "snapshot",
                Mode::View => "view",
                Mode::SnapshotAffected => "snapshot-affected",
                Mode::ViewAffected => "view-affected",
            }),
        ),
        ("facts", Json::number(facts)),
        ("branches", Json::number(branches)),
        ("materialized", Json::number(outcome.materialized)),
        ("shared", Json::number(outcome.shared)),
        ("fast_path_queries", Json::number(outcome.fast_path_queries)),
        ("base_facts", Json::number(base_facts)),
        ("base_proof_nodes", Json::number(base_proofs)),
        ("base_rss_kb", Json::number(base_rss)),
        ("base_peak_rss_kb", Json::number(base_peak)),
        ("total_rss_kb", Json::number(outcome.total_rss)),
        (
            "overhead_kb",
            Json::number(outcome.total_rss.saturating_sub(base_rss)),
        ),
        (
            "materialized_rss_kb",
            Json::number(outcome.materialized_rss),
        ),
        ("materialize_kb", Json::number(outcome.materialize_kb)),
        ("peak_rss_kb", Json::number(outcome.peak_rss)),
        ("marginal_kb_per_branch", Json::number(marginal)),
        (
            "branch_p50_us",
            Json::float(percentile(&outcome.samples, 0.50) as f64 / 1_000.0),
        ),
        (
            "branch_p95_us",
            Json::float(percentile(&outcome.samples, 0.95) as f64 / 1_000.0),
        ),
        (
            "query_p50_us",
            Json::float(percentile(&outcome.queries, 0.50) as f64 / 1_000.0),
        ),
        (
            "query_p95_us",
            Json::float(percentile(&outcome.queries, 0.95) as f64 / 1_000.0),
        ),
        (
            "materialize_ms",
            Json::float(outcome.materialize.as_secs_f64() * 1_000.0),
        ),
        (
            "base_state_hash",
            Json::string(format!("{base_state:016x}")),
        ),
        (
            "base_proof_hash",
            Json::string(format!("{base_proof:016x}")),
        ),
        (
            "last_state_hash",
            Json::string(format!("{:016x}", outcome.last_state_hash)),
        ),
        (
            "last_proof_hash",
            Json::string(format!("{:016x}", outcome.last_proof_hash)),
        ),
        ("last_facts", Json::number(outcome.last_facts)),
        ("last_proof_nodes", Json::number(outcome.last_proof_nodes)),
        ("check", Json::string(outcome.check)),
        ("check_tier", Json::string(outcome.check_tier)),
        ("machine", machine_json()),
    ]);
    println!("{}", report.render());
    Ok(())
}

fn snapshot(base: &Knowledge, kind: Kind, branches: usize) -> Result<Outcome, String> {
    let mut held: Vec<Knowledge> = Vec::with_capacity(branches);
    let mut samples: Vec<Duration> = Vec::with_capacity(branches);
    for branch in 0..branches {
        let delta = delta(base, kind, branch);
        let started = Instant::now();
        held.push(base.branch(&delta)?);
        samples.push(started.elapsed());
    }
    let materialized = held.len();
    let mut outcome = match (kind, held.last()) {
        (Kind::Assume, Some(knowledge)) => check_assume(knowledge, branches)?,
        (Kind::Retract, Some(knowledge)) => check_retract(knowledge, branches)?,
        (_, None) => base_outcome(base),
    };
    outcome.samples = samples;
    outcome.materialize = outcome.samples.iter().copied().max().unwrap_or_default();
    outcome.materialized = materialized;
    outcome.total_rss = current_rss_kb();
    outcome.materialized_rss = outcome.total_rss;
    outcome.materialize_kb = 0;
    outcome.peak_rss = peak_rss_kb();
    Ok(outcome)
}

fn view(base: &Knowledge, kind: Kind, branches: usize) -> Result<Outcome, String> {
    let mut held: Vec<BranchView<'_>> = Vec::with_capacity(branches);
    let mut samples: Vec<Duration> = Vec::with_capacity(branches);
    for branch in 0..branches {
        let delta = delta(base, kind, branch);
        let started = Instant::now();
        let view = BranchView::new(base, delta);
        samples.push(started.elapsed());
        let label = atom("label", &["n0".to_string()]);
        match view.answer(&label)? {
            Answer::Proven {
                tier: Tier::Observed,
                ..
            } => {}
            other => return Err(format!("label(n0) is not observed in the view: {other:?}")),
        }
        if view.is_materialized() {
            return Err("an unaffected query materialized the view".to_string());
        }
        held.push(view);
    }
    let fast_path_queries = held.len();
    let total_rss = current_rss_kb();
    let (mut outcome, materialize) = match (kind, held.last()) {
        (Kind::Assume, Some(view)) => {
            let started = Instant::now();
            let knowledge = view.materialize()?;
            let elapsed = started.elapsed();
            (check_assume(knowledge, branches)?, elapsed)
        }
        (Kind::Retract, Some(view)) => {
            let started = Instant::now();
            let knowledge = view.materialize()?;
            let elapsed = started.elapsed();
            (check_retract(knowledge, branches)?, elapsed)
        }
        (_, None) => (base_outcome(base), Duration::ZERO),
    };
    let materialized_rss = current_rss_kb();
    outcome.samples = samples;
    outcome.materialize = materialize;
    outcome.materialized = held.iter().filter(|view| view.is_materialized()).count();
    outcome.shared = held.iter().filter(|view| view.is_shared()).count();
    outcome.fast_path_queries = fast_path_queries;
    outcome.total_rss = total_rss;
    outcome.materialized_rss = materialized_rss;
    outcome.materialize_kb = materialized_rss.saturating_sub(total_rss);
    outcome.peak_rss = peak_rss_kb();
    Ok(outcome)
}

fn snapshot_affected(base: &Knowledge, kind: Kind, branches: usize) -> Result<Outcome, String> {
    let mut held: Vec<Knowledge> = Vec::with_capacity(branches);
    let mut samples: Vec<Duration> = Vec::with_capacity(branches);
    let mut queries: Vec<Duration> = Vec::with_capacity(branches);
    for branch in 0..branches {
        let delta = delta(base, kind, branch);
        let started = Instant::now();
        let knowledge = base.branch(&delta)?;
        samples.push(started.elapsed());
        let query = affected_query(kind, branch);
        let query_started = Instant::now();
        verify_affected(kind, knowledge.answer(&query))?;
        queries.push(query_started.elapsed());
        held.push(knowledge);
    }
    let mut outcome = match (kind, held.last()) {
        (Kind::Assume, Some(knowledge)) => check_assume(knowledge, branches)?,
        (Kind::Retract, Some(knowledge)) => check_retract(knowledge, branches)?,
        (_, None) => base_outcome(base),
    };
    outcome.samples = samples;
    outcome.queries = queries;
    outcome.materialize = outcome.queries.last().copied().unwrap_or_default();
    outcome.materialized = held.len();
    outcome.total_rss = current_rss_kb();
    outcome.materialized_rss = outcome.total_rss;
    outcome.materialize_kb = 0;
    outcome.peak_rss = peak_rss_kb();
    Ok(outcome)
}

fn view_affected(base: &Knowledge, kind: Kind, branches: usize) -> Result<Outcome, String> {
    let mut held: Vec<BranchView<'_>> = Vec::with_capacity(branches);
    let mut samples: Vec<Duration> = Vec::with_capacity(branches);
    let mut queries: Vec<Duration> = Vec::with_capacity(branches);
    for branch in 0..branches {
        let delta = delta(base, kind, branch);
        let started = Instant::now();
        let view = BranchView::new(base, delta);
        samples.push(started.elapsed());
        let query = affected_query(kind, branch);
        let query_started = Instant::now();
        let answer = view.answer(&query)?;
        queries.push(query_started.elapsed());
        verify_affected(kind, answer)?;
        if !view.is_materialized() {
            return Err("affected query did not materialize the view".to_string());
        }
        held.push(view);
    }
    let mut outcome = match (kind, held.last()) {
        (Kind::Assume, Some(view)) => check_view_assume(view, branches)?,
        (Kind::Retract, Some(view)) => check_retract(view.materialize()?, branches)?,
        (_, None) => base_outcome(base),
    };
    outcome.samples = samples;
    outcome.queries = queries;
    outcome.materialize = outcome.queries.last().copied().unwrap_or_default();
    outcome.materialized = held.iter().filter(|view| view.is_materialized()).count();
    outcome.shared = held.iter().filter(|view| view.is_shared()).count();
    outcome.total_rss = current_rss_kb();
    outcome.materialized_rss = outcome.total_rss;
    outcome.materialize_kb = 0;
    outcome.peak_rss = peak_rss_kb();
    Ok(outcome)
}

fn affected_query(kind: Kind, branch: usize) -> GroundAtom {
    match kind {
        Kind::Assume => atom("two_hop", &[format!("x{branch}"), "n1".to_string()]),
        Kind::Retract => atom("edge", &[format!("n{branch}"), format!("n{}", branch + 1)]),
    }
}

fn verify_affected(kind: Kind, answer: Answer) -> Result<(), String> {
    match (kind, answer) {
        (
            Kind::Assume,
            Answer::Proven {
                tier: Tier::Hypothetical,
                ..
            },
        ) => Ok(()),
        (Kind::Retract, Answer::Unknown { .. }) => Ok(()),
        (_, other) => Err(format!("unexpected affected answer: {other:?}")),
    }
}

fn base_outcome(base: &Knowledge) -> Outcome {
    Outcome {
        samples: Vec::new(),
        queries: Vec::new(),
        materialize: Duration::ZERO,
        total_rss: 0,
        materialized_rss: 0,
        materialize_kb: 0,
        peak_rss: 0,
        last_state_hash: base.state_hash(),
        last_proof_hash: base.proof_hash(),
        last_facts: base.complex.len(),
        last_proof_nodes: base.proofs.len(),
        check: "none".to_string(),
        check_tier: "none".to_string(),
        materialized: 0,
        shared: 0,
        fast_path_queries: 0,
    }
}

fn check_assume(knowledge: &Knowledge, branches: usize) -> Result<Outcome, String> {
    let query = atom("two_hop", &[format!("x{}", branches - 1), "n1".to_string()]);
    let tier = match knowledge.answer(&query) {
        Answer::Proven { tier, .. } => tier,
        other => return Err(format!("{} is not proven: {other:?}", query.key())),
    };
    if tier != Tier::Hypothetical {
        return Err(format!(
            "{} is {tier:?}, expected Hypothetical",
            query.key()
        ));
    }
    let mut outcome = base_outcome(knowledge);
    outcome.check = query.key();
    outcome.check_tier = tier.label().to_string();
    Ok(outcome)
}

fn check_view_assume(view: &BranchView<'_>, branches: usize) -> Result<Outcome, String> {
    let query = atom("two_hop", &[format!("x{}", branches - 1), "n1".to_string()]);
    let tier = match view.answer(&query)? {
        Answer::Proven { tier, .. } => tier,
        other => return Err(format!("{} is not proven: {other:?}", query.key())),
    };
    if tier != Tier::Hypothetical {
        return Err(format!(
            "{} is {tier:?}, expected Hypothetical",
            query.key()
        ));
    }
    view.verify_shared()?;
    let mut outcome = base_outcome_view(view)?;
    outcome.check = query.key();
    outcome.check_tier = tier.label().to_string();
    Ok(outcome)
}

fn base_outcome_view(view: &BranchView<'_>) -> Result<Outcome, String> {
    Ok(Outcome {
        samples: Vec::new(),
        queries: Vec::new(),
        materialize: Duration::ZERO,
        total_rss: 0,
        materialized_rss: 0,
        materialize_kb: 0,
        peak_rss: 0,
        last_state_hash: view.state_hash()?,
        last_proof_hash: view.proof_hash()?,
        last_facts: view.fact_count()?,
        last_proof_nodes: view.proof_count()?,
        check: "none".to_string(),
        check_tier: "none".to_string(),
        materialized: 0,
        shared: 0,
        fast_path_queries: 0,
    })
}

fn check_retract(knowledge: &Knowledge, branches: usize) -> Result<Outcome, String> {
    let query = atom(
        "edge",
        &[format!("n{}", branches - 1), format!("n{branches}")],
    );
    match knowledge.answer(&query) {
        Answer::Unknown { .. } => {}
        other => return Err(format!("{} survived retraction: {other:?}", query.key())),
    }
    let mut outcome = base_outcome(knowledge);
    outcome.check = query.key();
    outcome.check_tier = "unknown".to_string();
    Ok(outcome)
}

fn delta(base: &Knowledge, kind: Kind, branch: usize) -> BranchDelta {
    match kind {
        Kind::Assume => {
            let span: Span = base.fresh_span(format!("branch{branch}"));
            BranchDelta::new().assume(
                atom("edge", &[format!("x{branch}"), "n0".to_string()]),
                span,
            )
        }
        Kind::Retract => BranchDelta::new().retract(atom(
            "edge",
            &[format!("n{branch}"), format!("n{}", branch + 1)],
        )),
    }
}

fn atom(pred: &str, args: &[String]) -> GroundAtom {
    GroundAtom::new(pred, args.to_vec())
}

fn workload(facts: usize) -> String {
    let mut input = String::from(
        "sort agent.\n\
         pred edge(agent, agent).\n\
         pred two_hop(agent, agent).\n\
         pred label(agent).\n\
         fact @src(\"label\") label(n0).\n",
    );
    for i in 0..facts {
        input.push_str(&format!("fact @src(\"s{i}\") edge(n{i}, n{}).\n", i + 1));
    }
    input.push_str("rule @src(\"r\") two_hop(?x, ?z) :- edge(?x, ?y), edge(?y, ?z).\n");
    input
}

fn parse_usize(value: Option<&String>, flag: &str) -> Result<usize, String> {
    value
        .ok_or_else(|| format!("`{flag}` requires a number"))?
        .parse()
        .map_err(|_| format!("`{flag}` requires a number"))
}
