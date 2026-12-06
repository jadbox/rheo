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

#[test]
fn a_missing_at_path_refuses_by_name() {
    let dir = fixture("missing-at");
    fs::write(dir.join("a.md"), "# Plan\nThe pump is off.\n").unwrap();
    let out = ask(&dir, "how does @a.md differ from @missing.md?");
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("`@missing.md` does not name a file or directory"),
        "{stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_two_document_question_loads_one_scope() {
    let dir = fixture("scope");
    fs::write(dir.join("a.md"), "# Plan\nThe pump is off.\n").unwrap();
    fs::write(dir.join("b.md"), "# Plan\nThe valve is open.\n").unwrap();
    let reader = dir.join("fake-reader.sh");
    fs::write(
        &reader,
        "#!/bin/sh\nfor arg in \"$@\"; do printf '%s\\n' \"$arg\"; done\nprintf 'comparison: fake\\n'\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&reader).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&reader, perms).unwrap();
    }
    let out = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg("how does @a.md differ from @b.md?")
        .current_dir(&dir)
        .env("RHEO_READ_BIN", &reader)
        .output()
        .expect("ask");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{stdout}");
    assert!(stdout.contains("comparison: fake"), "{stdout}");
    // The reader sees each document as its own scope member and the comparison
    // cue, not a single-document prompt.
    assert_eq!(stdout.matches("--scope-text").count(), 2, "{stdout}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_library_condense_uses_the_reader_cache_without_a_flag() {
    let dir = fixture("condense-cache");
    fs::write(dir.join("a.md"), "# Plan\nThe pump is off.\n").unwrap();
    let log = dir.join("args.log");
    let reader = dir.join("fake-reader.sh");
    fs::write(
        &reader,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\ncase \" $* \" in\n  *\" --json \"*) echo '{{\"invariance\":{{\"sound\":true}},\"compacted_text\":\"ok\"}}' ;;\n  *) echo 'ok' ;;\nesac\n",
            log.display()
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&reader).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&reader, perms).unwrap();
    }
    let cache = dir.join("default-cache");
    let out = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg("Condense a.md")
        .current_dir(&dir)
        .env("RHEO_READ_BIN", &reader)
        .env("RHEO_ASK_CACHE", &cache)
        .output()
        .expect("ask");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let args = fs::read_to_string(&log).expect("args log");
    let expected = format!("--cache {}", cache.display());
    assert!(!args.lines().next().unwrap_or("").is_empty(), "{args}");
    for line in args.lines() {
        assert!(line.contains(&expected), "{line}");
    }
    let _ = fs::remove_dir_all(&dir);
}
