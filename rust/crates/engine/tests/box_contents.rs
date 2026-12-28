//! What stands beside and inside boxes, listings and exercises.
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;
use pages::{STORY, px, view};
use postext_engine::{
    Format, InlineBoxKind, Rect, Snapshot,
    vdt::{HeadingContent, LineRole, Object, Role},
};
use serde_json::{Value, json};

fn boxed(style: Value) -> Snapshot {
    let mut own = json!({"id":"tip","fontFamily":"EB Garamond","padding":{"top":px(10.),"right":px(10.),"bottom":px(10.),"left":px(10.)},
        "titleStyle":{"fontFamily":"Open Sans","fontWeight":600}});
    for (key, value) in style.as_object().unwrap() {
        own[key] = value.clone();
    }
    view(
        &format!("{STORY}\n\n:::callout{{style=tip title=\"Look\"}}\n{STORY}\n:::\n\n{STORY}"),
        json!({"calloutStyles":[own]}),
        &[],
    )
}

/// Frame of the box, left edge of its first line of text and its drawings.
fn frame(v: &Snapshot) -> (Rect, f64, Vec<Rect>) {
    let page = v.page(0).unwrap();
    let callout = page.fragments.iter().find_map(|f| f.callout.as_ref()).unwrap();
    let text = page.fragments.iter().find(|f| f.parent.is_some()).unwrap().lines[0].origin().x;
    let art = callout.art.iter().flat_map(|a| a.elements.iter()).map(|e| e.bounds).collect();
    (callout.backing, text, art)
}

#[test]
fn an_icon_takes_a_column_and_a_marker_stands_outside_the_box() {
    let (plain, text, none) = frame(&boxed(json!({})));
    assert!(none.is_empty());
    let icon = json!({"kind":"resource","resourceId":"bee","size":px(30.)});
    let v = boxed(json!({"icon":icon}));
    let (area, moved, art) = frame(&v);
    assert_eq!((area.x, area.width), (plain.x, plain.width));
    assert!(moved > text + 30.);
    let [icon] = art[..] else { panic!("{art:?}") };
    assert!(icon.x >= area.x && icon.right() <= moved && icon.height <= 30. + 1e-6);
    let page = v.page(0).unwrap();
    let callout = page.fragments.iter().find_map(|f| f.callout.as_ref()).unwrap();
    let HeadingContent::Image(img) = &callout.art.as_ref().unwrap().elements[0].content else { panic!() };
    assert!(img.decorative);
    assert!(page.image_placements().any(|(_, img)| img.file.as_deref() == Some("bee.svg")));

    let marker = json!({"kind":"glyph","glyph":"!","fontFamily":"Open Sans","size":px(30.),"gap":px(12.),"rule":{"enabled":true,"width":px(2.)}});
    let (area, _, art) = frame(&boxed(json!({"marker":marker})));
    assert!(area.x > plain.x && (area.right() - plain.right()).abs() < 1e-6);
    assert!(art.iter().all(|r| r.right() <= area.x + 1e-6), "{art:?} {area:?}");
}

#[test]
fn negative_padding_lets_the_text_leave_the_frame() {
    let (area, text, _) = frame(&boxed(json!({"padding":{"left":px(-12.),"right":px(-4.)}})));
    assert!((area.x - text - 12.).abs() < 1e-6, "{area:?} {text}");
}

fn code(callouts: Value) -> Value {
    let mut look = json!({"enabled":true,"fontFamily":"Open Sans","fontWeight":600});
    for (key, value) in callouts.as_object().unwrap() {
        look[key] = value.clone();
    }
    json!({"codeStyle":{"fontFamily":"Open Sans","fontSize":px(14.),"lineHeight":px(20.),"callouts":look}})
}
const LISTING: &str =
    "```python {id=code}\nx = 1  # <1>\ny = 2  # <2>\nz = 3  # <2>\n```\n1. First\n2. Second\n\nSee :conum[2] there.";

