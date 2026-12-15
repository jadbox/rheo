//! Measured construction-shape fixture: the generated game loop compiles,
//! passes the headless tick tests, and each phase mutant dies.

use rheo_code::construction::{generate_game_loop, match_game_loop_request};
use std::collections::BTreeMap;
use std::fs;
use std::process::Command;

fn plan() -> rheo_code::construction::ConstructionPlan {
    let slots = BTreeMap::from([
        ("state".to_string(), "GameState".to_string()),
        ("input".to_string(), "InputSource".to_string()),
        (
            "rules".to_string(),
            "(GameState, Input) -> GameState".to_string(),
        ),
        ("render".to_string(), "(GameState, Frame) -> ()".to_string()),
        ("running".to_string(), "() -> bool".to_string()),
    ]);
    let constraints = [
        "loop_body_repeats",
        "phases_sequential",
        "state_shared",
        "input_before_logic",
        "logic_before_render",
    ]
    .iter()
    .map(|item| item.to_string())
    .collect::<Vec<_>>();
    match_game_loop_request(
        "render loop with controller input plus game logic resolution",
        "shape_fixture",
        "game_loop",
        &slots,
        &constraints,
        &["rust:manual_loop".to_string()],
    )
    .unwrap()
    .unwrap()
}

fn write_crate(root: &std::path::Path, lib: &str) {
    fs::create_dir_all(root.join("src")).unwrap();
    let cargo = "[package]\nname = \"game_loop\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[lib]\nname = \"game_loop\"\npath = \"src/lib.rs\"\n\n[[bin]]\nname = \"game_loop\"\npath = \"src/main.rs\"\n\n[workspace]\n";
    fs::write(root.join("Cargo.toml"), cargo).unwrap();
    fs::write(root.join("src/lib.rs"), lib).unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
}

fn run_tests(root: &std::path::Path, target: &std::path::Path) -> bool {
    Command::new("cargo")
        .args(["test", "--quiet"])
        .current_dir(root)
        .env("CARGO_TARGET_DIR", target)
        .status()
        .expect("cargo test runs")
        .success()
}

#[test]
fn game_loop_tick_tests_pass_and_phase_mutants_die() {
    let root = std::env::temp_dir().join(format!(
        "rheo-construction-game-loop-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let target = root.join("target");
    let program = generate_game_loop(
        &plan(),
        "render loop with controller input plus game logic resolution",
    )
    .unwrap();
    let lib = program.file("src/lib.rs").unwrap();
    let pristine = root.join("pristine");
    write_crate(&pristine, lib);
    assert!(run_tests(&pristine, &target), "pristine game loop failed");

    for (name, from, to) in [
        (
            "input",
            "let frame = input.poll();",
            "let frame = Input::default();",
        ),
        ("resolve", "resolve(state, &frame);", "let _ = &frame;"),
        ("render", "render(state, renderer);", "let _ = renderer;"),
        ("init", "init(state);", "let _ = &mut *state;"),
    ] {
        let mutant_lib = lib.replace(from, to);
        assert_ne!(mutant_lib, lib, "mutant replacement `{name}` missed");
        let dir = root.join(format!("mutant-{name}"));
        write_crate(&dir, &mutant_lib);
        assert!(
            !run_tests(&dir, &target),
            "phase mutant `{name}` survived the tick tests"
        );
    }
    let _ = fs::remove_dir_all(&root);
}
