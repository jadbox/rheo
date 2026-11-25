//! Third optimization experiment: remove a clone when a borrow suffices.
//!
//! The hard metric is clone count. Output equality is exact; wall time is soft.

use std::hint::black_box;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const ITEMS: usize = 2_000_000;
const ROUNDS: usize = 7;
static CLONES: AtomicUsize = AtomicUsize::new(0);

struct Payload {
    values: Vec<u64>,
}

impl Clone for Payload {
    fn clone(&self) -> Self {
        CLONES.fetch_add(1, Ordering::Relaxed);
        Self {
            values: self.values.clone(),
        }
    }
}

impl Payload {
    fn new() -> Self {
        Self {
            values: (0..ITEMS as u64).collect(),
        }
    }
}

fn baseline(payload: &Payload) -> u64 {
    let owned = payload.clone();
    owned.values.iter().copied().sum()
}

fn candidate(payload: &Payload) -> u64 {
    payload.values.iter().copied().sum()
}

fn clones(run: fn(&Payload) -> u64, payload: &Payload) -> usize {
    CLONES.store(0, Ordering::Relaxed);
    black_box(run(payload));
    CLONES.load(Ordering::Relaxed)
}

fn measure(run: fn(&Payload) -> u64, payload: &Payload) -> Vec<Duration> {
    let _ = black_box(run(payload));
    let mut samples = Vec::with_capacity(ROUNDS);
    for _ in 0..ROUNDS {
        let started = Instant::now();
        black_box(run(payload));
        samples.push(started.elapsed());
    }
    samples.sort();
    samples
}

fn p50(samples: &[Duration]) -> Duration {
    samples[samples.len() / 2]
}

fn p95(samples: &[Duration]) -> Duration {
    let index = ((samples.len() as f64 * 0.95).ceil() as usize).saturating_sub(1);
    samples[index.min(samples.len() - 1)]
}

fn main() -> ExitCode {
    let enforce = std::env::args().any(|arg| arg == "--enforce");
    let payload = Payload::new();
    let base_value = baseline(&payload);
    let cand_value = candidate(&payload);
    if base_value != cand_value {
        eprintln!("optimization oracle: candidate changed the output");
        return ExitCode::from(1);
    }
    let base_clones = clones(baseline, &payload);
    let cand_clones = clones(candidate, &payload);
    let base = measure(baseline, &payload);
    let cand = measure(candidate, &payload);
    let ratio = p50(&cand).as_secs_f64() / p50(&base).as_secs_f64();
    println!(
        "{{\"case\":\"clone-removal\",\"items\":{ITEMS},\"rounds\":{ROUNDS},\"baseline_clones\":{base_clones},\"candidate_clones\":{cand_clones},\"baseline_p50_ns\":{},\"candidate_p50_ns\":{},\"baseline_p95_ns\":{},\"candidate_p95_ns\":{},\"ratio\":{ratio:.3},\"equivalent\":true}}",
        p50(&base).as_nanos(),
        p50(&cand).as_nanos(),
        p95(&base).as_nanos(),
        p95(&cand).as_nanos()
    );
    if enforce && cand_clones >= base_clones {
        eprintln!(
            "optimization oracle: candidate did not reduce clones ({base_clones} -> {cand_clones})"
        );
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_rewrite_preserves_the_sum() {
        let payload = super::Payload::new();
        assert_eq!(super::baseline(&payload), super::candidate(&payload));
    }
}
