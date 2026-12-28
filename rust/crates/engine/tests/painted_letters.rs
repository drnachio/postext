//! Where each letter of a line is painted. The places come from the PDF files
//! of 1.x, through `migration/tree/glyphs.mjs` and `letters.py`.
use postext_engine::{
    CONFIG_VERSION, Chapter, Command, Engine, FontDescriptor, OpenOptions, RubyPosition, Snapshot, Transform,
};
use serde_json::{Value, json};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../");

fn compose(markdown: &str, config: &Value) -> Snapshot {
    let mut engine = Engine::new();
    let mut face = |family: &str, weight: u16, italic: bool, file: &str| {
        let bytes = std::fs::read(format!("{ROOT}{file}")).unwrap();
        engine.register_font(FontDescriptor::new(family).style(weight, italic), bytes).unwrap();
    };
    for (weight, italic, name) in [(400, false, "400"), (400, true, "400i"), (700, false, "700"), (700, true, "700i")] {
        face("EB Garamond", weight, italic, &format!("packages/postext-cli/fonts/EBGaramond-{name}.ttf"));
    }
    face("Amiri", 400, false, "apps/web/public/presets/alf-layla/fonts/Amiri-Regular.ttf");
    face("Amiri", 700, false, "apps/web/public/presets/alf-layla/fonts/Amiri-Bold.ttf");
    let own = std::fs::read_to_string(format!("{ROOT}rust/migration/tree/letters-faces.json")).unwrap();
    for f in serde_json::from_str::<Vec<Value>>(&own).unwrap() {
        face(f["family"].as_str().unwrap(), f["weight"].as_u64().unwrap() as u16, false, f["file"].as_str().unwrap());
    }
    let manifest = json!({"id":"a","name":"A","version":2,"locale":config["locale"],"configVersion":CONFIG_VERSION,
        "chapters":[{"file":"a.md","title":"A"}],"config":config,"resources":[]});
    let chapter = Chapter::new("a.md", "A", markdown);
    engine.compose(&OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap()).unwrap()
}

/// The characters of each glyph with its origin, in points. A mark has those
/// of the letter under it.
fn letters(book: &Snapshot) -> Vec<(u64, String, f64, f64)> {
    let mut out = vec![];
    for page in book.pages() {
        let mut turns = vec![Transform::IDENTITY];
        book.paint(page.index, None, |command| {
            match command {
                Command::Push(group) => turns.push(group.transform.then(*turns.last().unwrap())),
                Command::Pop => _ = turns.pop(),
                Command::Glyphs(run) => {
                    let first = run.glyphs.iter().map(|g| g.cluster).min().unwrap_or(0);
                    for g in run.glyphs {
                        let units = run.text.encode_utf16().skip((g.cluster - first) as usize);
                        let units: Vec<u16> = units.take((g.cluster_end - g.cluster) as usize).collect();
                        let c = String::from_utf16(&units).unwrap();
                        let at = run.placement(g).then(*turns.last().unwrap()).0;
                        if !c.trim().is_empty() {
                            out.push((page.index as u64, c, at[4] * 72. / 300., at[5] * 72. / 300.));
                        }
                    }
                }
                _ => (),
            }
            Ok(())
        })
        .unwrap();
    }
    out
}

fn turned(v: &Value, out: &mut Vec<Value>) {
    for s in v["segments"].as_array().into_iter().flatten().filter(|s| s["orientation"].is_string()) {
        let width = (s["width"].as_f64().unwrap() * 1000.).round() / 1000.;
        out.push(json!([s["text"], s["orientation"], width]));
    }
    match v {
        Value::Object(o) => o.values().for_each(|v| turned(v, out)),
        Value::Array(a) => a.iter().for_each(|v| turned(v, out)),
        _ => (),
    }
}

