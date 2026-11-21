//! Randomized differential gate for shared branch overlays.
//!
//! Every generated positive assumption branch is compared with the full
//! `Knowledge::branch` rebuild on state, pointwise, proof, answers at several
//! discourse points, open queries, counts, and certificate rendering.

use rheo_reason::{
    Answer, BranchDelta, BranchView, GroundAtom, Span, Tier, evaluate, parse_atom, parse_program,
};
use std::collections::BTreeMap;

const CONSTANTS: [&str; 7] = ["a", "b", "c", "d", "e", "f", "g"];

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0 = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D);
        self.0
    }

    fn below(&mut self, bound: usize) -> usize {
        (self.next() as usize) % bound
    }

    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

fn program(rng: &mut Rng, trial: usize) -> String {
    let mut input = String::from(
        "sort agent.\n\
         pred p0(agent).\n\
         pred p1(agent).\n\
         pred p2(agent).\n\
         pred p3(agent).\n\
         pred e0(agent, agent).\n\
         pred e1(agent, agent).\n",
    );
    if trial.is_multiple_of(3) {
        input.push_str(
            "fact @src(\"s0\") p0(a).\n\
             fact @src(\"s1\") p1(b).\n\
             valid p2(g) @src(\"s0\") .. @src(\"s1\").\n",
        );
    }
    for (index, constant) in CONSTANTS[..6].iter().enumerate() {
        for pred in ["p0", "p1", "p2", "p3"] {
            if rng.chance(35) {
                input.push_str(&format!(
                    "fact @src(\"f{index}{pred}\") {pred}({constant}).\n"
                ));
            }
        }
        if rng.chance(45) {
            let other = CONSTANTS[rng.below(6)];
            input.push_str(&format!(
                "fact @src(\"e{index}\") e0({constant}, {other}).\n"
            ));
        }
        if rng.chance(30) {
            let other = CONSTANTS[rng.below(6)];
            input.push_str(&format!(
                "fact @src(\"q{index}\") e1({constant}, {other}).\n"
            ));
        }
        if rng.chance(15) {
            let pred = if rng.chance(50) { "p2" } else { "p3" };
            input.push_str(&format!("fact @src(\"n{index}\") !{pred}({constant}).\n"));
        }
    }
    input.push_str(
        "rule @src(\"r0\") p1(?x) :- p0(?x).\n\
         rule @src(\"r1\") p2(?x) :- p1(?x).\n\
         rule @src(\"r2\") p3(?x) :- p2(?x), e0(?x, ?y).\n\
         rule @src(\"r3\") p0(?x) :- p1(?y), e0(?y, ?x).\n\
         rule @src(\"r4\") p2(?x) :- p1(?x), p1(?x).\n\
         rule @src(\"r5\") p3(?x) :- p0(?x), e1(?x, ?y).\n\
         rule @src(\"r6\") p0(?x) :- p2(?x).\n\
         rule @src(\"r7\") p3(a) :- p0(?x).\n",
    );
    input
}

fn assumption(rng: &mut Rng, trial: usize) -> GroundAtom {
    let unary = rng.chance(60);
    let pred = if unary {
        ["p0", "p1", "p2", "p3"][rng.below(4)]
    } else {
        ["e0", "e1"][rng.below(2)]
    };
    let first = if rng.chance(25) {
        format!("n{trial}_{}", rng.below(3))
    } else {
        CONSTANTS[rng.below(CONSTANTS.len())].to_string()
    };
    if unary {
        GroundAtom::new(pred, vec![first])
    } else {
        let second = CONSTANTS[rng.below(CONSTANTS.len())].to_string();
        GroundAtom::new(pred, vec![first, second])
    }
}

fn same_answer(left: &Answer, right: &Answer) -> bool {
    match (left, right) {
        (
            Answer::Proven {
                tier: left_tier, ..
            },
            Answer::Proven {
                tier: right_tier, ..
            },
        ) => left_tier == right_tier,
        (Answer::Unknown { missing: left }, Answer::Unknown { missing: right }) => {
            left.key() == right.key()
        }
        (Answer::Contradiction { .. }, Answer::Contradiction { .. }) => true,
        _ => false,
    }
}

fn answer_tier(answer: &Answer) -> Option<Tier> {
    match answer {
        Answer::Proven { tier, .. } => Some(*tier),
        _ => None,
    }
}

