//! Transfer: the transform/guard law on a document family that did not author
//! the frames. The corpus is the HTML5 Pocket Reference, which the consistency
//! gate uses but the spec lexicon was not drawn from.
//!
//! Ignored by default (it compiles generated rows). Run:
//! `cargo test -p rheo-reason --test spec_transfer -- --ignored --nocapture`

use rheo_reason::spec::{
    Verdict, compare, project_code_source, project_prose, render_prose,
};
use rheo_reason::spec_rust::synth;
use std::path::PathBuf;
use std::process::Command;

const CUE_WORDS: [&str; 12] = [
    "turns",
    "switches",
    "opens",
    "closes",
    "stops",
    "starts",
    "evicts",
    "reports",
    "is open",
    "is closed",
    "is on",
    "is off",
];

fn sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        current.push(ch);
        if matches!(ch, '.' | '!' | '?') {
            let sentence = current.split_whitespace().collect::<Vec<_>>().join(" ");
            if !sentence.is_empty() {
                out.push(sentence);
            }
            current.clear();
        }
    }
    let tail = current.split_whitespace().collect::<Vec<_>>().join(" ");
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

#[test]
#[ignore = "transfer measurement over the book corpus"]
fn the_spec_law_faces_a_new_document_family() {
    let path = std::env::var_os("RHEO_SPEC_CORPUS")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join("corpora/text/html5-pocket-reference.txt")
        });
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!("skip: {} not found", path.display());
        return;
    };
    let rustc = Command::new("rustc").arg("--version").output().is_ok();
    let dir = std::env::temp_dir().join(format!("rheo-transfer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    // Extract before measuring: the cue rule is fixed and word-bounded.
    let cue = |sentence: &str| -> bool {
        CUE_WORDS.iter().any(|phrase| {
            let mut from = 0;
            while let Some(at) = sentence[from..].find(phrase) {
                let start = from + at;
                let end = start + phrase.len();
                let before = sentence[..start].chars().next_back();
                let after = sentence[end..].chars().next();
                let boundary = |ch: Option<char>| ch.is_none_or(|ch| !ch.is_alphanumeric());
                if boundary(before) && boundary(after) {
                    return true;
                }
                from = start + phrase.len().max(1);
            }
            false
        })
    };
    let all: Vec<String> = sentences(&text)
        .into_iter()
        .filter(|sentence| {
            sentence.len() <= 200
                && !sentence.contains('<')
                && !sentence.contains('>')
                && cue(sentence)
        })
        .collect();
    let total = all.len();
    let step = (total / 40).max(1);
    let mut candidates = 0usize;
    let mut exact = 0usize;
    let mut refused = 0usize;
    let mut wrong = 0usize;
    let mut render_exact = 0usize;
    let mut render_refused = 0usize;
    let mut render_wrong = 0usize;
    for sentence in all.iter().step_by(step) {
        candidates += 1;
        if candidates > 40 {
            break;
        }
        let spec = match project_prose("book", sentence) {
            Ok(spec) => spec,
            Err(reason) => {
                refused += 1;
                println!("refused(translate)\t{reason}\t{sentence}");
                continue;
            }
        };
        let generated = match synth(&spec) {
            Ok(generated) => generated,
            Err(reason) => {
                refused += 1;
                println!("refused(synth)\t{reason}\t{sentence}");
                continue;
            }
        };
        if !rustc {
            refused += 1;
            continue;
        }
        let file = dir.join(format!("row{candidates}.rs"));
        let binary = dir.join(format!("row{candidates}"));
        std::fs::write(&file, &generated.source).expect("write");
        let compiled = Command::new("rustc")
            .args(["--edition", "2024", "--test", "-o"])
            .arg(&binary)
            .arg(&file)
            .output()
            .expect("rustc");
        if !compiled.status.success() {
            refused += 1;
            println!("refused(compile)\t-\t{sentence}");
            continue;
        }
        if !Command::new(&binary)
            .output()
            .expect("run")
            .status
            .success()
        {
            refused += 1;
            println!("refused(test)\t-\t{sentence}");
            continue;
        }
        let Ok(code) = project_code_source("generated", &generated.source) else {
            refused += 1;
            println!("refused(project)\t-\t{sentence}");
            continue;
        };
        match compare(&spec, &code) {
            Verdict::Satisfies => {
                match render_prose(&spec).and_then(|rendered| {
                    let back = project_prose("rendered", &rendered)?;
                    Ok((rendered, back))
                }) {
                    Ok((_, back)) if compare(&spec, &back) == Verdict::Satisfies => {
                        render_exact += 1;
                    }
                    Ok((rendered, _)) => {
                        render_wrong += 1;
                        println!("render-wrong\t{rendered}\t{sentence}");
                    }
                    Err(reason) => {
                        render_refused += 1;
                        println!("render-refused\t{reason}\t{sentence}");
                    }
                }
                exact += 1;
                println!("exact\t{}\t{sentence}", generated.name);
            }
            Verdict::Violates(reason) => {
                wrong += 1;
                println!("wrong\t{reason}\t{sentence}");
            }
            Verdict::Refuses(reason) => {
                refused += 1;
                println!("refused(compare)\t{reason}\t{sentence}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    println!(
        "spec-transfer: extracted={total} candidates={candidates} exact={exact} refused={refused} wrong={wrong} render_exact={render_exact} render_refused={render_refused} render_wrong={render_wrong}"
    );
    assert_eq!(wrong, 0, "a transfer row synthesized a wrong contract");
    assert_eq!(render_wrong, 0, "a held-out render did not round-trip");
}
