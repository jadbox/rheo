//! S1.2: the map-count axiom applied to a site with a covering test.

use std::process::Command;

const SITE: &str = r#"
pub fn count_after_map(xs: &[i32]) -> usize {
    let n = xs.iter().map(|x| x + 1).count();
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_after_a_map() {
        assert_eq!(count_after_map(&[]), 0);
        assert_eq!(count_after_map(&[5]), 1);
        assert_eq!(count_after_map(&[-2, 0, 7]), 3);
    }
}
"#;

fn run(source: &str, name: &str) -> (bool, String) {
    let dir = std::env::temp_dir().join(format!("rheo-map-count-{name}"));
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
    (run.status.success(), String::from_utf8_lossy(&run.stdout).into_owned())
}

#[test]
fn the_map_count_axiom_lands_on_a_tested_site() {
    let _ = rheo_rust::oracle::install();
    let (rewritten, count) = rheo_reason::optimize::map_count(SITE);
    assert_eq!(count, 1, "the law did not fire: {rewritten}");
    assert!(rewritten.contains("let n = xs.iter().count();"), "{rewritten}");
    let (green, output) = run(&rewritten, "green");
    assert!(green, "the covering test failed: {output}");

    let mutant = rewritten.replace("xs.iter().count()", "xs.iter().skip(1).count()");
    let (green, _) = run(&mutant, "mutant");
    assert!(!green, "the skipped-count mutant survived the covering test");
}
