/// One policy law lives in `rheo-host::session`; this module is the CLI
/// re-export plus its existing regression tests.
pub(crate) use rheo_host::session::{Policy, root_for};
use std::path::Path;

/// The policy digest alone, without hashing the project files.
pub(crate) fn digest(root: &Path) -> String {
    match Policy::load(root) {
        Ok(policy) => policy.unwrap_or_default().digest(),
        Err(_) => String::new(),
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_policy_parses_and_the_digest_changes_on_tamper() {
        let policy = Policy::parse(
            "frozen = [\"src/lib.rs\", \"tests/a.rs\"]\ntest = \"cargo test\"\nwrite = false\nstrict = true\n",
        )
        .expect("policy");
        assert_eq!(policy.frozen, vec!["src/lib.rs", "tests/a.rs"]);
        assert_eq!(policy.test.as_deref(), Some("cargo test"));
        assert_eq!(policy.write, Some(false));
        assert!(policy.strict);
        let before = policy.digest();

        let tampered = Policy::parse(
            "frozen = [\"src/lib.rs\"]\ntest = \"cargo test\"\nwrite = false\nstrict = true\n",
        )
        .expect("tampered");
        assert_ne!(before, tampered.digest());
    }

    #[test]
    fn an_unknown_key_or_bad_value_refuses() {
        assert!(Policy::parse("nope = true").is_err());
        assert!(Policy::parse("frozen = \"src/lib.rs\"").is_err());
        assert!(Policy::parse("write = 1").is_err());
    }
}
