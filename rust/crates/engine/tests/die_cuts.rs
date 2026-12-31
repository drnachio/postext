//! Holes through the pages, in what is painted and published.
#![cfg(all(feature = "pdf", feature = "raster"))]
#[path = "common/pages.rs"]
mod pages;
use pages::{STORY, document, engine, px, view};
use postext_engine::{
    CancellationToken, Edit, ExportOptions, Format, Snapshot,
    preflight::{Check, Level},
    publication::Rasterizer,
};
use serde_json::{Value, json};

const TEXT: &str = "One.\n\n:::pagebreak\n\nTwo.\n\n:::pagebreak\n\nThree.";

/// A round hole through the first leaf, at the foot of its front.
fn cut(more: Value) -> Value {
    let mut config = json!({
        "page":{"width":px(600.),"height":px(460.),"backgroundColor":{"hex":"#ffffff"},
            "margins":{"top":px(60.),"bottom":px(60.),"left":px(60.),"right":px(60.)}},
        "dieCuts":{"shapes":[{"id":"sun","name":"Sun","shape":"circle","x":px(400.),"y":px(250.),"width":px(100.),"height":px(100.)}],
            "pages":[{"pages":"1","die":"sun"}]}});
    for (key, value) in more.as_object().unwrap() {
        config[key] = value.clone();
    }
    config
}
fn book(more: Value) -> Snapshot {
    let v = view(TEXT, cut(more), &[]);
    assert_eq!(v.page_count(), 3);
    v
}
fn pdf(v: &Snapshot, conformance: &[&str]) -> String {
    let mut options = ExportOptions::default();
    options.pdf.conformance = Some(conformance.iter().map(|s| s.to_string()).collect());
    String::from_utf8_lossy(&v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap().bytes)
        .into_owned()
}

#[test]
fn both_sides_of_the_leaf_have_the_hole() {
    let v = book(json!({}));
    let at = |n: usize| v.page(n).unwrap().die_cut.as_ref().map(|c| c.holes[0].bounds.x.round());
    assert_eq!([at(0), at(1), at(2)], [Some(400.), Some(100.), None]);
}

#[test]
fn a_pdf_draws_the_die_on_a_plate_of_its_own() {
    let file = pdf(&book(json!({})), &[]);
    for part in ["/Separation /Die /DeviceCMYK", "/C1 [0 1 0 0]", "/OCProperties", "/Name (Die line)", "/OPM 1"] {
        assert!(file.contains(part), "{part}");
    }
    let own = json!({"print":{"dieLine":{"ink":"Cut Contour","cmyk":{"c":50}}}});
    let file = pdf(&book(own), &[]);
    assert!(file.contains("/Separation /Cut#20Contour /DeviceCMYK") && file.contains("/C1 [0.5 0 0 0]"));
    // Optional content came after the version that PDF/A-1 is based on, and a
    // screen archive explains no process colour.
    let file = pdf(&book(json!({})), &["pdfa-1b"]);
    assert!(file.contains("/Separation /Die /DeviceRGB") && !file.contains("/OCG"));
    for config in [json!({"print":{"dieLine":{"output":"none"}}}), json!({"dieCuts":{}})] {
        let file = pdf(&book(config), &[]);
        assert!(!file.contains("/Separation") && !file.contains("/OCG") && !file.contains("/Properties"));
    }
}

#[test]
fn a_picture_of_the_page_is_empty_in_its_holes() {
    let v = book(json!({}));
    let draw = |page, beneath| {
        let options = ExportOptions { page, beneath, dpi: v.styles().page.dpi, ..Default::default() };
        let b = Rasterizer::new(&v).render(&options, &CancellationToken::new()).unwrap();
        move |x: u32, y: u32| {
            let i = 4 * (y * b.width + x) as usize;
            [b.rgba[i], b.rgba[i + 1], b.rgba[i + 2], b.rgba[i + 3]]
        }
    };
    let white = [255; 4];
    let front = draw(0, false);
    assert_eq!([front(450, 300)[3], front(405, 255)[3], front(390, 300)[3]], [0, 255, 255]);
    let back = draw(1, false);
    assert_eq!([back(150, 300)[3], back(450, 300)[3]], [0, 255]);
    // The third page shows from the front. Behind the back is the cover.
    let front = draw(0, true);
    assert_eq!([front(450, 300), front(390, 300)], [white; 2]);
    let edge = front(402, 300);
    assert!(edge[3] == 255 && edge[0] < 230, "{edge:?}");
    assert_eq!(draw(1, true)(150, 300), [0x3b, 0x38, 0x33, 255]);
}

