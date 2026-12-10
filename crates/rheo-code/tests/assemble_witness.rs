//! P11.6 witness leg: discriminating tests for the `assemble.rs` predicates.
//!
//! Each case is one predicate with a positive and a negative input. The test is
//! the witness the partition counts: it names the function, it calls it, and it
//! fails when the predicate's condition is reverted (the mutant check is in the
//! commit receipt).

use rheo_code::assemble::{
    is_connect, is_counting, is_marks_ts, is_task_list, is_word_count,
};

#[test]
fn the_assemble_predicates_keep_their_documented_conditions() {
    // `lower.contains("connect four") || lower.contains("connect 4")`
    assert!(is_connect("build a connect four board"));
    assert!(is_connect("build a connect 4 board"));
    assert!(!is_connect("build a maze with walls"));

    // `words && ranked`: every cue is pinned, so a body that loses one
    // disjunct is caught (measured: an unpinned `ranked` chain admitted a
    // different green body).
    for words in ["word", "token"] {
        for ranked in [
            "most common",
            "frequency",
            "counts each",
            "count how many times",
        ] {
            assert!(
                is_counting(&format!("a {words} {ranked} report")),
                "words={words:?} ranked={ranked:?} must count"
            );
        }
    }
    assert!(!is_counting("a word list in alphabetical order"));
    assert!(!is_counting("a frequency report over a stream"));

    // `unit && counting && stream`: word/token, a count, and a stream cue.
    assert!(is_word_count("count words from stdin"));
    assert!(is_word_count("count tokens in a file"));
    assert!(!is_word_count("count the characters in a file"));

    // `unit && cli && persist && !word && !line count`
    assert!(is_task_list("a task list cli that saves to a file"));
    assert!(!is_task_list("a task list service in the cloud"));
    assert!(!is_task_list("a cli that counts words and saves a file"));

    // `is_marks(request) && (typescript || " ts " || ends_with " ts")`
    assert!(is_marks_ts("tic tac toe on a 3x3 grid in typescript"));
    assert!(!is_marks_ts("tic tac toe on a 3x3 grid in rust"));
}
