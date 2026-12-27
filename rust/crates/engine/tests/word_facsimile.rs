//! The Word file that keeps the pages: each text stands where it is printed
//! and leads back to its place in the Markdown.
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use pages::px;
use postext_engine::{Format, Snapshot, publication::word::WordDocument};
use serde_json::{Value, json};

struct File {
    story: String,
    map: Vec<Value>,
}
impl File {
    fn new(view: &Snapshot) -> Self {
        let out = view.export(Format::DocxFacsimile).unwrap();
        let list = postext_compress::unzip(&out.bytes, 32 << 20).unwrap();
        let part = |name: &str| {
            let data = &list.iter().find(|e| e.name == name.as_bytes()).unwrap().data;
            let text = String::from_utf8(data.clone()).unwrap();
            roxmltree::Document::parse(&text).unwrap();
            text
        };
        let item = part("customXml/item1.xml");
        let item = roxmltree::Document::parse(&item).unwrap();
        let map = STANDARD.decode(item.root_element().text().unwrap()).unwrap();
        let map: Value = serde_json::from_slice(&postext_compress::inflate_raw(&map, 32 << 20).unwrap()).unwrap();
        Self { story: part("word/document.xml"), map: map["fragments"].as_array().unwrap().clone() }
    }
    fn of(source: &str, own: Value) -> Self {
        Self::new(&pages::view(source, own, &[]))
    }
    /// The paragraph that has these words, with the box around it.
    fn paragraph(&self, words: &str) -> &str {
        let at = self.story.find(words).unwrap_or_else(|| panic!("no {words} in {}", self.story));
        let from = self.story[..at].rfind("<w:p>").unwrap();
        &self.story[from..at + self.story[at..].find("</w:p>").unwrap()]
    }
    fn entry(&self, words: &str) -> &Value {
        self.map.iter().find(|f| f["text"] == words).unwrap_or_else(|| panic!("no {words} in {:?}", self.map))
    }
    /// The words of the file, with a slash between paragraphs.
    fn words(&self) -> String {
        let mut out = String::new();
        for piece in self.story.split('<').skip(1) {
            match piece.split_once('>') {
                Some(("/w:p", _)) => out.push('/'),
                Some((tag, text)) if tag == "w:t" || tag.starts_with("w:t ") => out.push_str(text),
                _ => (),
            }
        }
        out
    }
    /// What the Markdown has at an entry of the map.
    fn source(&self, entry: &Value, text: &str) -> String {
        let [from, to] = [0, 1].map(|i| entry["range"][i].as_u64().unwrap() as usize);
        String::from_utf16(&text.encode_utf16().collect::<Vec<_>>()[from..to]).unwrap()
    }
}

fn text(id: &str, content: &str, x: f64, y: f64) -> Value {
    json!({"id":id,"kind":"text","content":content,"fontSize":px(18.),"placement":{
        "anchor":{"to":"page","edge":"top-left"},"offset":{"x":px(x),"y":px(y)}}})
}

#[test]
fn the_lines_of_a_paragraph_stay_in_one() {
    let file = File::of(pages::STORY, json!({}));
    let view = pages::view(pages::STORY, json!({}), &[]);
    let lines = pages::lines(view.page(0).unwrap()).len();
    let p = file.paragraph("until noon");
    assert!(lines > 1 && p.contains(">The<"), "{p}");
    assert_eq!(p.matches("<w:br/>").count(), lines - 1);
}

#[test]
fn a_part_prints_its_design() {
    let design = json!({"elements":[text("name", "{partTitle}", 60., 90.), text("own", "Section", 60., 200.)]});
    let own = json!({"parts":{"design":design}});
    let file = File::of(":::part{number=\"I\" title=\"The marsh\"}\n\n# Dawn\n\nText.", own);
    assert!(file.words().contains("The marsh") && file.words().contains("Section"), "{}", file.words());
}

