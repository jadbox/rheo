//! Optional workspace policy: `rheo.toml`.
//!
//! A deliberately small TOML subset — `frozen` (array of strings), `test`
//! (string), `write` (bool), `strict` (bool). An unknown key or a malformed
//! value is a named refusal. The policy is hashed into the receipt, so a
//! tampered policy changes the receipt hash.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Policy {
    /// Paths the write gate must not edit (relative to the workspace root).
    pub frozen: Vec<String>,
    /// The suite the write gate runs instead of the whole crate.
    pub test: Option<String>,
    /// Whether a write is the default (else preview-first).
    pub write: Option<bool>,
    /// Turn a frozen violation or an `Unknown` into a non-zero exit.
    pub strict: bool,
}

impl Policy {
    /// The policy for `root`, or `None` when there is no `rheo.toml`.
    pub(crate) fn load(root: &Path) -> Result<Option<Self>, String> {
        let path = root.join("rheo.toml");
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        Self::parse(&text)
            .map(Some)
            .map_err(|error| format!("{}: {error}", path.display()))
    }

    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let mut policy = Self::default();
        for (number, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(format!("line {}: not `key = value`", number + 1));
            };
            let key = key.trim();
            let value = value.trim();
            let fail = |what: String| format!("line {}: {what}", number + 1);
            match key {
                "frozen" => policy.frozen = parse_list(value).map_err(fail)?,
                "test" => policy.test = Some(parse_string(value).map_err(fail)?),
                "write" => policy.write = Some(parse_bool(value).map_err(fail)?),
                "strict" => policy.strict = parse_bool(value).map_err(fail)?,
                other => return Err(fail(format!("unknown key `{other}`"))),
            }
        }
        Ok(policy)
    }

    /// A stable digest over the canonical fields; the receipt carries it.
    pub(crate) fn digest(&self) -> String {
        let mut frozen = self.frozen.clone();
        frozen.sort();
        let canonical = format!(
            "frozen={frozen:?};test={:?};write={:?};strict={}",
            self.test, self.write, self.strict
        );
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for byte in canonical.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100_0000_01b3);
        }
        format!("{hash:016x}")
    }

    /// Whether `file` is a frozen path this policy declares (relative to
    /// `root`).
    pub(crate) fn is_frozen(&self, root: &Path, file: &Path) -> bool {
        let Ok(relative) = file.strip_prefix(root) else {
            return false;
        };
        self.frozen
            .iter()
            .any(|frozen| Path::new(frozen) == relative)
    }
}

/// The nearest directory with a manifest or `.git`: the policy root.
pub(crate) fn root_for(path: &Path) -> Option<PathBuf> {
    let mut current = path.parent().unwrap_or(Path::new("."));
    loop {
        if current.join("Cargo.toml").is_file() || current.join(".git").exists() {
            return Some(current.to_path_buf());
        }
        match current.parent() {
            Some(parent) if parent != current => current = parent,
            _ => return None,
        }
    }
}

fn parse_list(value: &str) -> Result<Vec<String>, String> {
    let inner = value
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .ok_or_else(|| format!("`frozen` is not an array: {value}"))?;
    if inner.trim().is_empty() {
        return Ok(Vec::new());
    }
    inner
        .split(',')
        .map(|item| parse_string(item.trim()))
        .collect()
}

fn parse_string(value: &str) -> Result<String, String> {
    value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .map(str::to_string)
        .ok_or_else(|| format!("not a quoted string: {value}"))
}

fn parse_bool(value: &str) -> Result<bool, String> {
    match value {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("not a boolean: {value}")),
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
