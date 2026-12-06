//! A value-flag `match` is one operation and a row table.
//!
//! The adapter reads the exact Rust spelling (set/push, `String`/`PathBuf`);
//! the engine proves the arms are one `CoreIR` template and reports the
//! distinction quotient. A heterogeneous arm is not in a group, so the text's
//! other arms are untouched. The compiled differential runs the original and
//! the emitted parser over one argument grid and requires equal results.

use rheo_rust::arm_table::{ValueKind, emit, find};

const FIXTURE: &str = r#"
fn parse_things(args: &[String]) -> Result<Spec, String> {
    let mut index = 0usize;
    let mut path = None;
    let mut other = None;
    let mut third = None;
    let mut fourth = None;
    let mut json = false;
    while index < args.len() {
        match args[index].as_str() {
            "--path" => {
                path = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--path` requires a file".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--other" => {
                other = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--other` requires text".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--third" => {
                third = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--third` requires an id".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--fourth" => {
                fourth = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--fourth` requires a mode".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--root" => {
                root = Some(PathBuf::from(args.get(index + 1).ok_or_else(|| {
                    "`--root` requires a directory".to_string()
                })?));
                index += 2;
            }
            "--json" => {
                json = true;
                index += 1;
            }
            _ => return Err("unknown".to_string()),
        }
    }
    Ok(Spec { path, other, third, fourth, root, json })
}
"#;

fn function_lines(source: &str) -> usize {
    source
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count()
}

#[test]
fn a_value_flag_match_is_one_law_and_a_row_table() {
    let groups = find(FIXTURE, "parse_things");
    assert_eq!(groups.len(), 1, "one homogeneous group");
    let group = &groups[0];
    assert_eq!(group.kind, ValueKind::Set);
    assert_eq!(group.rows.len(), 4);

    let table = group.table().expect("one template");
    assert_eq!(table.arms(), 4);
    assert_eq!(table.delta_r_dist_bps(), 2500);

    let rewritten = emit(FIXTURE, "parse_things", &groups);
    assert!(rewritten.contains("fn value(args: &[String], index: &mut usize, flag: &str"));
    assert_eq!(
        rewritten
            .matches(" = Some(value(&args, &mut index,")
            .count(),
        4,
        "one row per arm"
    );
    // The heterogeneous `--root` and `--json` arms are untouched.
    assert!(rewritten.contains("PathBuf::from(args.get(index + 1)"));
    assert!(rewritten.contains("json = true;"));
    assert!(
        function_lines(&rewritten) < function_lines(FIXTURE),
        "the fold must shrink the function"
    );
}

#[test]
fn the_helper_is_inserted_before_the_doc_block() {
    let doc = FIXTURE.replacen("fn parse_things", "/// Parse things.\nfn parse_things", 1);
    let out = emit(&doc, "parse_things", &find(&doc, "parse_things"));
    assert!(out.contains("/// Parse things.\nfn parse_things"));
    assert!(out.find("fn value(").unwrap() < out.find("/// Parse things.").unwrap());
}

#[test]
fn two_arms_are_a_net_negative_abstraction() {
    let pair = r#"
fn pair(args: &[String]) -> Result<(), String> {
    let mut a = None;
    let mut b = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--a" => {
                a = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--a` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--b" => {
                b = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--b` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            _ => {}
        }
    }
    Ok(())
}
"#;
    assert!(find(pair, "pair").is_empty(), "three arms are the floor");
}

/// The emitted parser is run, not described: the original and the folded
/// function see one argument grid and must return the same map or the same
/// error on every case.
#[test]
fn a_multi_line_collection_chain_is_one_place() {
    let source = r#"
fn parse(args: &[String]) -> Result<(), String> {
    let common = Common { rest: args.to_vec() };
    let mut document = None;
    let mut cache_dir = None;
    let mut test = None;
    let mut index = 0usize;
    while index < common.rest.len() {
        match common.rest[index].as_str() {
            "--document" => {
                document = Some(
                    common
                        .rest
                        .get(index + 1)
                        .ok_or_else(|| "`--document` requires a file".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--cache-dir" => {
                cache_dir = Some(
                    common
                        .rest
                        .get(index + 1)
                        .ok_or_else(|| "`--cache-dir` requires a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--test" => {
                test = Some(
                    common
                        .rest
                        .get(index + 1)
                        .ok_or_else(|| "`--test` requires a command".to_string())?
                        .clone(),
                );
                index += 2;
            }
            _ => {}
        }
    }
    Ok(())
}
"#;
    let groups = find(source, "parse");
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].coll, "common.rest");
    let out = emit(source, "parse", &groups);
    assert!(out.contains("value(&common.rest, &mut index"));
}

#[test]
fn the_emitted_parser_is_a_compiled_differential() {
    let reference = r#"
use std::collections::BTreeMap;

fn before_parse(args: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut index = 0usize;
    let mut path = None;
    let mut other = None;
    let mut third = None;
    let mut fourth = None;
    while index < args.len() {
        match args[index].as_str() {
            "--path" => {
                path = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--path` requires a file".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--other" => {
                other = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--other` requires text".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--third" => {
                third = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--third` requires an id".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--fourth" => {
                fourth = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "`--fourth` requires a mode".to_string())?
                        .clone(),
                );
                index += 2;
            }
            other => return Err(format!("unknown {other}")),
        }
    }
    let mut out = BTreeMap::new();
    if let Some(value) = path {
        out.insert("path".to_string(), value);
    }
    if let Some(value) = other {
        out.insert("other".to_string(), value);
    }
    if let Some(value) = third {
        out.insert("third".to_string(), value);
    }
    if let Some(value) = fourth {
        out.insert("fourth".to_string(), value);
    }
    Ok(out)
}
"#;
    let groups = find(reference, "before_parse");
    assert_eq!(groups.len(), 1, "one group");
    let folded = emit(reference, "before_parse", &groups)
        .replacen("use std::collections::BTreeMap;\n", "", 1)
        .replacen("fn before_parse(", "fn after_parse(", 1);

    let cases = [
        vec![],
        vec!["--path", "a.md"],
        vec!["--path", "a.md", "--other", "x"],
        vec!["--other", "x", "--third", "t", "--fourth", "f"],
        vec!["--path", "a.md", "--path", "b.md"],
        vec!["--path"],
        vec!["--other"],
        vec!["--bogus", "x"],
    ];
    let mut body = String::from("fn main() {\n");
    for case in &cases {
        body.push_str(&format!(
            "    let args: Vec<String> = vec!{:?}.into_iter().map(|s: &str| s.to_string()).collect();\n",
            case
        ));
        body.push_str("    assert_eq!(before_parse(&args), after_parse(&args), \"case\");\n");
    }
    body.push_str("    println!(\"ok\");\n}\n");
    let program = format!("{reference}\n{folded}\n{body}");

    let dir = std::env::temp_dir().join(format!("rheo-arm-diff-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let source = dir.join("arm_diff.rs");
    let binary = dir.join("arm_diff");
    std::fs::write(&source, &program).expect("write");
    let compiled = std::process::Command::new("rustc")
        .args(["--edition", "2021", "-o"])
        .arg(&binary)
        .arg(&source)
        .output()
        .expect("rustc");
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = std::process::Command::new(&binary).output().expect("run");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&ran.stdout).trim(), "ok");
    let _ = std::fs::remove_dir_all(&dir);
}
