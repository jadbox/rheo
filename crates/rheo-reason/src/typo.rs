//! One-edit typo detection: adjacent transposition only.
//!
//! A suggestion is not a merge (`0091`). `Narmi` is not `Namri`; the reader
//! says so and names the near miss. No stemming, no edit-distance threshold:
//! exactly two adjacent characters swapped, case-insensitive.

/// True when `a` and `b` differ only by one adjacent transposition.
pub fn adjacent_transposition(a: &str, b: &str) -> bool {
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    if a.len() != b.len() || a.len() < 3 || a == b {
        return false;
    }
    let mut first = None;
    for (index, (left, right)) in a.iter().zip(&b).enumerate() {
        if left != right {
            match first {
                None => first = Some(index),
                Some(start) => {
                    // Exactly two mismatches, adjacent and swapped.
                    return index == start + 1
                        && a[start] == b[index]
                        && a[index] == b[start]
                        && a[..start] == b[..start]
                        && a[index + 1..] == b[index + 1..];
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjacent_swaps_are_near_misses() {
        assert!(adjacent_transposition("Narmi", "Namri"));
        assert!(adjacent_transposition("Javdi", "Javid"));
        assert!(adjacent_transposition("Ghanmia", "Ghanima"));
    }

    #[test]
    fn other_edits_are_not_claimed_as_typos() {
        assert!(!adjacent_transposition("Narmi", "Namri "));
        assert!(!adjacent_transposition("Narm", "Namri"));
        assert!(!adjacent_transposition("Narmix", "Namri"));
        assert!(!adjacent_transposition("Bohr", "Bohr Atomic Physics"));
        assert!(!adjacent_transposition("Namri", "Namri"));
        assert!(!adjacent_transposition("Nxmi", "Namri"));
    }
}
