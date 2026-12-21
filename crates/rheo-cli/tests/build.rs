//! `rheo ask "build <description> into <dir>"`: a program from one sentence.

use std::fs;
use std::process::Command;

fn build(description: &str) -> (String, String, bool) {
    let stamp = description
        .bytes()
        .fold(1469598103934665603u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(1099511628211)
        });
    let dir = std::env::temp_dir().join(format!("rheo-build-{}-{stamp:x}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("build {description} into {}", dir.display()))
        .output()
        .expect("run");
    (
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
        dir.display().to_string(),
        output.status.success(),
    )
}

#[test]
fn a_snake_is_built_from_one_description() {
    let (stdout, dir, ok) =
        build("a 30x15 snake that wraps, eats food, grows, keeps score, wasd controls");
    assert!(ok, "{stdout}");
    assert!(stdout.contains("3 derived, 7 templated"), "{stdout}");
    assert!(stdout.contains("test result: ok"), "{stdout}");
    assert!(stdout.contains("summary: 1 matched"), "{stdout}");
    assert!(stdout.contains("iterations: 1/3"), "{stdout}");
    let dir = std::path::PathBuf::from(dir);
    let source = fs::read_to_string(dir.join("src/main.rs")).expect("main.rs");
    for part in [
        "fn wrap(value: i32, limit: i32)",
        "fn advance(snake: &mut Vec<(i32, i32)>",
        "fn score_for(eaten: i64) -> i64",
        "fn step(head: (i32, i32)",
        "fn delta(key: u8) -> Option<(i32, i32)>",
        "fn food_at(seed: &mut u64",
        "fn render(game: &Game)",
        "fn main()",
    ] {
        assert!(source.contains(part), "missing `{part}`");
    }
    // The derived state body is indented as a function body.
    assert!(
        source.contains("if !grow {\n        snake.pop();\n    }"),
        "{source}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_word_frequency_cli_is_built_from_one_sentence() {
    let (stdout, dir, ok) =
        build("a cli that reads words from stdin and prints the ten most common ones");
    assert!(ok, "{stdout}");
    assert!(stdout.contains("counts_main"), "{stdout}");
    assert!(stdout.contains("test result: ok"), "{stdout}");
    let source = fs::read_to_string(std::path::Path::new(&dir).join("src/main.rs")).expect("main");
    assert!(source.contains(".take(10)"), "{source}");
    assert!(
        source.contains("b.1.cmp(&a.1).then(a.0.cmp(&b.0))"),
        "{source}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_tic_tac_toe_is_built_from_one_sentence() {
    let (stdout, dir, ok) = build("a 3x3 tic-tac-toe with X and O and win detection");
    assert!(ok, "{stdout}");
    assert!(stdout.contains("6 derived, 2 templated"), "{stdout}");
    assert!(stdout.contains("test result: ok"), "{stdout}");
    let source = fs::read_to_string(std::path::Path::new(&dir).join("src/main.rs")).expect("main");
    for part in [
        "fn place(board: &mut [char; 9]",
        "fn turn(mark: char) -> char",
        "LINES.iter().any(|line|",
        "fn winner(board: &[char; 9]) -> Option<char>",
        "fn is_draw(board: &[char; 9]) -> bool",
        "fn render(board: &[char; 9])",
        "fn main()",
    ] {
        assert!(source.contains(part), "missing `{part}`");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_connect_four_is_built_from_one_sentence() {
    let (stdout, dir, ok) = build("a connect four game with gravity and four in a row");
    assert!(ok, "{stdout}");
    assert!(stdout.contains("6 derived, 2 templated"), "{stdout}");
    assert!(stdout.contains("test result: ok"), "{stdout}");
    let source = fs::read_to_string(std::path::Path::new(&dir).join("src/main.rs")).expect("main");
    for part in [
        "fn drop(board: &mut [char; 42]",
        "fn has_winner(board: &[char; 42]) -> bool",
        "fn winner(board: &[char; 42]) -> Option<char>",
        "for line in LINES",
        "fn render(board: &[char; 42])",
        "fn main()",
    ] {
        assert!(source.contains(part), "missing `{part}`");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
#[ignore = "needs node"]
fn a_typescript_tic_tac_toe_is_built_from_one_sentence() {
    let (stdout, dir, ok) = build("a 3x3 tic-tac-toe in typescript");
    assert!(ok, "{stdout}");
    assert!(stdout.contains("5 derived, 1 templated"), "{stdout}");
    assert!(stdout.contains("node --test: ok"), "{stdout}");
    let source = fs::read_to_string(std::path::Path::new(&dir).join("src/game.ts")).expect("game");
    assert!(source.contains("LINES.some((line) =>"), "{source}");
    assert!(source.contains("export function winner"), "{source}");
    assert!(
        !source.contains(".iter()"),
        "Rust leaked into TypeScript: {source}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_plan_the_family_does_not_build_refuses_by_name() {
    let (stdout, dir, ok) =
        build("a 40x20 pong with two paddles, a bouncing ball, keeps score, arrows");
    assert!(!ok);
    assert!(stdout.contains("not buildable"), "{stdout}");
    assert!(stdout.contains("motion"), "{stdout}");
    // Nothing was written for a refused plan.
    assert!(!std::path::Path::new(&dir).join("src/main.rs").exists());
}

#[test]
fn a_description_without_a_grid_refuses() {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg("build a snake into /tmp/opencode/nope")
        .output()
        .expect("run");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("grid"), "{stderr}");
}

#[test]
fn a_tetris_is_built_from_one_description() {
    let (stdout, dir, ok) =
        build("a 10x20 tetris with falling blocks, line clears, score, arrow keys");
    assert!(ok, "{stdout}");
    assert!(stdout.contains("1 derived, 9 templated"), "{stdout}");
    assert!(stdout.contains("test result: ok"), "{stdout}");
    assert!(stdout.contains("summary: 1 matched"), "{stdout}");
    assert!(stdout.contains("iterations: 1/3"), "{stdout}");
    let dir = std::path::PathBuf::from(dir);
    let source = fs::read_to_string(dir.join("src/main.rs")).expect("main.rs");
    for part in [
        "fn spawn(game: &mut Game)",
        "fn step(game: &mut Game)",
        "fn lock(game: &mut Game)",
        "fn clear_lines(game: &mut Game) -> i64",
        "fn score_for(cleared: i64) -> i64",
        "fn render(game: &Game)",
        "fn main()",
    ] {
        assert!(source.contains(part), "missing `{part}`");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_pacman_is_built_from_one_description() {
    let (stdout, dir, ok) =
        build("a 28x31 pacman maze with pellets, ghosts, score, arrow keys and wasd");
    assert!(ok, "{stdout}");
    assert!(stdout.contains("2 derived, 14 templated"), "{stdout}");
    assert!(stdout.contains("test result: ok"), "{stdout}");
    assert!(
        stdout.contains("test plan: 5 cases") || stdout.contains("test plan: 6 cases"),
        "{stdout}"
    );
    assert!(
        stdout.contains("summary: 5 matched") || stdout.contains("summary: 6 matched"),
        "{stdout}"
    );
    assert!(stdout.contains("iterations: 1/3"), "{stdout}");
    for part in [
        "template  chase_state",
        "template  chase_advance",
        "template  chase_contact",
        "template  chase_render",
        "template  chase_loop",
    ] {
        assert!(stdout.contains(part), "missing `{part}`: {stdout}");
    }
    for forbidden in [
        "template  role_state",
        "resource_pool",
        "release_schedule",
        "wave_clock",
        "timed_window",
    ] {
        assert!(
            !stdout.contains(forbidden),
            "unrequested `{forbidden}`: {stdout}"
        );
    }
    let dir = std::path::PathBuf::from(dir);
    let source = fs::read_to_string(dir.join("src/main.rs")).expect("main.rs");
    for part in [
        "fn walls(width: i32, height: i32) -> Vec<u8>",
        "fn walkable(game: &Game, x: i32, y: i32) -> bool",
        "fn spawn_collectibles(game: &mut Game)",
        "fn advance_adversaries(game: &mut Game)",
        "fn collect_at_actor(game: &mut Game)",
        "fn score_for(cleared: i64) -> i64",
        "fn render(game: &Game)",
        "fn main()",
    ] {
        assert!(source.contains(part), "missing `{part}`");
    }
    let code = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//!"))
        .collect::<Vec<_>>()
        .join("\n");
    for forbidden in [
        "fn maze(",
        "fn scatter(",
        "player",
        "pellets",
        "ghosts",
        "START_LIVES",
        "RELEASE_INTERVAL",
        "WAVE_INTERVAL",
        "WINDOW_TICKS",
        "MODE_TRANSITIONS",
    ] {
        assert!(
            !code.contains(forbidden),
            "generated source still has `{forbidden}`"
        );
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_collectible_grid_is_assembled_without_role_support() {
    let (stdout, dir, ok) =
        build("a 12x12 grid game where a player collects coins and keeps score with arrow keys");
    assert!(ok, "{stdout}");
    assert!(stdout.contains("2 derived, 10 templated"), "{stdout}");
    assert!(stdout.contains("test result: ok"), "{stdout}");
    assert!(
        stdout.contains("summary: 3 matched") || stdout.contains("summary: 4 matched"),
        "{stdout}"
    );
    let dir = std::path::PathBuf::from(dir);
    let source = fs::read_to_string(dir.join("src/main.rs")).expect("main.rs");
    for part in [
        "fn spawn_collectibles(game: &mut Game)",
        "fn collect_at_actor(game: &mut Game)",
        "fn goal_met(game: &Game) -> bool",
        "struct Game {",
    ] {
        assert!(source.contains(part), "missing `{part}`");
    }
    for forbidden in [
        "advance_adversaries",
        "release_adversaries",
        "mode_window",
        "lives",
        "collect_special",
        "ADVERSARY_STARTS",
        "SPARSE_CELLS",
        "ENCLOSURE_LEFT",
    ] {
        assert!(
            !source.contains(forbidden),
            "collectible-only source leaked `{forbidden}`"
        );
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_walled_move_maze_is_built_without_pickups() {
    let (stdout, dir, ok) =
        build("a 12x12 maze where a player moves with arrow keys and avoids walls");
    assert!(ok, "{stdout}");
    assert!(stdout.contains("move_loop"), "{stdout}");
    assert!(stdout.contains("move_contract_tests"), "{stdout}");
    assert!(stdout.contains("summary: 1 matched"), "{stdout}");
    let dir = std::path::PathBuf::from(dir);
    let source = fs::read_to_string(dir.join("src/main.rs")).expect("main.rs");
    assert!(
        source.contains("fn move_actor(game: &mut Game)"),
        "{source}"
    );
    assert!(!source.contains("advance_adversaries"), "{source}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn an_http_route_server_is_built_from_one_description() {
    let (stdout, dir, ok) = build("a Rust HTTP server with GET /hello that returns hello");
    assert!(ok, "{stdout}");
    assert!(stdout.contains("template  http_main"), "{stdout}");
    let dir = std::path::PathBuf::from(dir);
    let source = fs::read_to_string(dir.join("src/main.rs")).expect("main.rs");
    assert!(
        source.contains("pub fn route_response(method: &str, path: &str)"),
        "{source}"
    );
    assert!(source.contains(r#""/hello""#), "{source}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn an_unsupported_domain_noun_refuses_by_name() {
    let (stdout, dir, ok) =
        build("a 12x12 tower defense game with enemies following a path, coins, and waves");
    assert!(!ok, "{stdout}");
    assert!(
        stdout.contains("unsupported domain noun: `tower defense`"),
        "{stdout}"
    );
    assert!(!std::path::Path::new(&dir).join("src/main.rs").exists());
}

#[test]
fn a_lines_cli_is_built_from_one_description() {
    let (stdout, dir, ok) = build("a cli that counts non-empty lines from stdin");
    assert!(ok, "{stdout}");
    assert!(stdout.contains("1 derived, 2 templated"), "{stdout}");
    assert!(stdout.contains("cli: 2"), "{stdout}");
    assert!(stdout.contains("2 passed"), "{stdout}");
    let dir = std::path::PathBuf::from(dir);
    let source = fs::read_to_string(dir.join("src/main.rs")).expect("main.rs");
    assert!(source.contains("!line.trim().is_empty()"), "{source}");
    assert!(source.contains("map_while(Result::ok)"), "{source}");
    assert!(dir.join("tests/run.rs").is_file());
    let _ = fs::remove_dir_all(dir);
}
