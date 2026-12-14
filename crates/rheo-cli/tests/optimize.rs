//! `rheo optimize`: the first-class optimizer verb over the ask route.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn run(args: &[&str]) -> (Option<i32>, String) {
    run_env(args, &[])
}

fn run_env(args: &[&str], envs: &[(&str, &Path)]) -> (Option<i32>, String) {
    run_named("optimize", args, envs)
}

fn run_named(verb: &str, args: &[&str], envs: &[(&str, &Path)]) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rheo"));
    command.arg(verb).args(args);
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().expect(verb);
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr),
    )
}

fn fake_lossy_reader(dir: &Path) -> PathBuf {
    let reader = dir.join("lossy-reader.sh");
    let invariance = r#"{"invariance":{"sound":true},"compacted_text":"full","condensation":{"lossy":true,"text":"folded text","reduction_percent":50.0}}"#;
    fs::write(
        &reader,
        format!(
            "#!/bin/sh\ncase \" $* \" in\n  *\" --json \"*) echo '{invariance}' ;;\n  *) echo 'folded text' ;;\nesac\n"
        ),
    )
    .expect("reader");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&reader).expect("reader").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&reader, perms).expect("reader mode");
    }
    reader
}

fn fake_reader(dir: &Path, sound: bool) -> PathBuf {
    let reader = dir.join(if sound {
        "fake-reader.sh"
    } else {
        "unsound-reader.sh"
    });
    let invariance = if sound {
        r#"{"invariance":{"sound":true},"compacted_text":"ok"}"#
    } else {
        r#"{"invariance":{"sound":false},"compacted_text":"bad"}"#
    };
    fs::write(
        &reader,
        format!(
            "#!/bin/sh\ncase \" $* \" in\n  *\" --json \"*) echo '{invariance}' ;;\n  *) echo 'ok' ;;\nesac\n"
        ),
    )
    .expect("reader");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&reader).expect("reader").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&reader, perms).expect("reader mode");
    }
    reader
}

#[test]
fn the_verb_names_its_surface() {
    let (code, text) = run(&["--help"]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("project|dir|file|fn"), "{text}");
    assert!(text.contains("--write"), "{text}");
}

