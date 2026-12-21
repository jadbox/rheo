//! The unit of selection: a **feature**, not a function.
//!
//! A realization claims a contract by passing the feature's witnesses, not by
//! matching a shape. The engine keeps only realizations whose witness passed,
//! drops the dominated ones, and extracts the minimum of the declared resource
//! order. A cheaper body that fails a witness is refused and named: no witness,
//! no selection.
//!
//! This is the half `simplify` lacks. A duplicate cut removes copies of one
//! operation; this chooses *which* operation the feature is. The order is the
//! e-graph's (`ResourceProfile::dominates`); a trade is resolved by the declared
//! lexicographic order `passes`, `comparisons`, `allocs`, `extra_space`, then
//! name, so the choice is deterministic and stated.

use crate::refine::ResourceProfile;

/// What the witness grid said about one realization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Witness {
    /// Every case agreed; `cases` is the grid width the proof ran.
    Passed { cases: usize },
    /// A case disagreed; `first` names it, so the receipt is citable.
    Failed { cases: usize, first: String },
    /// No proof was run (no oracle, or the law refused before the grid).
    Unproved,
}

/// One way to realize the feature, with its claim and its cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Realization {
    pub name: String,
    pub profile: ResourceProfile,
    pub witness: Witness,
}

/// The function's place in the whole, as the third clause of the definition
/// states it: a realization is a candidate only when its **role permits the
/// change**. An oracle is the slow side of a differential — folding it deletes
/// the witness; an entry point is the program's boundary; a planned deletion is
/// not a redundancy. Only production code may be replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Production,
    Oracle,
    Entry,
}

impl Role {
    fn label(self) -> &'static str {
        match self {
            Role::Production => "production",
            Role::Oracle => "oracle",
            Role::Entry => "entry",
        }
    }

    /// Only production code may be replaced: the other roles are refusals.
    fn permits_change(self) -> bool {
        matches!(self, Role::Production)
    }
}

/// The feature: a contract, the witnesses that define it, and the candidate
/// realizations. The contract is a citation in words; the witnesses are what
/// make it checkable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feature {
    pub name: String,
    pub contract: String,
    pub witnesses: Vec<String>,
    pub realizations: Vec<Realization>,
    /// The function's place in the whole. A non-production role refuses every
    /// realization before a witness is read.
    pub role: Role,
}

/// The verdict: a selected realization with its cost and grid, a refusal that
/// names every failed candidate, or `Unknown` when the question is not posed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Selected {
        name: String,
        profile: ResourceProfile,
        cases: usize,
    },
    Refused {
        tried: usize,
        reasons: Vec<String>,
    },
    Unknown(&'static str),
}

/// Choose the realization the feature's witnesses admit, minimum first.
///
/// The order, in words: a realization with no passed witness is not a
/// candidate; a dominated candidate is dropped; among the remainder the
/// declared lexicographic order decides (passes first), then the name breaks a
/// tie. A feature with no witnesses is `Unknown`, never a vacuous proof.
pub fn choose(feature: &Feature) -> Choice {
    if !feature.role.permits_change() {
        return Choice::Refused {
            tried: feature.realizations.len(),
            reasons: vec![format!(
                "role: {} — the place does not permit the change",
                feature.role.label()
            )],
        };
    }
    if feature.realizations.is_empty() {
        return Choice::Unknown("no realization claims the feature");
    }
    if feature.witnesses.is_empty() {
        return Choice::Unknown("no witness names the contract");
    }
    let mut reasons = Vec::new();
    let mut eligible: Vec<&Realization> = Vec::new();
    for realization in &feature.realizations {
        match &realization.witness {
            Witness::Passed { .. } => eligible.push(realization),
            Witness::Failed { first, .. } => {
                reasons.push(format!("{}: failed `{first}`", realization.name));
            }
            Witness::Unproved => {
                reasons.push(format!("{}: no witness", realization.name));
            }
        }
    }
    if eligible.is_empty() {
        return Choice::Refused {
            tried: feature.realizations.len(),
            reasons,
        };
    }
    let winners: Vec<&Realization> = eligible
        .iter()
        .copied()
        .filter(|realization| {
            !eligible.iter().any(|other| {
                other.name != realization.name
                    && other.profile.dominates(&realization.profile) == Some(true)
            })
        })
        .collect();
    let best = winners
        .into_iter()
        .min_by(|a, b| (a.profile, &a.name).cmp(&(b.profile, &b.name)))
        .expect("an eligible realization is its own winner");
    let cases = match &best.witness {
        Witness::Passed { cases } => *cases,
        _ => 0,
    };
    Choice::Selected {
        name: best.name.clone(),
        profile: best.profile,
        cases,
    }
}

