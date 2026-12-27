//! Headings with a design in the frames of composed pages (#2786).
use postext_engine::{Chapter, Command, Document, Edit, Engine, Fragment, Page, Snapshot, vdt::Role};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const TEXT: &str = "The bees leave the hive early and fly over the wide garden while the gardener counts them.";

fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", FACE).unwrap();
    e
}
fn pt(n: f64) -> Value {
    json!({"unit":"pt","value":n})
}
fn at(x: f64, y: f64, width: Value) -> Value {
    json!({"anchor":{"to":"container","edge":"top-left"},"offset":{"x":pt(x),"y":pt(y)},"size":{"width":width}})
}
fn frame(name: &str, x: f64, y: f64, (width, height): (f64, f64)) -> Value {
    json!({"name":name,"width":pt(width),"height":pt(height),"placement":{
        "anchor":{"to":"trim","edge":"top-left"},"offset":{"x":pt(x),"y":pt(y)}}})
}
/// A band as deep as 40 points with the number, and the title beside it.
fn design() -> Value {
    let words = |id: &str, content: &str, place: Value| {
        json!({"kind":"text","id":id,"content":content,"fontFamily":"EB Garamond","fontSize":pt(12.),
            "align":"left","overflow":"wrap","placement":place})
    };
    json!({"enabled":true,"minHeight":pt(40.),"slot":{"elements":[
        {"kind":"box","id":"band","style":{"backgroundColor":{"hex":"#f6e0c3"}},"placement":{
            "anchor":{"to":"container","edge":"top-left"},"size":{"width":"fill","height":pt(40.)}}},
        words("number","{number}",at(4., 4., json!("auto"))),
        words("title","{titleText}",at(24., 4., pt(90.))),
        words("kicker","{attr.kicker}",at(120., 4., json!("auto"))),
    ]}})
}
fn book(source: &str, frames: Value, over: Value) -> Document {
    let base = json!({
        "page":{"dpi":72,"width":pt(400.),"height":pt(400.),
            "margins":{"top":pt(20.),"left":pt(20.),"bottom":pt(20.),"right":pt(20.)}},
        "layout":{"layoutType":"single"},"header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":pt(10.),"lineHeight":pt(12.),"textAlign":"left",
            "firstLineIndent":pt(0.),"hyphenation":{"enabled":false}},
        "headings":{"fontFamily":"EB Garamond","levels":[{"level":1,"span":"page","fontSize":pt(14.),
            "breakBefore":{"enabled":true,"parity":"any"},"marginTop":pt(0.),"marginBottom":pt(0.),
            "advancedDesign":design()}]},
        "pageTemplates":[{"id":"p","area":"trim","frames":frames}]
    });
    let config = postext_engine::merge_config(&base, &over);
    Document::book("Bees", "en", vec![Chapter::new("x.md", "", source)], config).unwrap()
}
fn page(slots: &[(&str, &str)]) -> String {
    let frames: String = slots.iter().map(|(name, text)| format!(":::frame{{slot={name}}}\n{text}\n:::\n\n")).collect();
    format!("::::page{{template=p}}\n{frames}::::\n")
}
fn titles(p: &Page) -> Vec<(usize, &Fragment)> {
    p.fragments.iter().enumerate().filter(|(_, f)| matches!(f.role, Role::Heading(_))).collect()
}
fn painted(v: &Snapshot, page: usize) -> String {
    let mut out = String::new();
    v.paint(page, None, |cmd| {
        if let Command::Glyphs(g) = cmd {
            out.push_str(g.text);
        }
        Ok(())
    })
    .unwrap();
    out
}
fn same(e: &Engine, v: &Snapshot) {
    let fresh = e.compose(v.document()).unwrap();
    assert_eq!(v.diagnostics(), fresh.diagnostics());
    assert!(v.pages().eq(fresh.pages()));
}

