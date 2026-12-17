//! Held-out comparison questions from the Go book: the shape was authored on
//! the whitepaper, so these sentences did not author it.
//!
//! Run: `cargo test -p rheo-read --test comparison_transfer -- --ignored --nocapture`

use rheo_read::query::comparison_answer;
use std::path::PathBuf;

const ROWS: [(&str, &str, &str); 4] = [
    (
        "how is Go's syntax and style different from other languages?",
        "Go's syntax and style",
        "other languages",
    ),
    (
        "how is a variable created with new different from an ordinary local variable whose address is taken?",
        "a variable created with new",
        "an ordinary local variable whose address is taken",
    ),
    (
        "how is the expression that initializes the slice s different from that for the array a?",
        "the expression that initializes the slice s",
        "that for the array a",
    ),
    (
        "how is behavior different from languages that implicitly pass arrays by reference?",
        "behavior",
        "languages that implicitly pass arrays by reference",
    ),
];

fn corpus() -> PathBuf {
    std::env::var_os("RHEO_COMPARISON_CORPUS")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("RHEO_DATA")
                .map(|root| PathBuf::from(root).join("go/the-go-programming-language.txt"))
        })
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../corpora/text/the-go-programming-language.txt")
        })
}

#[test]
#[ignore = "held-out corpus measurement; run explicitly"]
fn comparison_questions_cite_both_terms() {
    let path = corpus();
    if !path.is_file() {
        eprintln!("skip: no corpus at {}", path.display());
        return;
    }
    let text = std::fs::read_to_string(&path).expect("corpus");
    let (mut exact, mut refused, mut wrong) = (0usize, 0usize, 0usize);
    for (question, left, right) in ROWS {
        let rendered = match comparison_answer(question, &text) {
            Ok(reply) => reply.to_string(),
            Err(reason) => format!("unknown: {reason}"),
        };
        if rendered.starts_with("unknown:") {
            refused += 1;
            println!(
                "refused\t{question}\t{}",
                rendered.lines().next().unwrap_or("")
            );
            continue;
        }
        let flat = |value: &str| {
            value
                .chars()
                .map(|ch| if ch.is_alphanumeric() { ch } else { ' ' })
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase()
        };
        let body = flat(&rendered);
        if body.contains(&flat(left)) && body.contains(&flat(right)) {
            exact += 1;
            println!("exact\t{question}");
        } else {
            wrong += 1;
            println!("wrong\t{question}\t{rendered}");
        }
    }
    println!(
        "comparison-transfer: rows={} exact={exact} refused={refused} wrong={wrong}",
        ROWS.len()
    );
    assert_eq!(wrong, 0, "a comparison cited a sentence without both terms");
}
