//! Regression bank for unified `rheo ask` compaction routing and `simplify` CLI.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("workspace root")
        .to_path_buf()
}

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rheo"))
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-compaction-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn json_path<'a>(val: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    let mut cur = val;
    for part in path.split('.') {
        cur = cur.get(part)?;
    }
    Some(cur)
}

#[test]
fn compaction_prompts_gold_table_passes() {
    let wordnet = root().join("training/lexicons/wordnet-3.1/dict");
    if !wordnet.is_dir() {
        return;
    }

    let dir = temp_dir("gold");
    let prose_doc = dir.join("sample.md");
    fs::write(
        &prose_doc,
        concat!(
            "<!-- page break -->\n",
            "A declaration is a binding of a name.\n",
            "We will see how names work in this chapter.\n",
            "A declaration is a binding of a name.\n",
            "The rain fell softly on the roof.\n",
            "Softly, the rain.\n",
        ),
    )
    .unwrap();

    let prose_weed = dir.join("weed.md");
    fs::write(
        &prose_weed,
        "Phase one takes 5 weeks + 3 dollars.\nA task is a unit of work.\n",
    )
    .unwrap();

    let prose_pronoun = dir.join("pronoun.md");
    fs::write(
        &prose_pronoun,
        "It is necessary to wait.\nIt is not necessary to wait.\n",
    )
    .unwrap();

    let rhl_doc = dir.join("program.rhl");
    fs::write(
        &rhl_doc,
        r#"
sort item.
pred p(item).
pred q(item).
pred r(item).
pred s(item).
pred t(item).
pred u(item).
pred dead(item).

fact @src("f1") p(a).
fact @src("f2") s(a).

rule @src("r1") q(?x) :- p(?x).
rule @src("r2") q(?y) :- p(?y).
rule @src("r3") r(?x) :- s(?x).
rule @src("r4") r(?x) :- p(?x).
rule @src("r5") dead(?x) :- u(?x).
rule @src("r6") t(?x) :- p(?x).
"#,
    )
    .unwrap();

    let tsv_path = root().join("crates/rheo-reason/tests/gold/compaction-prompts.tsv");
    let tsv = fs::read_to_string(&tsv_path).expect("read compaction-prompts.tsv");

    let mut row_count = 0usize;
    for (line_idx, raw) in tsv.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cols: Vec<&str> = raw.split('\t').collect();
        assert_eq!(
            cols.len(),
            10,
            "line {}: expected 10 columns, got {}",
            line_idx + 1,
            cols.len()
        );
        let id = cols[0];
        let expected_kind = cols[1];
        let target_raw = cols[2];
        let prompt = cols[3];
        let flags_raw = cols[4];
        let expected_exit: i32 = cols[5].parse().expect("expected_exit");
        let expected_status = cols[6];
        let expected_intent = cols[7];
        let check_expr = cols[8];

        let target = match target_raw {
            "$PROSE_DOC" => prose_doc.to_string_lossy().into_owned(),
            "$PROSE_WEED" => prose_weed.to_string_lossy().into_owned(),
            "$PROSE_PRONOUN" => prose_pronoun.to_string_lossy().into_owned(),
            "$RHL_DOC" => rhl_doc.to_string_lossy().into_owned(),
            other => root().join(other).to_string_lossy().into_owned(),
        };

        let mut args = vec!["ask".to_string()];
        if expected_kind == "code_workspace" {
            args.push("--root".to_string());
            args.push(target);
        } else {
            args.push(target);
        }
        args.push(prompt.to_string());
        for flag in flags_raw.split_whitespace() {
            args.push(flag.to_string());
        }

        let output = Command::new(bin())
            .args(&args)
            .output()
            .unwrap_or_else(|e| panic!("row {id}: failed to run: {e}"));
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.code(),
            Some(expected_exit),
            "row {id}: exit mismatch\nstdout: {stdout}\nstderr: {stderr}"
        );

        let parsed: serde_json::Value = serde_json::from_slice(&output.stdout)
            .unwrap_or_else(|e| panic!("row {id}: invalid json: {e}\nstdout: {stdout}"));
        assert_eq!(parsed["target_kind"], expected_kind, "row {id}");
        assert_eq!(parsed["status"], expected_status, "row {id}");
        assert_eq!(parsed["intent"], expected_intent, "row {id}");

        if let Some((path, rhs)) = check_expr.split_once('=') {
            let got = json_path(&parsed, path)
                .unwrap_or_else(|| panic!("row {id}: missing json path {path}"));
            if rhs == "true" || rhs == "false" {
                assert_eq!(got.as_bool(), Some(rhs == "true"), "row {id}: {path}");
            } else if let Ok(num) = rhs.parse::<u64>() {
                assert_eq!(got.as_u64(), Some(num), "row {id}: {path}");
            } else {
                assert_eq!(got.as_str(), Some(rhs), "row {id}: {path}");
            }
        } else if let Some((path, rhs)) = check_expr.split_once('>') {
            let got = json_path(&parsed, path)
                .and_then(|v| v.as_u64())
                .unwrap_or_else(|| panic!("row {id}: missing u64 json path {path}"));
            let min: u64 = rhs.parse().expect("min");
            assert!(got > min, "row {id}: expected {path} ({got}) > {min}");
        } else if let Some(path) = check_expr.strip_suffix(".non_empty") {
            let arr = json_path(&parsed, path)
                .and_then(|v| v.as_array())
                .unwrap_or_else(|| panic!("row {id}: missing array {path}"));
            assert!(!arr.is_empty(), "row {id}: expected {path} non-empty");
        } else if let Some(path) = check_expr.strip_suffix(".empty") {
            let arr = json_path(&parsed, path)
                .and_then(|v| v.as_array())
                .unwrap_or_else(|| panic!("row {id}: missing array {path}"));
            assert!(
                arr.is_empty(),
                "row {id}: expected {path} empty, got {arr:?}"
            );
        } else {
            assert!(
                json_path(&parsed, check_expr).is_some(),
                "row {id}: missing {check_expr}"
            );
        }

        if id == "prose_compact_essential" {
            // Falsifier: unparsed prose is counted honestly and never labelled dead/scaffolding.
            assert!(parsed["counts"]["unparsed"].as_u64().unwrap_or(0) >= 1);
            assert!(parsed["counts"]["essential"].as_u64().unwrap_or(0) >= 1);
            assert!(parsed["counts"]["duplicate"].as_u64().unwrap_or(0) >= 1);
        }

        row_count += 1;
    }
    assert!(row_count >= 9, "expected >= 9 gold rows, got {row_count}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn simplify_a_directory_dispatches_by_adapter() {
    // A directory verb must not hard-code one language: a TypeScript-only
    // directory is attempted by the TypeScript adapter, not refused as
    // "no `.rs` file". A preview needs no package, so it succeeds and names
    // the file; the write pass is the one that needs the test harness.
    let dir = temp_dir("ts-dir");
    fs::write(
        dir.join("mod.ts"),
        "export function inc(x: number): number {\n  return x + 1;\n}\n",
    )
    .unwrap();

    let output = Command::new(bin())
        .args(["ask", &format!("simplify {}", dir.display())])
        .output()
        .expect("run ask simplify <ts dir>");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stderr.contains("`.rs`"),
        "simplify still walks Rust only: {stderr}"
    );
    assert!(
        stdout.contains("mod.ts"),
        "the TypeScript file was never attempted: {stderr}{stdout}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_prose_file_takes_the_prose_law() {
    // An unknown extension used to fall through to the Rust adapter. A prose
    // file must be read by the prose law, never parsed as code: `audit` reports
    // its claims, and `map` (a function inventory) still refuses by name.
    let dir = temp_dir("prose-adapter");
    let md = dir.join("notes.md");
    fs::write(&md, "A task is a unit of work.\n").unwrap();

    let audit = Command::new(bin())
        .args(["ask", &format!("audit {}", md.display())])
        .output()
        .expect("run ask audit <prose file>");
    let stdout = String::from_utf8_lossy(&audit.stdout);
    assert!(
        stdout.contains("prose") && stdout.contains("claims"),
        "audit did not read the prose file: {stdout}"
    );

    let map = Command::new(bin())
        .args(["ask", &format!("map {}", md.display())])
        .output()
        .expect("run ask map <prose file>");
    let stderr = String::from_utf8_lossy(&map.stderr);
    assert!(
        stderr.contains("no code adapter"),
        "map did not refuse the prose file: {stderr}"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn natural_condense_prompts_route_and_save_safely() {
    let dir = std::env::temp_dir().join(format!("rheo-condense-save-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let rhl = dir.join("rules.rhl");
    let orig_rhl = r#"sort item.
pred p(item).
pred q(item).
fact @src("f1") p(a).
rule @src("r1") q(?x) :- p(?x).
rule @src("r2") q(?y) :- p(?y).
"#;
    fs::write(&rhl, orig_rhl).unwrap();

    // 1. Prompt-embedded path with `Condense <file.rhl>` and default read-only preview.
    let preview = Command::new(bin())
        .args(["ask", &format!("Condense {}", rhl.display())])
        .output()
        .expect("run ask Condense");
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    let stdout = String::from_utf8_lossy(&preview.stdout);
    assert!(stdout.contains("save options: overwrite"), "{stdout}");
    assert!(stdout.contains("rules.condensed.rhl"), "{stdout}");
    assert_eq!(fs::read_to_string(&rhl).unwrap(), orig_rhl);

    // 2. `rheo -p "Please simply <file.rhl>" --save-condensed` writes `rules.condensed.rhl` without mutating `rules.rhl`.
    let save_condensed = Command::new(bin())
        .args([
            "-p",
            &format!("Please simply {}", rhl.display()),
            "--save-condensed",
        ])
        .output()
        .expect("run -p Please simply --save-condensed");
    assert!(
        save_condensed.status.success(),
        "{}",
        String::from_utf8_lossy(&save_condensed.stderr)
    );
    let condensed_rhl = dir.join("rules.condensed.rhl");
    assert!(condensed_rhl.is_file(), "expected rules.condensed.rhl");
    let condensed_body = fs::read_to_string(&condensed_rhl).unwrap();
    assert!(condensed_body.contains("r1"), "{condensed_body}");
    assert!(!condensed_body.contains("r2"), "{condensed_body}");
    assert_eq!(fs::read_to_string(&rhl).unwrap(), orig_rhl);

    // 3. `Give me a condensed overview of <file.md>` with `--overwrite` updates the file in place.
    let md = dir.join("notes.md");
    fs::write(
        &md,
        "Ownership is a set of rules.\n<!-- page break -->\nWe will see more in Chapter 2.\n",
    )
    .unwrap();
    let overwrite_md = Command::new(bin())
        .args([
            "ask",
            &format!("Give me a condensed overview of {}", md.display()),
            "--overwrite",
            "--json",
        ])
        .output()
        .expect("run ask condensed overview --overwrite");
    assert!(
        overwrite_md.status.success(),
        "{}",
        String::from_utf8_lossy(&overwrite_md.stderr)
    );
    let parsed: serde_json::Value =
        serde_json::from_slice(&overwrite_md.stdout).expect("valid json");
    assert_eq!(parsed["status"], "ok");
    assert_eq!(
        parsed["save_options"]["saved"].as_str(),
        Some(md.to_str().unwrap())
    );
    let updated_md = fs::read_to_string(&md).unwrap();
    assert!(
        updated_md.contains("Ownership is a set of rules."),
        "{updated_md}"
    );
    assert!(!updated_md.contains("We will see more"), "{updated_md}");

    let _ = fs::remove_dir_all(&dir);
}
