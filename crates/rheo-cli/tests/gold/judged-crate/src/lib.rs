//! An authored corpus for the operation-in-context measure: each operation
//! states its condition in words (a re-expression, never an echo), is called
//! by another operation, and is covered by a test that names it.

/// Returns `true` when the count is greater than or equal to 5.
pub fn at_least_five(x: i32) -> bool {
    count(x) >= 5
}

/// Returns `true` when the count is greater than or equal to 2.
pub fn at_least_two(x: i32) -> bool {
    count(x) >= 2
}

/// The two gates in one call, so each has an exact caller.
pub fn gates(x: i32) -> (bool, bool) {
    (at_least_five(x), at_least_two(x))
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
    fn gates_is_tested() {
        assert_eq!(gates(5), (true, true));
    }
}
