//! Frozen-corpus gates. Skip when the local lexical resources are absent;
//! `RHEO_REQUIRE_INPUTS=1` turns absence into a failure.

use rheo_riddle::harness::{default_oewn, default_verbnet, run_holdout, run_paraphrases};
use rheo_riddle::oewn::Oewn;
use rheo_riddle::verbnet::VerbNet;

fn resources() -> Option<(Oewn, VerbNet)> {
    let oewn = default_oewn();
    let verbnet = default_verbnet();
    if !oewn.exists() || !verbnet.exists() {
        if std::env::var_os("RHEO_REQUIRE_INPUTS").is_some() {
            panic!(
                "RHEO_REQUIRE_INPUTS is set but the OEWN/VerbNet data is absent: {} / {}",
                oewn.display(),
                verbnet.display()
            );
        }
        eprintln!("skip: OEWN 2025 or VerbNet absent");
        return None;
    }
    Some((Oewn::load(&oewn).expect("OEWN"), VerbNet::new(verbnet)))
}

#[test]
fn frozen_holdout_has_no_wrong_answers() {
    let Some((caps, verbnet)) = resources() else {
        return;
    };
    let report = run_holdout(&caps, &verbnet, true, true, None).expect("holdout");
    assert_eq!(
        report.metrics.wrong, 0,
        "a wrong holdout answer is a release blocker"
    );
    assert!(
        report.metrics.correct >= 28,
        "coverage regressed: {} correct",
        report.metrics.correct
    );
}

#[test]
fn paraphrases_bind_identically_and_do_not_answer_wrong() {
    let Some((caps, verbnet)) = resources() else {
        return;
    };
    let report = run_paraphrases(&caps, &verbnet, true, true, None).expect("paraphrases");
    assert_eq!(
        report.metrics.different, 0,
        "a paraphrase changed the binding"
    );
    assert_eq!(report.metrics.refused, 0, "a paraphrase was refused");
    assert_eq!(report.metrics.wrong, 0, "a paraphrase got a wrong answer");
}
