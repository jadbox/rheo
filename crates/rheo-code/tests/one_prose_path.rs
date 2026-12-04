//! One prose-path predicate: the CLI imports the code reader's extension check.

#[test]
fn one_prose_path_predicate() {
    let code = include_str!("../src/code_reader.rs");
    let prompts = include_str!("../../rheo-cli/src/code_prompts.rs");
    let docs = include_str!("../../rheo-cli/src/docs.rs");
    assert_eq!(code.matches("pub fn is_prose_path(").count(), 1);
    assert!(
        !prompts.contains("fn is_prose_doc("),
        "code_prompts carries a duplicate"
    );
    assert!(!docs.contains("fn is_doc("), "docs carries a duplicate");
    assert!(prompts.contains("is_prose_path"));
    assert!(docs.contains("is_prose_path"));
}
