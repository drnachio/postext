//! Letters drawn with an outline, or in dots for a child to trace.
use postext_engine::{
    Brush, CONFIG_VERSION, Color, Command, Document, Engine, FontDescriptor, LetterInk, Path, PathElement, Snapshot,
};
use serde_json::{Value, json};

const FLEX: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/variable/roboto-flex-subset.ttf");

fn px(v: f64) -> Value {
    json!({"value":v,"unit":"px"})
}

/// A title of 40 px with the given settings, and a chip in dots.
fn compose(own: Value, text: &str) -> Snapshot {
    let mut title = json!({"kind":"text","id":"t","content":"{titleText}","fontFamily":"Flex","fontSize":px(40.),
        "color":{"hex":"#204060","model":"hex"},"align":"left",
        "placement":{"anchor":{"to":"container","edge":"top-left"},"size":{"width":"auto","height":"auto"}}});
    for (key, value) in own.as_object().unwrap() {
        title[key] = value.clone();
    }
    let config = json!({"configVersion":CONFIG_VERSION,"page":{"dpi":96},"layout":{"layoutType":"single"},
        "bodyText":{"fontFamily":"Flex","fontSize":px(14.),"textAlign":"left"},
        "chipStyles":[{"id":"trace","fontSize":px(30.),"dotted":{"spacing":px(4.),"size":px(2.)}}],
        "headings":{"fontFamily":"Flex","levels":[{"level":1,"advancedDesign":{"enabled":true,
            "minHeight":px(60.),"slot":{"elements":[title]}}}]}});
    let mut engine = Engine::new();
    let mut face = FontDescriptor::new("Flex");
    face.redistributable = true;
    engine.register_font(face, FLEX).unwrap();
    engine.compose(&Document::markdown(text).with_config(config).unwrap()).unwrap()
}

type Dots = (Vec<(f64, f64)>, Color, f64);
/// The ink of each text and the rows of dots, in the order of painting.
fn painted(v: &Snapshot) -> (Vec<(String, LetterInk)>, Vec<Dots>) {
    let (mut texts, mut rows) = (vec![], vec![]);
    let list = v.display_list(0).unwrap();
    for command in &list.commands {
        match command {
            Command::Glyphs(l) if !l.run.space => texts.push((l.text.to_owned(), l.ink)),
            Command::Path(Path::Contours(path), Brush::RoundStroke(color, size)) => {
                let at = |p: &PathElement| if let PathElement::Move(p) = p { Some((p.x, p.y)) } else { None };
                rows.push((path.iter().filter_map(at).collect(), *color, *size));
            }
            _ => {}
        }
    }
    (texts, rows)
}

#[test]
fn an_outline_goes_over_the_letters_or_alone() {
    let red = json!({"hex":"#ff0000","model":"hex"});
    let (texts, rows) = painted(&compose(json!({"stroke":{"width":px(2.),"color":red}}), "# guns\n\nsome bears"));
    let outline = |color, hollow| LetterInk::Outline { color, width: 2., hollow };
    assert_eq!(texts[0], ("guns".into(), outline(Color::rgb(255, 0, 0), false)));
    assert!(rows.is_empty() && texts[1..].iter().all(|t| t.1 == LetterInk::Filled), "{texts:?}");
    // Its colour is that of the text when it has none.
    let hollow = compose(json!({"stroke":{"width":px(2.),"hollow":true}}), "# guns\n\nsome bears");
    assert_eq!(painted(&hollow).0[0].1, outline(Color::rgb(0x20, 0x40, 0x60), true));
    let none = compose(json!({"stroke":{"width":px(0.),"hollow":true}}), "# guns\n\nsome bears");
    assert_eq!(painted(&none).0[0].1, LetterInk::Filled);
}

#[test]
fn dots_run_once_along_each_stroke() {
    let v = compose(json!({"dotted":{},"stroke":{"width":px(2.)}}), "# guns\n\nsome :chip[bears]{style=\"trace\"}");
    let (texts, rows) = painted(&v);
    assert_eq!(texts[0], ("guns".into(), LetterInk::Hidden));
    assert!(texts.contains(&("some".into(), LetterInk::Filled)));
    assert!(texts.contains(&("bears".into(), LetterInk::Hidden)));
    // A tenth of an em apart and a twentieth across, unless they say more.
    let [(title, ink, size), (_, _, chip)] = &rows[..] else { panic!("{}", rows.len()) };
    assert_eq!((*ink, *size, *chip), (Color::rgb(0x20, 0x40, 0x60), 2., 2.));
    for (i, a) in title.iter().enumerate() {
        let near = title.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, b)| (a.0 - b.0).hypot(a.1 - b.1));
        let near = near.fold(f64::INFINITY, f64::min);
        assert!((3.1..6.5).contains(&near), "{near}");
    }
    // Strokes of some 2 px: about 20 px of stroke per letter and half em.
    assert!((40..90).contains(&title.len()), "{}", title.len());
    let line = &v.page(0).unwrap().fragments[0].lines[0];
    assert!(title.iter().all(|p| p.0 > 0. && p.0 < line.line.advance), "{title:?}");
}

#[cfg(feature = "pdf-variations")]
#[test]
fn a_pdf_keeps_the_text_under_its_dots() {
    use postext_engine::Format;
    let modes = |own: Value| -> Vec<bool> {
        let file = compose(own, "# guns").export(Format::Pdf).unwrap();
        let data = page_data(&file.bytes);
        ["1 Tr", "2 Tr", "3 Tr", "1 J"].iter().map(|op| data.contains(op)).collect()
    };
    assert_eq!(modes(json!({"stroke":{"width":px(2.),"hollow":true}})), [true, false, false, false]);
    assert_eq!(modes(json!({"stroke":{"width":px(2.)}})), [false, true, false, false]);
    assert_eq!(modes(json!({"dotted":{}})), [false, false, true, true]);
}

#[cfg(feature = "pdf-variations")]
fn page_data(bytes: &[u8]) -> String {
    let mark = |from: usize, what: &[u8]| bytes[from..].windows(what.len()).position(|w| w == what).map(|n| from + n);
    let (mut at, mut out) = (0, String::new());
    while let Some(start) = mark(at, b"stream\n") {
        let start = start + 7;
        let end = mark(start, b"endstream").unwrap();
        if let Ok(data) = postext_compress::unzlib(&bytes[start..end - 1], 1 << 22) {
            out.push_str(&String::from_utf8_lossy(&data));
        }
        at = end + 9;
    }
    out
}
