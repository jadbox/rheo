//! A tiny neutral JSON tree for step projections. The CLI host converts it to
//! its own deterministic writer; plugins stay dependency-free.

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    Object(Vec<(String, Json)>),
}

impl Json {
    pub fn object(pairs: Vec<(&str, Json)>) -> Self {
        Self::Object(
            pairs
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }

    pub fn string(value: impl Into<String>) -> Self {
        Self::String(value.into())
    }

    pub fn number(value: impl ToString) -> Self {
        Self::Number(value.to_string())
    }

    pub fn float(value: f64) -> Self {
        if value.is_finite() {
            Self::Number(value.to_string())
        } else {
            Self::Null
        }
    }

    pub fn array(values: Vec<Self>) -> Self {
        Self::Array(values)
    }

    pub fn bool(value: bool) -> Self {
        Self::Bool(value)
    }

    /// The deterministic JSON spelling: one writer for every plugin. The three
    /// plugin copies are removed; a plugin imports this method, not a copy.
    pub fn render(&self) -> String {
        match self {
            Self::Null => "null".to_string(),
            Self::Bool(value) => value.to_string(),
            Self::Number(value) => value.clone(),
            Self::String(value) => format!("\"{}\"", escape(value)),
            Self::Array(values) => format!(
                "[{}]",
                values
                    .iter()
                    .map(Self::render)
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            Self::Object(pairs) => format!(
                "{{{}}}",
                pairs
                    .iter()
                    .map(|(key, value)| format!("\"{}\":{}", escape(key), value.render()))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        }
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_build_the_neutral_tree() {
        assert_eq!(
            Json::object(vec![("a", Json::number(1))]),
            Json::Object(vec![("a".to_string(), Json::Number("1".to_string()))])
        );
        assert_eq!(Json::string("x"), Json::String("x".to_string()));
        assert_eq!(Json::number(3), Json::Number("3".to_string()));
        assert_eq!(Json::float(1.5), Json::Number("1.5".to_string()));
        assert_eq!(Json::float(f64::INFINITY), Json::Null);
        assert_eq!(
            Json::array(vec![Json::bool(true)]),
            Json::Array(vec![Json::Bool(true)])
        );
        assert_eq!(Json::bool(false), Json::Bool(false));
    }
}
