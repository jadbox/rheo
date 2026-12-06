//! A subset JSON-schema validator: object, string/integer/number/boolean,
//! required, and `additionalProperties: false`.
//!
//! It is deliberately smaller than the spec. A keyword it does not know is
//! ignored, because the call policy, not the schema, is the security boundary.

use serde_json::Value;

/// Validate `arguments` against `schema`; the refusal names the missing or
/// mistyped field.
pub fn validate(schema: &Value, arguments: &Value) -> Result<(), String> {
    let Some(object) = arguments.as_object() else {
        return Err("schema: arguments are not an object".to_string());
    };
    let Some(schema) = schema.as_object() else {
        return Ok(());
    };
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for name in required.iter().filter_map(Value::as_str) {
            if !object.contains_key(name) {
                return Err(format!("schema: missing {name}"));
            }
        }
    }
    let properties = schema.get("properties").and_then(Value::as_object);
    if let Some(properties) = properties {
        for (name, property) in properties {
            let Some(value) = object.get(name) else {
                continue;
            };
            let Some(expected) = property.get("type").and_then(Value::as_str) else {
                continue;
            };
            if !matches(expected, value) {
                return Err(format!("schema: {name} is not a {expected}"));
            }
        }
    }
    if schema.get("additionalProperties").and_then(Value::as_bool) == Some(false)
        && let Some(properties) = properties
    {
        for name in object.keys() {
            if !properties.contains_key(name) {
                return Err(format!("schema: {name} is not a declared property"));
            }
        }
    }
    Ok(())
}

fn matches(expected: &str, value: &Value) -> bool {
    match expected {
        "string" => value.is_string(),
        "integer" => value
            .as_number()
            .is_some_and(|number| number.is_i64() || number.is_u64()),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "object" => value.is_object(),
        "array" => value.is_array(),
        "null" => value.is_null(),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn webfetch() -> Value {
        json!({
            "type": "object",
            "properties": {"url": {"type": "string"}},
            "required": ["url"],
            "additionalProperties": false
        })
    }

    #[test]
    fn a_required_string_passes() {
        assert!(validate(&webfetch(), &json!({"url": "https://example.com/"})).is_ok());
    }

    #[test]
    fn a_missing_or_mistyped_argument_refuses_by_name() {
        assert_eq!(
            validate(&webfetch(), &json!({})).unwrap_err(),
            "schema: missing url"
        );
        assert_eq!(
            validate(&webfetch(), &json!({"url": 42})).unwrap_err(),
            "schema: url is not a string"
        );
        assert_eq!(
            validate(&webfetch(), &json!({"url": "x", "extra": 1})).unwrap_err(),
            "schema: extra is not a declared property"
        );
    }

    #[test]
    fn the_scalar_types_are_distinct() {
        let schema = json!({
            "type": "object",
            "properties": {
                "i": {"type": "integer"},
                "n": {"type": "number"},
                "b": {"type": "boolean"}
            }
        });
        assert!(validate(&schema, &json!({"i": 1, "n": 1.5, "b": true})).is_ok());
        assert_eq!(
            validate(&schema, &json!({"i": 1.5})).unwrap_err(),
            "schema: i is not a integer"
        );
        assert_eq!(
            validate(&schema, &json!({"b": "true"})).unwrap_err(),
            "schema: b is not a boolean"
        );
    }
}
