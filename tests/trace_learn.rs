//! Trace folding: two named traces generalize to a law; a held-out trace
//! predicts the command and effects.

use rheo_reason::trace::{Trace, learn, learn_with_heldout};

const DEMO: &str = "# trace\ngoal\trun_rust_project\nname\tdemo\nvalid\t1\nstep\tcargo_new_hello\tcargo new demo\tc_absent_hello,c_tool_cargo\tc_dir_hello:dir:demo|c_manifest_hello:file:demo/Cargo.toml|c_source_hello:file:demo/src/main.rs\trust:p12\nstep\tcd_hello\tcd demo\tc_dir_hello\tc_cwd_hello:cwd:demo\tbash:p55\nstep\tcargo_run_hello\tcargo run\tc_cwd_hello,c_manifest_hello,c_source_hello,c_tool_cargo\tc_ran_hello:exit:0\trust:p14\n";
const ALPHA: &str = "# trace\ngoal\trun_rust_project\nname\talpha\nvalid\t1\nstep\tcargo_new_hello\tcargo new alpha\tc_absent_hello,c_tool_cargo\tc_dir_hello:dir:alpha|c_manifest_hello:file:alpha/Cargo.toml|c_source_hello:file:alpha/src/main.rs\trust:p12\nstep\tcd_hello\tcd alpha\tc_dir_hello\tc_cwd_hello:cwd:alpha\tbash:p55\nstep\tcargo_run_hello\tcargo run\tc_cwd_hello,c_manifest_hello,c_source_hello,c_tool_cargo\tc_ran_hello:exit:0\trust:p14\n";
const BETA: &str = "# trace\ngoal\trun_rust_project\nname\tbeta\nvalid\t1\nstep\tcargo_new_hello\tcargo new beta\tc_absent_hello,c_tool_cargo\tc_dir_hello:dir:beta|c_manifest_hello:file:beta/Cargo.toml|c_source_hello:file:beta/src/main.rs\trust:p12\nstep\tcd_hello\tcd beta\tc_dir_hello\tc_cwd_hello:cwd:beta\tbash:p55\nstep\tcargo_run_hello\tcargo run\tc_cwd_hello,c_manifest_hello,c_source_hello,c_tool_cargo\tc_ran_hello:exit:0\trust:p14\n";

#[test]
fn two_traces_fold_and_predict_heldout() {
    let train = vec![Trace::parse(DEMO).unwrap(), Trace::parse(ALPHA).unwrap()];
    let heldout = vec![Trace::parse(BETA).unwrap()];
    let report = learn_with_heldout(&train, &heldout);
    assert_eq!(report.laws.len(), 3);
    assert_eq!(report.heldout_total, 3);
    assert_eq!(report.heldout_ok, 3);
    let cargo = report
        .laws
        .iter()
        .find(|law| law.action == "cargo_new_hello")
        .expect("cargo law");
    assert_eq!(cargo.command_template, "cargo new {name}");
    assert_eq!(cargo.support, 2);
    assert!(cargo.spans.contains("rust:p12"));
    println!(
        "trace learn: laws={} heldout={}/{} cargo_template={}",
        report.laws.len(),
        report.heldout_ok,
        report.heldout_total,
        cargo.command_template
    );
}

#[test]
fn one_trace_does_not_make_a_law() {
    let train = vec![Trace::parse(DEMO).unwrap()];
    assert!(learn(&train).is_empty());
}