/// The design takes its place in the frame, is drawn once, and neither opens
/// a page nor spans one.
#[test]
fn a_frame_sets_records_and_paints_the_design_of_a_title() {
    let e = engine();
    let source = page(&[("a", &format!("{TEXT}\n\n# A wide garden {{kicker=\"Notes\"}}\n\n{TEXT}")), ("b", "# Hive")]);
    let frames = json!([frame("a", 30., 40., (160., 300.)), frame("b", 210., 40., (160., 300.))]);
    let v = e.compose(&book(&source, frames, json!({}))).unwrap();
    assert_eq!(v.page_count(), 1);
    let p = v.page(0).unwrap();
    let found = titles(p);
    assert_eq!(found.len(), 2);
    for (i, f) in &found {
        let band = p.heading_band(*i).unwrap();
        assert!(band.advanced && !band.opener);
        assert_eq!((f.bounds.width, f.bounds.height), (160., 40.));
        assert_eq!(band.bounds, f.bounds);
        assert_eq!(band.elements[0].bounds, f.bounds);
    }
    let (i, f) = found[0];
    let after = &p.fragments[i + 1];
    assert!(after.bounds.y >= f.bounds.bottom());
    assert_eq!(p.heading_band(i).unwrap().ordinary.len(), 1);
    let ink = painted(&v, 0);
    for words in ["A wide garden", "Notes", "Hive"] {
        assert_eq!(ink.matches(words).count(), 1, "{ink}");
    }
}

/// A story that goes on in a narrower frame, on this page or the next one,
/// sets its titles again at the new width.
#[test]
fn a_title_takes_the_width_of_the_frame_it_goes_on_in() {
    let e = engine();
    let text = [TEXT, "# One long title of the garden", TEXT, "# Another long title of the garden", TEXT].join("\n\n");
    let mut a = frame("a", 30., 40., (200., 100.));
    a["next"] = json!("b");
    let mut b = frame("b", 250., 40., (120., 100.));
    b["overflow"] = json!({"continueIn":"next-page","mark":false});
    let v = e.compose(&book(&page(&[("a", &text)]), json!([a, b]), json!({}))).unwrap();
    let mut seen = 0;
    for p in v.pages() {
        for frame in p.composed.iter().flat_map(|c| c.frames.iter()) {
            for i in frame.fragments.clone() {
                let Some(band) = p.heading_band(i) else { continue };
                seen += 1;
                assert_eq!(band.bounds.width, frame.rect.width);
                assert_eq!(band.elements[0].bounds.width, frame.rect.width);
                assert!(band.ordinary.iter().all(|l| l.bounds.right() <= frame.rect.right() + 0.01));
            }
        }
    }
    assert_eq!(seen, 2);
}

/// A frame that sets its text smaller draws the design as much smaller, and
/// what hangs from the paper still stands on it.
#[test]
fn a_design_shrinks_with_its_frame_and_keeps_its_place_on_the_paper() {
    let e = engine();
    let text = [TEXT, "# A wide garden", TEXT, TEXT].join("\n\n");
    for locale in ["en", "he"] {
        let mut a = frame("a", 60., 80., (160., 100.));
        a["fit"] = json!({"minScale":0.5});
        let mut design = design();
        design["slot"]["elements"][0]["placement"] = json!({"anchor":{"to":"page","edge":"top-left"},
            "size":{"width":"fill","height":pt(3.)}});
        let over = json!({"locale":locale,"headings":{"levels":[{"level":1,"advancedDesign":design}]}});
        let v = e.compose(&book(&page(&[("a", &text)]), json!([a]), over)).unwrap();
        let p = v.page(0).unwrap();
        let frame = &p.composed.as_ref().unwrap().frames[0];
        assert!(frame.scale < 1., "{}", frame.scale);
        let (i, f) = titles(p)[0];
        let mark = f.transform.bounds(p.heading_band(i).unwrap().elements[0].bounds);
        assert!((mark.x - p.trim.x).abs() < 0.01 && (mark.y - p.trim.y).abs() < 0.01, "{locale} {mark:?}");
        assert!((mark.width - p.trim.width).abs() < 0.01, "{locale} {mark:?}");
    }
}

