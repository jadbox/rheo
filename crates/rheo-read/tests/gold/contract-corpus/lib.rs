//! An authored contract corpus: docs state their conditions in words, and the
//! bodies implement them. It is the positive control for the two-sided
//! judgment — a worded condition proves, a wrong one finds, an echo is
//! labelled, and an unworded paraphrase refuses rather than guessing.

/// Returns `true` when `count(x) >= 2`.
pub fn echoed(x: i32) -> bool {
    count(x) >= 2
}

/// Returns `true` when count(x) is greater than or equal to 5.
pub fn at_least_five(x: i32) -> bool {
    count(x) >= 5
}

/// Returns `true` when count(x) is greater than or equal to 7.
pub fn wrong_threshold(x: i32) -> bool {
    count(x) >= 5
}

/// Returns the value when `cache` is present; `tail` is not empty. Otherwise
/// `None`.
pub fn conjunction(cache: Option<i32>, tail: &str) -> Option<i32> {
    if cache.is_none() {
        return None;
    }
    if tail.is_empty() {
        return None;
    }
    Some(cache.unwrap_or(0))
}

/// Returns the value when `cache` is present; `tail` is empty. Otherwise
/// `None`.
pub fn conjunction_wrong(cache: Option<i32>, tail: &str) -> Option<i32> {
    if cache.is_none() {
        return None;
    }
    if tail.is_empty() {
        return None;
    }
    Some(cache.unwrap_or(0))
}

/// Returns the doubled count.
///
/// # Panics
///
/// Panics if `x` is negative.
pub fn panics_when_negative(x: i32) -> i32 {
    assert!(x >= 0, "negative");
    count(x) * 2
}

fn count(x: i32) -> i32 {
    x.abs()
}