#[test]
fn random_shared_branches_match_full_rebuilds() {
    let mut checked = 0usize;
    let mut shared_views = 0usize;
    for trial in 0..60u64 {
        let mut rng = Rng::new(trial + 1);
        let source = program(&mut rng, trial as usize);
        let base = evaluate(&parse_program(&source).unwrap())
            .unwrap_or_else(|error| panic!("trial {trial}: {error}\n{source}"));
        let base_state = base.state_hash();
        let base_proof = base.proof_hash();

        let fresh = base.fresh_span(format!("b{trial}"));
        let mut delta = BranchDelta::new();
        let mut assumption_keys = Vec::new();
        let assumptions = 1 + rng.below(4);
        for index in 0..assumptions {
            let atom = assumption(&mut rng, trial as usize);
            assumption_keys.push(atom.key());
            let span = Span::at(format!("b{trial}_{index}"), fresh.order + index);
            delta = delta.assume(atom, span);
        }
        let full = base.branch(&delta).unwrap_or_else(|error| {
            panic!("trial {trial}: branch: {error}\nassumptions {assumption_keys:?}\n{source}")
        });
        let roots: std::collections::BTreeSet<usize> = full
            .proofs
            .roots
            .values()
            .flat_map(|entry| entry.pairs().into_iter().map(|(_, id)| id))
            .collect();
        let mut reachable = roots.clone();
        let mut stack: Vec<usize> = roots.into_iter().collect();
        while let Some(id) = stack.pop() {
            if let rheo_reason::Support::Rule { premises, .. } = &full.proofs.nodes[id].support {
                for &premise in premises {
                    if reachable.insert(premise) {
                        stack.push(premise);
                    }
                }
            }
        }
        assert_eq!(
            reachable.len(),
            full.proofs.len(),
            "trial {trial}: unreachable proof nodes"
        );
        let view = BranchView::new(&base, delta);
        // Either path is correct. The shared path is used when the overlay is
        // stable; otherwise the view falls back to the full snapshot.
        let shared_error = view.shared_error();
        if shared_error.is_none() {
            shared_views += 1;
        }
        // Either path is correct. The shared path is used when the overlay is
        // stable; otherwise the view falls back to the full snapshot.
        let shared_error = view.shared_error();
        if shared_error.is_none() {
            shared_views += 1;
        }
        if trial == 4 {
            eprintln!("DEBUG base node19 {}", base.proofs.nodes[19].atom.key());
            eprintln!(
                "DEBUG base answer p0(e): {:?}",
                base.answer(&GroundAtom::new("p0", vec!["e".to_string()]))
            );
        }

        assert_eq!(
            view.state_hash().unwrap(),
            full.state_hash(),
            "trial {trial}"
        );
        assert_eq!(
            view.pointwise_hash().unwrap(),
            full.pointwise_hash(),
            "trial {trial}"
        );
        assert_eq!(
            view.proof_hash().unwrap(),
            full.proof_hash(),
            "trial {trial}: assumptions {assumption_keys:?}\n{source}"
        );
        assert_eq!(view.fact_count().unwrap(), full.complex.len());
        assert_eq!(view.proof_count().unwrap(), full.proofs.len());
        view.verify_shared().unwrap();

        for (atom, _) in full.complex.iter() {
            for as_of in [usize::MAX, 0, 1, 2] {
                let shared = view.answer_at(atom, as_of).unwrap();
                let rebuilt = full.answer_at(atom, as_of);
                assert!(
                    same_answer(&shared, &rebuilt),
                    "trial {trial}: {} at {as_of}: {shared:?} vs {rebuilt:?}",
                    atom.key()
                );
            }
            let shared = view.answer(atom).unwrap();
            let rebuilt = full.answer(atom);
            if let (Some(shared_tier), Some(rebuilt_tier)) =
                (answer_tier(&shared), answer_tier(&rebuilt))
            {
                assert_eq!(shared_tier, rebuilt_tier, "trial {trial}: {}", atom.key());
                let shared_root = match shared {
                    Answer::Proven { root, .. } => root,
                    _ => unreachable!(),
                };
                let rebuilt_root = match rebuilt {
                    Answer::Proven { root, .. } => root,
                    _ => unreachable!(),
                };
                // With several valid supports at one point the engine picks
                // the first inserted interval, and a shared branch may pick a
                // different valid root. Hashes and tier still match; compare
                // certificates only where the root is unambiguous.
                let intervals_at_point = full
                    .complex
                    .get(atom)
                    .expect("answered atom exists")
                    .intervals
                    .iter()
                    .filter(|interval| interval.contains(usize::MAX))
                    .count();
                if view.is_shared() && intervals_at_point == 1 {
                    assert_eq!(
                        view.render(shared_root),
                        full.proofs.render(rebuilt_root),
                        "trial {trial}: {} root {shared_root}/{rebuilt_root} cert (assumptions {assumption_keys:?})\n{source}",
                        atom.key()
                    );
                }
            }
            checked += 1;
        }

        for query in [
            "p0(?x)",
            "p1(?x)",
            "p2(?x)",
            "p3(?x)",
            "e0(?x, ?y)",
            "e1(?x, ?y)",
        ] {
            let atom = parse_atom(query).unwrap();
            let mut shared: Vec<(String, Tier, BTreeMap<String, String>)> = view
                .query(&atom)
                .unwrap()
                .into_iter()
                .map(|matched| (matched.atom.key(), matched.tier, matched.binding))
                .collect();
            let mut rebuilt: Vec<(String, Tier, BTreeMap<String, String>)> = full
                .query(&atom)
                .unwrap()
                .into_iter()
                .map(|matched| (matched.atom.key(), matched.tier, matched.binding))
                .collect();
            shared.sort();
            rebuilt.sort();
            assert_eq!(shared, rebuilt, "trial {trial}: query {query}");
        }

        assert_eq!(base.state_hash(), base_state);
        assert_eq!(base.proof_hash(), base_proof);
    }
    println!(
        "random shared branches: 60 trials, {shared_views} shared views, {checked} ground answers checked"
    );
    assert!(shared_views > 0, "no trial took the shared path");
}
