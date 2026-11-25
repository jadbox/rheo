//! `ask --any` / `ask --all`: one question over a named folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const ROSTER: &str = "stilgar\tStilgar\tStilgar\nagarves\tAgarves\tAgarves\nalia\tAlia\tAlia\nbaron_harkonnen\tBaron Harkonnen\tBaron Harkonnen|Baron\n";

fn binary() -> &'static str {
    env!("CARGO_BIN_EXE_rheo-llm")
}

fn wordnet_available() -> bool {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    path.is_dir()
}

fn fixture(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-scope-cli-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scope dir");
    fs::write(
        dir.join("kill.txt"),
        "=== page 1 ===\nStilgar had killed Agarves.\n",
    )
    .expect("kill");
    fs::write(
        dir.join("possess.txt"),
        "=== page 1 ===\nAlia was possessed by Baron Harkonnen.\n",
    )
    .expect("possess");
    fs::write(dir.join("roster.tsv"), ROSTER).expect("roster");
    dir
}

fn run(dir: &Path, flag: &str) -> std::process::Output {
    Command::new(binary())
        .arg("ask")
        .arg(dir)
        .arg("who killed Agarves?")
        .arg(flag)
        .arg("--roster")
        .arg(dir.join("roster.tsv"))
        .output()
        .expect("scope ask")
}