/// A filter-count over one zipped collection: the atom the per-class rescan
/// repeats per class. Parsed from the Spec's code literal, not from source
/// layout.
struct FilterCount {
    collection: String,
    collection2: String,
    left: String,
    right: String,
    predicate: String,
}

fn filter_count(value: &str) -> Option<FilterCount> {
    let value = value.trim().trim_matches('`').trim();
    let body = value.strip_suffix(".count()")?;
    // The filter's own closing paren: `…filter(|(p, q)| PRED).count()`.
    let body = body.strip_suffix(')')?;
    let (head, predicate) = body.rsplit_once(".filter(|(")?;
    let (pattern, predicate) = predicate.split_once(")| ")?;
    let (left, right) = pattern.split_once(", ")?;
    let (collection, rest) = head.split_once(".iter().zip(")?;
    let collection2 = rest.strip_suffix(".iter())")?;
    Some(FilterCount {
        collection: collection.to_string(),
        collection2: collection2.to_string(),
        left: left.to_string(),
        right: right.to_string(),
        predicate: predicate.trim().to_string(),
    })
}

impl FilterCount {
    /// `**p == class && **q == class`, either side first.
    fn conjunction_of(&self, class: &str) -> bool {
        let (p, q) = (&self.left, &self.right);
        self.predicate == format!("**{p} == {class} && **{q} == {class}")
            || self.predicate == format!("**{q} == {class} && **{p} == {class}")
    }

    /// `**p == class || **q == class`, either side first.
    fn disjunction_of(&self, class: &str) -> bool {
        let (p, q) = (&self.left, &self.right);
        self.predicate == format!("**{p} == {class} || **{q} == {class}")
            || self.predicate == format!("**{q} == {class} || **{p} == {class}")
    }
}

