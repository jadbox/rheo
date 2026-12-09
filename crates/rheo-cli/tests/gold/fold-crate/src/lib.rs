//! A real certificate site: a stable sort by key followed by the first
//! element. The e-graph law rewrites it to `min_by_key`, and the naming test
//! is the oracle.

/// Returns the name with the smallest length, keeping source order among
/// equal lengths.
pub fn shortest_name<'a>(names: &'a [(&'a str, usize)]) -> Option<&'a str> {
    let mut candidates: Vec<(&str, usize)> = names.to_vec();
    if let Some((name, _)) = candidates.iter().min_by_key(|(_, length)| *length) {
        return Some(name);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortest_name_keeps_source_order_among_equal_lengths() {
        let names = [("bob", 3), ("amy", 3), ("cat", 3)];
        assert_eq!(shortest_name(&names), Some("bob"));
    }

    #[test]
    fn shortest_name_finds_the_smallest() {
        let names = [("alpha", 5), ("be", 2), ("gamma", 5)];
        assert_eq!(shortest_name(&names), Some("be"));
    }
}