#[test]
fn each_letter_is_painted_where_1x_paints_it() {
    let text = std::fs::read_to_string(format!("{ROOT}rust/migration/tree/letters-sample.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let mut bad = vec![];
    for case in &cases {
        let book = compose(case["markdown"].as_str().unwrap(), &case["config"]);
        let mut found = letters(&book);
        for letter in case["letters"].as_array().unwrap() {
            let (page, c) = (letter[0].as_u64().unwrap(), letter[1].as_str().unwrap());
            let (x, y) = (letter[2].as_f64().unwrap(), letter[3].as_f64().unwrap());
            let near = |l: &(u64, String, f64, f64)| {
                l.0 == page && l.1.contains(c) && (l.2 - x).abs() < 0.02 && (l.3 - y).abs() < 0.02
            };
            match found.iter().position(near) {
                Some(i) => _ = found.swap_remove(i),
                None => bad.push(format!("{}: no {c} at {x} {y}", case["key"])),
            }
        }
        bad.extend(found.iter().map(|l| format!("{}: {l:?} is not in 1.x", case["key"])));
        let mut ways = vec![];
        turned(&book.document_tree()["pages"], &mut ways);
        if case["turned"] != json!(ways) {
            bad.push(format!("{}: {ways:?}", case["key"]));
        }
    }
    assert!(cases.len() >= 19 && bad.is_empty(), "{}", bad.join("\n"));
}

/// A word with a vowel mark counts whole, also where it changes its style. The
/// foot of its first letter is 224 units under the baseline in Amiri Regular.
#[test]
fn a_vocalised_word_in_two_styles_has_the_ink_of_all_its_letters() {
    let latin = json!({"locale":"ar","layout":{"layoutType":"single"},
        "bodyText":{"fontFamily":"Amiri","fontSize":{"value":10,"unit":"pt"}}});
    for text in [
        "\u{648}**\u{627}\u{644}\u{62d}\u{62f}\u{651}** \u{646}\u{635}",
        "\u{648}\u{627}\u{644}\u{62d}\u{62f}\u{651} \u{646}\u{635}",
    ] {
        let book = compose(text, &small(latin.clone()));
        let tree = book.document_tree();
        let ink = &tree["pages"][0]["columns"][0]["blocks"][0]["lines"][0]["markInk"];
        assert!((ink["below"].as_f64().unwrap() - 0.224 * 125. / 3.).abs() < 0.01, "{ink}");
    }
}

/// Letters and digits take no emphasis dot, also in a cell of two digits
/// (clreq 5.3.1). The places are those of 1.x.
#[test]
fn numbers_take_no_emphasis_dots() {
    let book = compose("私は *UTF-16* と *F-16* と *12* と *12月* と *書く* 。", &small(json!({})));
    let tree = book.document_tree();
    let line = &tree["pages"][0]["columns"][0]["blocks"][0]["lines"][0];
    let dots: Vec<f64> = line["marks"].as_array().unwrap().iter().map(|m| m["x"].as_f64().unwrap()).collect();
    assert_eq!(dots.len(), 3, "{dots:?}");
    assert!(dots.iter().zip([593.25, 695.25, 736.917]).all(|(a, b)| (a - b).abs() < 0.001), "{dots:?}");
}

/// Half of the ink of a tone mark stands over the last symbol (clreq 5.5.3.3).
/// No face of the tests has the symbols: the box of a missing glyph has ink too.
#[test]
fn a_tone_mark_stands_at_the_head_of_the_last_symbol() {
    let config = json!({"locale":"zh-Hant","bodyText":{"fontFamily":"Noto Sans JP"},
        "layout":{"layoutType":"single","writingMode":"vertical-rl"}});
    let book = compose("{言|ㄧㄢˊ}中", &config);
    let page = book.page(0).unwrap();
    let line = page.lines().map(|(_, l)| l).find(|l| !l.line.readings().is_empty()).unwrap();
    let reading = &line.line.readings()[0];
    assert_eq!(reading.position, RubyPosition::Over);
    let tone = reading.runs.iter().find(|r| r.upright).unwrap();
    let symbols: Vec<_> = reading.runs.iter().filter(|r| !r.upright).collect();
    let end = symbols.iter().map(|r| r.origin.y + r.line.advance).fold(f64::MIN, f64::max);
    let last = end - symbols[0].line.advance / 2.;
    let middle = tone.ink_bounds().unwrap().center().y;
    assert!((middle - last).abs() < 0.01, "{middle} {last}");
}

fn small(own: Value) -> Value {
    let twelve = json!({"value":12,"unit":"mm"});
    let mut config = json!({"locale":"ja","page":{"sizePreset":"custom","width":{"value":90,"unit":"mm"},
        "height":{"value":110,"unit":"mm"},
        "margins":{"top":&twelve,"bottom":&twelve,"left":&twelve,"right":&twelve,"mirror":false}},
        "bodyText":{"fontFamily":"Noto Sans JP","fontSize":{"value":10,"unit":"pt"}},
        "layout":{"layoutType":"single","writingMode":"vertical-rl"}});
    config.as_object_mut().unwrap().extend(own.as_object().unwrap().clone());
    config
}

/// A formula of its own that lies on its side fills the strip of its line, and
/// its baseline in the document tree is that of 1.x.
#[test]
fn a_formula_of_a_vertical_page_is_painted_in_its_line() {
    let book = compose("私は書く。\n\n$$d = (1 + b + p)^2$$\n\n$$\\frac{1}{n^2}$$\n\n私は書く。\n", &small(json!({})));
    let tree = book.document_tree();
    let blocks = tree["pages"][0]["columns"][0]["blocks"].as_array().unwrap();
    let lines: Vec<_> = blocks.iter().filter(|b| b["type"] == "mathDisplay").map(|b| &b["lines"][0]).collect();
    for (line, baseline) in lines.iter().zip([274.380533464567, 418.4786167979004]) {
        assert!((line["baseline"].as_f64().unwrap() - baseline).abs() < 0.001, "{line}");
    }
    let page = book.page(0).unwrap();
    let mut boxes = vec![];
    let mut turns = vec![Transform::IDENTITY];
    book.paint(0, None, |command| {
        match command {
            Command::Push(group) => turns.push(group.transform.then(*turns.last().unwrap())),
            Command::Pop => _ = turns.pop(),
            Command::Equation(ink) => {
                boxes.push(ink.transform.then(*turns.last().unwrap()).bounds(ink.equation.layout.view_box))
            }
            _ => (),
        }
        Ok(())
    })
    .unwrap();
    assert_eq!((boxes.len(), lines.len()), (2, 2));
    for (ink, line) in boxes.iter().zip(lines) {
        let [top, height] = ["y", "height"].map(|k| line["bbox"][k].as_f64().unwrap());
        let right = page.bounds.width - top;
        assert!((ink.right() - right).abs() < 0.2 && (ink.x - (right - height)).abs() < 0.2, "{ink:?} {line}");
    }
}

/// The page of a part has the margins that the character grid gives to the
/// pages of the text. The numbers are those of 1.x.
#[test]
fn a_part_has_the_margins_of_the_character_grid() {
    let grid = json!({"cjk":{"grid":{"enabled":true,"charsPerLine":17,"linesPerPage":10}}});
    let book = compose(":::part{title=\"私の版\"}\n:::\n\n# 書く\n\n私は書く。\n", &small(grid));
    let tree = book.document_tree();
    let pages = tree["pages"].as_array().unwrap();
    assert_eq!(pages[0]["role"], "part");
    for page in pages {
        for (key, value) in
            [("x", 295.4396325459318), ("y", 218.99606299212587), ("width", 708.3333333333335), ("height", 625.)]
        {
            assert!(
                (page["contentArea"][key].as_f64().unwrap() - value).abs() < 0.001,
                "{key} {}",
                page["contentArea"]
            );
        }
    }
}

/// A number in a line of Latin words has the room of the shapes that are
/// painted: Amiri has wide parentheses for Arabic and narrow ones for Latin.
/// The distances are those between the letters in the file of 1.x.
#[test]
fn signs_of_a_design_text_have_the_room_of_their_latin_shapes() {
    let mm = |value: f64| json!({"value":value,"unit":"mm"});
    let words = "Texto: Ibn (1332-1406), al-Mu (uno) dos.";
    let text = json!({"kind":"text","id":"a","content":"{attr.a}","fontFamily":"Amiri","fontSize":{"value":9,"unit":"pt"},
        "align":"center","overflow":"wrap","direction":"ltr","placement":{"anchor":{"to":"page","edge":"top"},
        "offset":{"x":mm(0.),"y":mm(30.)},"size":{"width":mm(70.)}}});
    let mut config = small(json!({"locale":"ar","layout":{"layoutType":"single"},"headingStyles":[{"id":"imprint",
        "numbered":false,"span":"page","advancedDesign":{"enabled":true,"slot":{"elements":[text]}}}]}));
    config["bodyText"]["fontFamily"] = "Amiri".into();
    let book = compose(&format!("# A {{style=\"imprint\" a=\"{words}\"}}\n\nنص\n"), &config);
    let mut line = letters(&book);
    line.retain(|l| (l.3 - 93.68).abs() < 1.);
    line.sort_by(|a, b| a.2.total_cmp(&b.2));
    assert_eq!(line.iter().map(|l| &*l.1).collect::<String>(), words.replace(' ', ""));
    let from = line[0].2;
    for (at, distance) in [(9, 38.9), (19, 82.81), (21, 89.5), (24, 98.64), (27, 115.73), (31, 134.05), (34, 146.28)] {
        assert!((line[at].2 - from - distance).abs() < 0.03, "{at} {distance} {:?}", line[at]);
    }
}
