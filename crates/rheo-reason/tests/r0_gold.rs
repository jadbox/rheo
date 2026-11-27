//! R0 gold corpus: 20 programs with known closures and expected tiers.

use rheo_reason::{Answer, GroundAtom, Tier, evaluate, ground, parse_atom, parse_program};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug)]
enum Expect {
    Proven(Tier),
    Unknown(String),
    Contradiction,
}

fn load_expected(path: &Path) -> Vec<(GroundAtom, Expect)> {
    let text = std::fs::read_to_string(path).expect("expected file reads");
    text.lines()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            assert!(fields.len() >= 2, "{}: {line}", path.display());
            let query = ground(
                &parse_atom(fields[0]).expect("expected query parses"),
                &BTreeMap::new(),
            )
            .expect("expected query is ground");
            let expectation = match fields[1] {
                "proven" => {
                    assert_eq!(fields.len(), 3, "{}: {line}", path.display());
                    Expect::Proven(
                        Tier::from_label(fields[2])
                            .unwrap_or_else(|| panic!("{}: bad tier {line}", path.display())),
                    )
                }
                "unknown" => {
                    assert_eq!(fields.len(), 3, "{}: {line}", path.display());
                    Expect::Unknown(fields[2].to_string())
                }
                "contradiction" => Expect::Contradiction,
                other => panic!("{}: bad status `{other}`", path.display()),
            };
            (query, expectation)
        })
        .collect()
}

#[test]
fn r0_gold_corpus_matches_every_closure_and_tier() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/gold/r0");
    let mut programs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("gold directory reads")
        .map(|entry| entry.expect("gold entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rhl"))
        .collect();
    programs.sort();
    assert_eq!(programs.len(), 20, "R0 gold program count");

    let mut queries = 0usize;
    let mut observed = 0usize;
    let mut inferred = 0usize;
    let mut predicted = 0usize;
    let mut hypothesized = 0usize;
    let mut hypothetical = 0usize;
    let mut unknown = 0usize;
    let mut contradiction = 0usize;

    for path in &programs {
        let source = std::fs::read_to_string(path).expect("gold program reads");
        let program =
            parse_program(&source).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let knowledge =
            evaluate(&program).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let expected = load_expected(&path.with_extension("expected"));
        let actual_queries: Vec<GroundAtom> = program
            .queries
            .iter()
            .map(|atom| ground(atom, &BTreeMap::new()).expect("program query is ground"))
            .collect();
        assert_eq!(
            actual_queries.len(),
            expected.len(),
            "{}: expected query count",
            path.display()
        );
        for (query, (expected_query, _)) in actual_queries.iter().zip(&expected) {
            assert_eq!(
                query.key(),
                expected_query.key(),
                "{}: query order",
                path.display()
            );
        }
        for (query, (_expected_query, expectation)) in actual_queries.iter().zip(expected) {
            queries += 1;
            match (expectation, knowledge.answer(query)) {
                (Expect::Proven(expected), Answer::Proven { tier, .. }) => {
                    assert_eq!(tier, expected, "{}: {}", path.display(), query.key());
                    match tier {
                        Tier::Observed => observed += 1,
                        Tier::Inferred => inferred += 1,
                        Tier::Predicted => predicted += 1,
                        Tier::Hypothesized => hypothesized += 1,
                        Tier::Hypothetical => hypothetical += 1,
                    }
                }
                (Expect::Unknown(missing), Answer::Unknown { missing: actual }) => {
                    assert_eq!(
                        actual.key(),
                        missing,
                        "{}: {} missing atom",
                        path.display(),
                        query.key()
                    );
                    unknown += 1;
                }
                (Expect::Contradiction, Answer::Contradiction { .. }) => {
                    contradiction += 1;
                }
                (expectation, answer) => panic!(
                    "{}: {} expected {expectation:?}, got {answer:?}",
                    path.display(),
                    query.key()
                ),
            }
        }
    }

    println!(
        "R0 gold: {} programs, {queries} queries; observed={observed}, \
         inferred={inferred}, predicted={predicted}, hypothesized={hypothesized}, \
         hypothetical={hypothetical}, unknown={unknown}, contradiction={contradiction}",
        programs.len()
    );
    assert_eq!(observed, 7);
    assert_eq!(inferred, 9);
    assert_eq!(predicted, 0);
    assert_eq!(hypothesized, 1);
    assert_eq!(hypothetical, 1);
    assert_eq!(unknown, 9);
    assert_eq!(contradiction, 1);
    assert_eq!(queries, 28);
}