#[test]
fn an_svg_clips_its_page_and_copies_the_one_below() {
    let v = book(json!({}));
    let svg = |beneath| {
        let options = ExportOptions { beneath, ..Default::default() };
        String::from_utf8(v.export_with(Format::Svg, &options, &CancellationToken::new(), |_| {}).unwrap().bytes)
            .unwrap()
    };
    let (alone, whole) = (svg(false), svg(true));
    assert_eq!(alone.matches("clip-rule=\"evenodd\"").count(), 1);
    assert!(whole.len() > alone.len());
    for s in [&alone, &whole] {
        assert_eq!(s.matches("<g").count(), s.matches("</g>").count());
        assert_eq!(s.matches("data-block=").count(), 1);
    }
}

#[test]
fn preflight_finds_what_a_die_maker_would_send_back() {
    let hole = |x: f64, y: f64| {
        json!({"dieCuts":{"shapes":[{"id":"a","shape":"rect","x":px(x),"y":px(y),"width":px(80.),"height":px(80.),"wrap":false}],
            "pages":[{"pages":"1","die":"a"},{"pages":"2","die":"b"}]}})
    };
    let found = |x, y| {
        let report = book(hole(x, y)).preflight().unwrap();
        let dies = report.issues.into_iter().filter(|i| i.kind().starts_with("dieCut"));
        dies.map(|i| (i.kind(), i.page, i.severity)).collect::<Vec<_>>()
    };
    let unknown = ("dieCutUnknown", 0, Level::Warning);
    assert_eq!(found(300., 250.), [unknown]);
    assert_eq!(found(2., 250.), [unknown, ("dieCutGutter", 0, Level::Critical), ("dieCutGutter", 1, Level::Critical)]);
    assert_eq!(found(515., 250.), [unknown, ("dieCutTrim", 0, Level::Warning), ("dieCutTrim", 1, Level::Warning)]);
    assert_eq!(found(550., 250.), [unknown, ("dieCutTrim", 0, Level::Critical), ("dieCutTrim", 1, Level::Critical)]);
    // The word of the first page is in the way.
    assert_eq!(found(60., 50.), [unknown, ("dieCutText", 0, Level::Warning)]);
}

#[test]
fn fences_that_ask_for_nothing_known_are_reported() {
    let text = ":::diecut{die=\"moon\"}\nOne.\n:::\n\n:::paper{type=\"glass\" grammage=\"90\"}\nTwo.\n:::";
    let v = view(text, cut(json!({})), &[]);
    let codes: Vec<_> = v.diagnostics().iter().map(|d| d.code).collect();
    assert_eq!(codes, ["dieCutUnknown", "paperAttributeInvalid"]);
    assert_eq!(v.page(1).unwrap().paper.as_ref().unwrap().grammage, Some(90.));
    let issues = v.preflight().unwrap().issues;
    let i = issues.iter().find(|i| i.kind() == "dieCutUnknown").unwrap();
    assert!(i.source.is_some());
}

#[test]
#[cfg(feature = "publication")]
fn an_indesign_package_brings_the_dies_back() {
    let corners = json!({"dieCuts":{"shapes":[
            {"id":"sun","name":"Sun","shape":"circle","x":px(400.),"y":px(250.),"width":px(100.),"height":px(100.)},
            {"id":"door","shape":"roundRect","x":px(100.),"y":px(250.),"width":px(60.),"height":px(90.),"radius":px(12.),"wrap":false}],
        "pages":[{"pages":"1","die":"sun"},{"pages":"3","die":"door"}],
        "corners":{"radius":px(20.),"edges":"fore"}},
        "print":{"dieLine":{"ink":"Troquel"}}});
    let bytes = book(corners).export(Format::Idml).unwrap().bytes;
    let source = postext_engine::publication::idml::Document::read(&bytes).unwrap();
    let back = source.import(&Default::default()).unwrap();
    let config = &back.config;
    let shapes = config["dieCuts"]["shapes"].as_array().unwrap();
    let kinds: Vec<_> = shapes.iter().map(|s| (s["id"].as_str().unwrap(), s["shape"].as_str().unwrap())).collect();
    assert_eq!(kinds, [("sun", "circle"), ("door", "roundRect")]);
    assert_eq!(shapes[1]["wrap"], false);
    // Rounding the fore edge is the default.
    assert!(config["dieCuts"]["corners"]["radius"]["value"].as_f64().unwrap() > 0.);
    assert_ne!(config["dieCuts"]["corners"]["edges"], "all");
    assert_eq!(config["print"]["dieLine"]["ink"], "Troquel");
}

