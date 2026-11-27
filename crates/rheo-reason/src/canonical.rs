//! Canonical ground atoms and stable content hashes.
//!
//! A ground atom is the unit of truth in the complex. Its identity is its
//! content, not its insertion order. The reasoner keeps one atom per canonical
//! key and joins provenance into its support set.

use crate::syntax::{Atom, Term};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GroundAtom {
    pub pred: String,
    pub args: Vec<String>,
    pub negated: bool,
}

impl GroundAtom {
    pub fn new(pred: impl Into<String>, args: Vec<String>) -> Self {
        Self {
            pred: pred.into(),
            args,
            negated: false,
        }
    }

    /// The canonical display and identity key.
    pub fn key(&self) -> String {
        format!(
            "{}{}({})",
            if self.negated { "!" } else { "" },
            self.pred,
            self.args
                .iter()
                .map(|arg| constant_key(arg))
                .collect::<Vec<_>>()
                .join(",")
        )
    }

    /// The same distinction with the opposite orientation.
    pub fn negated(&self) -> Self {
        let mut out = self.clone();
        out.negated = !out.negated;
        out
    }
}

/// Format a constant for a canonical key. A plain identifier stays bare;
/// anything with whitespace, punctuation, or a non-ASCII character is quoted
/// and escaped, so a comma or quote cannot make the key ambiguous.
pub fn constant_key(value: &str) -> String {
    if is_plain_constant(value) {
        return value.to_string();
    }
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn is_plain_constant(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Ground an atom with a variable binding. Returns `None` if a variable is
/// unbound.
pub fn ground(atom: &Atom, binding: &BTreeMap<String, String>) -> Option<GroundAtom> {
    let mut args = Vec::with_capacity(atom.args.len());
    for term in &atom.args {
        match term {
            Term::Const(value) => args.push(value.clone()),
            Term::Var(name) => args.push(binding.get(name)?.clone()),
        }
    }
    Some(GroundAtom {
        pred: atom.pred.clone(),
        args,
        negated: atom.negated,
    })
}

/// FNV-1a 64-bit. Stable across runs and dependency-free; replace with BLAKE3
/// when the model format lands (R7).
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::parse_atom;

    #[test]
    fn ground_substitutes_variables() {
        let atom = parse_atom("sign(?a, ?d)").unwrap();
        let mut binding = BTreeMap::new();
        binding.insert("a".to_string(), "bob".to_string());
        binding.insert("d".to_string(), "treaty".to_string());
        let grounded = ground(&atom, &binding).unwrap();
        assert_eq!(grounded.key(), "sign(bob,treaty)");
    }

    #[test]
    fn negation_flips_orientation() {
        let atom = GroundAtom::new("p", vec!["bob".to_string()]);
        assert_eq!(atom.negated().key(), "!p(bob)");
        assert_eq!(atom.negated().negated(), atom);
    }

    #[test]
    fn hash_is_stable() {
        assert_eq!(fnv1a64(b"rheo"), fnv1a64(b"rheo"));
        assert_ne!(fnv1a64(b"rheo"), fnv1a64(b"Rheo"));
    }
}
