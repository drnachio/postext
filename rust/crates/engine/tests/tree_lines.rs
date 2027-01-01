//! Lines whose words need more than one way of setting, and what the document
//! tree tells about them.
use postext_engine::{CONFIG_VERSION, Chapter, Engine, FontDescriptor, OpenOptions, Snapshot};
use serde_json::{Value, json};

const AMIRI: &[u8] = include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf");
const GARAMOND: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn compose(markdown: &str, config: Value, resources: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine.register_font(FontDescriptor::new("EB Garamond"), GARAMOND).unwrap();
    compose_with(engine, markdown, config, resources)
}

fn compose_with(mut engine: Engine, markdown: &str, mut config: Value, resources: Value) -> Snapshot {
    engine.register_font(FontDescriptor::new("Amiri"), AMIRI).unwrap();
    config["page"] = json!({"sizePreset":"custom","width":config["width"].take(),"height":{"value":12,"unit":"cm"}});
    config.as_object_mut().unwrap().remove("width");
    config["layout"] = json!({"layoutType":"single"});
    let manifest = json!({"id":"lines","name":"Lines","version":2,"locale":config["locale"],
        "configVersion":CONFIG_VERSION,"chapters":[{"file":"a.md","title":"A"}],"config":config,
        "resources":resources});
    let chapter = Chapter::new("a.md", "A", markdown);
    let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap();
    engine.compose(&doc).unwrap()
}

fn page(cm: f64, locale: &str) -> Value {
    json!({"locale":locale,"width":{"value":cm,"unit":"cm"}})
}

/// Every record of the tree that has a field.
fn holding<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(fields) => {
            if fields.contains_key(key) {
                out.push(v);
            }
            fields.values().for_each(|v| holding(v, key, out));
        }
        Value::Array(items) => items.iter().for_each(|v| holding(v, key, out)),
        _ => {}
    }
}

fn found(tree: &Value, key: &str) -> Vec<Value> {
    let mut out = vec![];
    holding(tree, key, &mut out);
    out.into_iter().cloned().collect()
}

#[test]
fn an_address_goes_on_in_the_next_line_of_a_chinese_paragraph() {
    let text =
        "请参阅中文排版需求的说明文件 https://www.w3.org/TR/clreq/#line-composition 以及其他有关文件的全部内容。";
    let (mut cut, mut whole) = (0, 0);
    for width in 60..130 {
        let book = compose(text, page(f64::from(width) / 10., "zh"), json!([]));
        let lines: Vec<_> =
            book.pages().flat_map(|p| p.fragments.iter()).flat_map(|f| f.lines.iter()).map(|l| &l.line).collect();
        let words: String = lines.iter().map(|l| l.text.trim()).collect();
        assert_eq!(words.replace(' ', ""), text.replace(' ', ""), "at {width}");
        for line in &lines {
            assert!(line.cells, "{} at {width}", line.text);
            assert!(line.advance <= line.measure + 0.1, "{} at {width}: {}", line.text, line.advance);
            // Nothing is added where the address is cut.
            assert!(!line.text.ends_with('-'), "{}", line.text);
            cut += usize::from(line.hyphenated);
        }
        whole += usize::from(lines.iter().all(|l| !l.hyphenated));
    }
    assert!(cut > 0 && whole > 0, "{cut} {whole}");
}

#[test]
fn each_line_of_a_poem_keeps_its_own_readings() {
    let text = ":::verse\n{東海|とうかい}の{小島|こじま}\nわれ{泣|な}き\n{蟹|かに}と\n:::\n";
    let tree = compose(text, page(9., "ja"), json!([])).document_tree();
    let mut lines = vec![];
    holding(&tree["pages"], "segments", &mut lines);
    let read: Vec<Vec<_>> = lines
        .iter()
        .map(|l| {
            let segments = l["segments"].as_array().unwrap().iter();
            segments
                .filter(|s| !s["ruby"].is_null())
                .map(|s| (s["text"].as_str().unwrap(), s["ruby"]["text"].as_str().unwrap()))
                .collect()
        })
        .collect();
    assert_eq!(read, [vec![("東海", "とうかい"), ("小島", "こじま")], vec![("泣", "な")], vec![("蟹", "かに")]]);
}

