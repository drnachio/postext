use postext_engine::{
    CONFIG_VERSION, Chapter, Document, Edit, Engine, FontDescriptor, OpenOptions, ResourceField, Snapshot,
};
use serde_json::{Value, json};
#[path = "paragraph/divisions.rs"]
mod divisions;
const SERIAL: &str = "1234567890123456789";
const SUM: &str = "4,356,000.00";

fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font(
        "EB Garamond",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )
    .unwrap();
    e.register_font(
        FontDescriptor::new("EB Garamond").style(700, false),
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf").as_slice(),
    )
    .unwrap();
    e
}
fn cfg(width: usize) -> Value {
    let pt = |v: usize| json!({"unit":"pt","value":v});
    json!({"page":{"width":pt(width+36),"height":pt(364),"dpi":72,
              "margins":{"top":pt(18),"left":pt(18),"bottom":pt(18),"right":pt(18)}},
           "layout":{"layoutType":"single"},"header":{"elements":[]},"footer":{"elements":[]},
           "bodyText":{"textAlign":"justify","fontSize":pt(12),"lineHeight":pt(16),"firstLineIndent":pt(0),
               "snapToGrid":false,"hyphenation":{"enabled":false}}})
}
fn book(s: &str, width: usize) -> Document {
    Document::book("Numbers", "en", vec![Chapter::new("one.md", "", s)], cfg(width)).unwrap()
}
fn table(hyphenation: bool) -> Document {
    let mut c = cfg(124);
    c["tableStyle"] = json!({"cellPadding":{"unit":"pt","value":1},"bodyFontSize":{"unit":"pt","value":12},
          "bodyFontFamily":"EB Garamond","lineHeight":{"unit":"pt","value":16},"hyphenation":hyphenation});
    c["captionStyle"] =
        json!({"fontFamily":"EB Garamond","fontSize":{"unit":"pt","value":12},"hyphenation":hyphenation});
    let price = SERIAL.repeat(3);
    let matrix = [["A", "B", "C", "D"], ["1", "3,600", "21%", SUM], ["2", "45%", "45,680.80", "3,600"]];
    let rows = matrix.map(|r| r.map(|text| json!({"content":text})));
    let manifest = json!({"name":"Prices","id":"p","locale":"en","version":2,"configVersion":CONFIG_VERSION,"config":c,
        "chapters":[{"file":"one.md","title":""}],
        "resources":[{"id":"prices","kind":"table","typeId":"table","caption":format!("T {price}"),
            "note":format!("N {price}"),"placement":{"position":"here"},"table":{"model":{"rows":rows,"columnWidths":[1,1,1,1]}}}]});
    OpenOptions::default()
        .from_parts(
            manifest,
            vec![Chapter::new("one.md", "", "echo here.\n\n::resource{id=\"prices\"}")],
            Default::default(),
        )
        .unwrap()
}
fn numbers(doc: &Snapshot) -> Vec<usize> {
    (0..doc.diagnostic_count()).filter(|&i| doc.diagnostic(i).unwrap().code == "numberOverflow").collect()
}

#[test]
fn the_number_keeps_its_value_with_or_without_formatting() {
    let e = engine();
    for token in [SERIAL, "120km/h", "6.022e23", "(€1,250.00)", "3.600,25", "12.3E+56", "“3,600”,"] {
        for strong in [false, true] {
            let mark = if strong { "**" } else { "" };
            let text = format!("echo {mark}{token}{mark} now.");
            let view = e.compose(&book(&text, 24)).unwrap();
            let [index] = numbers(&view)[..] else { panic!("{token}: {:?}", view.diagnostics()) };
            let d = view.diagnostic(index).unwrap();
            let line = view.diagnostic_line(index).unwrap();
            assert!(view.line(line).unwrap().line.number_overflow);
            assert_eq!(view.line(line).unwrap().text(), token);
            assert_eq!(d.page, Some(0));
            assert_eq!(d.source.unwrap().start.utf8, text.find(token).unwrap());
            assert!(!view.diagnostics().iter().any(|d| d.code == "emergency-break"));
            assert!(view.diagnostic_line(view.diagnostic_count()).is_none());
        }
    }
}

