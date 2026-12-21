//! Stops on the second physical fragment still index the logical paragraph.
use postext_engine::{Chapter, Document, Engine, Snapshot};
use serde_json::{Value, json};
const FONT: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn compose(source: &str, config: Value) -> Snapshot {
    let mut e = Engine::new();
    e.register_font("EB Garamond", FONT).unwrap();
    let doc = Document::book("Offsets", "es", vec![Chapter::new("one.md", "", source)], config).unwrap();
    e.compose(&doc).unwrap()
}

fn check(v: &Snapshot, want: usize) {
    let mut seen = 0;
    for item in v.reading_order() {
        let Some(t) = item.text else { continue };
        for loc in v.locations(item.id) {
            let f = v.fragment(*loc).unwrap();
            for l in f.lines.iter() {
                for (i, s) in l.line.tabs().iter().enumerate() {
                    let source = v.tab_source(f, l, i).unwrap();
                    assert!(v.selected_source(source.into(), "").unwrap().contains(":tab"));
                    assert!(l.line.plain.contains(&s.offset), "{:?} vs {}", l.line.plain, s.offset);
                    assert_eq!(t.value.encode_utf16().nth(s.offset), Some(9), "{:?} {:?}", l.line.plain, t.value);
                    if l.text().contains("12,25") {
                        let amount = l.line.runs.iter().find(|r| l.line.run_text(r) == Some("12,25")).unwrap();
                        let j = amount.span.unwrap();
                        assert_eq!(amount.hyperlink_span(), Some(j));
                        assert!(
                            matches!(&t.spans[j as usize].role, postext_engine::Inline::Link(url) if url.ends_with("/south"))
                        );
                    }
                    seen += 1;
                }
            }
        }
    }
    assert_eq!(seen, want);
}

#[test]
fn a_drop_cap_keeps_the_original_field_index() {
    let text =
        ":::paragraphs{style=opening}\nRiverside :tab 12,40  \nSouth bank :tab 9,00  \nNorthern bridge :tab 11,25\n:::";
    let c = json!({"layout":{"layoutType":"single"},
        "paragraphStyles":[{"id":"opening","fontFamily":"EB Garamond","dropCap":{"lines":2},
              "tabStops":[{"position":"80%","align":"decimal","leader":"."}]}]});
    let v = compose(text, c);
    assert!(v.reading_order().any(|r| r.initial().is_some()));
    check(&v, 3);
}

#[test]
fn a_rebroken_suffix_keeps_the_original_field_index() {
    let text = "::::page{template=menu}\n:::frame{slot=first}\n*Water* :tab 4,25  \nÉté :tab 9,90  \n**South bank** :tab [12,25](https://example.net/south)  \nRiverside :tab 15,28\n:::\n::::";
    let px = |n: usize| json!({"unit":"px","value":n});
    let c = json!({"layout":{"layoutType":"single"},
    "bodyText":{"fontFamily":"EB Garamond","fontSize":px(27),"lineHeight":px(42),"firstLineIndent":px(0),
        "snapToGrid":false,"tabStops":[{"position":"80%","align":"decimal","leader":"."}]},
    "pageTemplates":[{"id":"menu","area":"trim","frames":[
      {"name":"first","width":px(510),"height":px(84),"flow":true,"next":"tail"},
      {"name":"tail","width":px(420),"height":px(500),
      "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(555),"y":px(0)}}}
    ]}]});
    let v = compose(text, c);
    for (name, measure) in [("first", 510.), ("tail", 420.)] {
        let f = &v.page(0).unwrap().frame_content(name).unwrap()[0];
        assert_eq!(f.lines.len(), 2, "{name}");
        for l in f.lines.iter() {
            assert_eq!(l.line.tabs()[0].at, 0.8 * measure, "{name}");
        }
    }
    check(&v, 4);
}
