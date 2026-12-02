//! Probability and roll prompts are answered by the pre-ledger plugin, before
//! any document or lexicon work.

use std::process::Command;

fn ask(prompt: &str) -> String {
    ask_with(&["-p", prompt])
}

fn ask_with(args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .args(args)
        .output()
        .expect("run rheo");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn a_coin_and_a_die_are_counted_exactly() {
    let stdout = ask("What is the probability that a coin of two sides flips one side?");
    assert!(stdout.contains("probability: 1/2"), "{stdout}");
    assert!(stdout.contains("method: exact enumeration"), "{stdout}");

    let stdout = ask("What is the chance a six sided die roles a 1 or 2?");
    assert!(stdout.contains("probability: 1/3"), "{stdout}");
    assert!(stdout.contains("favorable: 2 of 6"), "{stdout}");
    assert!(stdout.contains("proof: 2/6 = 1/3"), "{stdout}");
}

#[test]
fn a_sum_is_counted_from_the_declared_space() {
    let stdout = ask("What is the probability of rolling a sum of 7 with 2d6?");
    assert!(stdout.contains("probability: 1/6"), "{stdout}");
    assert!(stdout.contains("favorable: 6 of 36"), "{stdout}");
}

#[test]
fn a_bare_space_rolls_and_a_colon_form_asks() {
    let stdout = ask("2d6");
    assert!(stdout.contains("rolled 2d6:"), "{stdout}");

    let stdout = ask("2d6: sum 7");
    assert!(stdout.contains("probability: 1/6"), "{stdout}");

    let stdout = ask("1d20: at least 15");
    assert!(stdout.contains("probability: 3/10"), "{stdout}");
}

#[test]
fn a_seed_flag_reproduces_the_sample() {
    let first = ask_with(&["-p", "roll 2d6", "--seed", "42"]);
    let second = ask_with(&["ask", "roll 2d6", "--seed=42"]);
    assert_eq!(first, second);
    assert!(first.contains("seed: 42 (explicit)"), "{first}");
    assert!(first.contains("replay: rheo ask --seed 42"), "{first}");
}

#[test]
fn a_seed_is_a_soft_fact_in_the_prompt_and_across_questions() {
    let expected = ask_with(&["-p", "roll 2d6", "--seed", "42"]);
    for prompt in ["roll 2d6. Seed 42.", "Seed 42. Roll 2d6"] {
        assert_eq!(ask(prompt), expected, "{prompt}");
    }
    assert_eq!(
        ask_with(&["ask", "-p", "Seed 42.", "-p", "roll 2d6"]),
        expected
    );
}

#[test]
fn a_repeat_is_read_from_the_sentence() {
    let stdout = ask("roll 3d6 5 times seed 42");
    assert!(stdout.contains("×5"), "{stdout}");
    assert!(stdout.contains("  5:"), "{stdout}");
    assert!(stdout.contains("5 times"), "{stdout}");

    let stdout = ask("roll 2x 3d6 seed 42");
    assert!(stdout.contains("×2"), "{stdout}");
}

#[test]
fn json_projects_the_same_answer() {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg("What is the chance a six sided die rolls a 1 or 2?")
        .arg("--json")
        .output()
        .expect("run rheo");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("\"kind\":\"probability\""), "{stdout}");
    assert!(stdout.contains("\"fraction\":\"1/3\""), "{stdout}");
    assert!(stdout.contains("\"total\":6"), "{stdout}");
}

#[test]
fn a_seeded_roll_is_reproducible_and_labelled_a_sample() {
    let first = ask("roll 2d6 seed 42");
    let second = ask("roll 2d6 seed 42");
    assert_eq!(first, second);
    assert!(first.contains("rolled 2d6:"), "{first}");
    assert!(first.contains("seed: 42 (explicit)"), "{first}");
    assert!(
        first.contains("a roll is a sample, not an observation"),
        "{first}"
    );
}
