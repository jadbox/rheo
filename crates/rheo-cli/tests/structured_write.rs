//! `heal FILE --content|--from`: the structured-data write gate. JSON and YAML
//! must parse; the shape is reported; a write is re-read and kept.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn fixture(label: &str, name: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rheo-structured-{}-{label}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let file = dir.join(name);
    fs::write(&file, text).expect("fixture");
    file
}

fn run(file: &PathBuf, args: &[&str]) -> (bool, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("heal")
        .arg(file)
        .args(args)
        .output()
        .expect("run rheo");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn malformed_json_is_refused_with_the_parser_line() {
    let file = fixture("bad-json", "config.json", "{\"a\":1}\n");
    let (ok, stdout, stderr) = run(&file, &["--content", "{\"a\":1,}"]);
    assert!(!ok, "{stdout}{stderr}");
    assert!(stdout.contains("refused"), "{stdout}");
    assert!(stdout.contains("invalid JSON"), "{stdout}");
    assert!(stdout.contains("line 1"), "{stdout}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "{\"a\":1}\n");
}

#[test]
fn valid_json_is_written_and_the_shape_is_reported() {
    let file = fixture("json", "config.json", "{\"name\":\"rheo\",\"version\":1}\n");
    let (ok, stdout, stderr) = run(&file, &["--content", "{\"name\":\"rheo\"}"]);
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("$.version: removed"), "{stdout}");
    let (ok, stdout, stderr) =
        run(&file, &["--content", "{\"name\":\"rheo\",\"version\":2}", "--write"]);
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("written"), "{stdout}");
    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "{\"name\":\"rheo\",\"version\":2}"
    );
}

#[test]
fn malformed_yaml_is_refused_and_leaves_the_file() {
    let file = fixture("bad-yaml", "config.yaml", "a: 1\n");
    let (ok, stdout, stderr) = run(&file, &["--content", "a: [\n"]);
    assert!(!ok, "{stdout}{stderr}");
    assert!(stdout.contains("invalid YAML"), "{stdout}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "a: 1\n");
}

#[test]
fn valid_yaml_is_written() {
    let file = fixture("yaml", "config.yaml", "a: 1\n");
    let (ok, stdout, stderr) = run(&file, &["--content", "a: 2\n", "--write"]);
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("written"), "{stdout}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "a: 2\n");
}

#[test]
fn a_from_file_is_the_proposed_document() {
    let file = fixture("from", "config.json", "{\"a\":1}\n");
    let proposed = file.with_file_name("proposed.json");
    fs::write(&proposed, "{\"a\":2}\n").expect("proposal");
    let (ok, stdout, stderr) = run(
        &file,
        &["--from", proposed.to_str().unwrap(), "--write"],
    );
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("written"), "{stdout}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "{\"a\":2}\n");
}

#[test]
fn a_non_structured_extension_refuses_by_name() {
    // `.md` and `.txt` are prose with the contradiction gate; an extension
    // with no gate at all is the refusal this row pins.
    let file = fixture("text", "notes.csv", "a,b\n");
    let (ok, stdout, stderr) = run(&file, &["--content", "{}"]);
    assert!(!ok, "{stdout}{stderr}");
    assert!(stderr.contains("has no gate"), "{stderr}");
}


#[test]
fn a_structured_preview_shows_the_text_diff_and_real_line_delta() {
    let file = fixture("json-preview", "config.json", "{\"a\":1}\n");
    let (ok, stdout, stderr) = run(&file, &["--content", "{\"a\":2}\n", "--json"]);
    assert!(ok, "{stdout}{stderr}");
    let value: serde_json::Value = serde_json::from_str(stdout.trim()).expect("json");
    assert_eq!(value["status"], "preview", "{value}");
    assert!(
        value["diff"].as_str().is_some_and(|diff| diff.contains("+{\"a\":2}")),
        "{value}"
    );
    assert_eq!(value["report"]["diff_summary"]["added"], 1, "{value}");
    assert_eq!(value["report"]["diff_summary"]["removed"], 1, "{value}");
    assert_eq!(fs::read_to_string(&file).unwrap(), "{\"a\":1}\n");
}

#[test]
fn a_cli_json_structured_write_includes_the_report() {
    let file = fixture("json-report", "config.json", "{\"a\":1}\n");
    let (ok, stdout, stderr) = run(
        &file,
        &["--content", "{\"a\":1,\"b\":2}", "--write", "--json"],
    );
    assert!(ok, "{stdout}{stderr}");
    let value: serde_json::Value = serde_json::from_str(stdout.trim()).expect("json");
    assert_eq!(value["status"], "written", "{value}");
    assert_eq!(value["changed_units"][0]["kind"], "path", "{value}");
    assert_eq!(value["report"]["oracle"]["kind"], "json", "{value}");
    assert!(value["report"]["receipt"]["plan_id"].is_string(), "{value}");
    assert!(
        value["next"]
            .as_array()
            .is_some_and(|rows| rows.iter().any(|row| row["action"] == "verify")),
        "{value}"
    );
}
