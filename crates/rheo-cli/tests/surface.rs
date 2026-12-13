//! The CLI surface gate: every verb the help promises has a dispatch arm, and
//! every dispatch arm is promised (or a deliberate refusal). The test reads
//! the real `main.rs`, so a new command cannot appear hidden and a new promise
//! cannot appear unimplemented without failing here.

use rheo_code::surface::{Binding, bind, cli_promises, cli_realizations};

#[test]
fn the_cli_help_and_dispatch_are_one_surface() {
    let source = include_str!("../src/main.rs");
    let promises = cli_promises("src/main.rs", source);
    let realizations = cli_realizations("src/main.rs", source);
    let bindings = bind(&promises, &realizations);

    let promised_only: Vec<&str> = bindings
        .iter()
        .filter_map(|binding| match binding {
            Binding::PromisedOnly { key, .. } => Some(key.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        promised_only.is_empty(),
        "promised but not implemented: {promised_only:?}"
    );

    // The measured imperfection: two implemented commands are absent from
    // the help. This is a ratchet, not a blessing: documenting or removing one
    // updates this list. (`doctor` left this list when its help row landed.)
    let hidden: Vec<&str> = bindings
        .iter()
        .filter_map(|binding| match binding {
            Binding::Hidden { key, .. } => Some(key.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(hidden, vec!["clarify", "update"], "{bindings:?}");

    // A tombstone is maintained surface, not a hidden command.
    assert!(
        realizations
            .iter()
            .any(|realization| realization.key == "audit" && realization.kind == "refusal")
    );
    assert!(
        realizations
            .iter()
            .any(|realization| realization.key == "suggest" && realization.kind == "refusal")
    );
}
