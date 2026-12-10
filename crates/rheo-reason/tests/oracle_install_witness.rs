//! P11.6 witness leg: the oracle slot installs exactly once per language.

use rheo_reason::text_oracle::{install, NoOracle, OracleKind};

#[test]
fn an_oracle_installs_once_per_language() {
    // `slot(kind).set(oracle).is_ok()` — the first install wins, the second is a
    // no-op, and the languages have separate slots.
    assert!(install(OracleKind::Ts, &NoOracle));
    assert!(!install(OracleKind::Ts, &NoOracle));
    assert!(install(OracleKind::Rust, &NoOracle));
}
