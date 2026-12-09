//! An authored corpus for the operation-in-context measure: each decided
//! operation states its condition in words (a re-expression, never an echo),
//! is called by another operation, and is covered by a test that names it.

/// Returns `true` when the count is greater than or equal to 5.
pub fn at_least_five(x: i32) -> bool {
    count(x) >= 5
}

/// Returns `true` when the count is greater than or equal to 2.
pub fn at_least_two(x: i32) -> bool {
    count(x) >= 2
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

/// Returns `true` when `count(x) >= 7`.
pub fn echoed(x: i32) -> bool {
    count(x) >= 7
}

/// Returns the doubled count.
///
/// # Panics
///
/// Panics if `x` is negative.
pub fn doubled(x: i32) -> i32 {
    assert!(x >= 0, "negative");
    count(x) * 2
}

/// The two gates in one call, so each has an exact caller.
pub fn gates(x: i32) -> (bool, bool) {
    (at_least_five(x), at_least_two(x))
}

/// A caller for the conjunction.
pub fn conjoined(cache: Option<i32>, tail: &str) -> Option<i32> {
    conjunction(cache, tail)
}

/// A caller for the echo.
pub fn echoed_caller(x: i32) -> bool {
    echoed(x)
}

/// A caller for the guard.
pub fn doubled_caller(x: i32) -> i32 {
    doubled(x)
}

fn count(x: i32) -> i32 {
    x.abs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_least_five_is_tested() {
        assert!(at_least_five(5));
    }

    #[test]
    fn at_least_two_is_tested() {
        assert!(at_least_two(2));
    }

    #[test]
    fn conjunction_is_tested() {
        assert_eq!(conjunction(Some(3), "x"), Some(3));
        assert_eq!(conjunction(None, "x"), None);
        assert_eq!(conjunction(Some(3), ""), None);
    }

    #[test]
    fn doubled_is_tested() {
        assert_eq!(doubled(3), 6);
    }

    #[test]
    fn gates_is_tested() {
        assert_eq!(gates(5), (true, true));
    }
}