/// Three sheets whose template cuts a hole under a frame that grows with its
/// text. Only the backs of the leaves ask for it.
fn template() -> (String, Value) {
    let hole = json!({"kind":"cut","id":"window","parity":"even","placement":{"anchor":{"to":"#story","edge":"below"},
        "size":{"width":px(40.),"height":px(40.)}}});
    let line = json!({"kind":"box","id":"line","style":{"backgroundColor":{"hex":"#aabbcc"}},
        "placement":{"anchor":{"to":"#story","edge":"below"},"size":{"width":px(200.),"height":px(4.)}}});
    let story = json!({"name":"story","flow":true,"width":px(200.),
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(30.),"y":px(0.)}}});
    let sheet = ["One.", "Two.", "Three."].map(|t| format!("::::page{{template=p}}\n{t}\n::::\n"));
    (sheet.join("\n"), json!({"pageTemplates":[{"id":"p","frames":[story],"decoration":{"elements":[hole, line]}}]}))
}

#[test]
fn a_page_is_delivered_with_the_holes_of_the_other_side() {
    let (text, config) = template();
    let mut holes = vec![];
    let compose = |event: postext_engine::Progress<'_>| {
        if let Some(page) = event.page {
            holes.push(page.die_cut.as_ref().map(|c| c.holes[0].bounds.x.round()));
        }
    };
    let doc = document(&text, config, &[]);
    engine().compose_with(&doc, &CancellationToken::new(), compose).unwrap();
    assert_eq!(holes, [Some(470.), Some(90.), None]);
}

#[test]
fn a_hole_follows_its_frame_in_an_edit() {
    let (mut text, config) = template();
    let mut session = engine().session(document(&text, config, &[])).unwrap();
    let mut view = session.compose().unwrap();
    for (from, to) in [("Two.", STORY), ("One.", STORY), ("bees", "wasps")] {
        let at = text.find(from).unwrap();
        view = session.edit(Edit::new(&view, 0, at..at + from.len(), to)).unwrap().snapshot;
        text.replace_range(at..at + from.len(), to);
        let fresh = engine().compose(view.document()).unwrap();
        for n in 0..3 {
            assert_eq!(view.page(n).unwrap().die_cut, fresh.page(n).unwrap().die_cut, "{from} {n}");
            assert_eq!(view.page(n).unwrap().decorations, fresh.page(n).unwrap().decorations, "{from} {n}");
        }
    }
    assert!(view.page(0).unwrap().die_cut.as_ref().unwrap().holes[0].bounds.y > 100.);
}

/// Lines stay clear of a hole on both sides of its leaf, whatever way the
/// page is read and whichever margin its binding side has.
#[test]
fn text_keeps_clear_of_a_hole_in_every_direction() {
    let text = [STORY; 9].join(" ");
    let latin = [text.as_str(); 3].join("\n\n");
    let own = |more: Value, wrap: Value| {
        let mut config = cut(json!({"dieCuts":{"shapes":[{"id":"a","shape":"circle","x":px(330.),"y":px(150.),
            "width":px(110.),"height":px(110.),"wrap":wrap}],"pages":[{"pages":"1","die":"a"}]}}));
        config["page"]["margins"] =
            json!({"top":px(60.),"bottom":px(60.),"left":px(40.),"right":px(90.),"mirror":true});
        for (key, value) in more.as_object().unwrap() {
            config[key] = value.clone();
        }
        config
    };
    for more in
        [json!({}), json!({"direction":"rtl"}), json!({"layout":{"layoutType":"single","writingMode":"vertical-rl"}})]
    {
        let over = |wrap: Value| {
            let v = view(&latin, own(more.clone(), wrap), &[]);
            assert!(v.page_count() >= 2, "{more}");
            let issues = v.preflight().unwrap().issues;
            issues.iter().filter(|i| i.kind() == "dieCutText").map(|i| i.page).collect::<Vec<_>>()
        };
        assert_eq!(over(json!(false)), [0, 1], "{more}");
        assert!(over(json!({"gap":px(8.)})).is_empty(), "{more}");
    }
}

