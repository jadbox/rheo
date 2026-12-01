//! Item 10(d): a document claim about a function is checked against its
//! declaration and either agrees or names the counter-clause (the field and
//! both spans).

use rheo_read::query::prose::{compare_claim, compare_claim_body, read_document, read_document_of};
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
fn a_backticked_name_is_never_the_verb() {
    // `lines` is an ordinary English verb; fenced, it is the function name and
    // the verb is `returns`. Reading the name as the verb dropped the claim.
    let document = read_document(
        "n.md",
        "The `lines` function returns a string.\n",
        &|word| word == "lines" || word == "returns",
    );
    assert_eq!(document.specs.len(), 1);
    assert_eq!(
        compare_claim(&document.specs[0], "fn lines(&self) -> &str { &self.text }"),
        Some(Verdict::Match)
    );
    // A return type outside the kind table is a named refusal, never a silent
    // drop.
    assert!(matches!(
        compare_claim(
            &document.specs[0],
            "fn lines(&self) -> &[Line] { &self.lines }"
        ),
        Some(Verdict::Refusal(_))
    ));
}

#[test]
fn a_subject_less_docstring_inherits_its_owner() {
    // The dominant docstring form has no subject; the declaration supplies it.
    let document = read_document_of("m.py", "Returns a tuple.", "parse_line", &|word| {
        word == "returns"
    });
    assert_eq!(document.specs.len(), 1, "{:?}", document.skipped);
    assert_eq!(document.specs[0].effects[0].subject, "`parse_line`");
    assert_eq!(
        compare_claim(
            &document.specs[0],
            "fn parse_line(s: &str) -> (i64, i64) { (0, 0) }"
        ),
        Some(Verdict::Match)
    );
    // No owner, no hint: the sentence stays a skip, not a guessed subject.
    assert!(
        read_document("m.py", "Returns a tuple.", &|word| word == "returns")
            .specs
            .is_empty()
    );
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

#[test]
fn a_claim_is_confirmed_by_the_payload_the_body_constructs() {
    let claim = |sentence: &str| {
        let document = read_document("body.md", &format!("# Contract\n\n{sentence}\n"), &|word| {
            word == "returns"
        });
        document.specs[0].clone()
    };
    let number = claim("`pack` returns a number.");
    assert_eq!(
        compare_claim_body(&number, "Some(1)"),
        Some(Verdict::Match),
        "the payload of Some(1) is a number"
    );
    assert_eq!(compare_claim_body(&number, "1"), Some(Verdict::Match));
    match compare_claim_body(&claim("`pack` returns a string."), "Some(1)") {
        Some(Verdict::Mismatch {
            field, doc, source, ..
        }) => {
            assert_eq!(field, "return");
            assert_eq!(doc, "string");
            assert_eq!(source, "number");
        }
        other => panic!("expected a payload mismatch, got {other:?}"),
    }
    assert_eq!(
        compare_claim_body(&number, "self.value()"),
        Some(Verdict::Refusal(
            "the body kind is not in the kind table".to_string()
        ))
    );
}
