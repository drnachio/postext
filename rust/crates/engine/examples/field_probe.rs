//! Replay field-host.mjs without a host or a PDF reader.
use postext_engine::{
    Document,
    forms::{Argument, Calculation, Field, NumberFormat, NumberStyle},
};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::time::Instant;

fn calc(expr: &Calculation) -> Value {
    let args: Vec<_> = expr
        .arguments()
        .iter()
        .map(|arg| match arg {
            Argument::Number(n) if n.fract() == 0. && n.abs() < 9e15 => json!(*n as i64),
            Argument::Number(n) => json!(n),
            Argument::Field(s) => json!(s),
            Argument::Call(inner) => calc(inner),
        })
        .collect();
    json!({"op":expr.operation().name(),"args":args})
}
fn spec(f: Field) -> Value {
    let mut v = json!({"name":f.name,"kind":f.kind.name()});
    if let Some(fmt) = f.format {
        v["format"] = fmt.name().into()
    }
    if let Some(expr) = f.calculation {
        v["calc"] = calc(&expr);
        v["calc"]["fields"] = json!(expr.fields());
    }
    if let Some(on) = f.on {
        v["on"] = on.into()
    }
    if let Some(tooltip) = f.tooltip {
        v["tooltip"] = tooltip.into()
    }
    if !f.options.is_empty() {
        v["options"] = json!(f.options)
    }
    for (name, on) in [("readonly", f.readonly), ("required", f.required), ("multiline", f.multiline)] {
        if on {
            v[name] = true.into()
        }
    }
    v
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut numbers = vec![];
    let mut fields = 0;
    let mut bad = 0;
    for row in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&row?)?;
        let (expected, actual) = if let Some(source) = v["markdown"].as_str() {
            fields += 1;
            let doc = Document::markdown(source);
            let block = doc.parse(0)?;
            let field =
                block.block(0).into_iter().flat_map(|b| b.text.spans.iter()).find_map(|s| Field::parse(&s.attrs));
            (&v["field"], json!(field.map(spec)))
        } else {
            let style = NumberStyle::resolve(&v["overrides"], v["lang"].as_str().ok_or("missing locale")?);
            let raw = v["raw"].as_str().ok_or("missing raw value")?;
            let format = NumberFormat::parse(v["format"].as_str().ok_or("missing number format")?);
            let value = format.and_then(|f| style.format(raw, f));
            numbers.push((style, raw.to_owned(), format));
            (&v["expected"], json!(value))
        };
        if actual != *expected {
            bad += 1;
            println!("{}", json!({"input":v,"native":actual}));
        }
    }
    assert!(fields > 0 && !numbers.is_empty());
    let mut samples = vec![];
    if std::env::args().any(|a| a == "--bench") {
        for _ in 0..101 {
            let start = Instant::now();
            let chars = numbers
                .iter()
                .map(|(style, raw, format)| format.and_then(|f| style.format(raw, f)).map_or(0, |s| s.len()))
                .sum::<usize>();
            samples.push(start.elapsed().as_secs_f64() * 1000.);
            assert!(std::hint::black_box(chars) > 0);
        }
    }
    eprintln!(
        "{}",
        json!({"backend":"rust","fields":fields,"numbers":numbers.len(),"differences":bad,"samples":samples})
    );
    if bad > 0 {
        return Err("field differences".into());
    }
    Ok(())
}
