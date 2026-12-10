//! P11.6 witness leg: discriminating tests for two engine predicates.

use rheo_reason::program_plan::has_grid;
use rheo_reason::whatif_shape::auxiliary_initial;

#[test]
fn the_engine_predicates_keep_their_documented_conditions() {
    // `AUXILIARIES.contains(&first_word(text).as_str())`
    assert!(auxiliary_initial("Did the basis hold?"));
    assert!(auxiliary_initial("could the field be local?"));
    assert!(!auxiliary_initial("the basis holds."));

    // `grid(&text.to_lowercase()).is_some()`
    assert!(has_grid("lay out a 7x6 board"));
    assert!(!has_grid("lay out a board with no size"));
}
