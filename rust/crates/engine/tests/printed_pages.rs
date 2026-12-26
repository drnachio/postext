//! What the comparison of the printed pages of the public books with 1.x
//! found (#2764).
use postext_engine::{
    Chapter, Document, Engine, Rect, Snapshot,
    paint::{Command, LetterInk},
    vdt::{Decoration, DecorationSource, GeneratedKind},
};
use serde_json::{Value, json};

fn px(value: f64) -> Value {
    json!({"unit":"px","value":value})
}

fn engine() -> Engine {
    let mut e = Engine::new();
    for data in [
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..],
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400i.ttf")[..],
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf")[..],
    ] {
        e.register_font("EB Garamond", data).unwrap();
    }
    let emoji =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/color/noto-emoji-colrv1-subset.ttf");
    e.register_font("Noto Color Emoji", emoji.as_slice()).unwrap();
    e
}

/// Pages of 700 by 400 px with sides of 50 and text of 20 on 40.
fn view(markdown: &str, locale: &str, config: Value) -> Snapshot {
    let side = px(50.);
    let mut settings = json!({
        "page": {"width":px(700.),"height":px(400.),"dpi":150,
            "margins":{"top":side,"bottom":side,"left":side,"right":side}},
        "header":{"elements":[]},"footer":{"elements":[]},
        "layout": {"layoutType":"single"},
        "bodyText": {"fontFamily":"EB Garamond","fontSize":px(20.),"lineHeight":px(40.),"textAlign":"left",
            "firstLineIndent":px(0.),"hyphenation":{"enabled":false}},
    });
    for (part, values) in config.as_object().unwrap() {
        match values.as_object() {
            Some(values) => values.iter().for_each(|(key, value)| settings[part][key] = value.clone()),
            None => settings[part] = values.clone(),
        }
    }
    let chapter = Chapter::new("source.md", "", markdown);
    engine().compose(&Document::book("Book", locale, vec![chapter], settings).unwrap()).unwrap()
}

