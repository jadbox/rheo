//! A request's target is the *last* ` to <file>`, not a ` to <call>` inside
//! the mechanism.

#[test]
fn a_mechanism_ending_in_a_call_keeps_its_clause() {
    let prompt = "add a function named titles(notes: &[Note]) -> Vec<String> that maps each note in notes to `note.title.clone()` to src/lib.rs";
    let rewritten = rheo_rust::lsp_request(prompt)
        .expect("request")
        .expect("a named file is an lsp request");
    assert!(
        rewritten.contains(".map(|note| note.title.clone())"),
        "{rewritten}"
    );
    assert!(rewritten.ends_with("to src/lib.rs"), "{rewritten}");
}
