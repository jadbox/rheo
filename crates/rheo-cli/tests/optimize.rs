//! `rheo optimize`: the first-class optimizer verb over the ask route.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn run(args: &[&str]) -> (Option<i32>, String) {
    run_env(args, &[])
}

fn run_env(args: &[&str], envs: &[(&str, &Path)]) -> (Option<i32>, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rheo"));
    command.arg("optimize").args(args);
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().expect("optimize");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned()
            + &String::from_utf8_lossy(&output.stderr),
    )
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
