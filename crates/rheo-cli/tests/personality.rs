//! Profile and clock prompts are answered by the pre-ledger plugins, before
//! any document or lexicon work.

use std::process::Command;

fn ask(prompt: &str) -> (String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("-p")
        .arg(prompt)
        .output()
        .expect("run rheo");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn the_persona_answers_the_profile_prompts() {
    let (stdout, stderr) = ask("What is your name?");
    assert!(stdout.contains("Rheo"), "{stdout}{stderr}");
    // The persona's gender line is authorial: commit cadfbcb3 chose
    // "no gender"; the test follows the plugin, not the old wording.
    assert!(stdout.contains("no gender"), "{stdout}");

    let (stdout, _) = ask("who are you?");
    assert!(stdout.contains("reasoning engine"), "{stdout}");

    let (stdout, _) = ask("What do you like?");
    assert!(stdout.contains("well-formed proof"), "{stdout}");

    let (stdout, _) = ask("What are your characteristics and traits?");
    assert!(stdout.contains("precise"), "{stdout}");
    assert!(stdout.contains("no gender"), "{stdout}");
}

#[test]
fn the_world_answers_time_date_and_day() {
    let (stdout, stderr) = ask("What time is it?");
    assert!(stdout.contains("UTC"), "{stdout}{stderr}");

    let (stdout, _) = ask("What day is it today?");
    assert!(stdout.contains("UTC"), "{stdout}");

    let (stdout, _) = ask("What year is it?");
    assert!(stdout.contains("20"), "{stdout}");
}
