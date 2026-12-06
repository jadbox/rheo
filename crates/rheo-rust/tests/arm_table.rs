//! A value-flag `match` is one operation and a row table.
//!
//! The adapter reads the exact Rust spelling (set/push, `String`/`PathBuf`);
//! the engine proves the arms are one `CoreIR` template and reports the
//! distinction quotient. A heterogeneous arm is not in a group, so the text's
//! other arms are untouched.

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
        rewritten.matches("= Some(value(args, &mut index,").count(),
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
