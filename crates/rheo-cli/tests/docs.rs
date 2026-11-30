use std::fs;
use std::process::Command;

fn fixture(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-docs-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn ask(dir: &std::path::Path, question: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(question)
        .current_dir(dir)
        .output()
        .expect("run")
}

#[test]
fn two_documents_compare_and_contradict() {
    let dir = fixture("compare");
    fs::write(dir.join("a.md"), "# Plan\nThe project ships in 12 weeks.\n").unwrap();
    fs::write(dir.join("b.md"), "# Plan\nThe project ships in 8 weeks.\n").unwrap();
    for question in [
        "how does b.md differ from a.md",
        "does b.md contradict a.md?",
        "how does b.md compare to a.md?",
        "b.md vs a.md",
    ] {
        let out = ask(&dir, question);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(2), "{question}: {stdout}");
        assert!(
            stdout.contains("contradiction: weeks"),
            "{question}: {stdout}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_document_is_checked_internally() {
    let dir = fixture("logic");
    fs::write(
        dir.join("bad-plan.md"),
        "# Plan\nPhase one takes 5 weeks.\nPhase two takes 6 weeks.\n\n# Delivery\nThe project ships in 8 weeks.\n",
    )
    .unwrap();
    for question in ["is bad-plan.md logical?", "is bad-plan.md illogical?"] {
        let out = ask(&dir, question);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(2), "{question}: {stdout}");
        assert!(
            stdout.contains("internal inconsistent"),
            "{question}: {stdout}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn prose_optimize_reports_the_numeric_audit() {
    let dir = fixture("prose");
    fs::write(
        dir.join("bad.md"),
        "# Plan\nPhase one takes 5 weeks.\nPhase two takes 6 weeks.\n\n# Delivery\nThe project ships in 8 weeks.\n",
    )
    .unwrap();
    let out = ask(&dir, "optimize bad.md");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(2), "{stdout}");
    assert!(stdout.contains("prose"), "{stdout}");
    assert!(stdout.contains("11 weeks exceeds 8 weeks"), "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn logical_in_general_scans_the_library() {
    let dir = fixture("general");
    fs::write(dir.join("a.md"), "# Plan\nThe project ships in 12 weeks.\n").unwrap();
    for question in [
        "is a.md logical in general?",
        "does a.md contradict the global library?",
    ] {
        let out = ask(&dir, question);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(stdout.contains("library:"), "{question}: {stdout}");
        assert!(
            stdout.contains("library comparison"),
            "{question}: {stdout}"
        );
        assert!(
            matches!(out.status.code(), Some(0) | Some(1) | Some(2)),
            "{question}: {stdout}"
        );
    }
    let _ = fs::remove_dir_all(&dir);
}
