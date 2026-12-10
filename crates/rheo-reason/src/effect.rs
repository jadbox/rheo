//! Effect classes and liveness: one judgment, many projections.
//!
//! An effect class is the set of ways a call is visible outside its caller's
//! returned value. `pure` is the empty set; `idempotent` repeats to the same
//! state; `observable` to another observation; `fallible` to another failure
//! opportunity. `Unknown` absorbs and is the default: absence of a class is
//! never purity.
//!
//! Liveness is a separate judgment on a value: a result is dead only when no
//! read reaches the return, an effect argument, an escaping store, or a call
//! of unknown class. Removal requires `Dead`, not `not Live`.
//!
//! The engine owns both judgments. The adapter supplies the declaration
//! (`@pure`, `# Effects: pure`) as data; no function name lives here.

/// The ways a call is visible outside the caller's returned value. `pure` is
/// all-false, so a set always means "known".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EffectSet {
    pub idempotent: bool,
    pub observable: bool,
    pub fallible: bool,
}

impl EffectSet {
    /// The empty set: no way to observe the call.
    pub const PURE: Self = Self {
        idempotent: false,
        observable: false,
        fallible: false,
    };

    /// The union of two observations: a call is visible if either does.
    pub fn join(self, other: Self) -> Self {
        Self {
            idempotent: self.idempotent || other.idempotent,
            observable: self.observable || other.observable,
            fallible: self.fallible || other.fallible,
        }
    }
}

/// A callee's declared class. `Unknown` is the default and absorbs every join.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Class {
    #[default]
    Unknown,
    Known(EffectSet),
}

impl Class {
    pub const PURE: Self = Self::Known(EffectSet::PURE);
    /// Repeats to the same state: the one class a finite loop may collapse.
    pub const IDEMPOTENT: Self = Self::Known(EffectSet {
        idempotent: true,
        observable: false,
        fallible: false,
    });

    /// Whether the call has no way to be observed: the only class that makes a
    /// discarded result removable.
    /// Returns `true` when `self` is equal to Self::PURE.
    pub fn is_pure(self) -> bool {
        self == Self::PURE
    }

    /// Repeating the body does not add an observation: exactly `idempotent`,
    /// with no observable or fallible part. `pure` is not idempotent here; the
    /// loop law accepts either, because the empty set also repeats safely.
    /// Returns `true` when `self` is equal to Self::IDEMPOTENT.
    pub fn is_idempotent(self) -> bool {
        self == Self::IDEMPOTENT
    }

    /// The class of a call: the callee's class joined with its arguments'. An
    /// unknown part makes the whole call unknown.
    pub fn join(self, other: Self) -> Self {
        match (self, other) {
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            (Self::Known(left), Self::Known(right)) => Self::Known(left.join(right)),
        }
    }
}

/// Whether a value reaches an observer. The three-valued answer is not a
/// boolean: a use the dataflow cannot traverse is `Unknown`, and a rewrite
/// requires `Dead`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Liveness {
    Live,
    Dead,
    Unknown,
}

/// Whether a closed body is pure by construction: it returns a value built
/// from parameters, literals, comparisons, logical operators, `typeof`, and a
/// ternary, with no call, member access, index, arithmetic, mutation, macro,
/// allocation, or async/exception operator.
///
/// This is a bounded claim, not a proof. A coercion that throws (`x > 0` on an
/// object whose `valueOf` throws) or a debug overflow is the falsifier; the
/// covering test is the oracle, and an unannotated body that does not pass
/// this test stays `Unknown`.
/// Returns `true` when `!(text.is_empty()) && !(text.contains(cue)) && !(ch == '(') && !(ch == '!' && matches!(text[at + 1..].chars().next(), Some('(' | '[')))`.
pub fn closed_body_is_pure(body: &str) -> bool {
    let text = body.trim().trim_end_matches(';').trim();
    if text.is_empty() {
        return false;
    }
    for cue in [
        "await ", "yield ", "throw ", "new ", "async ", "=>", "++", "--", ".", "[", " + ", " - ",
        " * ", " / ", " % ", " += ", " -= ", " = ",
    ] {
        if text.contains(cue) {
            return false;
        }
    }
    for (at, ch) in text.char_indices() {
        if ch == '(' {
            let before = text[..at].trim_end();
            if before
                .chars()
                .last()
                .is_some_and(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | ')' | ']'))
            {
                return false;
            }
        }
        if ch == '!' && matches!(text[at + 1..].chars().next(), Some('(' | '[')) {
            return false;
        }
    }
    true
}

/// The class a callee declares, supplied by the adapter that read the source.
pub trait CalleeClass {
    fn class(&self, callee: &str) -> Class;
}

/// A map of declared classes, for adapters and tests. A path falls back to its
/// last segment, so `math.double` finds `double` when the adapter has no path.
#[derive(Clone, Debug, Default)]
pub struct Declared {
    classes: std::collections::BTreeMap<String, Class>,
}

impl Declared {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, name: impl Into<String>, class: Class) {
        self.classes.insert(name.into(), class);
    }
}

impl CalleeClass for Declared {
    fn class(&self, callee: &str) -> Class {
        let last = callee.rsplit('.').next().unwrap_or(callee);
        self.classes
            .get(callee)
            .or_else(|| self.classes.get(last))
            .copied()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_absorbs_and_pure_is_the_empty_set() {
        assert_eq!(Class::PURE.join(Class::PURE), Class::PURE);
        assert_eq!(Class::PURE.join(Class::Unknown), Class::Unknown);
        assert!(Class::PURE.is_pure());
        assert!(!Class::Unknown.is_pure());
        let observable = Class::Known(EffectSet {
            observable: true,
            ..EffectSet::PURE
        });
        assert_eq!(observable.join(Class::PURE), observable);
        assert!(!observable.is_pure());
    }

    #[test]
    fn idempotent_is_one_class_and_not_pure() {
        assert!(Class::IDEMPOTENT.is_idempotent());
        assert!(!Class::IDEMPOTENT.is_pure());
        assert!(!Class::PURE.is_idempotent());
        assert!(!Class::Unknown.is_idempotent());
        let observable = Class::Known(EffectSet {
            idempotent: true,
            observable: true,
            ..EffectSet::PURE
        });
        assert!(!observable.is_idempotent());
    }

    #[test]
    fn a_closed_body_is_pure_only_when_nothing_can_observe_it() {
        assert!(closed_body_is_pure("x > 0"));
        assert!(closed_body_is_pure("typeof value === \"string\""));
        assert!(closed_body_is_pure("return x < 0 ? -1 : 1;"));
        // A call, a member read, an index, arithmetic, or a mutation keeps the
        // body Unknown: each can observe or fail.
        assert!(!closed_body_is_pure("Math.abs(x)"));
        assert!(!closed_body_is_pure("x.length"));
        assert!(!closed_body_is_pure("xs[0]"));
        assert!(!closed_body_is_pure("x * 2"));
        assert!(!closed_body_is_pure("x += 1"));
        assert!(!closed_body_is_pure("println!(x)"));
    }

    #[test]
    fn a_path_finds_its_last_segment() {
        let mut declared = Declared::new();
        declared.insert("double", Class::PURE);
        assert!(declared.class("math.double").is_pure());
        assert_eq!(declared.class("other"), Class::Unknown);
    }
}