#[test]
fn a_group_separator_is_preferred_over_cutting_digits() {
    let e = engine();
    for ch in ['\u{a0}', '\u{202f}', '\u{2007}'] {
        let text = format!("300{ch}000{ch}000");
        let v = e.compose(&book(&text, 41)).unwrap();
        let lines = v
            .page(0)
            .unwrap()
            .lines()
            .map(|(f, l)| (l.text(), v.line_source(f, l).unwrap().utf16()))
            .collect::<Vec<_>>();
        assert_eq!(lines, vec![(&text[..6 + ch.len_utf8()], 0..7), ("000", 8..11)]);
        assert!(numbers(&v).is_empty());
    }
    // A figure space reserves 40.896 pt for seven characters here.
    let v = e.compose(&book("300\u{2007}000\u{2007}000", 40)).unwrap();
    assert_eq!(v.page(0).unwrap().lines().map(|(_, l)| l.text()).collect::<Vec<_>>(), ["300", "000", "000"]);
}

#[test]
fn replacing_a_figure_adds_then_clears_the_indexed_warning() {
    let e = engine();
    let mut s = e.session(book("echo 32 now.", 36)).unwrap();
    let clean = s.compose().unwrap();
    let next = s.edit(Edit::new(&clean, 0, 5..7, SERIAL)).unwrap().snapshot;
    let [index] = numbers(&next)[..] else { panic!() };
    assert_eq!(next.diagnostic(index).unwrap().source.unwrap().bytes(), 5..5 + SERIAL.len());
    assert_eq!(next.line(next.diagnostic_line(index).unwrap()).unwrap().text(), SERIAL);
    let back = s.edit(Edit::new(&next, 0, 5..5 + SERIAL.len(), "32")).unwrap().snapshot;
    assert_eq!(next.diagnostics(), e.compose(next.document()).unwrap().diagnostics());
    assert_eq!(back.diagnostics(), clean.diagnostics());
    assert!(back.pages().eq(clean.pages()));
    assert!(numbers(&clean).is_empty());
}

#[test]
fn each_placement_finding_identifies_its_field_and_exact_value() {
    let e = engine();
    for hyphenation in [false, true] {
        let doc = table(hyphenation);
        let v = e.compose(&doc).unwrap();
        let mut fields = Vec::new();
        for index in numbers(&v) {
            let id = v.diagnostic_line(index).unwrap();
            let d = v.diagnostic(index).unwrap();
            let field = v.resource_range(id).unwrap();
            assert_eq!(field.target.id.as_ref(), "prices");
            assert_eq!(d.source.unwrap().utf16(), 12..35);
            assert_eq!(&field.target.text(&doc).unwrap()[field.bytes()], v.line(id).unwrap().text());
            assert_eq!(id.location.page, d.page.unwrap());
            if field.target.field == (ResourceField::Cell { row: 1, column: 3 }) {
                assert_eq!(field.bytes(), 0..SUM.len());
                let fixed = doc.replace_resource(&field.target, field.bytes(), "12").unwrap();
                assert_eq!(numbers(&e.compose(&fixed).unwrap()).len(), 3);
            }
            fields.push(field.target.field);
        }
        fields.sort();
        assert_eq!(
            fields,
            [
                ResourceField::Caption,
                ResourceField::Note,
                ResourceField::Cell { row: 1, column: 3 },
                ResourceField::Cell { row: 2, column: 2 }
            ]
        );
    }
}

#[cfg(feature = "publication")]
#[test]
fn html_keeps_the_overflowing_price_readable() {
    use postext_engine::Format;
    let v = engine().compose(&table(false)).unwrap();
    for format in [Format::Html, Format::HtmlReflowable] {
        let html = String::from_utf8(v.export(format).unwrap().bytes).unwrap();
        assert!(html.contains(SUM));
    }
}
