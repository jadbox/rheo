//! The model table: value algebra and collection algebra as data.
//!
//! A law states obligations (`egraph::Guards`, `FusionGuards`); this table says
//! which *model* discharges them. The axis is not the language: two languages
//! with the same rows are the same model, so a law admitted for `ordered`,
//! `pure`, `total` fires in all of them and refuses in all of them where the
//! row is false. An adapter declares rows; it never decides a mechanism.
//!
//! The rows are conservatively stated: `i32` is not total (debug overflow
//! panics), `f64` is not associative and not total, a `HashMap` has no order.
//! A law whose obligation is absent from a row refuses by name.

/// A value model: what can be assumed of its arithmetic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValueRow {
    pub name: &'static str,
    /// `(a + b) + c == a + (b + c)` for every value in the domain.
    pub associative: bool,
    /// Every operation on the domain is defined (no overflow panic, no NaN).
    pub total: bool,
    /// The value is represented exactly (no rounding).
    pub exact: bool,
}

/// A collection model: what can be assumed of its iteration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectionRow {
    pub name: &'static str,
    /// Iteration follows the source/insertion order.
    pub ordered: bool,
    /// Iteration has no side effect and does not consume the collection.
    pub pure: bool,
}

pub const VALUE_ROWS: &[ValueRow] = &[
    // IEEE floating point: the classic trap. `(a+b)+c != a+(b+c)`, and a
    // division can produce NaN/Inf.
    ValueRow {
        name: "f64",
        associative: false,
        total: false,
        exact: false,
    },
    ValueRow {
        name: "f32",
        associative: false,
        total: false,
        exact: false,
    },
    // A machine integer in debug: associative, exact, but an overflow panics.
    ValueRow {
        name: "i32",
        associative: true,
        total: false,
        exact: true,
    },
    ValueRow {
        name: "u32",
        associative: true,
        total: false,
        exact: true,
    },
    // Modular arithmetic: a total ring.
    ValueRow {
        name: "wrapping-u32",
        associative: true,
        total: true,
        exact: true,
    },
    // An exact rational: associative and exact; division by zero is undefined.
    ValueRow {
        name: "BigRational",
        associative: true,
        total: false,
        exact: true,
    },
    // Python's arbitrary-precision integer: total and exact.
    ValueRow {
        name: "py-int",
        associative: true,
        total: true,
        exact: true,
    },
    // JavaScript numbers are IEEE doubles: exact only below 2^53.
    ValueRow {
        name: "js-number",
        associative: false,
        total: false,
        exact: false,
    },
];

pub const COLLECTION_ROWS: &[CollectionRow] = &[
    CollectionRow {
        name: "Vec",
        ordered: true,
        pure: true,
    },
    CollectionRow {
        name: "array",
        ordered: true,
        pure: true,
    },
    CollectionRow {
        name: "list",
        ordered: true,
        pure: true,
    },
    CollectionRow {
        name: "BTreeMap",
        ordered: true,
        pure: true,
    },
    // JavaScript `Map`/`Set` iterate in insertion order by specification.
    CollectionRow {
        name: "js-map",
        ordered: true,
        pure: true,
    },
    // A hash map's iteration order is unspecified.
    CollectionRow {
        name: "HashMap",
        ordered: false,
        pure: true,
    },
    CollectionRow {
        name: "HashSet",
        ordered: false,
        pure: true,
    },
    CollectionRow {
        name: "set",
        ordered: false,
        pure: true,
    },
];

/// The obligations a law needs of its model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Requirement {
    pub associative: bool,
    pub total: bool,
    pub ordered: bool,
}

pub fn value_row(name: &str) -> Option<&'static ValueRow> {
    VALUE_ROWS.iter().find(|row| row.name == name)
}

pub fn collection_row(name: &str) -> Option<&'static CollectionRow> {
    COLLECTION_ROWS.iter().find(|row| row.name == name)
}

/// Does `value` over `collection` discharge the law's obligations? A missing
/// row refuses: an undeclared model is not a default.
/// Returns `true` when `(!need.associative || value.associative) && (!need.total || value.total) && (!need.ordered || collection.ordered)`.
pub fn admits(value: &str, collection: &str, need: Requirement) -> bool {
    let Some(value) = value_row(value) else {
        return false;
    };
    let Some(collection) = collection_row(collection) else {
        return false;
    };
    (!need.associative || value.associative)
        && (!need.total || value.total)
        && (!need.ordered || collection.ordered)
}

/// The obligations of a **reorder** law: two folds fused into one pass that
/// changes the arithmetic order must be associative and total, or the result
/// is not the source's value.
pub const REORDER: Requirement = Requirement {
    associative: true,
    total: true,
    ordered: false,
};

/// The obligations of a **fusion** law that keeps the source order: only an
/// ordered, pure iteration is needed; the arithmetic is untouched.
pub const FUSION: Requirement = Requirement {
    associative: false,
    total: false,
    ordered: true,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reorder_law_is_refused_on_ieee_floats() {
        assert!(!admits("f64", "Vec", REORDER));
        assert!(!admits("js-number", "array", REORDER));
    }

    #[test]
    fn a_reorder_law_is_admitted_on_a_total_ring() {
        assert!(admits("wrapping-u32", "Vec", REORDER));
        assert!(admits("py-int", "list", REORDER));
        // A machine integer is associative but not total: overflow panics.
        assert!(!admits("u32", "Vec", REORDER));
    }

    #[test]
    fn a_fusion_law_needs_order_not_associativity() {
        // The source order is kept, so `f64` fuses (this is the measured
        // corpus law) and a hash map does not.
        assert!(admits("f64", "Vec", FUSION));
        assert!(admits("f64", "js-map", FUSION));
        assert!(!admits("f64", "HashMap", FUSION));
        assert!(!admits("f64", "set", FUSION));
    }

    #[test]
    fn an_undeclared_model_refuses() {
        assert!(!admits("decimal128", "Vec", REORDER));
        assert!(!admits("f64", "rope", FUSION));
    }
}
