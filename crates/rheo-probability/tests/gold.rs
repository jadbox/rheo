//! Authored probability and roll prompts. Every expectation is counted from the
//! declared space; a wrong answer is a wrong law, not a tuning knob.

use rheo_probability::{Outcome, answer};

fn probability(question: &str) -> (String, u64, u64) {
    match answer(question) {
        Outcome::Probability(probability) => (
            probability.fraction,
            probability.favorable,
            probability.total,
        ),
        other => panic!("{question}: expected a probability, got {other:?}"),
    }
}

#[test]
fn the_two_requested_prompts_are_exact() {
    assert_eq!(
        probability("What is the probability that a coin of two sides flips one side?"),
        ("1/2".to_string(), 1, 2)
    );
    assert_eq!(
        probability("What is the chance a six sided die roles a 1 or 2"),
        ("1/3".to_string(), 2, 6)
    );
}

#[test]
fn the_event_grammar_is_closed_and_counted() {
    for (question, fraction) in [
        (
            "What is the probability of rolling a 6 on a six-sided die?",
            "1/6",
        ),
        (
            "What is the probability of rolling at least a 4 with a d6?",
            "1/2",
        ),
        (
            "What is the probability of rolling an even number on a six-sided die?",
            "1/2",
        ),
        (
            "What is the probability of rolling a sum of 7 with 2d6?",
            "1/6",
        ),
        ("What is the chance two dice are doubles?", "1/6"),
        (
            "What is the probability that two dice show at least one 6?",
            "11/36",
        ),
        (
            "What is the probability that two coins both land heads?",
            "1/4",
        ),
        ("What is the probability of flipping heads?", "1/2"),
    ] {
        assert_eq!(probability(question).0, fraction, "{question}");
    }
}

#[test]
fn counts_composition_and_mixed_spaces_are_counted() {
    for (question, fraction) in [
        (
            "What is the probability that three coins show exactly two heads?",
            "3/8",
        ),
        (
            "What is the probability that 5d6 show at least three sixes?",
            "23/648",
        ),
        ("What is the probability that two dice show no 6?", "25/36"),
        (
            "What is the probability that two dice are doubles or a sum of 7?",
            "1/3",
        ),
        (
            "What is the probability that a d8 rolls a 6 or an 8?",
            "1/4",
        ),
        ("What is the probability that a d8 rolls a 6 and an 8?", "0"),
        ("1d6 + 1d8: sum 7", "1/8"),
        ("2d6: sum 7", "1/6"),
        ("1d20: at least 15", "3/10"),
    ] {
        assert_eq!(probability(question).0, fraction, "{question}");
    }
}

#[test]
fn a_bare_space_rolls_and_a_repeat_is_read_from_the_sentence() {
    assert!(matches!(answer("2d6"), Outcome::Roll(_)));
    assert!(matches!(answer("d20"), Outcome::Roll(_)));

    match answer("roll 3d6 5 times seed 42") {
        Outcome::Rolls(rolls) => {
            assert_eq!(rolls.faces.len(), 5);
            assert_eq!(rolls.seed, 42);
            assert!(rolls.render().contains("×5"));
            assert!(rolls.render().contains("5 times"));
        }
        other => panic!("expected rolls, got {other:?}"),
    }
    match answer("roll 2x 3d6 seed 42") {
        Outcome::Rolls(rolls) => assert_eq!(rolls.faces.len(), 2),
        other => panic!("expected rolls, got {other:?}"),
    }
    match answer("roll 2x3d6 seed 42") {
        Outcome::Rolls(rolls) => assert_eq!(rolls.faces.len(), 2),
        other => panic!("expected rolls, got {other:?}"),
    }
}

#[test]
fn an_impossible_or_ambiguous_event_refuses() {
    for question in [
        "What is the probability of rolling a 9 on a six-sided die?",
        "What is the probability that two dice show a 1 or 2?",
    ] {
        assert!(
            matches!(answer(question), Outcome::Refused(_)),
            "{question}"
        );
    }
    let Outcome::Refused(reason) = answer("What is the probability that two dice show a 1 or 2?")
    else {
        panic!("expected a refusal");
    };
    assert!(reason.contains("try:"), "{reason}");
}

#[test]
fn a_non_random_question_is_not_claimed() {
    assert!(matches!(
        answer("What is the capital of France?"),
        Outcome::NotMine
    ));
    // A document question that mentions the word `dice` is not a probability
    // space question; only a roll/flip verb makes it ours.
    assert!(matches!(
        answer("What is the probability that dice appear in the document?"),
        Outcome::NotMine
    ));
    // A colon before the space is a document heading, not a canonical form.
    assert!(matches!(answer("Chapter 3: dice"), Outcome::NotMine));
    // A roll verb without an event is ours, and refuses honestly.
    assert!(matches!(
        answer("What is the probability of rolling a die?"),
        Outcome::Refused(_)
    ));
}

#[test]
fn a_roll_carries_its_seed_and_range() {
    match answer("roll 3d8 seed 99") {
        Outcome::Roll(roll) => {
            assert_eq!(roll.seed, 99);
            assert_eq!(roll.faces.len(), 3);
            assert!(roll.faces.iter().all(|face| (1..=8).contains(face)));
            assert!(roll.render().contains("sample, not an observation"));
        }
        other => panic!("expected a roll, got {other:?}"),
    }
}
