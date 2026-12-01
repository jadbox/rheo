//! `optimize` rewrites only a body the laws built. A quoted block is a copy,
//! so the verb refuses it by name and leaves the file untouched.

use std::fs;
use std::path::PathBuf;
use std::process::Command;

const SOURCE: &str = r#"pub fn skip(text: &str) -> usize {
    let mut index = 0;
    while index < text.len() {
        if !text.as_bytes()[index].is_ascii_whitespace() {
            break;
        }
        index += 1;
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips() {
        assert_eq!(skip("  x"), 2);
    }
}
"#;

fn fixture(tag: &str) -> PathBuf {
    fixture_with(tag, SOURCE)
}

fn fixture_with(tag: &str, source: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rheo-opt-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"probe-opt\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    fs::write(dir.join("src/lib.rs"), source).unwrap();
    dir
}

#[test]
fn a_quoted_block_that_round_trips_is_canonical() {
    let dir = fixture("quoted");
    let file = dir.join("src/lib.rs");
    let before = fs::read_to_string(&file).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("optimize {}", file.display()))
        .output()
        .expect("run");
    let report = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        report.contains("already canonical"),
        "a faithful copy is canonical: {report:?}"
    );
    assert!(
        !report.contains("quotes a block"),
        "no false refusal: {report:?}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), before);
    let _ = fs::remove_dir_all(&dir);
}

/// A legal but non-canonical body: a manual sum over a slice, where the
/// element is a reference. The fold law states it and the writer emits the
/// iterator reduction.
const ACCUMULATOR: &str = r#"pub fn total(values: &[i64]) -> i64 {
    let mut sum = 0;
    for value in values {
        sum += *value;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums() {
        assert_eq!(total(&[1, 2, 3]), 6);
        assert_eq!(total(&[]), 0);
    }
}
"#;

/// A search loop: the first match is the search it spells.
const SEARCH: &str = r#"pub fn first_negative(values: &[i64]) -> Option<i64> {
    for value in values {
        if *value < 0 {
            return Some(*value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches() {
        assert_eq!(first_negative(&[2, -3]), Some(-3));
        assert_eq!(first_negative(&[1]), None);
    }
}
"#;

// The accumulator and its mapped form are laws (`optimize::fold_loops`), and a
// search loop is a law of its own: the loop is still the mechanism it spells.
// A fallible fold is not a law yet, so it stays as written.
#[test]
fn a_manual_accumulator_is_rewritten_and_the_crate_stays_green() {
    for (tag, source, needle) in [
        ("accumulator", ACCUMULATOR, "values.iter().copied().sum()"),
        (
            "projected",
            MAPPED,
            "items.iter().map(|item| item.abs()).sum()",
        ),
        (
            "search",
            SEARCH,
            "values.iter().copied().find(|value| *value < 0)",
        ),
    ] {
        assert_rewritten(tag, source, needle);
    }
}

fn assert_rewritten(tag: &str, source: &str, needle: &str) {
    let dir = fixture_with(tag, source);
    let file = dir.join("src/lib.rs");
    let output = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("ask")
        .arg(format!("optimize {}", file.display()))
        .output()
        .expect("run");
    let report = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(report.contains("rewritten"), "{report:?}");
    let body = fs::read_to_string(&file).unwrap();
    assert!(body.contains(needle), "{body}");
    // `optimize` ran the crate's tests as its oracle; run them again to pin
    // that the spliced body is what is green.
    let tests = Command::new(env!("CARGO"))
        .arg("test")
        .current_dir(&dir)
        .output()
        .expect("cargo test");
    assert!(
        tests.status.success(),
        "{}{}",
        String::from_utf8_lossy(&tests.stdout),
        String::from_utf8_lossy(&tests.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

/// A computed element: the loop maps before it reduces.
const MAPPED: &str = r#"pub fn total_magnitude(items: &[i64]) -> i64 {
    let mut total = 0;
    for item in items {
        total += item.abs();
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magnitudes() {
        assert_eq!(total_magnitude(&[-2, 3]), 5);
        assert_eq!(total_magnitude(&[]), 0);
    }
}
"#;

/// A fallible element: the reduction sums into a `Result` and unwraps it.
const FALLIBLE: &str = r#"pub fn total(items: &[String]) -> Result<i64, std::num::ParseIntError> {
    let mut total = 0;
    for item in items {
        total += item.parse::<i64>()?;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn totals() {
        let values = ["1".to_string(), "2".to_string()];
        assert_eq!(total(&values), Ok(3));
        assert!(total(&["x".to_string()]).is_err());
    }
}
"#;
