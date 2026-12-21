//! A minimal unified diff: one zero-context hunk around the changed line range.
//! The transform edits spans; this is the review projection.

use std::path::Path;

const CONTEXT: usize = 0;

pub fn unified(path: &Path, before: &str, after: &str) -> String {
    let old: Vec<&str> = before.split('\n').collect();
    let new: Vec<&str> = after.split('\n').collect();
    let mut prefix = 0;
    while prefix < old.len() && prefix < new.len() && old[prefix] == new[prefix] {
        prefix += 1;
    }
    let mut suffix = 0;
    while suffix < old.len() - prefix
        && suffix < new.len() - prefix
        && old[old.len() - 1 - suffix] == new[new.len() - 1 - suffix]
    {
        suffix += 1;
    }
    let start = prefix.saturating_sub(CONTEXT);
    let old_end = (old.len() - suffix + CONTEXT).min(old.len());
    let new_end = (new.len() - suffix + CONTEXT).min(new.len());
    let mut out = String::new();
    out.push_str(&format!("--- a/{}\n", path.display()));
    out.push_str(&format!("+++ b/{}\n", path.display()));
    out.push_str(&format!(
        "@@ -{},{} +{},{} @@\n",
        start + 1,
        old_end - start,
        start + 1,
        new_end - start
    ));
    for line in &old[start..old_end] {
        out.push('-');
        out.push_str(line);
        out.push('\n');
    }
    for line in &new[start..new_end] {
        out.push('+');
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn the_diff_names_the_file_and_the_changed_lines_only() {
        let before = "intro\nstay\ndogs dogs\ntail\n";
        let after = "intro\nstay\ncats cats\ntail\n";
        let diff = unified(Path::new("notes.md"), before, after);
        assert!(
            diff.starts_with("--- a/notes.md\n+++ b/notes.md\n@@"),
            "{diff}"
        );
        assert!(diff.contains("-dogs dogs"), "{diff}");
        assert!(diff.contains("+cats cats"), "{diff}");
        assert!(!diff.contains("-intro"), "{diff}");
        assert!(!diff.contains("+tail"), "{diff}");
    }
}
