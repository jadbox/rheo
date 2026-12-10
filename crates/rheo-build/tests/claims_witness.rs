//! P11.6 witness leg: a construction claim is a recognized request whose parse
//! yields a target.

#[test]
fn a_construction_claim_needs_both_a_recognized_target_and_a_parsed_request() {
    // `recognizes(prompt) && parse_request(prompt).ok().flatten().is_some()`
    assert!(rheo_build::claims(
        "make a rust function named list_html that returns a string that contains an html list with items cat, dog"
    ));
    // Recognized but not parseable: `recognizes` alone is not a claim.
    assert!(rheo_build::recognizes("make a rust function"));
    assert!(!rheo_build::claims("make a rust function"));
    assert!(!rheo_build::claims("who wrote this chapter?"));
    assert!(!rheo_build::claims("make a poem about the field"));
}