/// The lines of a title go round a frame that pushes them.
#[test]
fn a_title_beside_a_frame_that_pushes_is_as_deep_as_its_lines() {
    let e = engine();
    let text = ["# A wide garden with a title of many words", TEXT].join("\n\n");
    let mut b = frame("b", 30., 40., (90., 80.));
    b["exclude"] = json!("push");
    let slots = page(&[("a", &text), ("b", "Hive")]);
    let v = e.compose(&book(&slots, json!([frame("a", 30., 40., (160., 300.)), b]), json!({}))).unwrap();
    let p = v.page(0).unwrap();
    let (i, f) = titles(p)[0];
    let band = p.heading_band(i).unwrap();
    assert!(band.ordinary.len() > 3, "{}", band.ordinary.len());
    assert!(f.bounds.height > 40. && p.fragments[i + 1].bounds.y >= f.bounds.bottom());
}

/// A box that need not keep together goes on in the next frame as wide, and
/// the design moves whole. The second frame starts at the title in the box.
#[test]
fn a_box_with_a_design_is_cut_between_frames() {
    let e = engine();
    let text = [":::callout{type=open}", TEXT, "# A wide garden", TEXT, "# Hive", TEXT, ":::"].join("\n\n");
    let mut a = frame("a", 30., 40., (150., 100.));
    a["next"] = json!("b");
    let over = json!({"calloutStyles":[{"id":"open","keepTogether":false,"splitMinLines":1}]});
    let source = page(&[("a", &text)]);
    let mut session = e.session(book(&source, json!([a, frame("b", 210., 40., (150., 300.))]), over)).unwrap();
    let v = session.compose().unwrap().clone();
    let p = v.page(0).unwrap();
    let frames = &p.composed.as_ref().unwrap().frames;
    let held = |k: usize| titles(p).iter().filter(|(i, _)| frames[k].fragments.contains(i)).count();
    assert_eq!(p.fragments.iter().filter(|f| f.callout.is_some()).count(), 2);
    assert_eq!(held(0) + held(1), 2);
    assert!(held(1) > 0 && frames[1].overflow == 0.);
    let start = v.frame_source(0, "b").unwrap().start.utf16;
    assert!(source[start..].starts_with("# "), "{}", &source[start..]);
    for (from, to) in
        [("A wide garden", "A very wide garden of many flowers"), ("Hive", "The hive"), ("fly over", "fly")]
    {
        let v = session.snapshot().unwrap().clone();
        let source = v.document().chapter(0).unwrap().source.text().into_owned();
        let at = source.find(from).unwrap();
        session.edit(Edit { revision: v.revision(), chapter: 0, bytes: at..at + from.len(), text: to }).unwrap();
        same(&e, session.snapshot().unwrap());
    }
}

