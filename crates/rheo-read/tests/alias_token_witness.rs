//! P11.6 witness leg: a word that is a token of an admitted alias, but not a
//! match on its own.

use std::path::Path;

#[test]
fn an_alias_token_is_not_a_whole_name_match() {
    let dir = std::env::temp_dir().join(format!("rheo-alias-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(
        dir.join("characters.tsv"),
        "bohr\tBohr\tBohr Atomic Physics\n",
    )
    .expect("roster");
    let roster = rheo_read::index::Roster::load(&dir.join("characters.tsv")).expect("roster");
    let text = "=== page 1 ===\nThe Bohr Atomic Physics group met in Copenhagen.\n";
    let index = rheo_read::index::build(text, Some(&roster));

    // `aliases(index).iter().any(|(_, alias)| alias.iter().any(|t| t == stem))`
    assert!(rheo_read::query::clause::alias_token(&index, "Bohr"));
    assert!(rheo_read::query::clause::alias_token(&index, "Bohr's"));
    assert!(!rheo_read::query::clause::alias_token(&index, "Einstein"));
    let _ = std::fs::remove_dir_all(&dir);
}
