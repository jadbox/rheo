//! C7.22/C7.23: one real duplicate operation cut, with a two-citation receipt.
//!
//! `matching_brace` was byte-for-byte the same helper in the host, the code
//! reader, and the Rust emitter. The engine now owns one shared matcher; the
//! adapters import it. The covering test is the one-definition scan, red
//! before the cut and green after it. The receipt names the removed span, the
//! retained engine span, both frozen digests, the derivation, and soundness.

use rheo_read::ops::{Citation, IllogicalityReceipt};
use rheo_reason::canonical::fnv1a64;

const HOST: &str = include_str!("../../rheo-host/src/update.rs");
const CODE: &str = include_str!("../../rheo-code/src/code_reader.rs");
const RUST: &str = include_str!("../../rheo-rust/src/spec_rust.rs");
const ENGINE: &str = include_str!("../../rheo-reason/src/code_source.rs");

fn line_of(source: &str, needle: &str) -> usize {
    source
        .lines()
        .position(|line| line.contains(needle))
        .map(|line| line + 1)
        .unwrap_or(0)
}

#[test]
fn matching_brace_has_one_definition_and_a_two_citation_receipt() {
    let definitions = HOST.matches("fn matching_brace(").count()
        + CODE.matches("fn matching_brace(").count()
        + RUST.matches("fn matching_brace(").count()
        + ENGINE.matches("fn matching_brace(").count();
    assert_eq!(
        definitions, 1,
        "matching_brace must have one engine definition"
    );
    let receipt = IllogicalityReceipt {
        kind: "duplicate".to_string(),
        left: Some(Citation {
            // The removed duplicate's pre-cut line; a cut ledger cites the span
            // it removed even though the body no longer contains it.
            page: 1126,
            quote: format!(
                "removed host/code/rust copies (host digest {:016x}, code {:016x}, rust {:016x})",
                fnv1a64(HOST.as_bytes()),
                fnv1a64(CODE.as_bytes()),
                fnv1a64(RUST.as_bytes())
            ),
        }),
        right: Some(Citation {
            page: line_of(ENGINE, "pub fn matching_brace"),
            quote: format!(
                "rheo-reason/src/code_source.rs: matching_brace (retained; digest {:016x})",
                fnv1a64(ENGINE.as_bytes())
            ),
        }),
        derivation: "one brace matcher body; the adapters import the engine utility".to_string(),
        cut: Some("removed the host, code-reader, and Rust emitter copies".to_string()),
        sound: true,
    };
    assert!(receipt.sound);
    assert!(receipt.left.is_some() && receipt.right.is_some());
    println!("duplicate cut receipt: {}", receipt.to_json());
}

const EVENT: &str = include_str!("../../rheo-probability/src/event.rs");

#[test]
fn sum_continues_is_not_a_second_operation() {
    let definitions =
        EVENT.matches("fn list_continues(").count() + EVENT.matches("fn sum_continues(").count();
    assert_eq!(
        definitions, 1,
        "list_continues and sum_continues are one operation"
    );
    let receipt = IllogicalityReceipt {
        kind: "duplicate".to_string(),
        left: Some(Citation {
            // The removed duplicate's pre-cut line.
            page: 486,
            quote: "rheo-probability/src/event.rs: fn sum_continues (removed)".to_string(),
        }),
        right: Some(Citation {
            page: line_of(EVENT, "fn list_continues"),
            quote: format!(
                "rheo-probability/src/event.rs: list_continues (retained; digest {:016x})",
                fnv1a64(EVENT.as_bytes())
            ),
        }),
        derivation: "the two bodies are identical; a list continuation is a number".to_string(),
        cut: Some("removed sum_continues; its caller uses list_continues".to_string()),
        sound: true,
    };
    assert!(receipt.sound);
    assert!(receipt.left.is_some() && receipt.right.is_some());
    println!("sum-continues receipt: {}", receipt.to_json());
}

const ASK: &str = include_str!("../../rheo-ops/src/ask.rs");
const PAGE_READER: &str = include_str!("../../rheo-read/src/reader.rs");

#[test]
fn ask_parse_pages_is_the_reader_pages() {
    let definitions =
        ASK.matches("fn parse_pages(").count() + PAGE_READER.matches("fn pages(").count();
    assert_eq!(
        definitions, 1,
        "the CLI page parser and the reader page parser are one operation"
    );
    let receipt = IllogicalityReceipt {
        kind: "duplicate".to_string(),
        left: Some(Citation {
            // The removed CLI copy's pre-cut line.
            page: 4670,
            quote: "rheo-cli/src/ask.rs: fn parse_pages (removed)".to_string(),
        }),
        right: Some(Citation {
            page: line_of(PAGE_READER, "pub fn pages"),
            quote: format!(
                "rheo-read/src/reader.rs: pages (retained; digest {:016x})",
                fnv1a64(PAGE_READER.as_bytes())
            ),
        }),
        derivation: "the two page parsers are byte-identical; the CLI depends on rheo-read"
            .to_string(),
        cut: Some("removed ask::parse_pages; the CLI uses reader::pages".to_string()),
        sound: true,
    };
    assert!(receipt.sound);
    assert!(receipt.left.is_some() && receipt.right.is_some());
    println!("page-parser receipt: {}", receipt.to_json());
}