/// Words of each marker of the list, and of the line that cites a number.
fn explained(v: &Snapshot) -> (Vec<String>, String) {
    let pieces = || v.pages().flat_map(|p| p.fragments.iter());
    let all = || pieces().flat_map(|f| f.lines.iter());
    let items = || pieces().filter(|f| matches!(f.role, Role::ListItem(_))).flat_map(|f| f.lines.iter());
    let word = |l: &postext_engine::PlacedLine| l.line.accessible_text().into_owned();
    let cited = all().map(word).find(|t| t.starts_with("See")).unwrap();
    (items().filter(|l| l.role == LineRole::Marker).map(word).collect(), cited)
}

#[test]
fn a_listing_and_the_list_under_it_share_their_numbers() {
    let v = view(LISTING, code(json!({})), &[]);
    let words = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(explained(&v), (words(&["1", "2"]), "See 2 there.".into()));
    // The comment that carried the mark is gone from the code.
    let text = v.page(0).unwrap().fragments.iter().flat_map(|f| f.lines.iter()).map(|l| l.text()).collect::<String>();
    assert!(!text.contains('#') && !text.contains('<'), "{text}");

    let v = view(LISTING, code(json!({"show":"lines"})), &[]);
    assert_eq!(explained(&v), (words(&["Line 1", "Lines 2–3"]), "See lines 2–3 there.".into()));

    let v = view(LISTING, code(json!({"show":"none"})), &[]);
    let (marks, cited) = explained(&v);
    assert!(marks.is_empty(), "{marks:?}");
    assert_eq!(cited, "See 2 there.");
    assert!(!v.pages().any(|p| p.fragments.iter().any(|f| f.lines.iter().any(|l| l.text() == "First"))));
}

#[test]
fn bare_words_after_the_language_of_a_fence_are_its_title() {
    let title = |info: &str| {
        let v = view(&format!("```{info}\nx\n```"), json!({"codeStyle":{"fontFamily":"Open Sans"}}), &[]);
        let p = v.page(0).unwrap();
        p.fragments.iter().find_map(|f| f.callout.as_ref()).map_or(String::new(), |c| c.title.value.to_string())
    };
    assert_eq!(title("python Count the bees"), "Count the bees");
    assert_eq!(title("python {title=\"Named\"} Bare"), "Named");
    assert_eq!(title("python"), "");
}

#[test]
fn a_question_without_paper_and_a_list_after_a_writing_area() {
    let areas = |attrs: &str| {
        let v = view(&format!(":::exercise {{type=open {attrs}}}\nWhy?\n:::\n\n- One\n- Two"), json!({}), &[]);
        let page = v.page(0).unwrap();
        let height = page.fragments.iter().find_map(|f| match f.object.as_deref() {
            Some(Object::Table(t)) if t.answer.is_some() => Some(t.bounds.height),
            _ => None,
        });
        let foot = page.fragments.iter().filter(|f| f.object.is_some()).map(|f| f.bounds.bottom()).fold(0., f64::max);
        let item = page.fragments.iter().flat_map(|f| f.lines.iter()).find(|l| l.text() == "One").unwrap();
        (height.unwrap_or(0.), item.bounds.y - foot)
    };
    let (ruled, after) = areas("lines=3");
    assert!(ruled > 60. && after >= -1e-6, "{ruled} {after}");
    assert_eq!(areas("area=none").0, 0.);
}

fn captioned(symbol: &str) -> Snapshot {
    let figure = json!({"id":"fig","typeId":"figure","kind":"svg","createdAt":0,"updatedAt":0,"altText":"A field",
        "svg":{"fileId":"bee.svg","width":300,"height":60},"placement":{"position":"here"},
        "caption":format!("Look for {symbol} in it.")});
    view("Before.\n\n::resource{id=\"fig\"}\n\nAfter.", json!({}), &[figure])
}

