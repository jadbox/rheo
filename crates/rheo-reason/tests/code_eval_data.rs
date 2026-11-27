//! Held-out value model: struct fields and Option.
//!
//! The engine knows no schema; a struct value is self-describing. The fixture
//! schema is declared here, after the law, so a workspace table cannot fit it.
//! Zero wrong means exact equality with the declared values; a missing field
//! refuses by name.

use rheo_reason::code_eval::{Value, evaluate};
use std::collections::BTreeMap;

fn rect(w: i64, h: i64) -> Value {
    let mut fields = BTreeMap::new();
    fields.insert("w".to_string(), Value::Int(w));
    fields.insert("h".to_string(), Value::Int(h));
    Value::Struct {
        name: "Rect".to_string(),
        fields,
    }
}

fn point(x: i64, y: i64) -> Value {
    let mut fields = BTreeMap::new();
    fields.insert("x".to_string(), Value::Int(x));
    fields.insert("y".to_string(), Value::Int(y));
    Value::Struct {
        name: "Point".to_string(),
        fields,
    }
}

fn value(body: &str, args: &[(&str, Value)]) -> Result<Value, String> {
    evaluate(body, args, &BTreeMap::new()).map(|outcome| outcome.value)
}

#[test]
fn a_struct_field_reads_by_name() {
    assert_eq!(
        value("r.w * r.h", &[("r", rect(2, 3))]).expect("area"),
        Value::Int(6)
    );
    assert_eq!(
        value("p.x + p.y", &[("p", point(4, 5))]).expect("sum"),
        Value::Int(9)
    );
}

#[test]
fn a_struct_literal_builds_from_fields() {
    assert_eq!(
        value("Rect { w: r.w * 2, h: r.h }", &[("r", rect(2, 3))]).expect("scale"),
        rect(4, 3)
    );
    assert_eq!(
        value("Point { x: p.y, y: p.x }", &[("p", point(4, 5))]).expect("swap"),
        point(5, 4)
    );
}

#[test]
fn option_matches_by_variant() {
    let some = Value::Some(Box::new(Value::Int(5)));
    assert_eq!(
        value("match o { Some(x) => x, None => 0 }", &[("o", some)]).expect("some"),
        Value::Int(5)
    );
    assert_eq!(
        value("match o { Some(x) => x, None => 0 }", &[("o", Value::None)]).expect("none"),
        Value::Int(0)
    );
}

#[test]
fn if_let_binds_the_some_value() {
    let some = Value::Some(Box::new(Value::Int(5)));
    assert_eq!(
        value("if let Some(x) = o { x + 1 } else { 0 }", &[("o", some)]).expect("some"),
        Value::Int(6)
    );
    assert_eq!(
        value(
            "if let Some(x) = o { x + 1 } else { 0 }",
            &[("o", Value::None)]
        )
        .expect("none"),
        Value::Int(0)
    );
}

#[test]
fn a_missing_field_refuses_by_name() {
    let error = value("r.z", &[("r", rect(2, 3))]).expect_err("no field");
    assert!(error.contains("no field `z`"), "{error}");
}