fn rules(v: &Snapshot, page: usize) -> Vec<Rect> {
    let page = v.page(page).unwrap();
    let painted = page.decorations.iter().zip(page.decoration_sources.iter());
    painted
        .filter(|(_, source)| matches!(source, DecorationSource::ColumnRule))
        .map(|(d, _)| match d {
            Decoration::Fill(bounds, _) => *bounds,
            other => panic!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_box_across_the_columns_divides_the_line_between_them() {
    let columns = json!({"layoutType":"double","gutterWidth":px(20.),
        "columnRule":{"enabled":true,"lineWidth":px(2.)}});
    let words = "One two three four five six seven eight nine ten. ".repeat(6);
    let plain = view(&words, "en", json!({"layout":columns}));
    assert_eq!(rules(&plain, 0).len(), 1);
    let styles = json!([{"id":"wide","span":"page"}]);
    let source = format!("{words}\n\n:::callout{{type=wide}}\nAcross.\n:::\n\n{words}");
    let boxed = view(&source, "en", json!({"layout":columns,"calloutStyles":styles}));
    let page =
        (0..boxed.page_count()).find(|&n| boxed.page(n).unwrap().lines().any(|(_, l)| l.text() == "Across.")).unwrap();
    let line = boxed.page(page).unwrap().lines().find(|(_, l)| l.text() == "Across.").unwrap().1.bounds;
    let found = rules(&boxed, page);
    assert!(!found.is_empty());
    for r in found {
        assert!(r.bottom() <= line.y + 0.01 || r.y >= line.bottom() - 0.01, "{r:?} {line:?}");
    }
}

#[test]
fn an_index_speaks_the_language_of_the_settings() {
    let source = "A quince:index{term=quince see=pears}.\n\n:::index\n:::";
    let v = view(source, "en", json!({"locale":"es"}));
    let entries = v.reading_order().filter_map(|i| i.first.generated.clone());
    let text: Vec<_> =
        entries.filter(|g| matches!(g.kind, GeneratedKind::Index(_))).map(|g| g.text.value.to_string()).collect();
    assert!(text.iter().any(|t| t.contains("Véase")), "{text:?}");
}

#[test]
fn a_line_that_opens_with_a_bracket_ends_where_the_column_does() {
    let vertical = json!({"layout":{"writingMode":"vertical-rl"},"bodyText":{"firstLineIndent":px(20.)}});
    let source = ":::paragraphs{align=end}\n（天地玄黃）\n:::\n\n:::paragraphs{align=end}\n天地玄黃\n:::";
    let v = view(source, "ja", vertical);
    let ends: Vec<_> = v
        .page(0)
        .unwrap()
        .lines()
        .map(|(_, l)| (l.line.text.to_string(), l.line.offset + l.line.alignment + l.line.advance))
        .collect();
    assert_eq!(ends.len(), 2, "{ends:?}");
    assert!((ends[0].1 - ends[1].1).abs() < 0.01, "{ends:?}");
}

#[cfg(feature = "csl")]
mod cited {
    use super::*;
    const BIB: &str = "\n\n:::references{format=bibtex}\n@book{a, author={天地}, title={玄黃宇宙}, year=2020, edition={2}, publisher={洪荒}}\n:::\n";

    #[test]
    fn the_number_of_an_entry_stands_upright_in_vertical_text() {
        let config = json!({"layout":{"writingMode":"vertical-rl"},"citations":{"style":"ieee"}});
        let v = view(&format!("天地[@a]。{BIB}"), "zh", config);
        let (_, entry) = v.pages().flat_map(|p| p.lines()).find(|(_, l)| l.text().starts_with("[1]")).unwrap();
        let number = entry.line.runs.iter().find(|r| entry.text()[r.text.clone()] == *"1");
        assert!(number.is_some_and(|r| r.combined), "{:?}", entry.line.runs);
    }

    #[test]
    fn a_reference_is_written_in_the_variety_of_the_settings() {
        for (locale, word) in [("en-GB", "edn"), ("en-US", "ed.")] {
            let v = view(&format!("Read [@a].{BIB}"), "en", json!({"locale":locale}));
            let text: Vec<_> = v.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text().to_owned()).collect();
            assert!(text.iter().any(|t| t.contains(&format!("(2nd {word})"))), "{text:?}");
        }
    }

    #[test]
    fn a_list_of_works_stands_at_the_right_of_an_arabic_book() {
        let bib = "\n\n:::references{format=bibtex}\n@book{a, author={Cole, Les}, title={A book}, year=2020}\n:::\n";
        let v = view(&format!("كتاب [@a].{bib}"), "ar", json!({"locale":"ar","direction":"rtl"}));
        let (_, entry) = v.pages().flat_map(|p| p.lines()).find(|(_, l)| l.text().contains("A book")).unwrap();
        let end = entry.origin().x + entry.line.advance;
        assert!((end - 650.).abs() < 0.01, "{:?} {} {}", entry.origin(), entry.line.alignment, entry.line.advance);
    }
}

#[test]
fn a_letter_with_colors_is_drawn_and_stays_in_the_text() {
    let v = view("A 👑.", "en", json!({"bodyText":{"fontFamily":"EB Garamond, Noto Color Emoji"}}));
    let mut drawings = vec![];
    let mut hidden = 0;
    for command in v.display_list(0).unwrap().commands.iter() {
        match command {
            Command::Vector(area, svg, _) => drawings.push((*area, svg.to_string())),
            Command::Glyphs(letters) if letters.ink == LetterInk::Hidden => hidden += 1,
            _ => {}
        }
    }
    assert_eq!((drawings.len(), hidden), (1, 1));
    let (area, svg) = &drawings[0];
    assert!(area.width > 0. && svg.contains("fill=\"#"), "{svg}");
}

#[test]
fn an_exercise_takes_the_colors_of_its_part() {
    let ink = |palette: &str| {
        let source = format!(
            ":::part{{title=Sea page=false{palette}}}\n:::\n\n:::exercise\nPick one.\n\n- [x] Moss\n- [ ] Wolf\n:::"
        );
        let colors = json!([{"id":"main-color","name":"main","value":{"hex":"#005500","model":"hex"}}]);
        let v = view(&source, "en", json!({"colorPalette":colors}));
        let mut found = vec![];
        for page in 0..v.page_count() {
            found.extend(v.display_list(page).unwrap().commands.iter().map(|c| format!("{c:?}")));
        }
        let has = |r: u8, g: u8| found.iter().any(|c| c.contains(&format!("Color {{ r: {r}, g: {g}, b: 0, a: 255 }}")));
        (has(0xaa, 0), has(0, 0x55))
    };
    assert_eq!(ink(""), (false, true));
    assert_eq!(ink(" palette=\"main-color=#AA0000\""), (true, false));
}