#[test]
fn a_symbol_is_as_tall_as_a_capital_and_read_by_its_description() {
    let v = captioned(":icon[a bee]{resource=bee}");
    let page = v.page(0).unwrap();
    let line = page.fragments.iter().flat_map(|f| f.lines.iter()).find(|l| l.role == LineRole::Caption).unwrap();
    let chip = line.line.runs.iter().find_map(|r| r.chip.as_ref()).unwrap();
    assert_eq!(chip.kind, InlineBoxKind::Symbol);
    assert!(line.line.accessible_text().contains("Look for a bee in it."));
    let height = chip.ascent + chip.descent;
    assert!((chip.width - 2. * height).abs() < 1e-6 && (height - 0.75 * chip.size).abs() < 1.);
    let (at, img) = line.symbols().next().unwrap();
    assert_eq!(img.file.as_deref(), Some("bee.svg"));
    assert!(line.bounds.expand(0.5).contains(at.bounds(img.bounds).center()));

    let html = String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    assert!(html.contains("<img class=\"pt-symbol\"") && html.contains("alt=\"a bee\" src=\"data:image/svg+xml"));
    let html = String::from_utf8(
        captioned(":icon[star]{glyph=\"*\" color=#aa0000}").export(Format::HtmlReflowable).unwrap().bytes,
    )
    .unwrap();
    assert!(html.contains("role=\"img\" aria-label=\"star\"") && html.contains("color:#aa0000"), "{html}");
}

#[cfg(all(feature = "pdf", feature = "raster"))]
#[test]
fn a_symbol_is_a_figure_of_the_tagged_file_and_an_ornament_is_not() {
    let figures = |v: Snapshot| {
        let pdf = v.export(Format::Pdf).unwrap().bytes;
        String::from_utf8_lossy(&pdf).matches("/Placement /Inline").count()
    };
    let (named, plain) =
        (figures(captioned(":icon[a bee]{resource=bee}")), figures(captioned(":icon[]{resource=bee}")));
    assert_eq!((named, plain), (1, 0));
}

#[test]
fn the_art_of_a_box_reaches_the_editable_formats() {
    let v = boxed(json!({"icon":{"kind":"resource","resourceId":"bee","size":px(30.)}}));
    for format in [Format::DocxFacsimile, Format::Idml, Format::Html] {
        let bare = boxed(json!({})).export(format).unwrap().bytes.len();
        assert!(v.export(format).unwrap().bytes.len() > bare + 40, "{format:?}");
    }
}

#[test]
fn an_edit_of_a_listing_reaches_the_list_and_the_text_about_it() {
    let own = code(json!({"show":"lines"}));
    let mut session = pages::engine().session(pages::document(LISTING, own.clone(), &[])).unwrap();
    let before = session.compose().unwrap();
    let at = LISTING.find("y = 2").unwrap();
    let edited = session.edit(postext_engine::Edit::new(&before, 0, at..at, "w = 0\n")).unwrap().snapshot;
    let fresh = view(&LISTING.replace("y = 2", "w = 0\ny = 2"), own, &[]);
    assert_eq!(explained(&edited), explained(&fresh));
    assert_eq!(explained(&fresh).1, "See lines 3–4 there.");
}

#[test]
fn a_blank_keeps_the_space_its_answer_takes_beside_han_characters() {
    let advance = |answer: &str| {
        let text = format!(":::exercise {{type=gap lang=zh}}\n他[[{answer}]]走\n:::");
        let v = view(
            &text,
            json!({"bodyText":{"fontFamily":"EB Garamond","fontSize":px(18.),"lineHeight":px(24.),"cjk":{"autospace":true}}}),
            &[],
        );
        let line = v
            .page(0)
            .unwrap()
            .fragments
            .iter()
            .flat_map(|f| f.lines.iter())
            .find(|l| l.text().contains('走'))
            .unwrap()
            .line
            .clone();
        let blank = line.runs.iter().rev().find_map(|r| r.chip.as_ref()).unwrap().width;
        line.advance - blank
    };
    // A quarter of an em on each side.
    assert!((advance("bee") - advance("蜂") - 9.).abs() < 0.01);
}

