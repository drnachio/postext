use super::*;
use serde_json::Value;

#[test]
fn across_runs_spaces_stay_outside_marks() {
    let bold = Segment { bold: true, ..Default::default() };
    let tokens = vec![
        Segment { text: " left ".into(), ..bold },
        Segment::raw(":tab"),
        Segment { text: " a b ".into(), script: Some("sup"), ..Default::default() },
        Segment { text: "1]".into(), ruby: Some(("one".into(), true)), ..Default::default() },
    ];
    assert_eq!(markdown(tokens), " **left** :tab ^a^ ^b^ :ruby[1\\]]{rt=\"one\" group}");
    assert_eq!(line_breaks(format!("A {LINE}\t {LINE} 1. a"), false), "A\\\n\u{2060}1. a");
    assert_eq!(line_breaks(format!("A {LINE} B"), true), "A \\\\ B");
}
#[test]
fn link_brackets_and_explicit_directions() {
    let seg = Segment {
        text: "a[b]c".into(),
        href: Some("https://a.org/n m".into()),
        dir: Some("rtl"),
        ..Default::default()
    };
    assert_eq!(
        markdown(vec![seg]),
        ":rtl[[a](https://a.org/n%20m)[[b](https://a.org/n%20m)\\][c](https://a.org/n%20m)]"
    );
}

fn segment(v: &Value) -> Segment {
    let string = |key: &str| v[key].as_str().map(String::from);
    Segment {
        text: string("t").unwrap(),
        raw: v["raw"] == true,
        href: string("href"),
        span: string("span"),
        mark: string("mark"),
        when: string("when"),
        bold: v["b"] == true,
        italic: v["i"] == true,
        small_caps: v["sc"] == true,
        underline: v["u"] == true,
        strike: v["s"] == true,
        tcy: v["tcy"] == true,
        ruby: v["ruby"]["text"].as_str().map(|text| (text.into(), v["ruby"]["group"] == true)),
        dots: v["dots"].as_str().map(|dots| {
            assert_eq!(dots, r#"{style="sesame"}"#);
            r#"{style="sesame"}"#
        }),
        script: v["script"].as_str().map(|value| match value {
            "sup" => "sup",
            "sub" => "sub",
            _ => panic!("unknown script"),
        }),
        dir: v["dir"].as_str().map(|value| match value {
            "ltr" => "ltr",
            "rtl" => "rtl",
            _ => panic!("unknown direction"),
        }),
    }
}
#[test]
#[ignore = "requires the checked inline operations produced by migration/idml/replay.py"]
fn captured_idml_marks() {
    let data = std::fs::read_to_string(std::env::var_os("POSTEXT_IDML_MARKS").expect("path to marks.ndjson")).unwrap();
    let mut differences = 0;
    let mut n = 0;
    for line in data.split_terminator('\n') {
        let (input, expected): (Vec<Value>, String) = serde_json::from_str(line).unwrap();
        let actual = markdown(input.iter().map(segment).collect());
        if actual != expected {
            eprintln!("call {n} expected {expected:?}, got {actual:?}");
            differences += 1;
        }
        n += 1;
    }
    assert_eq!(n, 433);
    assert_eq!(differences, 0);
}
