//! P11.6 witness leg: the BM25 config's fitted flag.

use rheo_library::ledger::EmbedderConfig;

#[test]
fn a_config_is_fitted_only_once_the_average_length_is_positive() {
    let unfitted = EmbedderConfig::default();
    assert!(!unfitted.is_fitted());

    let fitted = EmbedderConfig {
        avgdl: 2.5,
        ..Default::default()
    };
    assert!(fitted.is_fitted());

    // The boundary is strict: exactly zero is not fitted.
    let zero = EmbedderConfig {
        avgdl: 0.0,
        ..Default::default()
    };
    assert!(!zero.is_fitted());
}