#[test]
fn marks_stay_inside_a_box_of_a_vertical_page() {
    for icon in [
        json!({"kind":"resource","resourceId":"bee","size":px(30.)}),
        json!({"kind":"glyph","glyph":"!","fontFamily":"Open Sans","size":px(30.)}),
    ] {
        let style = json!({"id":"tip","fontFamily":"EB Garamond","icon":icon});
        let own = json!({"layout":{"layoutType":"single","writingMode":"vertical-rl"},"calloutStyles":[style]});
        let v = view(&format!(":::callout\n{STORY}\n:::"), own, &[]);
        let callout = v.page(0).unwrap().fragments.iter().find_map(|f| f.callout.clone()).unwrap();
        let art = callout.art.as_ref().unwrap();
        for drawn in art.elements.iter() {
            assert!(callout.backing.expand(0.01).contains(drawn.bounds.center()), "{:?}", drawn.bounds);
            assert!(drawn.bounds.right() <= callout.backing.right() + 0.01, "{:?} {:?}", drawn.bounds, callout.backing);
            if let HeadingContent::Image(img) = &drawn.content {
                assert!((img.bounds.width - 2. * img.bounds.height).abs() < 0.01, "{:?}", img.bounds);
            }
        }
    }
}

#[test]
fn the_text_a_design_sets_is_read_in_every_format() {
    let design = json!({"enabled":true,"setsContent":true,"slot":{"elements":[{"id":"t","kind":"text","content":"{boxText}",
        "fontFamily":"EB Garamond","fontSize":px(18.),"overflow":"wrap","width":px(300.),
        "placement":{"anchor":{"to":"container","edge":"top-left"},"size":{"width":px(300.)}}}]}});
    let style = json!({"id":"tip","fontFamily":"EB Garamond","design":design});
    let v = view(":::callout\nSoft wax\n\nand honey\n:::", json!({"calloutStyles":[style]}), &[]);
    let page = v.page(0).unwrap();
    let callout = page.fragments.iter().find_map(|f| f.callout.as_ref()).unwrap();
    assert_eq!(&*callout.art.as_ref().unwrap().printed, "Soft wax\nand honey");
    let html = String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    // As in 1.x, the box is its drawing, with the words for whoever cannot see it.
    assert!(html.contains("pt-callout-drawing") && html.contains("alt=\"Soft wax · and honey\""), "{html}");
    let html = String::from_utf8(v.export(Format::Html).unwrap().bytes).unwrap();
    assert!(html.contains("role=\"img\"") && html.contains("Soft wax"));
    #[cfg(feature = "pdf")]
    {
        let pdf = v.export(Format::Pdf).unwrap().bytes;
        assert!(String::from_utf8_lossy(&pdf).contains("/Alt"));
    }
}

#[test]
fn a_number_in_the_text_leads_to_its_listing() {
    let linked = |n: &str| {
        let v = view(&LISTING.replace(":conum[2]", &format!(":conum[{n}]")), code(json!({})), &[]);
        let html = String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
        let cited = html.split("See ").nth(1).unwrap();
        cited.starts_with("<a href=\"#") && cited.contains("pt-conum")
    };
    assert!(linked("2") && !linked("7"));
}

#[test]
fn a_callout_number_that_is_not_one_stays_as_written() {
    for bad in ["", "x", "00001", "-1"] {
        let v = view(&LISTING.replace(":conum[2]", &format!(":conum[{bad}]")), code(json!({})), &[]);
        assert_eq!(explained(&v).1, format!("See :conum[{bad}] there."));
    }
}

#[test]
fn a_listing_leaves_room_for_the_list_about_it() {
    let rows = (0..29).map(|i| if i < 3 { format!("a = {i}  # <{}>\n", i + 1) } else { format!("a = {i}\n") });
    let text =
        format!("{STORY}\n\n```python\n{}```\n1. First\n2. Second\n3. Third\n\n{STORY}", rows.collect::<String>());
    let with_code = |list: Value| {
        let v = view(&text, code(list), &[]);
        let first = v.pages().position(|p| p.fragments.iter().any(|f| matches!(f.role, Role::ListItem(_)))).unwrap();
        v.page(first).unwrap().fragments.iter().any(|f| f.callout.is_some())
    };
    assert!(with_code(json!({})));
    assert!(!with_code(json!({"list":{"keepWithListing":false}})));
}