/// The rest of a paragraph can have other letter spacing beside a hole that
/// is further down the page. It used to be sent under it without an end.
#[test]
fn a_paragraph_comes_to_a_hole_further_down() {
    let words = "The bees leave the hive early and fly over the wide garden while the gardener counts them one by one \
        until noon and writes the number in a small book kept under the bench by the door of the shed ";
    let long = words.repeat(4);
    let cut = |from: usize, to: usize| format!("{}.", long[from..to].trim());
    let text = [cut(0, 570), cut(190, 760), format!("- {}\n- {}\n- In a small", cut(0, 190), cut(190, 420))];
    let own = json!({
        "page":{"width":px(500.),"height":px(600.),"margins":{"top":px(50.),"bottom":px(50.),"left":px(50.),"right":px(90.)}},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.),"textAlign":"justify"},
        "dieCuts":{"shapes":[{"id":"a","shape":"rect","x":px(330.),"y":px(490.),"width":px(70.),"height":px(60.),"leaves":2}],
            "pages":[{"pages":"1","die":"a"}]}});
    let v = view(&text.join("\n\n"), own, &[]);
    assert!(v.preflight().unwrap().issues.iter().all(|i| i.kind() != "dieCutText"));
}

/// Boxes, titles and tables stand clear of a hole wherever it is in the
/// column, and none passes the foot. 1.x prints them over a hole that begins
/// under their head.
#[test]
fn boxes_titles_and_tables_stand_clear_of_holes() {
    let long = [STORY; 3].join(" ");
    let text = format!(
        "{STORY}\n\n:::callout{{type=\"note\"}}\n{STORY}\n:::\n\n:::callout{{type=\"note\" wrap=\"left\" width=\"0.3\"}}\n{STORY}\n:::\n\n\
        {long}\n\n## A title of some length over the hole of the page\n\n{STORY}\n\n| One | Two |\n| --- | --- |\n| Bees leave | the hive |\n\
        | They fly | over the garden |\n\n:::callout{{type=\"note\"}}\n{long}\n\n{long}\n:::\n\n{long}"
    );
    // One in the column, one at its edge and one that it does not touch.
    for (x, width) in [(180., 110.), (420., 40.), (20., 60.)] {
        for y in (40..=480).step_by(40).map(f64::from) {
            let own = json!({
                "page":{"width":px(900.),"height":px(600.),
                    "margins":{"top":px(50.),"bottom":px(50.),"left":px(50.),"right":px(50.)}},
                "layout":{"layoutType":"double","gutterWidth":px(24.)},
                "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.),"textAlign":"left"},
                "calloutStyles":[{"id":"note","label":{"enabled":false},"marginTop":px(12.),"marginBottom":px(12.)}],
                "dieCuts":{"shapes":[{"id":"a","shape":"rect","x":px(x),"y":px(y),"width":px(width),"height":px(70.),
                    "wrap":{"gap":px(4.)}}],"pages":[{"pages":"1","die":"a"}]}});
            let v = view(&text, own, &[]);
            assert!(v.page_count() >= 2);
            // Two pixels from the hole is less than its gap, but not over it.
            let cut = |c: &Check| matches!(c, Check::DieCutText { distance, .. } if *distance == 0.);
            assert!(!v.preflight().unwrap().issues.iter().any(|i| cut(&i.check)), "{x} {y}");
            for page in v.pages() {
                let deepest = page.fragments.iter().map(|f| f.bounds.bottom()).fold(0., f64::max);
                assert!(deepest <= 551., "{x} {y}: {deepest} on page {}", page.index);
            }
        }
    }
}

