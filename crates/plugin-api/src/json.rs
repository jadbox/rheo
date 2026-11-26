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
