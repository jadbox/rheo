//! Second optimization experiment: `contains_key` + `insert` vs `entry`.
//!
//! The hard metric is hash work, counted by a custom hasher. The output map is
//! exact; wall time is printed but soft.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::hint::black_box;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const ITEMS: u64 = 1_000_000;
const ROUNDS: usize = 7;
static HASHES: AtomicUsize = AtomicUsize::new(0);

#[derive(Default)]
struct CountingHasher(u64);

impl Hasher for CountingHasher {
    fn write(&mut self, bytes: &[u8]) {
        HASHES.fetch_add(1, Ordering::Relaxed);
        for byte in bytes {
            self.0 = self.0.wrapping_mul(31).wrapping_add(u64::from(*byte));
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

type Map = HashMap<u64, u64, BuildHasherDefault<CountingHasher>>;

fn baseline(items: u64) -> Map {
    let mut map = Map::default();
    for key in 0..items {
        if map.contains_key(&key) {
            *map.get_mut(&key).expect("present") += 1;
        } else {
            map.insert(key, 1);
        }
    }
    map
}

fn candidate(items: u64) -> Map {
    let mut map = Map::default();
    for key in 0..items {
        *map.entry(key).or_insert(0) += 1;
    }
    map
}

fn hashes(run: fn(u64) -> Map) -> usize {
    HASHES.store(0, Ordering::Relaxed);
    let map = run(ITEMS);
    black_box(&map);
    HASHES.load(Ordering::Relaxed)
}

fn measure(run: fn(u64) -> Map) -> Vec<Duration> {
    let _ = black_box(run(ITEMS));
    let mut samples = Vec::with_capacity(ROUNDS);
    for _ in 0..ROUNDS {
        let started = Instant::now();
        let map = run(ITEMS);
        black_box(&map);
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
    let base_map = baseline(ITEMS);
    let cand_map = candidate(ITEMS);
    if base_map != cand_map {
        eprintln!("optimization oracle: candidate changed the map");
        return ExitCode::from(1);
    }
    let base_hashes = hashes(baseline);
    let cand_hashes = hashes(candidate);
    let base = measure(baseline);
    let cand = measure(candidate);
    let ratio = p50(&cand).as_secs_f64() / p50(&base).as_secs_f64();
    println!(
        "{{\"case\":\"entry-api\",\"items\":{ITEMS},\"rounds\":{ROUNDS},\"baseline_hashes\":{base_hashes},\"candidate_hashes\":{cand_hashes},\"baseline_p50_ns\":{},\"candidate_p50_ns\":{},\"baseline_p95_ns\":{},\"candidate_p95_ns\":{},\"ratio\":{ratio:.3},\"equivalent\":true}}",
        p50(&base).as_nanos(),
        p50(&cand).as_nanos(),
        p95(&base).as_nanos(),
        p95(&cand).as_nanos()
    );
    if enforce && cand_hashes >= base_hashes {
        eprintln!(
            "optimization oracle: candidate did not reduce hash work ({base_hashes} -> {cand_hashes})"
        );
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_rewrite_preserves_the_map() {
        assert_eq!(super::baseline(10_000), super::candidate(10_000));
    }
}