/// A table that stands upright in vertical text is divided between the
/// columns of a group. 1.x sets it whole, wider than they are.
#[test]
fn an_upright_table_in_columns_is_no_wider_than_they_are() {
    let rows = "| Bees leave the hive | early and fly | over the garden |\n".repeat(9);
    let text = format!(
        "{STORY}\n\n:::columns{{count=2}}\n| One | Two | Three |\n| --- | --- | --- |\n{rows}\n{STORY}\n:::\n\nAfter."
    );
    let own = json!({"layout":{"layoutType":"single","writingMode":"vertical-rl"},
        "page":{"width":px(600.),"height":px(460.),
            "margins":{"top":px(60.),"bottom":px(60.),"left":px(60.),"right":px(60.)}},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.)}});
    let v = view(&text, own, &[]);
    let tables = v.pages().flat_map(|p| p.fragments.iter()).filter_map(|f| match f.object.as_deref() {
        Some(postext_engine::vdt::Object::Table(_)) => Some(f.bounds),
        _ => None,
    });
    let tables: Vec<_> = tables.collect();
    assert!(tables.len() >= 2, "{tables:?}");
    // Half of the 340 pixels between the margins, less half a gutter.
    assert!(tables.iter().all(|b| b.height < 170. && b.y >= 59. && b.bottom() <= 401.), "{tables:?}");
}

/// Pages with a hole on each of the first ones.
fn pierced(text: &str, layout: &str, (x, y): (f64, f64), (width, height): (f64, f64)) -> Snapshot {
    let own = json!({
        "page":{"width":px(900.),"height":px(600.),
            "margins":{"top":px(50.),"bottom":px(50.),"left":px(50.),"right":px(50.)}},
        "layout":{"layoutType":layout,"gutterWidth":px(24.)},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.),"textAlign":"left"},
        "calloutStyles":[{"id":"note","label":{"enabled":false},"marginTop":px(12.),"marginBottom":px(12.)}],
        "dieCuts":{"shapes":[{"id":"a","shape":"rect","x":px(x),"y":px(y),"width":px(width),"height":px(height),
            "wrap":{"gap":px(4.)}}],"pages":[{"pages":"1-9","die":"a"}]}});
    let v = view(text, own, &[]);
    let over = |c: &Check| matches!(c, Check::DieCutText { distance, .. } if *distance == 0.);
    assert!(!v.preflight().unwrap().issues.iter().any(|i| over(&i.check)), "{x} {y}");
    v
}

/// A table that no column holds clear of the holes is divided at them. All
/// its rows are there once.
#[test]
fn a_long_table_is_divided_at_the_holes() {
    let rows: String = (0..60).map(|n| format!("| Bees {n} | leave the hive | early |\n")).collect();
    let text = format!("{STORY}\n\n| One | Two | Three |\n| --- | --- | --- |\n{rows}\n{STORY}");
    for y in [120., 200., 260., 333.] {
        let v = pierced(&text, "double", (180., y), (540., 60.));
        let tree = v.document_tree().to_string();
        for n in 0..60 {
            assert_eq!(tree.matches(&format!("\"text\":\"Bees {n}\"")).count(), 1, "row {n}, hole at {y}");
        }
    }
}

/// A hole does not leave a title alone at the foot of its column, with its
/// box in the next one.
#[test]
fn a_title_keeps_its_box_when_a_hole_takes_the_room() {
    let lead = [STORY; 3].join(" ");
    let code = "### Bees in the hive\n\n```\nlet a = 1;\nlet b = 2;\n```";
    for count in 1..=5 {
        let text = [&vec![lead.as_str(); count][..], &[code, &lead, &lead, &lead]].concat().join("\n\n");
        for y in (67..=520).step_by(10).map(f64::from) {
            let v = pierced(&text, "single", (370., y), (57., 100.));
            let blocks: Vec<_> = v.pages().flat_map(|p| p.fragments.iter().map(move |f| (p.index, f))).collect();
            let title =
                blocks.iter().position(|(_, f)| matches!(f.role, postext_engine::vdt::Role::Heading(_))).unwrap();
            assert_eq!(blocks[title].0, blocks[title + 1].0, "{count} paragraphs, hole at {y}");
        }
    }
}

