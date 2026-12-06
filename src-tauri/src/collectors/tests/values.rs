use serde_json::json;

use crate::collectors::schema::{Case, Decimal, FieldType, Op};
use crate::collectors::value::{Value, apply, coerce, collapse, number_text, parse_number};

#[test]
fn numbers_are_read_through_currency_units_and_separators() {
    assert_eq!(parse_number("199,000 LKR", Decimal::Dot), Some(199_000.0));
    assert_eq!(parse_number("Rs. 1,234.50", Decimal::Dot), Some(1_234.5));
    assert_eq!(parse_number("1.234,56 €", Decimal::Comma), Some(1_234.56));
    assert_eq!(parse_number("-12.5%", Decimal::Dot), Some(-12.5));
    assert_eq!(parse_number("1\u{a0}299", Decimal::Dot), Some(1_299.0));
    assert_eq!(parse_number("Only 3 left, 4,500.", Decimal::Dot), Some(3.0));
    assert_eq!(parse_number("no digits", Decimal::Dot), None);
    assert_eq!(parse_number("1.2.3", Decimal::Dot), None);
}

#[test]
fn text_is_collapsed_and_numbers_print_without_a_trailing_zero() {
    assert_eq!(collapse("  a \n\t b\u{a0}c  "), "a b c");
    assert_eq!(number_text(199_000.0), "199000");
    assert_eq!(number_text(0.5), "0.5");
}

#[test]
fn operations_apply_in_order() {
    let ops = vec![
        Op::Regex {
            pattern: r"^([^|]+)".into(),
            group: None,
        },
        Op::Trim,
        Op::Lower,
    ];
    assert_eq!(
        apply(Value::Text("CASINGS | ROG EDITION".into()), &ops),
        Some(Value::Text("casings".into()))
    );
    let number = vec![Op::Number {
        decimal: None,
        min: Some(1.0),
        max: Some(10_000.0),
    }];
    assert_eq!(
        apply(Value::Text("5,000 LKR".into()), &number),
        Some(Value::Num(5_000.0))
    );
    assert_eq!(apply(Value::Text("0 LKR".into()), &number), None);
    assert_eq!(apply(Value::Text("abc".into()), &number), None);
    let replace = vec![Op::Replace {
        from: ",".into(),
        to: "".into(),
    }];
    assert_eq!(
        apply(Value::Text("1,234".into()), &replace),
        Some(Value::Text("1234".into()))
    );
}

#[test]
fn a_map_turns_text_into_text_numbers_or_booleans_case_insensitively() {
    let map = vec![Op::Map {
        cases: vec![
            Case {
                contains: Some("out of stock".into()),
                equals: None,
                starts_with: None,
                to: json!(false),
            },
            Case {
                contains: None,
                equals: None,
                starts_with: Some("in stock".into()),
                to: json!(true),
            },
        ],
        default: Some(json!(false)),
    }];
    assert_eq!(
        apply(Value::Text("OUT OF STOCK".into()), &map),
        Some(Value::Bool(false))
    );
    assert_eq!(
        apply(Value::Text("In Stock - Colombo".into()), &map),
        Some(Value::Bool(true))
    );
    assert_eq!(
        apply(Value::Text("whatever".into()), &map),
        Some(Value::Bool(false))
    );
}

#[test]
fn values_are_fitted_to_the_declared_type() {
    assert_eq!(
        coerce(Value::Text("1,400 LKR".into()), FieldType::Number),
        Some(Value::Num(1_400.0))
    );
    assert_eq!(
        coerce(Value::Text("yes".into()), FieldType::Bool),
        Some(Value::Bool(true))
    );
    assert_eq!(
        coerce(Value::Num(5.0), FieldType::Text),
        Some(Value::Text("5".into()))
    );
    assert_eq!(coerce(Value::Text("   ".into()), FieldType::Text), None);
    assert_eq!(coerce(Value::Bool(true), FieldType::Number), None);
    let long = "x".repeat(900);
    let Some(Value::Text(text)) = coerce(Value::Text(long), FieldType::Text) else {
        panic!("text expected");
    };
    assert_eq!(text.chars().count(), 500);
}
