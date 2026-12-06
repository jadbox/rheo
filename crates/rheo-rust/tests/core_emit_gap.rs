//! The writer's re-read gate cannot pass while the AST lens refuses the
//! emitted spelling. This pins the gap; it is not a pass.

#[test]
fn the_ast_lens_does_not_read_argmin_yet() {
    let source = "fn pick(candidates: Vec<Item>) -> Option<Item> { \
                  candidates.into_iter().min_by_key(|x| x.score) }";
    let error = rheo_rust::core_ast::core_ir(source, "pick").unwrap_err();
    assert!(
        error.contains("not an accumulator or build loop"),
        "the lens must refuse the argmin spelling by name, got: {error}"
    );
}