#[test]
fn relief_measures_clearance_from_trim_and_crease_on_a_sheet_with_marks() {
    let (text, mut settings) = template();
    settings["page"] = pages::config(json!({}))["page"].clone();
    settings["page"]["dpi"] = json!(96);
    settings["page"]["cutLines"] = json!({"enabled":true,"foldMarks":[px(123.)]});
    let plate = |id: &str, process: &str, x: f64| {
        json!({
            "kind":"cut","id":id,"process":process,
            "placement":{"anchor":{"to":"container","edge":"top-left"},
              "offset":{"x":px(x-60.),"y":px(120.)},"size":{"width":px(40.),"height":px(40.)}}
        })
    };
    settings["pageTemplates"][0]["decoration"]["elements"] = json!([
        plate("edge", "emboss", 4.),
        plate("left", "deboss", 75.),
        plate("across", "emboss", 110.),
        plate("right", "deboss", 135.),
        plate("outside", "deboss", 565.)
    ]);
    let v = view(text.split("\n\n").next().unwrap(), settings, &[]);
    let report = v.preflight().unwrap();
    let issues: Vec<_> = report.issues.iter().filter(|i| i.kind().starts_with("relief")).collect();
    let wire = v.tree_preflight(&Default::default(), false, &CancellationToken::new()).unwrap();
    let printed: Vec<_> =
        wire.iter().filter(|v| matches!(v["kind"].as_str(), Some("reliefFold" | "reliefTrim"))).collect();
    assert_eq!(issues.len(), 4, "{issues:#?}");
    assert_eq!(printed.len(), issues.len());
    for ((issue, out), (kind, source, process, distance, severity)) in issues.iter().zip(printed).zip([
        ("reliefTrim", "edge", "emboss", 1.1, Level::Warning),
        ("reliefFold", "left", "deboss", 2.1, Level::Warning),
        ("reliefFold", "across", "emboss", 0., Level::Critical),
        ("reliefTrim", "outside", "deboss", -1.3, Level::Critical),
    ]) {
        assert_eq!(issue.severity, severity);
        assert_eq!(issue.kind(), kind);
        assert!(issue.rect.is_some());
        assert_eq!(issue.to_value(), *out);
        assert_eq!(out["source"], source);
        assert_eq!(out["process"], process);
        assert_eq!(out["distanceMm"], distance);
    }
}

/// A hole and the reflection of the hole on the other side can close
/// the line in the middle of a paragraph (#2794).
#[test]
fn overlapping_cuts_leave_no_words_in_a_zero_width_line() {
    let source = [STORY; 3].join(" ");
    for direction in ["ltr", "rtl"] {
        for prefix in ["", "- ", "> "] {
            for width in [140., 210.] {
                let config = json!({
                    "direction":direction,
                    "page":{"width":px(500.),"height":px(600.),
                        "margins":{"top":px(50.),"bottom":px(50.),"left":px(50.),"right":px(50.)}},
                    "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.),"textAlign":"justify"},
                    "dieCuts":{"shapes":[{"id":"a","shape":"rect","x":px(238.),"y":px(98.),"width":px(width),"height":px(80.),
                        "wrap":{"gap":px(10.)}}],"pages":[{"pages":"1-2","die":"a"}]}});
                let text = format!("{prefix}{source}\n\n:::pagebreak\n\nEnd.");
                let v = view(&text, config, &[]);
                let what = format!("{direction} '{prefix}' {width}");
                assert!((2..=3).contains(&v.page_count()), "{what}");
                let mut words = String::new();
                for page in v.pages() {
                    for (_, line) in page.lines() {
                        if line.role == postext_engine::vdt::LineRole::Body {
                            assert!(line.line.measure > 0., "{what} {:?}", line.text());
                            words.push_str(line.text());
                        }
                    }
                }
                let letters = |s: &str| s.chars().filter(char::is_ascii_alphabetic).collect::<String>();
                assert_eq!(letters(&words), letters(&format!("{source}End")), "{what}");
                assert!(!v.preflight().unwrap().issues.iter().any(|i| i.kind() == "dieCutText"), "{what}");
            }
        }
    }
}