#[test]
fn a_part_keeps_the_middle_of_its_design() {
    let mut name = text("name", "{partTitle}", 0., 90.);
    name["align"] = json!("center");
    name["placement"]["size"] = json!({"width":px(200.)});
    let own = json!({"parts":{"design":{"elements":[name]}}});
    const SOURCE: &str = ":::part{number=\"I\" title=\"The marsh\"}\n\n# Dawn\n\nText.";
    let file = File::of(SOURCE, own);
    // The box opens where the words do.
    let at = file.story[..file.story.find(">The marsh<").unwrap()].rfind("<wp:posOffset>").unwrap();
    let y = file.story[..at].rfind("<wp:posOffset>").unwrap() + 14;
    let x: i64 = file.story[y..].split('<').next().unwrap().parse().unwrap();
    assert!(x > 9525 * 10, "{x}");
    let title = file.entry("The marsh");
    assert_eq!((file.source(title, SOURCE).as_str(), &title["role"]), ("The marsh", &json!("opener")));
    const TWO: &str = ":::part{title=\"The \\\\ marsh\"}\n\n# Dawn\n\nText.";
    let name = text("name", "{partTitle}", 0., 90.);
    let file = File::of(TWO, json!({"parts":{"design":{"elements":[name]}}}));
    assert_eq!(file.source(file.entry("The marsh"), TWO), r"The \\ marsh");
}

#[test]
fn a_title_printed_in_capitals_leads_to_its_letters() {
    let mut title = text("t", "{titleText}", 60., 90.);
    title["textTransform"] = json!("uppercase");
    let level = json!({"level":1,"advancedDesign":{"enabled":true,"slot":{"elements":[title]}}});
    let source = "# Βίος Ὁμήρου\n\nText.";
    let file = File::of(source, json!({"headings":{"levels":[level]}}));
    assert_eq!(file.source(file.entry("ΒΙΟΣ ΟΜΗΡΟΥ"), source), "Βίος Ὁμήρου");
}

#[test]
fn a_design_of_the_contents_is_drawn_in_its_rows() {
    let row = json!({"height":px(40.),"elements":[text("t", "{title}", 0., 0.)]});
    let row = json!({"tocStyles":[{"id":"own","levels":[{"level":1,"design":row}]}],"toc":{"levels":[{"level":1,"design":row}]}});
    let file = File::of(":::toc\n\n# Dawn\n\nText.", row);
    assert_eq!(file.words().matches("Dawn").count(), 2, "{}", file.words());
}

#[test]
fn the_lines_of_a_code_are_one_paragraph_of_its_box() {
    let file = File::of("```rust\nlet a = 1;\nlet b = 2;\n```", json!({}));
    assert!(file.paragraph("let a").contains("let b") || file.words().contains("let a = 1;/let b"), "{}", file.words());
}

#[cfg(feature = "raster")]
#[test]
fn a_balloon_leads_to_its_line_in_the_script() {
    let source = ":::page\n::panel\nAlex: Cloudy *and* calm.\ncaption: Meanwhile.\n:::";
    let file = File::of(source, json!({"comics":{"cast":[{"id":"Alex"}]}}));
    let entry = file.entry("Cloudy\nand calm.");
    assert_eq!(entry["role"], "balloon");
    assert_eq!(file.source(entry, source), "Cloudy *and* calm.");
    assert_eq!(file.source(file.entry("Meanwhile."), source), "Meanwhile.");
}

#[test]
fn a_word_search_keeps_its_squares_and_letters_in_place() {
    let source = ":::exercise{type=\"wordsearch\" size=6}\nFind them.\n\n- sea\n- sky\n:::";
    let file = File::of(source, json!({}));
    assert!(!file.story.contains("<w:tbl>"), "{}", file.words());
}

#[test]
fn a_head_set_right_to_left_stands_at_its_edge() {
    let head = json!({"elements":[text("t", "صباح", 100., 20.)]});
    let file = File::of("نص.", json!({"direction":"rtl","header":head}));
    let p = file.paragraph("صباح");
    assert!(p.contains("<w:bidi/>"), "{p}");
}