#[test]
fn a_passage_is_shaped_in_its_own_language() {
    let glyphs = |text: &str| -> usize {
        let book = compose(text, page(9., "en"), json!([]));
        let lines = book.pages().flat_map(|p| p.fragments.iter()).flat_map(|f| f.lines.iter());
        lines.flat_map(|l| l.line.runs.iter()).map(|r| r.glyphs.len()).sum()
    };
    // Turkish does not join these two letters: it has another i.
    let (joined, apart) = (glyphs("fi"), glyphs(":ltr[fi]{lang=tr}"));
    assert_eq!((joined, apart), (1, 2));
}

#[test]
fn a_formula_tells_the_words_of_its_author_and_its_colour() {
    let mut config = page(9., "en");
    config["math"] = json!({"macros":{"half":"\\frac{1}{2}"},"color":{"hex":"#123456","model":"hex"}});
    let tree = compose("Here is $\\half$.\n\n$$\n\\half + x\n$$\n", config, json!([])).document_tree();
    let shown: Vec<_> = found(&tree["pages"], "mathRender");
    assert!(shown.len() >= 2);
    assert!(shown.iter().all(|m| m["mathRender"]["color"] == "#123456"), "{shown:?}");
    assert!(shown.iter().all(|m| m["mathRender"]["svg"].as_str().unwrap().starts_with("<svg color=\"#123456\" ")));
    let block = shown.iter().find(|m| m["type"] == "mathDisplay").unwrap();
    assert!(block["tex"].as_str().unwrap().contains("\\half"), "{}", block["tex"]);
    assert!(block["mathRender"]["tex"].as_str().unwrap().contains("\\frac"));
}

#[test]
fn page_math_keeps_letters_in_svg_and_in_drawing_order() {
    let source = "Read $\\text{ó}$. \n\n$$\n\\text{π}+\\text{ü}\n$$\n";
    let tree = compose(source, page(9., "en"), json!([])).document_tree();
    let shown: Vec<_> = found(&tree["pages"], "mathRender");
    let drawing =
        |display| &shown.iter().find(|m| m["mathRender"]["displayMode"] == Value::Bool(display)).unwrap()["mathRender"];
    let inline = drawing(false);
    assert_eq!(inline["paths"], json!([]));
    let letter = &inline["fallbackText"][0];
    assert_eq!(letter["beforePath"], 0);
    assert_eq!(letter["text"], "ó");
    assert_eq!(letter["fill"], "currentColor");
    let xml = inline["svg"].as_str().unwrap();
    assert!(!xml.contains(" color="));
    assert!(xml.contains("fill=\"currentColor\">ó</text>"));
    let block = drawing(true);
    let xml = block["svg"].as_str().unwrap();
    let plus = xml.find("<path ").unwrap();
    assert!(xml.find("π</text>").unwrap() < plus);
    assert!(plus < xml.find("ü</text>").unwrap());
    assert_eq!(block["fallbackText"][0]["beforePath"], 0);
    assert_eq!(block["fallbackText"][1]["beforePath"], 1);
}

#[test]
fn the_first_of_two_scripts_in_one_place_is_stacked() {
    let tree = compose("Here x~0~^2^ and y~1~.", page(9., "en"), json!([])).document_tree();
    let scripts = found(&tree["pages"], "script");
    let told: Vec<_> = scripts.iter().map(|s| (s["text"].as_str().unwrap(), s["stacked"] == true)).collect();
    assert_eq!(told, [("0", true), ("2", false), ("1", false)]);
}

#[test]
fn a_name_without_a_number_is_a_label_up_to_its_separator() {
    let mut config = page(9., "en");
    config["resourceTypes"] = json!([{"id":"two","name":"Figure 2","shortLabel":"Figure 2","captionPrefix":"Figure 2",
        "numberingTemplate":"","resetOn":"never","counterFormat":"decimal"}]);
    let picture = json!([{"id":"a","typeId":"two","kind":"table","caption":"Words of it","createdAt":0,"updatedAt":0,
        "table":{"model":{"rows":[[{"content":"x"}]]}}}]);
    let tree = compose("See :ref{id=\"a\"}.\n", config, picture).document_tree();
    let label: String =
        found(&tree["pages"], "captionLabel").iter().map(|s| s["text"].as_str().unwrap().to_owned()).collect();
    assert_eq!(label.replace('\u{a0}', " "), "Figure 2. ");
}

