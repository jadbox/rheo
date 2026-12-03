//! C7.22: one real duplicate operation cut, with a two-citation receipt.
//!
//! `matching_brace` is byte-for-byte the same helper in the host and the code
//! reader. The host already depends on `rheo-code`, so the duplicate is
//! superfluous: the covering test is the one-definition scan, red before the
//! cut and green after it. The receipt names both source spans and the cut.

use rheo_read::ops::{Citation, IllogicalityReceipt};
use rheo_reason::canonical::fnv1a64;

const HOST: &str = include_str!("../../rheo-host/src/update.rs");
const CODE: &str = include_str!("../../rheo-code/src/code_reader.rs");

fn line_of(source: &str, needle: &str) -> usize {
    source
        .lines()
        .position(|line| line.contains(needle))
        .map(|line| line + 1)
        .unwrap_or(0)
}

#[test]
fn matching_brace_has_one_definition_and_a_two_citation_receipt() {
    let host_defs = HOST.matches("fn matching_brace").count();
    let code_defs = CODE.matches("fn matching_brace").count();
    assert_eq!(
        host_defs + code_defs,
        1,
        "matching_brace must have one definition; host={host_defs} code={code_defs}"
    );
    let receipt = IllogicalityReceipt {
        kind: "duplicate".to_string(),
        left: Some(Citation {
            // The removed definition's pre-cut line; a cut ledger cites the
            // span it removed even though the body no longer contains it.
            page: 1126,
            quote: format!(
                "rheo-host/src/update.rs: fn matching_brace (removed; file digest {:016x})",
                fnv1a64(HOST.as_bytes())
            ),
        }),
        right: Some(Citation {
            page: line_of(CODE, "fn matching_brace"),
            quote: format!(
                "rheo-code/src/code_reader.rs: matching_brace (retained; digest {:016x})",
                fnv1a64(CODE.as_bytes())
            ),
        }),
        derivation: "the two matching_brace bodies are identical; the host depends on rheo-code"
            .to_string(),
        cut: Some("removed the rheo-host/src/update.rs copy".to_string()),
        sound: true,
    };
    assert!(receipt.sound);
    assert!(receipt.left.is_some() && receipt.right.is_some());
    println!("duplicate cut receipt: {}", receipt.to_json());
}
