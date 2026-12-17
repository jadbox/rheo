//! Held-out prose: the undivided-universe chapter (Bohm & Hiley extract).
//!
//! The chapter did not author the reader's frames. Each row names the sentence
//! that answers it, or `None` when the reader is expected to abstain. A row is
//! exact when the cited sentence contains the expected span, refused when the
//! reader abstains, and false when it cites another sentence.
//!
//! Run: `RHEO_BOOK=... cargo test -p rheo-read --test book_qa -- --ignored --nocapture`

use rheo_read::{graph, index, query, wordnet::WordNet};
use rheo_reason::support::SupportProfile;
use std::path::PathBuf;

fn book() -> Option<PathBuf> {
    std::env::var_os("RHEO_BOOK")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("RHEO_DATA")
                .map(|root| PathBuf::from(root).join("undivided/implicate2.txt"))
        })
}

fn wordnet() -> Option<WordNet> {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../training/lexicons/wordnet-3.1/dict");
    if !dir.is_dir() {
        return None;
    }
    Some(
        WordNet::load_cached(&dir, Some(&rheo_read::wordnet::shared_cache_dir())).expect("wordnet"),
    )
}

const ROWS: [(&str, Option<&str>, Option<&str>); 11] = [
    // The held-out comparison: the book's own distinction.
    (
        "how is the implicate order different from the explicate order?",
        Some("implicate order is general and neces"),
        None,
    ),
    // A descriptive passage the reader already cites.
    (
        "what is the explicate order?",
        Some("explicate order of"),
        None,
    ),
    // The book hyphenates `holo-\nmovement`; the support fold joins the
    // line-break hyphen and cites the definitional sentence.
    (
        "what is the holomovement?",
        Some("call this ground the holo"),
        None,
    ),
    (
        "what is the quantum potential?",
        Some("quantum potential becomes negligible"),
        None,
    ),
    // Recorded gap: the only `beables` sentence is refused by the support tier.
    ("what are the beables?", None, None),
    (
        "what is the wave function?",
        Some("wave function that is constant"),
        None,
    ),
    // An absent fact refuses.
    ("what is the capital of France?", None, None),
    // A copula counter-question cites the contrast, not an event kind.
    (
        "is the implicate order explicate?",
        Some("implicate order is general and neces"),
        Some("does not assert"),
    ),
    // The predicate in the copula's slot answers yes.
    (
        "is the implicate order general?",
        Some("implicate order is general and neces"),
        Some("yes: the document asserts"),
    ),
    // A compound predicate is one slot; the split is resolved by the book.
    (
        "is the implicate order general and necessary?",
        Some("implicate order is general and neces"),
        Some("yes: the document asserts"),
    ),
    // A polar verb question: the book's own denial.
    (
        "does the law of motion involve the superposition?",
        Some("law of motion does not involve"),
        Some("no: the document denies"),
    ),
];

#[test]
#[ignore = "held-out book measurement; run explicitly"]
fn the_undivided_chapter_answers_and_refuses_honestly() {
    let Some(path) = book() else {
        eprintln!("skip: no book; set RHEO_BOOK or RHEO_DATA");
        return;
    };
    if !path.is_file() {
        eprintln!("skip: no book at {}", path.display());
        return;
    }
    let Some(wordnet) = wordnet() else {
        eprintln!("skip: WordNet not found");
        return;
    };
    let text = std::fs::read_to_string(&path).expect("book");
    let index = index::build(&text, None);
    let graph = graph::build(&text, &index, &wordnet);
    let (mut exact, mut refused, mut wrong) = (0usize, 0usize, 0usize);
    for (question, expected, note) in ROWS {
        let rendered =
            match query::reply_with_text(question, &index, &graph, &wordnet, None, Some(&text)) {
                Ok(mut reply) => {
                    reply.support_profile = Some(SupportProfile::english());
                    reply.retry_support();
                    reply.to_string()
                }
                Err(reason) => format!("unknown: {reason}"),
            };
        let flat = |value: &str| value.split_whitespace().collect::<Vec<_>>().join(" ");
        let answered = !rendered.starts_with("unknown:") && !rendered.starts_with("refused:");
        let noted = note.is_none_or(|note| flat(&rendered).contains(&flat(note)));
        match expected {
            Some(span) if answered && flat(&rendered).contains(&flat(span)) && noted => exact += 1,
            Some(_) if answered => {
                wrong += 1;
                println!("false\t{question}\n{rendered}");
            }
            Some(_) => {
                refused += 1;
                println!("refused\t{question}");
            }
            None if !answered => exact += 1,
            None => {
                wrong += 1;
                println!("false\t{question}\t{rendered}");
            }
        }
    }
    println!(
        "book-qa: rows={} exact={exact} refused={refused} wrong={wrong}",
        ROWS.len()
    );
    assert_eq!(wrong, 0, "a held-out book row cited the wrong sentence");
}
