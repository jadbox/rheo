#[test]
fn the_state_claim_forms_project_a_guard_and_a_return() {
    for sentence in [
        "returns 1 when x > 0",
        "returns 1 if x > 0",
        "when x > 0, returns 1",
        "if x > 0, returns 1",
    ] {
        let spec = rheo_reason::spec::project_state_claim("claim", sentence).expect(sentence);
        assert!(
            spec.effects.iter().any(|effect| effect.kind == "guard"),
            "{sentence}: {spec:?}"
        );
        assert!(
            spec.effects.iter().any(|effect| effect.kind == "return"),
            "{sentence}: {spec:?}"
        );
    }
    let bare = rheo_reason::spec::project_state_claim("claim", "returns 1").expect("bare");
    assert!(bare.effects.iter().any(|effect| effect.kind == "return"));
    assert!(!bare.effects.iter().any(|effect| effect.kind == "guard"));
}
