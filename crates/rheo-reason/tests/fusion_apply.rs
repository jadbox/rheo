//! S1.2: the count fusion applied to a site with a covering test.
//!
//! The site is the run_bot shape: two filtered counts over one slice. The law
//! emits from its e-graph term; the rewritten site compiles and its covering
//! test passes, while a doubled-counter mutant fails the same test.

use std::process::Command;

const SITE: &str = r#"
pub fn counts(bits: &[[u8; 2]]) -> (usize, usize) {
    let field = bits.iter().filter(|bit| bit[0] != 0).count();
    let stale = bits.iter().filter(|bit| bit[1] != 0).count();
    (field, stale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_field_and_stale() {
        assert_eq!(counts(&[[1, 0], [0, 1], [1, 1]]), (2, 2));
        assert_eq!(counts(&[]), (0, 0));
        assert_eq!(counts(&[[0, 0]]), (0, 0));
    }
}
"#;

fn run(source: &str, name: &str) -> (bool, String) {
    let dir = std::env::temp_dir().join(format!("rheo-fusion-apply-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("site.rs");
    std::fs::write(&file, source).expect("site");
    let binary = dir.join("site");
    let build = Command::new("rustc")
        .args(["--edition", "2021", "--test"])
        .arg(&file)
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("rustc runs");
    if !build.status.success() {
        return (false, String::from_utf8_lossy(&build.stderr).into_owned());
    }
    let run = Command::new(&binary).output().expect("the test binary runs");
    (
        run.status.success(),
        String::from_utf8_lossy(&run.stdout).into_owned(),
    )
}

#[test]
fn the_count_fusion_lands_on_a_tested_site() {
    let _ = rheo_rust::oracle::install();
    let (rewritten, count) = rheo_reason::optimize::two_pass_counts(SITE);
    assert_eq!(count, 1, "the law did not fire: {rewritten}");
    assert_eq!(
        rewritten.matches("for bit in bits.iter()").count(),
        1,
        "the fused loop is not the site's: {rewritten}"
    );
    let (green, output) = run(&rewritten, "green");
    assert!(green, "the covering test failed on the fused site: {output}");

    // The seeded mutant is the oracle: a doubled counter must fail the same
    // covering test, so a green run is not vacuous.
    let mutant = rewritten.replace("stale += 1;", "stale += 2;");
    let (green, _) = run(&mutant, "mutant");
    assert!(!green, "the doubled-counter mutant survived the covering test");
}
