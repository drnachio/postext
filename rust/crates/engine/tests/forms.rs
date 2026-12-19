use postext_engine::forms::{Calculation, Field, Kind, NumberFormat, NumberStyle};
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn evaluates_nested_calls_and_deduplicates_names_in_reading_order() {
    let c = Calculation::parse("avg(-1, product(2.5, line.qty), MAX(-4, line.qty, x), min(.5, y))").unwrap();
    assert_eq!(c.fields(), ["line.qty", "x", "y"]);
    let n = c.evaluate(|k| match k {
        "line.qty" => Some(5.),
        "x" => Some(7.),
        _ => None,
    });
    assert_eq!(n, Some(4.625));
    assert_eq!(c.evaluate(|_| Some(f64::INFINITY)), None);
    assert_eq!(Calculation::parse("avg(0, 0, 2)").unwrap().evaluate(|_| None), Some(0.666667));
    assert_eq!(Calculation::parse("avg(-.000001,0)").unwrap().evaluate(|_| None), Some(0.0));
}
#[test]
fn malformed_or_pathological_formulas_are_rejected_without_recursion_overflow() {
    for raw in [
        "a + b",
        "sum()",
        "sin(x)",
        "min((1,2))",
        "max(1)",
        "sum(total) trailing",
        "sum(3, junk(4))",
        "avg(0, min(",
        "sum(2)()",
    ] {
        assert_eq!(Calculation::parse(raw).is_some(), raw == "max(1)", "{raw}");
    }
    let deep = format!("{}name{}", "sum(".repeat(9000), ")".repeat(9000));
    assert!(Calculation::parse(&deep).is_none());
    assert!(Calculation::parse(&format!("sum({})", "8".repeat(70000))).is_none());
}
#[test]
fn localized_display_does_not_change_the_input_and_numbers_are_opt_in() {
    let mut attrs = BTreeMap::from([
        ("field".into(), " amount ".into()),
        ("format".into(), "currency".into()),
        ("calc".into(), "sum(qty,2)".into()),
    ]);
    let amount = Field::parse(&attrs).unwrap();
    assert_eq!(amount.name, "amount");
    assert_eq!(amount.kind, Kind::Number);
    assert!(amount.readonly);
    let st = NumberStyle::resolve(&json!({"currencyBefore":false}), "es-ES");
    assert_eq!(amount.display("-1,230.45", &st), "-1.230,45 €");
    assert_eq!(amount.display("abc", &st), "abc");
    assert_eq!(st.format("-0.4", NumberFormat::Integer).as_deref(), Some("0"));
    assert_eq!(st.format("-2,5", NumberFormat::Integer).as_deref(), Some("-3"));
    attrs.insert("kind".into(), "text".into());
    assert_eq!(Field::parse(&attrs).unwrap().display("4", &st), "4");
}