#[test]
fn ask_any_and_all_over_a_folder() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let dir = fixture("any");
    let any = run(&dir, "--any");
    let stdout = String::from_utf8_lossy(&any.stdout);
    let stderr = String::from_utf8_lossy(&any.stderr);
    assert_eq!(any.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("yes: 1 witness"), "{stdout}");
    assert!(stdout.contains("kill.txt p1"), "{stdout}");
    assert!(stdout.contains("coverage 2/2"), "{stdout}");
    assert!(!stdout.contains("possess.txt p1"), "{stdout}");

    let all = run(&dir, "--all");
    let stdout = String::from_utf8_lossy(&all.stdout);
    let stderr = String::from_utf8_lossy(&all.stderr);
    assert_eq!(all.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("no: 1 counterexample"), "{stdout}");
    assert!(stdout.contains("possess.txt p1–p1"), "{stdout}");
    assert!(stdout.contains("[Coverage]"), "{stdout}");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ask_any_over_an_empty_folder_is_unknown() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rheo-scope-empty-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("empty dir");
    fs::write(dir.join("roster.tsv"), ROSTER).expect("roster");
    let output = run(&dir, "--any");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stdout}{stderr}");
    assert!(stdout.contains("unknown:"), "{stdout}");
    assert!(stdout.contains("empty"), "{stdout}");
    assert!(stdout.contains("coverage 0/0"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ask_auto_scopes_a_library_entry() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let base = std::env::temp_dir().join(format!("rheo-scope-tag-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let books = base.join("books");
    let library = base.join("library");
    fs::create_dir_all(&books).expect("books");
    fs::create_dir_all(&library).expect("library");
    fs::write(
        books.join("kill.txt"),
        "=== page 1 ===\nStilgar had killed Agarves.\n",
    )
    .expect("kill");
    fs::write(
        books.join("possess.txt"),
        "=== page 1 ===\nAlia was possessed by Baron Harkonnen.\n",
    )
    .expect("possess");
    fs::write(books.join("roster.tsv"), ROSTER).expect("roster");
    std::os::unix::fs::symlink(&books, library.join("dune")).expect("library link");

    let output = Command::new(binary())
        .arg("ask")
        .arg("dune")
        .arg("who killed Agarves?")
        .args(["--roster"])
        .arg(books.join("roster.tsv"))
        .env("RHEO_LIBRARY_DIR", &library)
        .output()
        .expect("scope tag");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("yes: 1 witness"), "{stdout}");
    assert!(stdout.contains("coverage 2/2"), "{stdout}");

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn ask_auto_scopes_a_glob() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let dir = fixture("glob");
    let empty_library = dir.join("library");
    fs::create_dir_all(&empty_library).expect("empty library");
    let glob = dir.join("*.txt");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&glob)
        .arg("who killed Agarves?")
        .args(["--roster"])
        .arg(dir.join("roster.tsv"))
        .env("RHEO_LIBRARY_DIR", &empty_library)
        .output()
        .expect("scope glob");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("yes: 1 witness"), "{stdout}");
    assert!(stdout.contains("coverage 2/2"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ask_branch_carries_a_checked_certificate() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let dir = fixture("branch-cert");
    let cert = dir.join("branch.rheom");
    let output = Command::new(binary())
        .arg("ask")
        .arg(dir.join("kill.txt"))
        .args(["--retract"])
        .arg("event_role(e_kill_0f52fb9814ed8ffe, patient, agarves)")
        .args(["--query-atom"])
        .arg("event_role(e_kill_0f52fb9814ed8ffe, patient, agarves)")
        .args(["--roster"])
        .arg(dir.join("roster.tsv"))
        .args(["--cert"])
        .arg(&cert)
        .output()
        .expect("branch");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("before: proven:Observed"), "{stdout}");
    assert!(stdout.contains("after: unknown"), "{stdout}");
    assert!(stdout.contains("changed: true"), "{stdout}");
    assert!(cert.is_file(), "{stdout}{stderr}");

    let check = Command::new(binary())
        .arg("check")
        .arg(&cert)
        .output()
        .expect("check branch");
    let stdout = String::from_utf8_lossy(&check.stdout);
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert_eq!(check.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("certificate: ok"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn scope_certificate_checks_and_rejects_a_tampered_witness() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let dir = fixture("cert");
    let cert = dir.join("scope.json");
    let ask = Command::new(binary())
        .arg("ask")
        .arg(&dir)
        .arg("who killed Agarves?")
        .args(["--any", "--roster"])
        .arg(dir.join("roster.tsv"))
        .args(["--cert"])
        .arg(&cert)
        .output()
        .expect("scope cert");
    let stdout = String::from_utf8_lossy(&ask.stdout);
    let stderr = String::from_utf8_lossy(&ask.stderr);
    assert_eq!(ask.status.code(), Some(0), "{stdout}{stderr}");
    assert!(cert.is_file(), "{stdout}{stderr}");

    let check = Command::new(binary())
        .arg("check-scope")
        .arg(&cert)
        .args(["--scope"])
        .arg(&dir)
        .output()
        .expect("check-scope");
    let stdout = String::from_utf8_lossy(&check.stdout);
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert_eq!(check.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("scope certificate: ok"), "{stdout}");

    let text = fs::read_to_string(&cert).expect("cert");
    let tampered = text.replace("Stilgar had killed Agarves.", "not in the source");
    fs::write(&cert, tampered).expect("tamper");
    let check = Command::new(binary())
        .arg("check-scope")
        .arg(&cert)
        .args(["--scope"])
        .arg(&dir)
        .output()
        .expect("check-scope tampered");
    let stderr = String::from_utf8_lossy(&check.stderr);
    assert_ne!(check.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("state hash mismatch"), "{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn branch_report_names_the_assumption_and_writes_as_constructed() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let dir = fixture("branch-report");
    let run = |retract: &str, out: &str, yes: bool| {
        let mut command = Command::new(binary());
        command
            .arg("branch-report")
            .arg(dir.join("kill.txt"))
            .args(["--retract"])
            .arg(retract)
            .args(["--query-atom"])
            .arg("event_role(e_kill_0f52fb9814ed8ffe, patient, agarves)")
            .args(["--roster"])
            .arg(dir.join("roster.tsv"))
            .args(["--out", out])
            .current_dir(&dir);
        if yes {
            command.arg("--yes");
        }
        command.output().expect("branch report")
    };

    let changed = run(
        "event_role(e_kill_0f52fb9814ed8ffe, patient, agarves)",
        "changed.md",
        true,
    );
    let stdout = String::from_utf8_lossy(&changed.stdout);
    let stderr = String::from_utf8_lossy(&changed.stderr);
    assert_eq!(changed.status.code(), Some(0), "{stdout}{stderr}");
    let report = fs::read_to_string(dir.join("changed.md")).expect("changed report");
    assert!(
        report.contains("assumption: `event_role(e_kill_0f52fb9814ed8ffe, patient, agarves)`"),
        "{report}"
    );
    assert!(report.contains("before: proven:Observed"), "{report}");
    assert!(report.contains("after: unknown"), "{report}");
    assert!(report.contains("changed: true"), "{report}");
    assert!(report.contains("constructed, not observed."), "{report}");

    let unchanged = run("event(e_kill_0f52fb9814ed8ffe)", "unchanged.md", true);
    let stdout = String::from_utf8_lossy(&unchanged.stdout);
    let stderr = String::from_utf8_lossy(&unchanged.stderr);
    assert_eq!(unchanged.status.code(), Some(0), "{stdout}{stderr}");
    let report = fs::read_to_string(dir.join("unchanged.md")).expect("unchanged report");
    assert!(
        report.contains("assumption: `event(e_kill_0f52fb9814ed8ffe)`"),
        "{report}"
    );
    assert!(report.contains("after: proven:Observed"), "{report}");
    assert!(report.contains("changed: false"), "{report}");

    let preview = run("event(e_kill_0f52fb9814ed8ffe)", "preview.md", false);
    let stdout = String::from_utf8_lossy(&preview.stdout);
    assert_eq!(preview.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("add --yes to write this report"),
        "{stdout}"
    );
    assert!(!dir.join("preview.md").exists());

    let escape = run("event(e_kill_0f52fb9814ed8ffe)", "../escape.md", true);
    let stderr = String::from_utf8_lossy(&escape.stderr);
    assert_ne!(escape.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("inside the current directory"), "{stderr}");
    assert!(!dir.parent().expect("parent").join("escape.md").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ask_why_explains_the_first_witness_and_outcome() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let dir = fixture("why");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&dir)
        .arg("who killed Agarves?")
        .args(["--any", "--json", "--why", "--roster"])
        .arg(dir.join("roster.tsv"))
        .output()
        .expect("scope why");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.contains("\"outcome\": \"answered\""), "{stdout}");
    assert!(stdout.contains("\"reason_code\": \"answered\""), "{stdout}");
    assert!(stderr.contains("why: outcome=answered"), "{stderr}");
    assert!(stderr.contains("kind="), "{stderr}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_clean_property_gold_answers_definitions_and_refuses_noise() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rheo-scope-property-gold-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("gold dir");
    let clean = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/gold/property");
    fs::copy(clean.join("clean.txt"), dir.join("clean.txt")).expect("clean");
    let noisy_dir =
        std::env::temp_dir().join(format!("rheo-scope-property-noisy-{}", std::process::id()));
    let _ = fs::remove_dir_all(&noisy_dir);
    fs::create_dir_all(&noisy_dir).expect("noisy dir");
    fs::copy(clean.join("noisy.txt"), noisy_dir.join("noisy.txt")).expect("noisy");
    let table = fs::read_to_string(clean.join("questions.tsv")).expect("questions");
    for line in table.lines().filter(|line| !line.trim().is_empty()) {
        let (term, question) = line.split_once('\t').expect("term and question");
        let output = Command::new(binary())
            .arg("ask")
            .arg(&dir)
            .args(["--any", question, "--why"])
            .output()
            .expect("property gold");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
        assert!(
            stdout.starts_with(&format!("{term} — definition")),
            "{stdout}"
        );
        assert!(stderr.contains("kind=definition"), "{stderr}");
        assert!(stderr.contains("outcome=answered"), "{stderr}");
    }
    let noisy = Command::new(binary())
        .arg("ask")
        .arg(&noisy_dir)
        .args(["--any", "What are the qualities of a mouse?", "--why"])
        .output()
        .expect("noisy property");
    let stdout = String::from_utf8_lossy(&noisy.stdout);
    let stderr = String::from_utf8_lossy(&noisy.stderr);
    assert_eq!(noisy.status.code(), Some(1), "{stdout}{stderr}");
    assert!(!stdout.contains("mouse — definition"), "{stdout}");
    assert!(stdout.contains("mouse — passages"), "{stdout}");
    assert!(stderr.contains("outcome=unknown"), "{stderr}");
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&noisy_dir);
}

#[test]
fn a_property_question_with_a_clean_definition_answers_definition() {
    if !wordnet_available() {
        eprintln!("skip: WordNet not found");
        return;
    }
    let dir = std::env::temp_dir().join(format!("rheo-scope-definition-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scope dir");
    fs::write(
        dir.join("mouse.txt"),
        "=== page 1 ===\nA mouse is a small rodent with a pointed snout.\n",
    )
    .expect("mouse text");
    let output = Command::new(binary())
        .arg("ask")
        .arg(&dir)
        .args(["--any", "What are the qualities of a mouse?", "--why"])
        .output()
        .expect("property scope");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}{stderr}");
    assert!(stdout.starts_with("mouse — definition"), "{stdout}");
    assert!(stdout.contains("A mouse is a small rodent"), "{stdout}");
    assert!(stderr.contains("outcome=answered"), "{stderr}");
    assert!(stderr.contains("kind=definition"), "{stderr}");
    let _ = fs::remove_dir_all(&dir);
}
