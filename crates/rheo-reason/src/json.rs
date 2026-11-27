//! Minimal deterministic JSON writer.
//!
//! The CLI's `--json` surface does not need a parser or a dependency. This is
//! a compact writer with sorted object keys, so two runs produce identical
//! bytes for the same values.

use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl Json {
    pub fn number(value: impl ToString) -> Self {
        Self::Number(value.to_string())
    }

    pub fn bool(value: bool) -> Self {
        Self::Bool(value)
    }

    pub fn float(value: f64) -> Self {
        if value.is_finite() {
            Self::Number(format!("{value:.6}"))
        } else {
            Self::Null
        }
    }

    pub fn string(value: impl Into<String>) -> Self {
        Self::String(value.into())
    }

    pub fn array(values: Vec<Json>) -> Self {
        Self::Array(values)
    }

    pub fn object(pairs: Vec<(&str, Json)>) -> Self {
        Self::Object(
            pairs
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        self.write_into(&mut out);
        out
    }

    fn write_into(&self, out: &mut String) {
        match self {
            Self::Null => out.push_str("null"),
            Self::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Self::Number(value) => out.push_str(value),
            Self::String(value) => write_string(out, value),
            Self::Array(values) => {
                out.push('[');
                for (index, value) in values.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    value.write_into(out);
                }
                out.push(']');
            }
            Self::Object(fields) => {
                out.push('{');
                for (index, (key, value)) in fields.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    write_string(out, key);
                    out.push(':');
                    value.write_into(out);
                }
                out.push('}');
            }
        }
    }
}

fn write_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => {
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_are_sorted_and_strings_are_escaped() {
        let value = Json::object(vec![
            ("z", Json::number(1)),
            ("a", Json::string("line\n\"quote\"")),
        ]);
        assert_eq!(value.render(), r#"{"a":"line\n\"quote\"","z":1}"#);
    }

    #[test]
    fn non_finite_floats_become_null() {
        assert_eq!(Json::float(f64::NAN), Json::Null);
        assert_eq!(Json::float(1.5).render(), "1.500000");
    }

    #[test]
    fn constructors_build_bool_and_array() {
        assert_eq!(Json::bool(true), Json::Bool(true));
        assert_eq!(
            Json::array(vec![Json::bool(false)]),
            Json::Array(vec![Json::Bool(false)])
        );
    }
}