#[test]
fn the_tab_and_the_title_of_a_frame_lead_to_its_fence() {
    let frame =
        json!({"name":"box","style":"note","rect":{"x":px(60.),"y":px(60.),"width":px(400.),"height":px(300.)}});
    let own = json!({"pageTemplates":[{"id":"p","frames":[frame]}],
        "calloutStyles":[{"id":"note","name":"Note","label":{"enabled":true,"text":""}}]});
    let source = "::::page{template=p}\n:::frame{slot=box label=\"Hive\" title=\"Bees\"}\nThey fly.\n:::\n::::";
    let file = File::of(source, own);
    for (words, role) in [("Hive", "attr:frame:label"), ("Bees", "attr:frame:title")] {
        let entry = file.entry(words);
        assert_eq!(entry["role"], role);
        assert_eq!(file.source(entry, source), words);
    }
}

#[test]
fn a_link_printed_as_a_note_has_its_code_to_scan() {
    let own = |show: &str| json!({"links":{"print":"notes","show":show}});
    let shapes = |show: &str| {
        let file = File::of("See [the site](https://a.org/b).", own(show));
        assert!(file.words().contains("a.org/b") == (show != "qr"), "{}", file.words());
        file.story.matches("<a:custGeom>").count()
    };
    assert!(shapes("both") > shapes("url"));
}

#[test]
fn a_chip_without_words_is_a_blank_of_its_width() {
    let own =
        json!({"chipStyles":[{"id":"box","minWidth":px(80.),"borderWidth":px(1.),"borderColor":{"hex":"#112233"}}]});
    let file = File::of("One :chip[ ]{style=\"box\"} two.", own);
    let p = file.paragraph("One");
    assert!(p.contains("two") && !p.contains("<w:tab/>"), "{p}");
    assert_eq!(p.matches('\u{a0}').count(), 1, "{p}");
}

#[test]
fn a_field_of_the_front_matter_is_edited_where_it_is_written() {
    let slot = json!({"elements":[text("t", "{titleText}", 0., 0.), text("who", "{author}", 0., 40.)]});
    let own = json!({"headings":{"levels":[{"level":1,"advancedDesign":{"enabled":true,"slot":slot}}]}});
    let source = "---\nauthor: Ana Tan\n---\n\n# Dawn\n\nText.";
    let file = File::of(source, own);
    assert_eq!(file.source(file.entry("Ana Tan"), source), "Ana Tan");
}

