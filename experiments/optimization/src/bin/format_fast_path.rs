//! Fourth optimization experiment: `format!` in a loop vs a reused buffer.
//!
//! Hard metric: allocation count. Output bytes must be identical.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::hint::black_box;
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const ITEMS: usize = 200_000;
const ROUNDS: usize = 7;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

struct Counting;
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

fn baseline(items: usize) -> String {
    let mut out = String::new();
    for value in 0..items {
        out.push_str(&format!("{value},"));
    }
    out
}

fn candidate(items: usize) -> String {
    let mut out = String::with_capacity(items * 8);
    for value in 0..items {
        write!(&mut out, "{value},").expect("write");
    }
    out
}

fn allocations(run: fn(usize) -> String) -> usize {
    ALLOCS.store(0, Ordering::Relaxed);
    let out = run(ITEMS);
    black_box(&out);
    ALLOCS.load(Ordering::Relaxed)
}

fn measure(run: fn(usize) -> String) -> Vec<Duration> {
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

fn main() -> ExitCode {
    let enforce = std::env::args().any(|arg| arg == "--enforce");
    let base_text = baseline(ITEMS);
    let cand_text = candidate(ITEMS);
    if base_text != cand_text {
        eprintln!("optimization oracle: candidate changed the bytes");
        return ExitCode::from(1);
    }
    let base_allocs = allocations(baseline);
    let cand_allocs = allocations(candidate);
    let base = measure(baseline);
    let cand = measure(candidate);
    let ratio = p50(&cand).as_secs_f64() / p50(&base).as_secs_f64();
    println!(
        "{{\"case\":\"format-fast-path\",\"items\":{ITEMS},\"rounds\":{ROUNDS},\"baseline_allocations\":{base_allocs},\"candidate_allocations\":{cand_allocs},\"baseline_p50_ns\":{},\"candidate_p50_ns\":{},\"baseline_p95_ns\":{},\"candidate_p95_ns\":{},\"ratio\":{ratio:.3},\"equivalent\":true}}",
        p50(&base).as_nanos(),
        p50(&cand).as_nanos(),
        p95(&base).as_nanos(),
        p95(&cand).as_nanos()
    );
    if enforce && cand_allocs >= base_allocs {
        eprintln!(
            "optimization oracle: candidate did not reduce allocations ({base_allocs} -> {cand_allocs})"
        );
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_rewrite_preserves_the_bytes() {
        assert_eq!(super::baseline(10_000), super::candidate(10_000));
    }
}
