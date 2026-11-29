//! The translator's held-out set: natural phrase ||| expected clause.
//! Written before the lexicon grew, so the mapping is measured, not fitted.
//! The ratchet counts the mapped rows; the refused rows are the queue.

use rheo_reason::code_phrase::{Language, translate};

const DATA: &str = include_str!("code_phrase_holdout.txt");

fn rows() -> Vec<(&'static str, &'static str)> {
    DATA.lines()
        .filter_map(|line| line.split_once(" ||| "))
        .collect()
}

#[test]
fn the_held_out_set_is_measured_not_fitted() {
    let mut mapped = Vec::new();
    let mut refused = Vec::new();
    for (natural, clause) in rows() {
        match translate(Language::Rust, natural) {
            Ok(sentence) => {
                assert_eq!(sentence, clause, "mapped but wrong: {natural}");
                mapped.push(natural);
            }
            Err(reason) => refused.push((natural, reason)),
        }
    }
    for (natural, reason) in &refused {
        println!("refused: {natural} :: {reason}");
    }
    println!(
        "code-phrase holdout: {} mapped, {} refused",
        mapped.len(),
        refused.len()
    );
    // The ratchet: only the measured rows map. Growing the lexicon beyond
    // this number means a held-out row started working, which is the point.
    assert_eq!(mapped.len(), 19, "the held-out mapping count changed");
}
