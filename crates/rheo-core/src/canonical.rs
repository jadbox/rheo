//! Canonical JSON spelling and content digests shared by host stores.
//!
//! Deterministic serialization and one FNV-1a spelling (from `plugin-api`)
//! keep model/ledger/session digests comparable across crates.

use serde_json::Value;

/// Deterministic JSON text with sorted object keys.
pub fn canonical_json(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::String(value) => serde_json::to_string(value).unwrap_or_default(),
        Value::Array(values) => format!(
            "[{}]",
            values
                .iter()
                .map(canonical_json)
                .collect::<Vec<_>>()
                .join(",")
        ),
        Value::Object(map) => {
            let mut keys: Vec<_> = map.keys().collect();
            keys.sort();
            format!(
                "{{{}}}",
                keys.into_iter()
                    .map(|key| format!(
                        "{}:{}",
                        serde_json::to_string(key).unwrap_or_default(),
                        canonical_json(&map[key])
                    ))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        }
    }
}

/// Stable content digest shared by session pins, learning ledger, and receipts.
pub fn content_digest(bytes: &[u8]) -> String {
    format!("{:016x}", plugin_api::fnv1a64(bytes))
}

pub fn short_digest(text: &str) -> String {
    content_digest(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_json_sorts_keys_and_digest_is_stable() {
        let text = canonical_json(&json!({"b": 1, "a": [true, null]}));
        assert_eq!(text, r#"{"a":[true,null],"b":1}"#);
        assert_eq!(content_digest(b"abc"), "e71fa2190541574b");
        assert_eq!(short_digest("abc"), content_digest(b"abc"));
    }
}