/// An edit of a title, of the text before it and of its attribute gives the
/// pages of a new composition.
#[test]
fn an_edit_beside_a_design_in_a_frame_equals_a_new_composition() {
    let e = engine();
    let boxed = format!(":::callout\n# Boxed title\n\n{TEXT}\n:::");
    let text = [TEXT, "# One long title {kicker=\"Notes\"}", TEXT, &boxed, "# Another title", TEXT].join("\n\n");
    let mut a = frame("a", 30., 40., (180., 170.));
    a["next"] = json!("b");
    a["fit"] = json!({"minScale":0.8});
    let mut b = frame("b", 230., 40., (140., 120.));
    b["overflow"] = json!({"continueIn":"next-page"});
    let source = format!("# Body\n\nBefore.\n\n{}\n# After\n\nThe end.\n", page(&[("a", &text)]));
    let mut session = e.session(book(&source, json!([a, b]), json!({}))).unwrap();
    let v = session.compose().unwrap().clone();
    let held: usize = v.pages().filter(|p| p.composed.is_some()).map(|p| titles(p).len()).sum();
    assert_eq!(held, 3);
    same(&e, &v);
    for (from, to) in [
        ("One long title", "One much longer title of the wide garden"),
        ("Notes", "Other notes"),
        ("The bees leave", "The many busy bees of the south leave"),
        ("Boxed title", "Box"),
        ("Another title", "Another title that needs two or three lines in its frame"),
        ("Before", "Before this\n\n# New\n\nBefore"),
        ("much longer ", ""),
        ("# Another", "Another"),
    ] {
        let v = session.snapshot().unwrap().clone();
        let source = v.document().chapter(0).unwrap().source.text().into_owned();
        let start = source.find(from).unwrap_or_else(|| panic!("{from}"));
        let v = session.edit(Edit::new(&v, 0, start..start + from.len(), to)).unwrap().snapshot;
        same(&e, &v);
    }
}

/// Each way to publish the pages writes the words that the design prints.
#[cfg(feature = "publication")]
#[test]
fn the_exports_write_the_design() {
    use postext_engine::{CancellationToken, ExportOptions, Format};
    let e = engine();
    let source = page(&[("a", &format!("{TEXT}\n\n# Garden {{kicker=\"Kestrel\"}}\n\n{TEXT}"))]);
    let v = e.compose(&book(&source, json!([frame("a", 30., 40., (180., 300.))]), json!({}))).unwrap();
    for format in [Format::Html, Format::EpubFixed, Format::DocxFacsimile, Format::Idml] {
        let bytes = v.export_with(format, &ExportOptions::default(), &CancellationToken::new(), |_| {}).unwrap().bytes;
        let mut text = String::new();
        if bytes.starts_with(b"PK") {
            for file in postext_compress::unzip(&bytes, 64 << 20).unwrap() {
                text.push_str(&String::from_utf8_lossy(&file.data));
            }
        } else {
            text = String::from_utf8_lossy(&bytes).into_owned();
        }
        assert!(text.contains("Kestrel"), "{format:?}");
        assert!(text.to_lowercase().contains("f6e0c3") || text.contains("246 224 195"), "{format:?} has no band");
    }
}

/// The lines that each frame of the first page holds.
fn held(v: &Snapshot) -> Vec<usize> {
    let p = v.page(0).unwrap();
    let count =
        |f: &postext_engine::vdt::ComposedFrame| p.fragments[f.fragments.clone()].iter().map(|f| f.lines.len()).sum();
    p.composed.as_ref().unwrap().frames.iter().map(count).collect()
}

/// A title that ends the story weighs as many lines as its words take, so
/// the text before it stays in the first frame.
#[test]
fn a_title_with_a_design_weighs_its_lines_at_a_cut() {
    let e = engine();
    let text = [TEXT, "# A wide garden of the bees"].join("\n\n");
    let mut a = frame("a", 30., 40., (120., 62.));
    a["next"] = json!("b");
    let v =
        e.compose(&book(&page(&[("a", &text)]), json!([a, frame("b", 210., 40., (120., 200.))]), json!({}))).unwrap();
    assert_eq!(held(&v)[0], 3);
    let second = v.page(0).unwrap().composed.as_ref().unwrap().frames[1].fragments.clone();
    assert_eq!(titles(v.page(0).unwrap())[0].0, second.start);
}

