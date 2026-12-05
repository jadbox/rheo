//! S3.3 holdout: Rust iterator reductions, never used by the corpus.
//!
//! The AST lens reads accumulator and build loops; these two iterator chains
//! are its named boundary. No external dependencies.

/// How many samples sit below the alarm threshold.
pub fn count_below(samples: &[i64], threshold: i64) -> usize {
    samples
        .iter()
        .copied()
        .filter(|sample| *sample < threshold)
        .count()
}

/// The sum of the squared magnitudes.
pub fn total_square(samples: &[i64]) -> i64 {
    samples.iter().copied().map(|sample| sample * sample).sum()
}
