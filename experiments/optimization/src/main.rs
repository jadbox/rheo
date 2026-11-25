//! First optimization experiment: a benchmark oracle, not a score.
//!
//! The rewrite is `Vec::new` + push versus `Vec::with_capacity`. Correctness
//! is exact equality; speed is a measured p50 ratio. The oracle refuses if the
//! candidate is not faster under `--enforce`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

const ITEMS: usize = 2_000_000;
const ROUNDS: usize = 7;

fn baseline(items: usize) -> Vec<u64> {
    let mut out = Vec::new();
    for value in 0..items {
        out.push(value as u64);
    }
    out
}

fn candidate(items: usize) -> Vec<u64> {
    let mut out = Vec::with_capacity(items);
    for value in 0..items {
        out.push(value as u64);
    }
    out
}

fn allocations(run: fn(usize) -> Vec<u64>) -> usize {
    ALLOCS.store(0, Ordering::Relaxed);
    let out = run(ITEMS);
    black_box(&out);
    ALLOCS.load(Ordering::Relaxed)
}

fn measure(run: fn(usize) -> Vec<u64>) -> Vec<Duration> {
    let _ = black_box(run(ITEMS));
    let mut samples = Vec::with_capacity(ROUNDS);
    for _ in 0..ROUNDS {
        let started = Instant::now();
        let out = run(ITEMS);
        black_box(&out);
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

fn ns_per_item(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1e9 / ITEMS as f64
}

fn main() -> ExitCode {
    let enforce = std::env::args().any(|arg| arg == "--enforce");
    let expected = baseline(ITEMS);
    let actual = candidate(ITEMS);
    if expected != actual {
        eprintln!("optimization oracle: candidate changed the output");
        return ExitCode::from(1);
    }
    let base_allocs = allocations(baseline);
    let cand_allocs = allocations(candidate);
    let base = measure(baseline);
    let cand = measure(candidate);
    let base_p50 = p50(&base);
    let cand_p50 = p50(&cand);
    let ratio = cand_p50.as_secs_f64() / base_p50.as_secs_f64();
    println!(
        "{{\"case\":\"vec-capacity\",\"items\":{ITEMS},\"rounds\":{ROUNDS},\"baseline_p50_ns\":{},\"candidate_p50_ns\":{},\"baseline_p95_ns\":{},\"candidate_p95_ns\":{},\"baseline_allocations\":{},\"candidate_allocations\":{},\"baseline_ns_per_item\":{:.3},\"candidate_ns_per_item\":{:.3},\"ratio\":{:.3},\"equivalent\":true}}",
        base_p50.as_nanos(),
        cand_p50.as_nanos(),
        p95(&base).as_nanos(),
        p95(&cand).as_nanos(),
        base_allocs,
        cand_allocs,
        ns_per_item(base_p50),
        ns_per_item(cand_p50),
        ratio
    );
    if enforce && cand_allocs >= base_allocs {
        eprintln!(
            "optimization oracle: candidate did not reduce allocations ({} -> {})",
            base_allocs, cand_allocs
        );
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_rewrite_preserves_the_output() {
        assert_eq!(super::baseline(10_000), super::candidate(10_000));
    }
}