/// The label of a reference is one word that is never made longer.
#[test]
fn a_line_is_not_filled_inside_the_label_of_a_reference() {
    let text = "السلام السلام السلام السلام :ref{id=\"a\"} السلام السلام السلام السلام السلام :ref{id=\"a\"} السلام السلام";
    let picture = json!([{"id":"a","typeId":"two","kind":"table","caption":"السلام","createdAt":0,"updatedAt":0,
        "table":{"model":{"rows":[[{"content":"السلام"}]]}}}]);
    let (mut longer, mut labels) = (0, 0);
    for width in 50..90 {
        let mut config = page(f64::from(width) / 10., "ar");
        config["bodyText"] = json!({"fontFamily":"Amiri","textAlign":"justify","kashida":"auto"});
        config["resourceTypes"] = json!([{"id":"two","name":"السلام","shortLabel":"السلام","captionPrefix":"السلام",
            "numberingTemplate":"","resetOn":"never","counterFormat":"decimal"}]);
        let tree = compose(text, config, picture.clone()).document_tree();
        longer += found(&tree["pages"][0]["columns"], "kashida").len();
        for label in found(&tree["pages"], "refResourceId") {
            assert!(label["kashida"].is_null(), "{label}");
            labels += 1;
        }
    }
    assert!(longer > 0 && labels > 0, "{longer} {labels}");
}

/// The letters of a word are one piece, whatever file of the font they are in.
#[test]
fn a_word_with_letters_in_several_files_is_one_piece() {
    let mut engine = Engine::new();
    for range in ["U+0000-0061", "U+0062-00FF"] {
        engine.register_font(FontDescriptor::new("EB Garamond").unicode_range(range), GARAMOND).unwrap();
    }
    let tree = compose_with(engine, "A bad cab.", page(8., "en"), json!([])).document_tree();
    let lines = found(&tree, "segments");
    let pieces: Vec<_> = lines[0]["segments"].as_array().unwrap().iter().map(|s| s["text"].as_str().unwrap()).collect();
    assert_eq!(pieces, ["A", " ", "bad", " ", "cab."]);
}

#[test]
fn a_single_reading_on_a_new_verse_line_does_not_join_the_last_one() {
    let text = ":::verse\n見る{山|さんざん}\n{花|はなばな}が咲く\n:::\n";
    let tree = compose(text, page(9., "ja"), json!([])).document_tree();
    let segments = found(&tree["pages"], "ruby");
    let rows = segments.iter().map(|s| &s["ruby"]).collect::<Vec<_>>();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0]["text"], "さんざん");
    assert_eq!(rows[1]["text"], "はなばな");
    assert_eq!((&rows[0]["id"], &rows[1]["id"]), (&json!(1), &json!(2)), "{rows:?}");
    assert!(rows.iter().all(|r| r["jukugo"] != true), "{rows:?}");

    let grouped = ":::verse\n{山|やま}\n:ruby[先生]{rt=\"せん せい\" mode=jukugo}\n{花|はな}\n:::\n";
    let tree = compose(grouped, page(9., "ja"), json!([])).document_tree();
    let groups = found(&tree["pages"], "ruby")
        .into_iter()
        .map(|s| {
            let r = &s["ruby"];
            (r["id"].as_u64().unwrap(), r["jukugo"] == true)
        })
        .collect::<Vec<_>>();
    assert_eq!(groups, [(1, false), (2, true), (2, true), (3, false)]);
}

/// A Latin reading beside horizontal ideographs occupies the same place
/// above them as an explicit over-reading, also beside kanbun marks.
#[test]
fn horizontal_pinyin_uses_the_width_of_its_base() {
    for s in [
        r#":ruby[樁霜]{rt="zhuāng shuāng" pos=over}"#,
        r#":kunten[:ruby[紅]{rt="hóng" pos=over}]{kaeri="レ" okuri="ダ"}"#,
    ] {
        let view = compose(s, page(12., "zh"), json!([]));
        let widths = view
            .pages()
            .flat_map(|p| p.positioned_lines())
            .flat_map(|(_, l)| l.line.readings())
            .map(|r| r.base_width)
            .collect::<Vec<_>>();
        let over = view.document_tree();
        let right = compose(&s.replace("pos=over", "pos=right"), page(12., "zh"), json!([])).document_tree();
        let readings =
            |v: &Value| found(&v["pages"], "ruby").into_iter().map(|r| r["ruby"].clone()).collect::<Vec<_>>();
        let expected = readings(&over);
        assert!(!expected.is_empty());
        assert_eq!(readings(&right), expected);
        let actual = expected.iter().map(|r| r["baseWidth"].as_f64().unwrap()).collect::<Vec<_>>();
        assert_eq!(actual, widths, "{s}");
        assert!(expected.iter().all(|r| r["position"] == "over" && r["baseWidth"].as_f64().unwrap() > 0.));
    }
}
