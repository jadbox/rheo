//! The reader accepts its own envelope contract and refuses a bumped one.

#[test]
fn the_reader_accepts_its_contract_and_refuses_a_bumped_one() {
    let bin = env!("CARGO_BIN_EXE_rheo-read");
    let accepted = std::process::Command::new(bin)
        .args(["--contract-version", "1"])
        .output()
        .expect("reader runs");
    let accepted_err = String::from_utf8_lossy(&accepted.stderr);
    assert!(
        !accepted_err.contains("unknown option"),
        "the current reader rejected its own handshake: {accepted_err}"
    );

    let refused = std::process::Command::new(bin)
        .args(["--contract-version", "999"])
        .output()
        .expect("reader runs");
    let refused_err = String::from_utf8_lossy(&refused.stderr);
    assert!(
        refused_err.contains("reader contract 999"),
        "a bumped contract was not refused: {refused_err}"
    );
}
