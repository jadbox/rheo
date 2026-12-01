//! Item 10(d): a document claim about a function is checked against its
//! declaration and either agrees or names the counter-clause (the field and
//! both spans).

use rheo_read::query::prose::{compare_claim, read_document};
use rheo_reason::signature::Verdict;

const STR: &str = "fn first_word(s: &String) -> &str {\n    &s[..]\n}";
const LEN: &str = "fn first_word(s: &String) -> usize {\n    s.len()\n}";

#[test]
fn a_document_claim_is_checked_against_the_declaration() {
    let document = read_document(
        "contract.md",
        "# Contract\n\nThe `first_word` function returns a string.\n",
        &|word| word == "returns",
    );
    assert_eq!(document.specs.len(), 1, "{:?}", document.skipped);
    let claim = &document.specs[0];
    assert_eq!(
        compare_claim(claim, STR),
        Some(Verdict::Match),
        "{:?}",
        rheo_reason::spec::render_prose(claim)
    );
    match compare_claim(claim, LEN) {
        Some(Verdict::Mismatch {
            field,
            doc_span,
            source_span,
            ..
        }) => {
            assert_eq!(field, "return");
            assert!(doc_span.ends_with(":3"), "{doc_span}");
            assert!(source_span.contains("line 1"), "{source_span}");
        }
        other => panic!("expected a return mismatch, got {other:?}"),
    }
}

#[test]
fn a_claim_that_names_no_function_is_not_compared() {
    let document = read_document(
        "quiet.md",
        "# A quiet plan\nThe project ships in 8 weeks.\n",
        &|word| word == "ships",
    );
    assert_eq!(document.specs.len(), 1);
    assert_eq!(compare_claim(&document.specs[0], STR), None);
}
