//! S2.1b: the site obligations are captured from the text law, not guessed.

#[test]
fn the_site_obligations_are_captured_from_the_law() {
    let text = "        candidates.sort_by_key(|(_, length)| *length);\n        if let Some((action, _)) = candidates.first() {\n            return Some(*action);\n        }\n";
    let guards = rheo_reason::optimize::proven_guards(text).expect("the site proves its guards");
    assert!(guards.stable_sort, "{guards:?}");
    assert!(guards.pure_key, "{guards:?}");
    assert!(guards.order_unobserved, "{guards:?}");
    assert!(guards.pure_source, "{guards:?}");
    assert!(
        rheo_reason::optimize::proven_guards("let x = 1;\n").is_none(),
        "a non-site has no obligations"
    );
}