#[test]
fn numbers_out_of_range_do_no_harm() {
    let own = || code(json!({"show":"lines"}));
    for start in ["9223372036854775807", "-9223372036854775808", "x"] {
        let v = view(&LISTING.replace("{id=code}", &format!("{{id=code start={start}}}")), own(), &[]);
        assert!(v.pages().count() > 0);
    }
    for symbol in ["resource=bee size=1e308", "resource=bee drop=1e308", "glyph=A size=nan", "line=\"\" size=-1"] {
        let v = captioned(&format!(":icon[a bee]{{{symbol}}}"));
        let lines: Vec<_> = v.pages().flat_map(|p| p.fragments.iter()).flat_map(|f| f.lines.iter()).collect();
        assert!(!lines.is_empty() && lines.iter().all(|l| l.bounds.width.is_finite()), "{symbol}");
    }
}

#[test]
fn a_box_that_goes_on_says_so_at_its_foot() {
    use postext_engine::vdt::{Decoration, DecorationSource};
    let story = vec![STORY; 40].join("\n\n");
    let lay = |on: bool| {
        view(
            &format!(":::callout{{style=tip title=\"Look\"}}\n{story}\n:::"),
            json!({"calloutStyles":[{"id":"tip","fontFamily":"EB Garamond","titleStyle":{"fontFamily":"Open Sans","fontWeight":600},
                "continuesMarkerEnabled":on,"continuesMarker":"Overleaf","continuesMarkerItalic":false}]}),
            &[],
        )
    };
    let v = lay(true);
    let count = v.pages().count();
    assert!(count > 1);
    for (i, page) in v.pages().enumerate() {
        let callout = page.fragments.iter().find_map(|f| f.callout.as_ref()).unwrap();
        let words: Vec<_> = page
            .decorations
            .iter()
            .zip(page.decoration_sources.iter())
            .filter(|(_, s)| **s == DecorationSource::Onward)
            .map(|(d, _)| if let Decoration::Text(l) = d { l } else { panic!("{d:?}") })
            .collect();
        if i + 1 == count {
            assert!(words.is_empty() && callout.onward.is_empty());
            continue;
        }
        let [line] = words[..] else { panic!("{words:?}") };
        assert_eq!(line.text(), "Overleaf");
        assert!(
            line.bounds.y >= callout.body.bottom() - 1e-6 && line.bounds.bottom() <= callout.backing.bottom() + 1e-6
        );
        // It ends where the lines of the box end.
        assert!((line.advance_bounds().right() - callout.body.right()).abs() < 1e-6);
    }
    let html = String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    assert!(!html.contains("Overleaf"));
    assert!(lay(false).pages().all(|p| !p.decoration_sources.contains(&DecorationSource::Onward)));
}

/// A table is upright in vertical text. One that is taller than the column
/// goes on to the next page within the sides and under the title of its box.
#[test]
fn a_long_upright_table_goes_on_with_its_box() {
    let rows: String = (0..20).map(|n| format!("| Bees {n} leave | early and fly | the garden |\n")).collect();
    let table = format!("| One | Two | Three |\n| --- | --- | --- |\n{rows}");
    let sides = json!({"top":px(15.),"right":px(10.),"bottom":px(15.),"left":px(10.)});
    let own = json!({"layout":{"layoutType":"single","writingMode":"vertical-rl"},
        "calloutStyles":[{"id":"tip","fontFamily":"EB Garamond","padding":sides}]});
    for open in [":::callout", ":::callout{title=\"Look\"}"] {
        let v = view(&format!("{STORY}\n\n{open}\n{table}:::\n\nThe end."), own.clone(), &[]);
        let (mut parts, mut shown) = (0, 0);
        for page in v.pages() {
            let sheet = page.trim;
            for f in page.fragments.iter().filter(|f| matches!(f.role, Role::Table | Role::Callout)) {
                let b = f.bounds;
                assert!(b.x >= sheet.x && b.right() <= sheet.right() && b.bottom() <= sheet.bottom(), "{open} {b:?}");
                if f.role == Role::Table {
                    parts += 1;
                    let words: Vec<_> = f.lines.iter().map(|l| l.text()).collect();
                    shown += (0..20).filter(|n| words.iter().any(|w| w.starts_with(&format!("Bees {n} ")))).count();
                }
            }
        }
        assert!(parts > 1 && shown == 20, "{open} {parts} {shown}");
        assert!(!v.diagnostics().iter().any(|d| d.code == "calloutOverflow"), "{open}");
    }
}
