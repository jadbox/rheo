//! The reader's pre-plugin answers exact linear algebra through the shared
//! `plugin-linalg` engine and falls through on non-math questions.

use rheo_read::query;

#[test]
fn direct_linear_algebra_answers_with_a_proof_and_span() {
    let reply = query::linalg_reply("Solve the system: x + y = 5, x - y = 1. What is x?")
        .expect("a linear-algebra reply");
    assert_eq!(reply.verdict.status(), "answer");
    let text = reply.to_string();
    assert!(text.contains("x = 3"), "{text}");
    assert!(text.contains("verified by substitution"), "{text}");
    assert!(text.contains("spans: prompt:clause:1:x + y = 5"), "{text}");
}

#[test]
fn malformed_and_underdetermined_linear_algebra_are_named() {
    let refused =
        query::linalg_reply("Solve the system: x + y = 5, x + y = 6").expect("refusal reply");
    assert_eq!(refused.verdict.status(), "refused");
    assert!(refused.to_string().contains("inconsistent"), "{refused}");

    let unknown = query::linalg_reply("Solve the system: x + y = 5").expect("unknown reply");
    assert_eq!(unknown.verdict.status(), "unknown");
    assert!(unknown.to_string().contains("underdetermined"), "{unknown}");
}

#[test]
fn ordinary_questions_fall_through_to_the_document_reader() {
    assert!(query::linalg_reply("Who wrote Hamlet?").is_none());
    assert!(query::linalg_reply("What is the Primordial Basis?").is_none());
}
