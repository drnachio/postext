//! What the editable Word file takes from the settings of the book: its
//! columns, its lists, its fonts and the styles that it names.
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;
use postext_engine::{Chapter, Document, Engine, FontDescriptor, Format};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const LORA: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");

type Parts = BTreeMap<String, String>;

fn parts(bytes: &[u8]) -> Parts {
    let list = postext_compress::unzip(bytes, 32 << 20).unwrap();
    list.into_iter()
        .map(|e| (String::from_utf8(e.name).unwrap(), String::from_utf8_lossy(&e.data).into_owned()))
        .collect()
}
fn book(lang: &str, source: &str, own: Value) -> Parts {
    let doc = Document::book("Notebook", lang, vec![Chapter::new("one.md", "First", source)], pages::config(own));
    parts(&doc.unwrap().manuscript().unwrap().export(Format::Docx).unwrap().bytes)
}
fn story(parts: &Parts) -> &str {
    &parts["word/document.xml"]
}
/// The definition of a style by its name.
fn style<'a>(parts: &'a Parts, name: &str) -> &'a str {
    let all = parts["word/styles.xml"].split("<w:style ");
    let name = format!(r#"<w:name w:val="{name}"/>"#);
    all.skip(1).find(|s| s.contains(&name)).unwrap_or_else(|| panic!("no style {name}"))
}
/// The families that the file carries, with their faces.
fn carried(parts: &Parts) -> Vec<(String, usize)> {
    let fonts = parts["word/fontTable.xml"].split("<w:font w:name=\"").skip(1);
    let own = fonts.map(|f| (f[..f.find('"').unwrap()].to_owned(), f.matches("<w:embed").count()));
    own.filter(|f| f.1 > 0).collect()
}

#[test]
fn a_file_carries_only_the_families_that_its_words_use() {
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans", "Source Code Pro"] {
        for (weight, italic) in [(400, false), (700, false), (400, true), (700, true)] {
            let mut face = FontDescriptor::new(family).style(weight, italic);
            face.redistributable = true;
            engine.register_font(face, LORA).unwrap();
        }
    }
    let own = json!({"bodyText":{"fontFamily":"Lora"},"headings":{"fontFamily":"Lora","fontWeight":700}});
    let doc = Document::markdown("# Dawn\n\nThe lamp is out.").with_config(pages::config(own)).unwrap();
    let file = doc.manuscript().unwrap().with_fonts(engine.fonts()).export(Format::Docx).unwrap();
    let used = carried(&parts(&file.bytes));
    assert!(used.iter().all(|(name, _)| name.starts_with("Lora")), "{used:?}");
    assert!(!used.is_empty());
}