#[test]
fn simplify_and_condense_share_the_code_operation() {
    let dir = std::env::temp_dir().join(format!("rheo-rewrite-aliases-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("scratch");
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"rewrite_aliases\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .expect("manifest");
    let file = dir.join("src/lib.rs");
    fs::write(
        &file,
        "pub fn count(text: &str) -> usize {\n    let trimmed = text.trim();\n    trimmed.parse::<usize>().unwrap_or(0)\n}\n",
    )
    .expect("code");
    for verb in ["optimize", "simplify", "condense"] {
        let (code, text) = run_named(verb, &[file.to_str().unwrap()], &[]);
        assert_eq!(code, Some(0), "{verb}: {text}");
        assert!(text.contains("rewrite proposed"), "{verb}: {text}");
        assert!(!text.contains("Code compaction"), "{verb}: {text}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn simplify_and_condense_share_the_prose_operation() {
    let dir = std::env::temp_dir().join(format!("rheo-rewrite-prose-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    let doc = dir.join("notes.md");
    fs::write(&doc, "# Plan\nThe pump is off.\n").expect("doc");
    let reader = fake_reader(&dir, true);
    for verb in ["optimize", "simplify", "condense"] {
        let (code, text) = run_named(
            verb,
            &[doc.to_str().unwrap()],
            &[("RHEO_READ_BIN", &reader)],
        );
        assert_eq!(code, Some(0), "{verb}: {text}");
        assert!(text.contains("ok"), "{verb}: {text}");
        assert!(!text.contains("prose ·"), "{verb}: {text}");
    }
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_target_refuses_by_name() {
    let (code, text) = run(&["/nonexistent/optimize-probe"]);
    assert_eq!(code, Some(3), "{text}");
    assert!(text.contains("does not name a file or directory"), "{text}");
}

#[test]
fn a_prose_file_condenses_and_writes_only_with_consent() {
    let dir = std::env::temp_dir().join(format!("rheo-optimize-prose-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    let doc = dir.join("notes.md");
    fs::write(&doc, "# Plan\nThe pump is off.\n").expect("doc");
    let reader = fake_reader(&dir, true);

    let (code, text) = run_env(&[doc.to_str().unwrap()], &[("RHEO_READ_BIN", &reader)]);
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("ok"), "{text}");
    assert_eq!(
        fs::read_to_string(&doc).expect("doc"),
        "# Plan\nThe pump is off.\n",
        "a preview must not write"
    );

    let (code, text) = run_env(
        &[doc.to_str().unwrap(), "--write"],
        &[("RHEO_READ_BIN", &reader)],
    );
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(
        fs::read_to_string(&doc).expect("doc"),
        "ok",
        "the invariance-witnessed condensation is the write"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_duplicate_fold_is_visible_in_the_preview() {
    let dir = rheo_host::test_support::temp_crate(
        "optimize-fold-preview",
        &[
            (
                "Cargo.toml",
                "[package]\nname = \"fold_preview\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
            ),
            (
                "src/lib.rs",
                "/// Doubles a value.\nfn twice_a(x: i64) -> i64 {\n    x * 2\n}\n\n/// Doubles a value.\nfn twice_b(x: i64) -> i64 {\n    x * 2\n}\n\npub fn both(x: i64) -> i64 {\n    twice_a(x) + twice_b(x)\n}\n",
            ),
        ],
    );
    let file = dir.join("src/lib.rs");
    let (code, text) = run(&[file.to_str().unwrap()]);
    assert_eq!(code, Some(0), "{text}");
    assert!(
        text.contains("fold: duplicate twice_b -> twice_a"),
        "the preview hides an abstraction fold: {text}"
    );
    assert_eq!(
        fs::read_to_string(&file).expect("source"),
        "/// Doubles a value.\nfn twice_a(x: i64) -> i64 {\n    x * 2\n}\n\n/// Doubles a value.\nfn twice_b(x: i64) -> i64 {\n    x * 2\n}\n\npub fn both(x: i64) -> i64 {\n    twice_a(x) + twice_b(x)\n}\n",
        "a preview must not write"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn code_optimize_json_is_machine_readable() {
    let dir = rheo_host::test_support::temp_crate(
        "optimize-json",
        &[
            (
                "Cargo.toml",
                "[package]\nname = \"optimize_json\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
            ),
            (
                "src/lib.rs",
                "fn twice_a(x: i64) -> i64 {\n    x * 2\n}\n\nfn twice_b(x: i64) -> i64 {\n    x * 2\n}\n\npub fn both(x: i64) -> i64 {\n    twice_a(x) + twice_b(x)\n}\n",
            ),
        ],
    );
    let file = dir.join("src/lib.rs");
    let (code, text) = run(&[file.to_str().unwrap(), "--json"]);
    assert_eq!(code, Some(0), "{text}");
    let value: serde_json::Value =
        serde_json::from_str(text.trim()).unwrap_or_else(|_| panic!("not json: {text}"));
    assert_eq!(value["status"], "proposed", "{text}");
    assert!(
        value["folds"]
            .as_array()
            .is_some_and(|folds| folds.iter().any(|fold| fold
                .as_str()
                .is_some_and(|fold| fold.starts_with("duplicate ")))),
        "{text}"
    );
    assert_eq!(value["edits"].as_array().map(Vec::len), Some(0), "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_lossy_condensation_is_labelled_and_saved_beside_the_source() {
    let dir = std::env::temp_dir().join(format!("rheo-optimize-lossy-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    let doc = dir.join("notes.md");
    let original = "# Plan\nThe pump is off.\n";
    fs::write(&doc, original).expect("doc");
    let reader = fake_lossy_reader(&dir);

    let (code, text) = run_env(
        &[doc.to_str().unwrap(), "--lossy"],
        &[("RHEO_READ_BIN", &reader)],
    );
    assert_eq!(code, Some(0), "{text}");
    assert!(text.contains("lossy condensation"), "{text}");
    assert!(text.contains("folded text"), "{text}");
    assert_eq!(
        fs::read_to_string(&doc).expect("doc"),
        original,
        "a lossy preview must not write"
    );

    let (code, text) = run_env(
        &[doc.to_str().unwrap(), "--lossy", "--write"],
        &[("RHEO_READ_BIN", &reader)],
    );
    assert_eq!(code, Some(0), "{text}");
    assert_eq!(
        fs::read_to_string(&doc).expect("doc"),
        original,
        "a lossy write never replaces the source"
    );
    let copy = dir.join("notes.condensed.md");
    assert_eq!(
        fs::read_to_string(&copy).expect("copy"),
        "folded text",
        "the labelled lossy copy is the write"
    );

    let (code, text) = run_env(
        &[doc.to_str().unwrap(), "--lossy", "--json"],
        &[("RHEO_READ_BIN", &reader)],
    );
    assert_eq!(code, Some(0), "{text}");
    let value: serde_json::Value =
        serde_json::from_str(text.trim()).unwrap_or_else(|_| panic!("not json: {text}"));
    assert_eq!(value["status"], "lossy", "{text}");
    assert_eq!(value["lossy"], true, "{text}");
    assert_eq!(value["reduction_percent"], 50.0, "{text}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn an_unsound_condensation_refuses_the_write() {
    let dir = std::env::temp_dir().join(format!("rheo-optimize-unsound-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    let doc = dir.join("notes.md");
    let original = "# Plan\nThe pump is off.\n";
    fs::write(&doc, original).expect("doc");
    let reader = fake_reader(&dir, false);

    let (code, text) = run_env(
        &[doc.to_str().unwrap(), "--write"],
        &[("RHEO_READ_BIN", &reader)],
    );
    assert_ne!(code, Some(0), "an unsound cut must refuse: {text}");
    assert_eq!(
        fs::read_to_string(&doc).expect("doc"),
        original,
        "a refused cut writes nothing"
    );
    let _ = fs::remove_dir_all(&dir);
}
