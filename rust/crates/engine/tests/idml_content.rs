//! An IDML package has the content that the pages have, once each, with the
//! names that a designer looks for.
#![cfg(feature = "publication")]
use postext_engine::{
    CancellationToken, Chapter, Document, Engine, ExportOptions, Format, Snapshot, publication::idml,
};
use serde_json::{Value, json};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const ARABIC: &[u8] = include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf");

fn compose(text: &str, lang: &str, config: Value) -> Snapshot {
    let mut engine = Engine::new();
    for (name, data) in [("EB Garamond", ROMAN), ("Open Sans", ROMAN), ("Amiri", ARABIC)] {
        engine.register_font(name, data).unwrap();
    }
    engine.compose(&Document::book("Atlas", lang, vec![Chapter::new("a.md", "", text)], config).unwrap()).unwrap()
}
/// The parts of the package whose path starts with `folder`.
fn parts(view: &Snapshot, folder: &str) -> String {
    let options = ExportOptions { embed_fonts: false, ..Default::default() };
    let made = view.export_with(Format::Idml, &options, &CancellationToken::new(), |_| {}).unwrap();
    let package = idml::Package::open(&made.bytes).unwrap();
    let names: Vec<_> = package.names().filter(|n| n.starts_with(folder)).collect();
    names.into_iter().map(|n| package.text(n).unwrap().unwrap().to_string()).collect()
}
fn count(xml: &str, tag: &str) -> usize {
    xml.matches(&format!("<{tag} ")).count()
}
fn number(cell: &str, name: &str) -> usize {
    let (_, rest) = cell.split_once(&format!(" {name}=\"")).unwrap();
    rest.split_once('"').unwrap().0.parse().unwrap()
}

#[test]
fn each_part_of_a_cut_table_counts_its_own_rows() {
    let rows: String = (0..90).map(|n| format!("| {n} | {} |\n", n * 7)).collect();
    let config = json!({"tableStyle":{"overflow":"split"}});
    let view = compose(&format!("| A | B |\n| - | - |\n{rows}"), "en", config);
    let stories = parts(&view, "Stories/");
    let tables: Vec<_> = stories.split("<Table ").skip(1).collect();
    assert!(tables.len() > 1, "{}", view.page_count());
    for table in tables {
        let table = table.split_once("</Table>").unwrap().0;
        let (rows, columns) = (count(table, "Row"), count(table, "Column"));
        let mut covered = 0;
        for cell in table.split("<Cell ").skip(1) {
            let name = cell.split_once(" Name=\"").unwrap().1.split_once('"').unwrap().0;
            let (column, row) = name.split_once(':').unwrap();
            let (across, down) = (number(cell, "ColumnSpan"), number(cell, "RowSpan"));
            assert!(
                column.parse::<usize>().unwrap() + across <= columns && row.parse::<usize>().unwrap() + down <= rows
            );
            covered += across * down;
        }
        assert_eq!(covered, rows * columns);
    }
}

#[test]
fn the_paragraphs_of_an_exercise_have_styles_of_their_own() {
    let text = ":::exercise{type=arithmetic}\nWork these out.\n\n- 45 + 28\n- 63 + 19\n:::\n\n:::exercise\nPick one.\n\n- [x] Moss\n- [ ] Wolf\n:::";
    let styles = parts(&compose(text, "en", json!({})), "Resources/Styles");
    for name in ["instruction", "option", "frame-grid-0 title"] {
        assert!(
            styles.contains(&format!(" Name=\"__postext-ex-exercise-{name}")),
            "{name} {:?}",
            styles.split(" Name=\"").skip(1).map(|s| s.split('"').next()).collect::<Vec<_>>()
        );
    }
}

#[test]
fn operations_side_by_side_are_read_one_after_the_other() {
    let text = ":::exercise{type=arithmetic}\nWork these out.\n\n- 45 + 28\n- 63 + 19\n:::";
    let view = compose(text, "en", json!({}));
    let tree = view.document_tree();
    let mut digits = String::new();
    fn read(v: &Value, out: &mut String) {
        match v {
            Value::Object(o) => {
                if o.get("elementId").and_then(Value::as_str).is_some_and(|id| id.starts_with("cell-")) {
                    out.extend(o["lines"][0]["text"].as_str());
                }
                o.values().for_each(|v| read(v, out));
            }
            Value::Array(a) => a.iter().for_each(|v| read(v, out)),
            _ => (),
        }
    }
    read(&tree["pages"], &mut digits);
    assert!(digits.contains("45+2863+19"), "{digits}");
}