/// A figure can cross the cut, while the words next to it can move
/// within the width that the figure already reserves for them.
#[test]
fn a_caption_finds_room_in_its_slot_on_either_face_of_the_leaf() {
    use postext_engine::vdt::LineRole;
    let source = "::resource{id=\"f\"}\n\nAfter.\n\n:::pagebreak\n\nEnd.";
    let caption = |v: &Snapshot| {
        let (page, f, l) = v
            .pages()
            .find_map(|p| p.lines().find(|(_, l)| l.role == LineRole::Caption).map(|(f, l)| (p, f, l)))
            .unwrap();
        assert!(l.text().contains("Bees"));
        let ink = f.transform.bounds(l.advance_bounds());
        (page.index, f.bounds, ink, l.line.measure)
    };
    for (direction, writing) in [("ltr", "horizontal-tb"), ("rtl", "horizontal-tb"), ("ltr", "vertical-rl")] {
        for position in ["here", "top", "bottom"] {
            let resource = json!({"id":"f","typeId":"figure","kind":"svg","caption":"Bees.",
                "svg":{"source":r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="80" viewBox="0 0 300 80"><rect width="300" height="80"/></svg>"#},
                "placement":{"position":position}});
            let own = json!({"direction":direction,"layout":{"layoutType":"single","writingMode":writing},
              "page":{"width":px(680.),"height":px(650.),"margins":{"top":px(50.),"bottom":px(50.),"left":px(50.),"right":px(50.)}},
              "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.)}});
            let compose = |config| view(source, config, std::slice::from_ref(&resource));
            let original = compose(own.clone());
            let (page, frame, at, measure) = caption(&original);
            let where_ = format!("{direction} {writing} {position}");
            let trial = |enabled: bool| {
                let mut config = own.clone();
                let wrap = if enabled { json!({"gap":px(8.)}) } else { json!(false) };
                let die = json!({"id":"a","shape":"rect","x":px(at.x+3.),"y":px(at.y),
                    "width":px(10.),"height":px(at.height),"wrap":wrap});
                config["dieCuts"] = json!({"shapes":[die],"pages":[{"pages":(page+1).to_string(),"die":"a"}]});
                compose(config)
            };
            let over = |v: &Snapshot| {
                v.preflight().unwrap().issues.iter().any(|i| {
                    matches!(&i.check,
                Check::DieCutText{text,..} if text.contains("Bees"))
                })
            };
            let ordinary = trial(false);
            assert!(over(&ordinary), "{where_} control");
            assert_eq!(caption(&ordinary).2, at);
            let kept = trial(true);
            let (now, box_, moved, width) = caption(&kept);
            assert!(!over(&kept), "{where_}");
            assert_eq!((now, box_, moved.y, moved.width, width), (page, frame, at.y, at.width, measure), "{where_}");
            assert!(moved.x >= frame.x - 0.01 && moved.right() <= frame.right() + 0.01, "{where_} {moved:?} {frame:?}");
        }
    }
}

/// The back of the first leaf is cut through the entire usable part of
/// a caption. The next column has room for the figure and all its words.
#[test]
fn a_floating_caption_with_no_clear_interval_uses_another_slot() {
    use postext_engine::vdt::LineRole;
    let resource = json!({"id":"f","typeId":"figure","kind":"svg","caption":"The garden.",
        "svg":{"width":300,"height":420,"source":r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="420" viewBox="0 0 300 420"><rect width="300" height="420"/></svg>"#},
        "placement":{"position":"top"}});
    let source = format!("{}As :ref{{id=\"f\"}} shows. {}", "Water flows. ".repeat(45), "Water flows. ".repeat(190));
    for layout in ["oneAndHalf", "double"] {
        let compose = |wrap: Value| {
            let config = json!({
              "layout":{"layoutType":layout,"writingMode":"vertical-rl","gutterWidth":px(24.)},
              "page":{"width":px(900.),"height":px(600.),"margins":{"top":px(50.),"bottom":px(50.),"left":px(50.),"right":px(50.),"mirror":true}},
              "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.)},
              "dieCuts":{"shapes":[{"id":"a","shape":"rect","x":px(104.),"y":px(279.),"width":px(107.),"height":px(94.),"wrap":wrap}],
                  "pages":[{"pages":"1","die":"a"}]}
            });
            view(&source, config, std::slice::from_ref(&resource))
        };
        let over = |v: &Snapshot| {
            v.preflight()
                .unwrap()
                .issues
                .iter()
                .any(|i| matches!(&i.check, Check::DieCutText{text,..} if text.contains("garden")))
        };
        let plain = compose(json!(false));
        assert!(over(&plain), "{layout} control");
        let kept = compose(json!({"gap":px(20.)}));
        let captions = kept
            .pages()
            .flat_map(|p| p.lines())
            .filter(|(_, l)| l.role == LineRole::Caption && l.text().contains("garden"))
            .count();
        assert_eq!(captions, 1, "{layout}");
        assert!(!over(&kept), "{layout}");
        assert_eq!(kept.pages().count(), plain.pages().count(), "{layout}");
    }
}

/// An inline picture can remain on its leaf if just the caption clears
/// the foot of the cut. The picture itself can cover the opening.
#[test]
fn an_inline_figure_keeps_its_caption_under_a_window() {
    use postext_engine::vdt::LineRole;
    let resource = json!({"id":"f","typeId":"figure","kind":"svg","caption":"The garden.",
        "svg":{"width":300,"height":420,"source":r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="420" viewBox="0 0 300 420"><rect width="300" height="420"/></svg>"#},
        "placement":{"position":"here","wrap":"start","width":0.5}});
    let source = "::resource{id=\"f\"}\n\nSome words.\n\n:::pagebreak\n\nEnd.";
    for direction in ["ltr", "rtl"] {
        let config = json!({
            "direction":direction,
            "page":{"width":px(500.),"height":px(600.),"margins":{"top":px(50.),"bottom":px(50.),"left":px(50.),"right":px(50.),"mirror":true}},
            "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.)},
            "dieCuts":{"shapes":[{"id":"a","shape":"roundRect","x":px(368.),"y":px(248.),"width":px(60.),"height":px(172.),"wrap":{"gap":px(20.)}}],
                "pages":[{"pages":"1-2","die":"a"}]}
        });
        let kept = view(source, config, std::slice::from_ref(&resource));
        let page = kept.pages().next().unwrap();
        let (f, caption) =
            page.lines().find(|(_, l)| l.role == LineRole::Caption && l.text().contains("garden")).unwrap();
        let at = f.transform.bounds(caption.advance_bounds());
        assert!(at.y >= 440. - 0.01 && at.bottom() <= 550.01, "{direction} {at:?}");
        assert!(!kept.preflight().unwrap().issues.iter().any(|i| i.kind() == "dieCutText"));
    }
}

/// A word can fit in the unindented strip but the first line cannot.
#[test]
fn the_indent_and_the_first_word_both_need_room() {
    let config = json!({
        "page":{"width":px(500.),"height":px(600.),
            "margins":{"top":px(50.),"bottom":px(50.),"left":px(50.),"right":px(50.)}},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.),"firstLineIndent":px(24.)},
        "dieCuts":{"shapes":[{"id":"a","shape":"rect","x":px(50.),"y":px(50.),"width":px(370.),"height":px(87.),
            "wrap":{"gap":px(10.)}}],"pages":[{"pages":"1","die":"a"}]}
    });
    let text = "The river runs for many miles.";
    let v = view(text, config, &[]);
    let page = v.pages().next().unwrap();
    let (frame, line) = page.lines().next().unwrap();
    let at = frame.transform.bounds(line.advance_bounds());
    assert_eq!(line.text(), text);
    assert!((at.x - 74.).abs() < 0.01 && (at.y - 147.).abs() < 0.01, "{at:?}");
    assert!((line.line.measure - 376.).abs() < 0.01);
}

/// A round hole touches the padding under the last row, not the words.
/// Skipping to another leaf would leave two needless empty pages.
#[test]
fn a_vertical_box_does_not_skip_a_leaf_for_its_padding() {
    let config = json!({
        "page":{"width":px(500.),"height":px(600.),
            "margins":{"top":px(50.),"bottom":px(50.),"left":px(50.),"right":px(50.)}},
        "layout":{"writingMode":"vertical-rl"},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16.),"lineHeight":px(20.),"textAlign":"justify"},
        "calloutStyles":[{"id":"note","label":{"enabled":false},"marginTop":px(12.),"marginBottom":px(12.)}],
        "dieCuts":{"shapes":[{"id":"a","shape":"ellipse","x":px(127.),"y":px(324.),"width":px(132.),"height":px(110.),
            "wrap":{"gap":px(4.)}}],"pages":[{"pages":"1-3","die":"a"}]}
    });
    let text = ":::callout{type=\"note\"}\nEvening tide the river rises in the hills and runs for many miles \
        through a dry valley before it meets the sea at a wide mouth where boats wait for the evening tide the river.\n:::\n\nEnd.";
    let v = view(text, config, &[]);
    assert_eq!(v.page_count(), 1);
    assert!(v.pages().next().unwrap().lines().any(|(_, l)| l.text().contains("Evening")));
    assert!(!v.preflight().unwrap().issues.iter().any(|i| i.kind() == "dieCutText"));
}
