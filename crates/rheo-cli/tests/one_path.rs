//! One answer path: a reader-owned shape is answered in-process, and the same
//! text answers the same way whatever the extension.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn binary() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rheo"))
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
    assert_eq!(
        txt_text, md_text,
        "the extension must not change the answer"
    );
    let _ = fs::remove_dir_all(&dir);
}