/// Synthesize the one-pass histogram from the **contract** (`Spec`), not from
/// the source's line layout. The shape is the per-class rescan:
///
/// ```text
/// loop <class> in 0..<classes>
///   bind <inter> to <A>.iter().zip(<B>.iter()).filter(… && …).count()
///   bind <union> to <A>.iter().zip(<B>.iter()).filter(… || …).count()
///   when <union> > 0
///     add <inter> / <union> to <sum>
///     add 1 to <used>
/// ```
///
/// The emitter is the line law's own (`optimize::histogram_block`), so the two
/// recognizers cannot drift; only the recognition is contract-level. A body
/// whose filter expressions span one line, or whose accumulator is
/// `sum = sum + …`, has the same Spec and therefore the same alternative. Any
/// other shape is `None`.
pub fn histogram_body_from_spec(spec: &crate::spec::Spec) -> Option<String> {
    let start = spec
        .effects
        .iter()
        .position(|effect| effect.kind == "loop")?;
    let loop_effect = &spec.effects[start];
    let (lower, classes) = loop_effect.relation.split_once("..")?;
    if lower.trim() != "0" || classes.trim().is_empty() {
        return None;
    }
    let class = loop_effect.subject.trim();
    if class.is_empty() {
        return None;
    }
    // The loop body: until its matching `endloop`, nesting-aware.
    let mut depth = 0usize;
    let mut end = None;
    for (index, effect) in spec.effects.iter().enumerate().skip(start) {
        match effect.kind {
            "loop" => depth += 1,
            "endloop" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    end = Some(index);
                    break;
                }
            }
            _ => {}
        }
    }
    let body = &spec.effects[start + 1..end?];
    let counts: Vec<(&str, FilterCount)> = body
        .iter()
        .filter(|effect| effect.kind == "bind" && effect.object == "let")
        .filter_map(|effect| {
            let count = filter_count(&effect.relation)?;
            Some((effect.subject.trim(), count))
        })
        .collect();
    let mut inter = None;
    let mut union = None;
    let mut collection = None;
    for (name, count) in &counts {
        if count.conjunction_of(class) {
            inter = Some(*name);
            collection = Some((count.collection.clone(), count.collection2.clone()));
        } else if count.disjunction_of(class) {
            union = Some(*name);
            collection = Some((count.collection.clone(), count.collection2.clone()));
        }
    }
    let (inter, union) = (inter?, union?);
    let (arr_a, arr_b) = collection?;
    // The guard and the two accumulations, named by the contract.
    let when = body
        .iter()
        .find(|effect| effect.kind == "when" && effect.subject.trim() == format!("{union} > 0"))?;
    let _ = when;
    let mut sum = None;
    let mut used = None;
    // `t += v` and `t = t + v` are one accumulation in two spellings; the
    // Spec keeps the clause the source wrote, so the contract reads both.
    let accumulates = |effect: &crate::spec::Effect, target: &str, value: &str| {
        let object = effect.object.trim().trim_matches('`').trim();
        match effect.relation.as_str() {
            "add" => object == value,
            "set" => object == format!("{target} + {value}"),
            _ => false,
        }
    };
    for effect in body {
        if effect.kind != "state" {
            continue;
        }
        let target = effect.subject.trim();
        if accumulates(effect, target, &format!("{inter} as f64 / {union} as f64")) {
            sum = Some(target);
        } else if accumulates(effect, target, "1") {
            used = Some(target);
        }
    }
    let (sum, used) = (sum?, used?);
    // The function's own tail, reused verbatim: the alternative changes the
    // loop's order, not the answer's shape.
    let tail = spec
        .effects
        .iter()
        .rev()
        .find(|effect| effect.kind == "return" || effect.kind == "value")?;
    let tail = tail.object.trim().trim_matches('`').trim();
    if tail.is_empty() {
        return None;
    }
    let block = crate::optimize::histogram_block(
        "",
        &crate::optimize::HistogramNames {
            sum,
            used,
            inter,
            union,
            class,
            classes: classes.trim(),
            arr_a: &arr_a,
            arr_b: &arr_b,
        },
    );
    Some(format!("{block}\n{tail}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refine::Cost;

    fn profile(passes: u32, comparisons: Cost) -> ResourceProfile {
        ResourceProfile {
            passes,
            comparisons,
            allocs: Cost::Zero,
            extra_space: Cost::Const,
        }
    }

    fn feature(realizations: Vec<Realization>) -> Feature {
        Feature {
            role: Role::Production,
            name: "a feature".to_string(),
            contract: "the contract".to_string(),
            witnesses: vec!["the grid".to_string()],
            realizations,
        }
    }

    /// The role clause: an oracle's realization is refused before a witness is
    /// read — the slow side of a differential is never folded, however cheap a
    /// replacement claims to be.
    #[test]
    fn a_non_production_role_refuses_every_realization() {
        let mut trial = feature(vec![Realization {
            name: "one_pass".to_string(),
            profile: ResourceProfile {
                passes: 1,
                comparisons: Cost::Linear,
                allocs: Cost::Zero,
                extra_space: Cost::Const,
            },
            witness: Witness::Passed { cases: 6 },
        }]);
        trial.role = Role::Oracle;
        match choose(&trial) {
            Choice::Refused { tried, reasons } => {
                assert_eq!(tried, 1);
                assert_eq!(reasons.len(), 1);
                assert!(reasons[0].contains("role: oracle"), "{reasons:?}");
            }
            other => panic!("an oracle realization was selected: {other:?}"),
        }
        trial.role = Role::Entry;
        assert!(matches!(choose(&trial), Choice::Refused { .. }));
        trial.role = Role::Production;
        assert!(matches!(choose(&trial), Choice::Selected { .. }));
    }

    #[test]
    fn the_dominated_passing_realization_is_not_selected() {
        let feature = feature(vec![
            Realization {
                name: "two passes".to_string(),
                profile: profile(2, Cost::Linear),
                witness: Witness::Passed { cases: 85 },
            },
            Realization {
                name: "one pass".to_string(),
                profile: profile(1, Cost::Linear),
                witness: Witness::Passed { cases: 85 },
            },
        ]);
        assert_eq!(
            choose(&feature),
            Choice::Selected {
                name: "one pass".to_string(),
                profile: profile(1, Cost::Linear),
                cases: 85
            }
        );
    }

    #[test]
    fn a_cheaper_realization_without_a_witness_is_refused_and_named() {
        let case = feature(vec![
            Realization {
                name: "two passes".to_string(),
                profile: profile(2, Cost::Linear),
                witness: Witness::Passed { cases: 85 },
            },
            Realization {
                name: "one pass".to_string(),
                profile: profile(1, Cost::Linear),
                witness: Witness::Unproved,
            },
        ]);
        assert_eq!(
            choose(&case),
            Choice::Selected {
                name: "two passes".to_string(),
                profile: profile(2, Cost::Linear),
                cases: 85
            }
        );
        let only_unproved = feature(vec![Realization {
            name: "one pass".to_string(),
            profile: profile(1, Cost::Linear),
            witness: Witness::Unproved,
        }]);
        assert_eq!(
            choose(&only_unproved),
            Choice::Refused {
                tried: 1,
                reasons: vec!["one pass: no witness".to_string()]
            }
        );
    }

    #[test]
    fn a_failed_witness_is_named_and_never_selected() {
        let feature = feature(vec![Realization {
            name: "histogram".to_string(),
            profile: profile(1, Cost::Linear),
            witness: Witness::Failed {
                cases: 4,
                first: "labels [2, 2]".to_string(),
            },
        }]);
        assert_eq!(
            choose(&feature),
            Choice::Refused {
                tried: 1,
                reasons: vec!["histogram: failed `labels [2, 2]`".to_string()]
            }
        );
    }

    #[test]
    fn an_unposed_feature_is_unknown() {
        let mut unposed = feature(vec![Realization {
            name: "one pass".to_string(),
            profile: profile(1, Cost::Linear),
            witness: Witness::Passed { cases: 1 },
        }]);
        unposed.witnesses.clear();
        assert_eq!(
            choose(&unposed),
            Choice::Unknown("no witness names the contract")
        );
        assert_eq!(
            choose(&feature(Vec::new())),
            Choice::Unknown("no realization claims the feature")
        );
    }

    /// A trade is decided by the declared order, not by insertion order.
    #[test]
    fn a_trade_is_decided_by_the_declared_order() {
        let mut slower_space = profile(2, Cost::Linear);
        slower_space.extra_space = Cost::Const;
        let mut faster_space = profile(1, Cost::Linear);
        faster_space.extra_space = Cost::Linear;
        let mut feature = feature(vec![
            Realization {
                name: "b: one pass, linear space".to_string(),
                profile: faster_space,
                witness: Witness::Passed { cases: 4 },
            },
            Realization {
                name: "a: two passes, const space".to_string(),
                profile: slower_space,
                witness: Witness::Passed { cases: 4 },
            },
        ]);
        assert_eq!(
            choose(&feature),
            Choice::Selected {
                name: "b: one pass, linear space".to_string(),
                profile: faster_space,
                cases: 4
            }
        );
        // The same profile set with the names swapped still picks passes first.
        feature.realizations.swap(0, 1);
        assert!(matches!(
            choose(&feature),
            Choice::Selected { name, .. } if name.starts_with("b:")
        ));
    }
}