#[test]
fn a_chain_of_frames_has_the_styles_of_its_first_frame() {
    let frame = |name: &str, x: u32| {
        json!({"name":name,"width":{"value":50,"unit":"mm"},"height":{"value":30,"unit":"mm"},
            "placement":{"anchor":{"to":"container","edge":"top-left"},
                "offset":{"x":{"value":x,"unit":"mm"},"y":{"value":10,"unit":"mm"}}}})
    };
    let mut first = frame("first", 10);
    first["next"] = "second".into();
    let config = json!({"pageTemplates":[{"id":"p","area":"trim","frames":[first, frame("second", 80)]}]});
    let words = "The road passes the old school and crosses the river near the market. ".repeat(5);
    let view = compose(&format!("::::page{{template=p}}\n:::frame{{slot=first}}\n{words}\n:::\n::::"), "en", config);
    let styles = parts(&view, "Resources/Styles");
    assert!(styles.contains(" Name=\"first\"") && !styles.contains(" Name=\"second"), "{styles}");
}

#[test]
fn a_label_keeps_a_mark_of_direction_at_its_end() {
    let config = json!({"chipStyles":[{"id":"code","backgroundEnabled":true}],"bodyText":{"fontFamily":"Amiri"}});
    let view = compose("بسم :chip[الله.\u{200f}]{style=code} بسم الله.", "ar", config);
    assert!(parts(&view, "Stories/").contains('\u{200f}'));
}

#[test]
fn a_box_is_drawn_behind_its_words() {
    let config = json!({"calloutStyles":[{"id":"note","backgroundEnabled":true,
        "background":{"hex":"#ffeecc","model":"hex"}}]});
    let view = compose("Before.\n\n:::callout{type=note}\nIn the box.\n:::\n\nAfter.", "en", config);
    let spreads = parts(&view, "Spreads/") + &parts(&view, "Stories/");
    assert!(parts(&view, "Resources/Graphic").contains("255 238 204"));
    assert!(spreads.contains("FillColor=\"Color/R=255 G=238 B=204\""), "{spreads}");
    assert_eq!(spreads.matches(">box.<").count(), 1, "{spreads}");
}

#[test]
fn a_table_from_right_to_left_is_read_from_its_first_column() {
    let config = json!({"bodyText":{"fontFamily":"Amiri"}});
    let view = compose("| الأول | الثاني |\n| - | - |\n| 1 | 2 |", "ar", config);
    let stories = parts(&view, "Stories/");
    let table = stories.split_once("<Table ").expect("table").1.split_once("</Table>").unwrap().0;
    assert!(table.contains("TableDirection=\"RightToLeftDirection\""), "{table}");
    let first = table.split_once("Name=\"0:0\"").unwrap().1.split_once("</Cell>").unwrap().0;
    assert!(first.contains("الأول"), "{first}");
    assert!(table.find(">1<") < table.find(">2<"), "{table}");
}

#[test]
fn a_finished_task_is_struck_through() {
    let lines = |done: &str, config| count(&parts(&compose(done, "en", config), "Spreads/"), "GraphicLine");
    let plain = lines("- [ ] A task", json!({}));
    assert_eq!(lines("- [x] A task", json!({})), plain + 1);
    assert_eq!(lines("- [x] A task", json!({"unorderedLists":{"taskCompletedStrikethrough":false}})), plain);
}

#[test]
fn the_host_story_is_listed_before_each_anchored_box() {
    let view = compose(
        "Before.\n\n:::callout{type=note}\nA red box.\n:::\n\nMiddle.\n\n:::callout{type=note}\nA second box.\n:::\n\nAfter.",
        "en",
        json!({"calloutStyles":[{"id":"note","backgroundEnabled":true,
            "background":{"hex":"#ffeecc","model":"hex"}}]}),
    );
    let xml = parts(&view, "Stories/");
    assert_eq!(xml.matches("AnchoredPosition=\"Anchored\"").count(), 2);
    let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
    options.idml.line_breaks = idml::LineBreaks::Reflow;
    let file = view.export_with(Format::Idml, &options, &CancellationToken::new(), |_| {}).unwrap();
    let pkg = idml::Package::open(&file.bytes).unwrap();
    let above = pkg
        .names()
        .filter(|n| n.starts_with("Stories/"))
        .map(|n| pkg.text(n).unwrap().unwrap().matches("AnchoredPosition=\"AboveLine\"").count())
        .sum::<usize>();
    assert_eq!(above, 2);
    let map = parts(&view, "designmap.xml");
    let mut anchors = 0;
    for story in xml.split("<Story Self=\"").skip(1) {
        let host = story.split_once('"').unwrap().0;
        for frame in story.split("<TextFrame ").skip(1) {
            let child = frame.split_once("ParentStory=\"").unwrap().1.split_once('"').unwrap().0;
            let position = |id| map.find(&format!("src=\"Stories/Story_{id}.xml\"")).unwrap();
            assert!(position(host) < position(child), "{host} must precede {child}");
            anchors += 1;
        }
    }
    assert_eq!(anchors, 2);
}

