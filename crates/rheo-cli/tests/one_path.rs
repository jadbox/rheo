//! One answer path: a reader-owned shape is answered in-process, and the same
//! text answers the same way whatever the extension.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rheo"))
}

/// The answer without its provenance line. The source names the file the
/// answer came from, so two extensions of one text differ there by law, not
/// by answer.
fn without_source(text: &str) -> String {
    text.lines()
        .filter(|line| !line.starts_with("source: "))
        .collect::<Vec<_>>()
        .join("\n")
}

const TEXT: &str = "=== page 1 ===\nOn Rotten Tomatoes , it holds a 14 % rating based on 128 critics .\nBlended was rated 14 % based on fewer than 127 critics .\n";

#[test]
fn a_consistency_question_answers_in_process_and_agrees_across_extensions() {
    let dir = std::env::temp_dir().join(format!("rheo-one-path-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let txt = dir.join("book.txt");
    let md = dir.join("book.md");
    fs::write(&txt, TEXT).unwrap();
    fs::write(&md, TEXT).unwrap();
    let ask = |path: &PathBuf| {
        Command::new(binary())
            .arg("ask")
            .arg(path)
            .arg("does this document contradict itself?")
            .output()
            .expect("run")
    };
    let txt_out = ask(&txt);
    let md_out = ask(&md);
    let txt_text = String::from_utf8_lossy(&txt_out.stdout);
    let md_text = String::from_utf8_lossy(&md_out.stdout);
    assert!(txt_out.status.success(), "{txt_text}");
    assert!(txt_text.contains("quantity_range"), "{txt_text}");
    assert!(txt_text.contains("blended"), "{txt_text}");
    // In-process: no discovery subprocess banner.
    assert!(
        !String::from_utf8_lossy(&txt_out.stderr).contains("using discovery"),
        "{}",
        String::from_utf8_lossy(&txt_out.stderr)
    );
    assert!(
        txt_text.contains("source: book.txt"),
        "the answer cites its own file: {txt_text}"
    );
    assert_eq!(
        without_source(&txt_text),
        without_source(&md_text),
        "the extension must not change the answer"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn copula_polar_comparison_and_definition_answer_in_process() {
    let dir = std::env::temp_dir().join(format!("rheo-shapes-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let text = "=== page 1 ===\nThe table is the query path.\nProvenance is traceability, not veracity.\nA borrowed binding cannot move.\nThe table is the query path, while a cache is a copy of it.\n";
    let txt = dir.join("shapes.txt");
    let md = dir.join("shapes.md");
    fs::write(&txt, text).unwrap();
    fs::write(&md, text).unwrap();
    let ask = |path: &PathBuf, question: &str| {
        let output = Command::new(binary())
            .arg("ask")
            .arg(path)
            .arg(question)
            .output()
            .expect("run");
        (
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        )
    };
    for (question, marker) in [
        ("is the table the query path?", "yes:"),
        ("can a borrowed binding move?", "no:"),
        ("what is the table?", "table"),
        ("how is the table different from the cache?", "contrast"),
    ] {
        let (txt_text, txt_err) = ask(&txt, question);
        let (md_text, _) = ask(&md, question);
        assert!(txt_text.contains(marker), "{question}: {txt_text}");
        assert!(!txt_text.starts_with("unknown:"), "{question}: {txt_text}");
        assert!(
            !txt_err.contains("using discovery"),
            "{question}: {txt_err}"
        );
        assert!(
            txt_text.contains("source: shapes.txt"),
            "{question}: the answer cites its own file: {txt_text}"
        );
        assert_eq!(
            without_source(&txt_text),
            without_source(&md_text),
            "{question}: the extension changed the answer"
        );
    }
}
