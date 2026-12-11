//! The book-scale gold set: a real book answers a definition, a comparison, a
//! passage, and refuses an out-of-book question. The book is local and
//! git-ignored; the test skips when it is absent and fails under
//! `RHEO_REQUIRE_INPUTS=1`.

use std::path::PathBuf;

use rheo_read::discourse::{AnswerKind, read};

fn book() -> Option<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../The_Undivided_universe.md");
    match std::fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(error) => {
            if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
                panic!("{}: {error}", path.display());
            }
            None
        }
    }
}

#[test]
fn the_undivided_book_answers_the_discourse_gold() {
    let Some(text) = book() else {
        return;
    };
    let graph = read("undivided", &text);
    let cases: [(&str, AnswerKind, &str); 4] = [
        (
            "What is the implicate order?",
            AnswerKind::Definition,
            "new concept of order",
        ),
        (
            "How does the implicate order differ from the explicate order?",
            AnswerKind::Comparison,
            "general and necessary",
        ),
        (
            "What does the text say about the holomovement?",
            AnswerKind::Passages,
            "call this ground the holomovement",
        ),
        (
            "What is the Riemann hypothesis?",
            AnswerKind::Refusal,
            "does not",
        ),
    ];
    for (question, kind, phrase) in cases {
        let answer = graph.ask(question);
        assert_eq!(answer.kind, kind, "{question}: {answer:?}");
        assert!(
            answer.text.to_lowercase().contains(&phrase.to_lowercase()),
            "{question}: {answer:?}"
        );
        if kind != AnswerKind::Refusal {
            assert!(!answer.cites.is_empty(), "{question}: {answer:?}");
            assert!(
                answer.cites.iter().all(|cite| cite.source == "undivided"),
                "{question}: {answer:?}"
            );
        }
    }
}