/// A frame that can set its text smaller does so to keep whole a word wider
/// than its line, in the title or in the text, alone or in a chain.
#[test]
fn a_frame_shrinks_to_keep_a_word_whole() {
    let mut e = engine();
    let bold = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf");
    e.register_font(postext_engine::FontDescriptor::new("EB Garamond").style(700, false), &bold[..]).unwrap();
    let over = json!({"bodyText":{"textAlign":"justify","hyphenation":{"enabled":true}}});
    // The sizes that 1.x takes.
    for (text, wanted) in [
        (format!("# **Garden** extraordinarily\n\n{TEXT}"), [0.825, 0.825]),
        (format!("{TEXT}\n\nExtraordinarily so."), [0.75, 0.825]),
    ] {
        for linked in [false, true] {
            let wide = if text.starts_with('#') { 74. } else { 44. };
            let mut a = frame("a", 30., 40., (wide, 90.));
            a["fit"] = json!({"minScale":0.5});
            let mut frames = vec![a];
            if linked {
                frames[0]["next"] = json!("b");
                let mut b = frame("b", 210., 40., (wide, 200.));
                b["fit"] = json!({"minScale":0.5});
                frames.push(b);
            } else {
                frames[0]["height"] = pt(300.);
            }
            let source = page(&[("a", &text)]);
            let mut session = e.session(book(&source, json!(frames), over.clone())).unwrap();
            let v = session.compose().unwrap().clone();
            let word = "extraordinarily";
            let scale = v.page(0).unwrap().composed.as_ref().unwrap().frames[0].scale;
            assert!((scale - wanted[usize::from(linked)]).abs() < 1e-9, "{linked} {scale} {text}");
            // Without the long word the text returns to its size.
            let at = source.to_lowercase().find(word).unwrap();
            let v = session.edit(Edit::new(&v, 0, at..at + word.len(), "word")).unwrap().snapshot;
            same(&e, &v);
            assert_eq!(v.page(0).unwrap().composed.as_ref().unwrap().frames[0].scale, 1.);
            let v = session.edit(Edit::new(&v, 0, at..at + 4, word)).unwrap().snapshot;
            same(&e, &v);
        }
    }
}

/// A hidden title leaves the space between its neighbours as it was.
#[test]
fn a_hidden_title_adds_no_space_in_a_frame() {
    let e = engine();
    let over = json!({"bodyText":{"paragraphSpacing":pt(6.)},"headingStyles":[{"id":"quiet","hidden":true}],
        "headings":{"levels":[{"level":1,"marginBottom":pt(8.)}]}});
    let place = |text: &str| {
        let frames = json!([frame("a", 30., 40., (160., 300.))]);
        let v = e.compose(&book(&page(&[("a", text)]), frames, over.clone())).unwrap();
        let p = v.page(0).unwrap();
        (p.fragments.last().unwrap().bounds, titles(p).last().map(|(_, f)| f.bounds.y))
    };
    for before in [TEXT, "# Garden"] {
        let plain = place(&format!("{before}\n\n{TEXT}"));
        let (last, quiet) = place(&format!("{before}\n\n# Quiet {{style=quiet}}\n\n{TEXT}"));
        assert_eq!(last, plain.0);
        let foot = if before == TEXT { 76. } else { 80. };
        assert!((quiet.unwrap() - foot).abs() < 0.1, "{quiet:?}");
    }
}

/// A word wider than its line in a design of a vertical page is divided by
/// its letters, with no hyphen.
#[test]
fn a_vertical_design_divides_a_wide_word_by_letters() {
    let e = engine();
    let mut large = design();
    large["slot"]["elements"][2]["fontSize"] = pt(20.);
    let over = json!({"headings":{"levels":[{"level":1,"advancedDesign":large}]},"layout":{"layoutType":"single","writingMode":"vertical-rl"},
        "bodyText":{"textAlign":"justify","hyphenation":{"enabled":true}}});
    let v = e
        .compose(&book(&page(&[("a", "# Extraordinarily **wide**")]), json!([frame("a", 30., 40., (300., 60.))]), over))
        .unwrap();
    let p = v.page(0).unwrap();
    let title = &titles(p)[0].1.lines;
    let cut = title.iter().find(|l| l.line.word_divided.is_some()).expect("a divided word");
    assert_eq!(cut.text(), "Extraordin");
}