#[test]
fn anchored_frames_share_an_object_style_that_retains_their_four_insets() {
    let px = |value| json!({"unit":"px","value":value});
    let view = compose(
        "Before.\n\n:::callout{type=note}\nA boxed line.\n:::\n\nMiddle.\n\n:::callout{type=note}\nA boxed line.\n:::\n\nAfter.",
        "en",
        json!({"calloutStyles":[{"id":"note","backgroundEnabled":true,
            "padding":{"left":px(18),"right":px(12),"top":px(6),"bottom":px(9)},
            "background":{"hex":"#ffeecc","model":"hex"}}]}),
    );
    for mode in [idml::LineBreaks::Keep, idml::LineBreaks::Reflow] {
        let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
        options.idml.line_breaks = mode;
        let file = view.export_with(Format::Idml, &options, &CancellationToken::new(), |_| {}).unwrap();
        let pkg = idml::Package::open(&file.bytes).unwrap();
        let xml = pkg.text("Resources/Styles.xml").unwrap().unwrap();
        let styles = roxmltree::Document::parse(&xml).unwrap();
        let mut ids = Vec::new();
        let insets = |node: roxmltree::Node<'_, '_>| {
            node.descendants()
                .find(|e| e.has_tag_name("InsetSpacing"))
                .unwrap()
                .children()
                .filter(|e| e.has_tag_name("ListItem"))
                .map(|e| e.text().unwrap().parse::<f64>().unwrap())
                .collect::<Vec<_>>()
        };
        for path in pkg.names().filter(|n| n.starts_with("Stories/")) {
            let story = pkg.text(path).unwrap().unwrap();
            let story = roxmltree::Document::parse(&story).unwrap();
            for frame in story.descendants().filter(|e| e.has_tag_name("TextFrame")) {
                let id = frame.attribute("AppliedObjectStyle").unwrap();
                let style = styles.descendants().find(|e| e.attribute("Self") == Some(id)).unwrap();
                assert_eq!(style.attribute("EnableTextFrameGeneralOptions"), Some("true"));
                let values = insets(frame);
                assert_eq!(values.len(), 4);
                assert_ne!(values[0], values[1]);
                assert_eq!(values, insets(style));
                ids.push(id.to_owned());
            }
        }
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[0], ids[1]);
    }
}

#[test]
fn the_frame_insets_are_four_indesign_units() {
    let view = compose("# Opening\n\nThe river flows.", "en", json!({"bodyText":{"textAlign":"left"}}));
    let xml = parts(&view, "Spreads/");
    let props = xml.split_once("<InsetSpacing type=\"list\">").unwrap().1.split_once("</InsetSpacing>").unwrap().0;
    let values: Vec<_> = props
        .split("<ListItem type=\"unit\">")
        .skip(1)
        .map(|s| s.split_once('<').unwrap().0.parse::<f64>().unwrap())
        .collect();
    assert_eq!(values.len(), 4);
    assert!(values.iter().any(|n| *n > 0.));
}

#[test]
fn the_initial_of_a_designed_frame_keeps_its_drop_without_lowering_the_body() {
    let frame = |name: &str, x: u32| {
        json!({"name":name,"width":{"value":50,"unit":"mm"},"height":{"value":45,"unit":"mm"},
            "placement":{"anchor":{"to":"container","edge":"top-left"},
                "offset":{"x":{"value":x,"unit":"mm"},"y":{"value":10,"unit":"mm"}}}})
    };
    let mut first = frame("left", 10);
    first["next"] = "right".into();
    let config = json!({"paragraphStyles":[{"id":"start","dropCap":{"lines":3}}],
        "pageTemplates":[{"id":"p","area":"trim","frames":[first,frame("right",80)]}]});
    let words = "The road passes the old school and crosses the river near the market. ".repeat(6);
    let view = compose(
        &format!(
            "::::page{{template=p}}\n:::frame{{slot=left}}\n:::paragraphs{{style=start}}\n{words}\n:::\n:::\n::::"
        ),
        "en",
        config,
    );
    let story = parts(&view, "Stories/");
    let initial = story.split_once("<Content>T</Content>").expect("separate initial").0;
    let applied = initial.rsplit_once("AppliedParagraphStyle=\"").unwrap().1.split_once('"').unwrap().0;
    let styles = parts(&view, "Resources/Styles");
    let paragraph = styles.split_once(&format!("Self=\"{applied}\"")).unwrap().1.split_once('>').unwrap().0;
    assert!(paragraph.contains("BaselineShift=\"-"), "{paragraph}");
    let spread = parts(&view, "Spreads/");
    let anchor = spread.split_once(" Name=\"left\"").unwrap().1.split_once("MinimumFirstBaselineOffset=\"").unwrap().1;
    let offset = anchor.split_once('"').unwrap().0.parse::<f64>().unwrap();
    assert!(offset > 0. && offset < 18., "{offset}");
}