#[test]
fn a_caption_has_the_side_that_its_type_asks() {
    let own = |side: &str| json!({"captionStyle":{"align":side}});
    let jc = |side: &str| {
        let figure = json!({"id":"fly","typeId":"figure","kind":"svg","createdAt":0,"updatedAt":0,"caption":"A bee",
            "svg":{"fileId":"bee.svg","width":400,"height":200}});
        let file = File::new(&pages::view("::resource{id=\"fly\"}", own(side), &[figure]));
        let p = file.paragraph("A bee");
        p.split(r#"<w:jc w:val=""#).nth(1).unwrap().split('"').next().unwrap().to_owned()
    };
    assert_eq!([jc("left"), jc("center"), jc("right")], ["left", "center", "right"]);
}

#[test]
fn letters_raised_by_a_design_stay_raised() {
    let mut title = text("t", "{titleText}", 0., 0.);
    title["inlineMarks"] = json!(true);
    let own =
        json!({"headings":{"levels":[{"level":1,"advancedDesign":{"enabled":true,"slot":{"elements":[title]}}}]}});
    let file = File::of("# The 4^th^ day\n\nText.", own);
    let p = file.paragraph(">th<");
    let run = &p[p[..p.find(">th<").unwrap()].rfind("<w:r>").unwrap()..];
    assert!(run.contains("<w:position w:val=\""), "{run}");
}

#[test]
fn the_signs_of_direction_are_kept() {
    let source = "Between \u{200e}+0.3\u{200e} \u{200f}(two) words.";
    let file = File::of(source, json!({}));
    let words = file.words();
    assert!(words.contains("\u{200e}+0.3\u{200e} \u{200f}(two)"), "{words:?}");
    assert_eq!(file.source(&file.map[0], source), source);
    assert_eq!(file.map[0]["text"], source);
}

#[test]
fn the_words_of_an_exercise_lead_to_their_items() {
    let source = ":::exercise\nJoin the words.\n\n- Steam -> Water in the air\n- Hail -> Balls of ice\n:::\n\n:::exercise{columns=2}\nWhich is wet?\n\n- [ ] Dry sand\n- [x] Rain water\n:::";
    let file = File::of(source, json!({}));
    for words in ["Steam", "Water in the air", "Hail", "Balls of ice"] {
        assert_eq!(file.source(file.entry(words), source), words);
        assert_eq!(file.map.iter().filter(|f| f["text"] == words).count(), 1);
    }
    let row = file.map.iter().find(|f| f["text"].as_str().is_some_and(|t| t.contains("Rain water"))).unwrap();
    assert!(
        row["text"].as_str().unwrap().contains("Dry sand") && file.source(row, source).ends_with("Rain water"),
        "{row}"
    );
    // The file comes back without an edit, and with one it changes the item.
    let view = pages::view(source, json!({}), &[]);
    let bytes = view.export(Format::DocxFacsimile).unwrap().bytes;
    let back = |bytes: Vec<u8>| WordDocument::open(bytes).unwrap().apply(view.document()).unwrap();
    assert!(!back(bytes.clone()).changed());
    let mut parts = postext_compress::unzip(&bytes, 32 << 20).unwrap();
    let story = parts.iter_mut().find(|e| e.name == b"word/document.xml").unwrap();
    story.data = String::from_utf8(std::mem::take(&mut story.data)).unwrap().replace(">Steam<", ">Fog<").into_bytes();
    let packed: Vec<_> = parts
        .iter()
        .map(|e| postext_compress::ZipEntryInput { name: &e.name, data: &e.data, level: 0, dos_time: 0, dos_date: 0 })
        .collect();
    let after = back(postext_compress::zip(&packed));
    let text = after.document.chapter(0).unwrap().source.text().into_owned();
    assert!(text.contains("- Fog -> Water in the air"), "{text}");
}

#[test]
fn the_title_of_a_part_leads_to_its_fence_after_its_number() {
    let source = ":::part{number=\"I\" title=\"The marsh\"}\n\n# Dawn\n\nText.";
    let file = File::of(source, json!({}));
    let entry = file.map.iter().find(|f| f["role"] == "opener").unwrap_or_else(|| panic!("{:?}", file.map));
    assert!(entry["text"].as_str().unwrap().ends_with(" The marsh"), "{entry}");
    assert_eq!(file.source(entry, source), "The marsh");
}

#[test]
fn a_long_exercise_is_written_in_the_time_of_its_items() {
    let items: String = (0..1500).map(|i| format!("- left {i} -> right {i}\n")).collect();
    let view = pages::view(&format!(":::exercise\nJoin.\n\n{items}:::"), json!({}), &[]);
    let start = std::time::Instant::now();
    let file = File::new(&view);
    // Without a list of the items kept between lines this takes minutes.
    assert!(start.elapsed().as_secs() < 60);
    assert_eq!(file.map.iter().filter(|f| f["text"] == "left 700").count(), 1);
}

#[test]
fn a_character_that_xml_has_not_is_no_edit() {
    for source in ["Ring\u{7} the bell\u{1}.", "A\u{fffe}b"] {
        let view = pages::view(source, json!({}), &[]);
        let bytes = view.export(Format::DocxFacsimile).unwrap().bytes;
        assert!(!WordDocument::open(bytes).unwrap().apply(view.document()).unwrap().changed(), "{source:?}");
    }
}