#[test]
fn a_column_for_figures_is_room_in_the_margin() {
    let half = json!({"layout":{"layoutType":"oneAndHalf","sideColumnRole":"floats","sideColumnPercent":25,"gutterWidth":pages::px(20.)}});
    let one = book("en", "Text.", json!({}));
    let own = book("en", "Text.", half);
    assert!(!story(&own).contains(r#"w:num="2""#), "{}", story(&own));
    let right = |p: &Parts| -> i64 {
        let from = story(p).split(r#"w:right=""#).last().unwrap();
        from[..from.find('"').unwrap()].parse().unwrap()
    };
    assert!(right(&own) - right(&one) == 576 + 96, "{}", right(&own));
}

#[test]
fn a_language_that_divides_no_words_does_not_ask_for_it() {
    let on = json!({"bodyText":{"hyphenation":{"enabled":true}}});
    let asks = |lang: &str| {
        book(lang, "Text.", on.clone())["word/settings.xml"].contains(r#"<w:autoHyphenation w:val="true"/>"#)
    };
    assert!(asks("en") && !asks("ja") && !asks("ja-Latn"));
}

#[test]
fn tasks_have_the_box_of_their_state() {
    let file = book("en", "- [ ] Open\n- [x] Done\n\n1. One\n   - Deeper\n2. Two", json!({}));
    let xml = &file["word/numbering.xml"];
    assert!(xml.contains('☐') && xml.contains('☒') || xml.contains('□') && xml.contains('■'), "{xml}");
    // A number and a sign deeper in it are levels of one list.
    let story = story(&file);
    let list = |text: &str| {
        let from = &story[..story.find(&format!(">{text}<")).unwrap()];
        let from = &from[from.rfind(r#"<w:numId w:val=""#).unwrap() + 16..];
        from[..from.find('"').unwrap()].to_owned()
    };
    assert_eq!(list("One"), list("Deeper"));
    assert_eq!(list("One"), list("Two"));
    assert_ne!(list("Open"), list("Done"));
}

#[test]
fn the_dash_of_a_dialogue_has_the_space_that_was_written() {
    let file = book("es", "— Hola —dijo.", json!({}));
    assert!(story(&file).contains("— Hola —dijo."), "{}", story(&file));
}

#[test]
fn the_rows_of_a_contents_have_the_styles_of_an_editor() {
    let file = book("en", ":::toc{levels=\"1-2\"}\n\n# Dawn\n\nText.\n\n## Noon\n\nText.", json!({}));
    for (name, id) in [("toc 1", "TOC1"), ("toc 2", "TOC2")] {
        assert!(style(&file, name).contains(&format!(r#"w:styleId="{id}""#)));
        assert!(story(&file).contains(&format!(r#"<w:pStyle w:val="{id}"/>"#)));
    }
    assert!(file["word/settings.xml"].contains("<w:updateFields"));
}

#[test]
fn a_part_gives_its_colour_to_headings_labels_and_references() {
    let colour = |hex: &str| json!({"hex":hex,"model":"hex","paletteId":"band"});
    let own = json!({"colorPalette":[{"id":"band","name":"Band","value":{"hex":"#225588","model":"hex"}}],
        "headings":{"fontFamily":"Open Sans","fontWeight":600,"color":colour("#225588")},
        "bodyText":{"fontFamily":"EB Garamond","referenceColor":colour("#225588")}});
    let source = "# One\n\nA [link](https://example.net).\n\n:::part{title=\"Mud\" palette=\"band=#8c5e24\"}\n:::\n\n# Two\n\nA [link](https://example.net).";
    let file = book("en", source, own);
    let story = story(&file);
    let (before, after) = story.split_once(">Two<").unwrap();
    assert!(!before.contains(r#"<w:color w:val="8C5E24"/>"#));
    assert!(after.contains(r#"<w:color w:val="8C5E24"/>"#), "{after}");
    let heading = &before[before.rfind("<w:pStyle").unwrap()..];
    assert!(heading.starts_with(r#"<w:pStyle w:val="PostextHeading18C5E24"/>"#), "{heading}");
}

#[test]
fn the_start_of_a_design_is_on_the_right_of_an_arabic_page() {
    let text = |id: &str, content: &str, more: Value| {
        let mut e = json!({"id":id,"kind":"text","content":content,"align":"start",
            "placement":{"anchor":{"to":"container","edge":"top-left"},"size":{"width":"fill"}}});
        more.as_object().unwrap().iter().for_each(|(k, v)| e[k] = v.clone());
        e
    };
    let slot = json!({"elements":[text("title", "{titleText}", json!({})),
        text("other", "{attr.other}", json!({"direction":"ltr","placement":{"anchor":{"to":"#title","edge":"below"}}}))]});
    let own =
        json!({"direction":"rtl","headings":{"levels":[{"level":1,"advancedDesign":{"enabled":true,"slot":slot}}]}});
    let file = book("ar", "# \u{635}\u{628}\u{627}\u{62d} {other=\"Morning\"}\n\nText.", own);
    // Left is where a paragraph set from right to left starts.
    assert!(style(&file, "Postext Design L1 title").contains(r#"<w:jc w:val="left"/>"#));
    assert!(style(&file, "Postext Design L1 other").contains(r#"<w:jc w:val="right"/>"#));
}

#[test]
fn emphasis_takes_the_family_that_has_the_face() {
    let mut engine = Engine::new();
    for (weight, italic) in [(400, false), (500, false), (700, false), (400, true), (700, true)] {
        let mut face = FontDescriptor::new("Lora").style(weight, italic);
        face.redistributable = true;
        engine.register_font(face, LORA).unwrap();
    }
    let file = |weight: u16| {
        let own = json!({"bodyText":{"fontFamily":"Lora","fontWeight":weight}});
        let doc = Document::markdown("Some *slanted* words.\n\n- An **item**").with_config(pages::config(own)).unwrap();
        parts(&doc.manuscript().unwrap().with_fonts(engine.fonts()).export(Format::Docx).unwrap().bytes)
    };
    let run = |file: &Parts, word: &str| {
        let story = story(file);
        let at = story.find(&format!(">{word}<")).unwrap();
        story[story[..at].rfind("<w:r>").unwrap()..at].to_owned()
    };
    // The medium family has no italic and no bold. Word would draw them.
    let medium = file(500);
    for word in ["slanted", "item"] {
        assert!(run(&medium, word).contains(r#"<w:rFonts w:ascii="Lora PTX""#), "{}", run(&medium, word));
    }
    assert!(!run(&file(400), "slanted").contains("<w:rFonts"));
}

#[test]
fn emphasis_in_a_list_has_the_colours_of_the_text() {
    let own = json!({"bodyText":{"boldColor":{"hex":"#aa0000","model":"hex"}}});
    let file = book("en", "Some **words**.\n\n- An **item**", own);
    assert_eq!(story(&file).matches(r#"<w:color w:val="AA0000"/>"#).count(), 2, "{}", story(&file));
}

#[test]
fn captions_of_types_in_other_letters_keep_their_own_style() {
    let kind = |id: &str, hex: &str| json!({"id":id,"name":id,"captionPrefix":id,"captionStyle":{"color":{"hex":hex,"model":"hex"}}});
    let own = json!({"resourceTypes":[kind("图", "#ff0000"), kind("表", "#00ff00"), kind("note", "#0000ff")]});
    let table = |id: &str, kind: &str| {
        let rows = json!({"rows":[[{"content":"cell"}]],"headerRowCount":0,"columnWidths":[1]});
        json!({"id":id,"typeId":kind,"kind":"table","createdAt":0,"updatedAt":0,"caption":format!("Words {id}"),"table":{"model":rows}})
    };
    let text = "::resource{id=\"a\"}\n\n::resource{id=\"b\"}\n\n::resource{id=\"c\"}";
    let doc = pages::document(text, own, &[table("a", "图"), table("b", "表"), table("c", "note")]);
    let file = parts(&doc.manuscript().unwrap().export(Format::Docx).unwrap().bytes);
    for (id, name, hex) in [("a", "图", "FF0000"), ("b", "表", "00FF00"), ("c", "note", "0000FF")] {
        let own = style(&file, &format!("Caption: {name}"));
        assert!(own.contains(&format!(r#"<w:color w:val="{hex}"/>"#)), "{own}");
        let key = own.split(r#"w:styleId=""#).nth(1).unwrap().split('"').next().unwrap();
        assert!(story(&file).contains(&format!("Words {id}")));
        assert!(story(&file).contains(&format!(r#"<w:pStyle w:val="{key}"/>"#)), "{key}");
    }
}
