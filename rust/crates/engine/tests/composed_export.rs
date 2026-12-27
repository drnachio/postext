//! Word and IDML place the frames of a composed page as the page does.
#![cfg(feature = "publication")]
use postext_engine::{
    CancellationToken, Chapter, Document, Engine, ExportOptions, Format, Point, Rect, Snapshot,
    publication::idml::{Package, Spreads},
};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const DPI: f64 = 300.;

fn px(n: f64) -> Value {
    json!({"unit":"px","value":n})
}
fn compose(source: &str, templates: Value, options: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FACE).unwrap();
    let base = json!({
        "page":{"width":px(1000.),"height":px(1400.),"dpi":DPI},
        "layout":{"layoutType":"single"},"header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"textAlign":"left","fontFamily":"EB Garamond","fontSize":px(40.),"lineHeight":px(50.),
            "firstLineIndent":px(0.),"hyphenation":{"enabled":false}},
        "pageTemplates":templates});
    let config = postext_engine::merge_config(&base, &options);
    let doc = Document::book("Atlas", "en", vec![Chapter::new("x.md", "", source)], config).unwrap();
    engine.compose(&doc).unwrap()
}
fn frame(name: &str, x: f64, height: f64) -> Value {
    json!({"name":name,"width":px(480.),"height":px(height),
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(x),"y":px(113.)}}})
}
fn write(view: &Snapshot, format: Format, spreads: Spreads) -> Vec<u8> {
    let mut options = ExportOptions::default();
    options.idml.spreads = spreads;
    view.export_with(format, &options, &CancellationToken::new(), |_| {}).unwrap().bytes
}
fn word(view: &Snapshot) -> (String, Vec<String>) {
    let bytes = write(view, Format::DocxFacsimile, Spreads::Auto);
    let files = postext_compress::unzip(&bytes, 32 << 20).unwrap();
    let names = files.iter().map(|f| String::from_utf8(f.name.clone()).unwrap()).collect::<Vec<_>>();
    let at = names.iter().position(|n| n == "word/document.xml").unwrap();
    let xml = String::from_utf8(files[at].data.clone()).unwrap();
    (xml, names)
}
/// A drawing of a Word page in points, unturned, and its turn.
struct Drawing {
    role: String,
    page: usize,
    rect: Rect,
    turn: f64,
    text: String,
    size: Option<f64>,
    leading: Option<f64>,
}
fn drawings(xml: &str) -> Vec<Drawing> {
    let doc = roxmltree::Document::parse(xml).unwrap();
    let number = |n: Option<&str>| n.and_then(|s| s.parse::<f64>().ok());
    let mut out = vec![];
    let mut page = 0;
    let anchored = |n: &roxmltree::Node<'_, '_>| n.ancestors().skip(1).any(|a| a.has_tag_name_local("anchor"));
    for n in doc.descendants() {
        // The section of a page closes in the paragraph that anchors it.
        if n.has_tag_name_local("p") && !anchored(&n) {
            for a in n.descendants().filter(|a| a.has_tag_name_local("anchor")) {
                let find = |name: &str| a.descendants().find(|d| d.has_tag_name_local(name));
                let offsets =
                    a.descendants().filter(|d| d.has_tag_name_local("posOffset")).map(|d| number(d.text()).unwrap());
                let [x, y] = offsets.take(2).collect::<Vec<_>>()[..] else { panic!() };
                let extent = find("extent").unwrap();
                let side = |k| number(extent.attribute(k)).unwrap() / 12700.;
                let attr = |tag: &str, key: &str| {
                    let node = find(tag)?;
                    number(node.attributes().find(|a| a.name() == key).map(|a| a.value()))
                };
                let name = find("docPr").unwrap().attribute("name").unwrap();
                out.push(Drawing {
                    role: name.split(' ').nth(1).unwrap().into(),
                    page,
                    rect: Rect::new(x / 12700., y / 12700., side("cx"), side("cy")),
                    turn: attr("xfrm", "rot").unwrap_or(0.) / 60000.,
                    text: a.descendants().filter(|d| d.has_tag_name_local("t")).filter_map(|d| d.text()).collect(),
                    size: attr("sz", "val").map(|n| n / 2. * attr("w", "val").unwrap_or(100.) / 100.),
                    leading: a
                        .descendants()
                        .filter(|d| d.has_tag_name_local("spacing"))
                        .find_map(|d| number(d.attributes().find(|a| a.name() == "line").map(|a| a.value())))
                        .map(|n| n / 20.),
                });
            }
            if n.descendants().any(|d| d.has_tag_name_local("sectPr")) {
                page += 1;
            }
        }
    }
    out
}
trait Local {
    fn has_tag_name_local(&self, name: &str) -> bool;
}
impl Local for roxmltree::Node<'_, '_> {
    fn has_tag_name_local(&self, name: &str) -> bool {
        self.is_element() && self.tag_name().name() == name
    }
}
/// A text frame or a picture of a spread, in points from the top left
/// corner of the first page of the spread.
#[derive(Debug)]
struct Item {
    tag: String,
    name: String,
    id: String,
    next: String,
    rect: Rect,
    turn: f64,
    baseline: f64,
    text: String,
    spread: usize,
}
fn items(view: &Snapshot, spreads: Spreads) -> Vec<Item> {
    let bytes = write(view, Format::Idml, spreads);
    let package = Package::open(&bytes).unwrap();
    let story = |id: &str| {
        let xml = package.text(&format!("Stories/Story_{id}.xml")).unwrap().unwrap().to_string();
        let doc = roxmltree::Document::parse(&xml).unwrap();
        doc.descendants().filter(|n| n.has_tag_name("Content")).filter_map(|n| n.text()).collect::<String>()
    };
    let mut names = package.names().filter(|n| n.starts_with("Spreads/")).map(str::to_string).collect::<Vec<_>>();
    names.sort_by_key(|n| (n.len(), n.clone()));
    let mut out = vec![];
    for (spread, name) in names.iter().enumerate() {
        let xml = package.text(name).unwrap().unwrap().to_string();
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let numbers = |s: &str| s.split(' ').map(|n| n.parse::<f64>().unwrap()).collect::<Vec<_>>();
        let corner = doc.descendants().find(|n| n.has_tag_name("Page")).unwrap();
        let corner = numbers(corner.attribute("ItemTransform").unwrap());
        for n in doc.descendants().filter(|n| ["TextFrame", "Rectangle", "Polygon"].contains(&n.tag_name().name())) {
            let m = numbers(n.attribute("ItemTransform").unwrap());
            let points = n
                .descendants()
                .filter(|p| p.has_tag_name("PathPointType"))
                .map(|p| numbers(p.attribute("Anchor").unwrap()))
                .collect::<Vec<_>>();
            let of = |k: usize| points.iter().map(move |p| p[k]);
            let low = |k| of(k).fold(f64::INFINITY, f64::min);
            let high = |k| of(k).fold(f64::NEG_INFINITY, f64::max);
            let c = Point::new((low(0) + high(0)) / 2., (low(1) + high(1)) / 2.);
            let at = Point::new(m[0] * c.x + m[2] * c.y + m[4], m[1] * c.x + m[3] * c.y + m[5]);
            let (w, h) = (high(0) - low(0), high(1) - low(1));
            let baseline = n
                .descendants()
                .find_map(|p| p.attribute("MinimumFirstBaselineOffset"))
                .and_then(|s| s.parse().ok())
                .unwrap_or(0.);
            out.push(Item {
                tag: n.tag_name().name().into(),
                name: n.attribute("Name").unwrap_or_default().into(),
                id: n.attribute("Self").unwrap().into(),
                next: n.attribute("NextTextFrame").unwrap_or("n").into(),
                rect: Rect::new(at.x - w / 2. - corner[4], at.y - h / 2. - corner[5], w, h),
                turn: m[1].atan2(m[0]).to_degrees(),
                baseline,
                text: n.attribute("ParentStory").map(story).unwrap_or_default(),
                spread,
            });
        }
    }
    out
}
fn pt(n: f64) -> f64 {
    n * 72. / DPI
}
#[track_caller]
fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not {b}");
}

const SENTENCE: &str = "How does a map show the world? The answer depends on who draws it. ";

fn fitted(rotate: f64) -> Snapshot {
    let source = format!("::::page{{template=p}}\n{}\n\nSecond.\n::::", SENTENCE.repeat(2));
    let mut body = frame("body", 100., 230.);
    body["flow"] = true.into();
    body["rotate"] = rotate.into();
    let view = compose(&source, json!([{"id":"p","frames":[body]}]), json!({}));
    assert_eq!(view.page(0).unwrap().composed.as_ref().unwrap().frame("body").unwrap().scale, 0.9);
    view
}

#[test]
fn a_fitted_frame_keeps_its_size_and_place_in_word() {
    for rotate in [0., 90., 30.] {
        let view = fitted(rotate);
        let page = view.page(0).unwrap();
        let all = drawings(&word(&view).0);
        let texts = all.iter().filter(|d| d.role == "body").collect::<Vec<_>>();
        assert_eq!(texts.len(), 2);
        for (d, f) in texts.iter().zip(page.fragments.iter()) {
            near(d.size.unwrap(), pt(36.), 0.06);
            if f.lines.len() > 1 {
                near(d.leading.unwrap(), pt(45.), 0.05);
            }
            near(d.turn.rem_euclid(360.), rotate, 0.01);
            // The first baseline of the box, 0.8 of the leading below its
            // top, and the start of the lines, two points from its edge.
            let c = d.rect.center();
            let local = Point::new(d.rect.x + 2., d.rect.y + 0.8 * d.leading.unwrap());
            let (sin, cos) = d.turn.to_radians().sin_cos();
            let v = local - c;
            let at = Point::new(c.x + v.x * cos - v.y * sin, c.y + v.x * sin + v.y * cos);
            let line = &f.lines[0];
            let native = f.transform.apply(Point::new(line.origin().x, line.baseline()));
            near(at.x, pt(native.x), 0.1);
            near(at.y, pt(native.y), 0.1);
        }
    }
}

#[test]
fn a_fitted_frame_keeps_its_size_and_place_in_indesign() {
    for rotate in [0., 90., 30.] {
        let view = fitted(rotate);
        let page = view.page(0).unwrap();
        let frame = page.composed.as_ref().unwrap().frame("body").unwrap();
        let all = items(&view, Spreads::Auto);
        let [item] = &all[..] else { panic!("{all:?}") };
        assert_eq!((item.name.as_str(), item.tag.as_str()), ("body", "TextFrame"));
        assert!(item.text.ends_with("draws it.Second."), "{}", item.text);
        near(item.turn, rotate, 0.01);
        near(item.baseline, pt(36.), 0.01);
        let c = Point::new(pt(frame.rect.center().x), pt(frame.rect.center().y));
        if rotate == 0. {
            let line = &page.fragments[0].lines[0];
            let at = page.fragments[0].transform.apply(Point::new(line.origin().x, line.baseline()));
            near(item.rect.x, pt(at.x), 0.01);
            near(item.rect.y + item.baseline, pt(at.y), 0.01);
        } else {
            near(item.rect.center().x, c.x, 0.01);
            near(item.rect.center().y, c.y, 0.01);
            near(item.rect.width, pt(frame.rect.width), 0.01);
        }
        let bytes = write(&view, Format::Idml, Spreads::Auto);
        let package = Package::open(&bytes).unwrap();
        let styles = package.text("Resources/Styles.xml").unwrap().unwrap().to_string();
        assert!(styles.contains(r#"PointSize="8.64""#) && styles.contains(">10.8</Leading>"));
    }
}

#[test]
fn the_title_and_the_tab_shrink_with_the_words_of_their_frame() {
    let source = format!(
        "::::page{{template=p}}\n:::frame{{slot=box label=\"Hive\" title=\"Bees\"}}\n{}\n:::\n::::",
        SENTENCE.repeat(3)
    );
    let mut body = frame("box", 100., 330.);
    body["style"] = "note".into();
    let styles = json!({"calloutStyles":[{"id":"note","name":"Note",
        "label":{"enabled":true,"text":"","fontSize":px(30.)},"titleFontSize":px(44.),"backgroundColor":{"hex":"#eeeeee","model":"hex"}}]});
    let view = compose(&source, json!([{"id":"p","frames":[body]}]), styles);
    let page = view.page(0).unwrap();
    let frame = page.composed.as_ref().unwrap().frame("box").unwrap();
    let k = frame.scale;
    assert!(k < 1., "{k} {}", frame.overflow);
    let panel = frame.panel.as_ref().unwrap();
    let words = drawings(&word(&view).0);
    let frames = items(&view, Spreads::Auto);
    for line in panel.label.iter().chain(panel.title.iter()) {
        let start = frame.content_transform.apply(Point::new(line.origin().x, line.baseline()));
        let d = words.iter().find(|d| d.text == *line.line.text).unwrap();
        near(d.size.unwrap(), pt(line.line.runs[0].size * k), 0.06);
        near(d.rect.x + 2., pt(start.x), 0.1);
        near(d.rect.y + 0.8 * d.leading.unwrap(), pt(start.y), 0.1);
    }
    // InDesign has them at the start of the story of the frame.
    let first = &panel.label.as_ref().unwrap().line.text;
    let title = panel.title.iter().map(|l| &*l.line.text).collect::<String>();
    assert!(frames.iter().any(|i| i.text.starts_with(&format!("{title}{first}How does"))), "{frames:?}");
}

fn spread(content: &str, options: Value) -> Snapshot {
    let mut f = frame("band", 700., 189.);
    f["width"] = px(600.);
    f["crossGutter"] = true.into();
    let source = format!("::::page{{template=p spread}}\n:::frame{{slot=band}}\n{content}\n:::\n::::");
    let view = compose(&source, json!([{"id":"p","spread":true,"area":"trim","frames":[f]}]), options);
    assert_eq!(view.page_count(), 3);
    view
}

#[test]
fn the_words_of_a_spread_frame_are_in_word_once() {
    let view = spread("A line on both pages.", json!({}));
    let (xml, names) = word(&view);
    let all = drawings(&xml);
    let owner = view.page(1).unwrap().composed.as_ref().unwrap().frame("band").unwrap().facing.is_some();
    let (home, side) = if owner { (2, 1) } else { (1, 2) };
    let texts = all.iter().filter(|d| d.text.contains("both pages")).map(|d| (d.page, &*d.role)).collect::<Vec<_>>();
    assert_eq!(texts, [(home, "body")]);
    let copies = all.iter().filter(|d| d.role == "picture").collect::<Vec<_>>();
    let [copy] = &copies[..] else { panic!() };
    assert_eq!(copy.page, side);
    assert!(names.iter().any(|n| n.ends_with(".svg")));
    let frame = view.page(side).unwrap().composed.as_ref().unwrap().frame("band").unwrap();
    // Cut at the edge of the sheet, where the page meets the other one.
    let shown = frame.bounds().intersection(view.page(side).unwrap().bounds).unwrap();
    near(copy.rect.x, pt(shown.x), 0.1);
    near(copy.rect.width, pt(shown.width), 0.1);
    assert!(!xml.contains("descr=\"A line"));
}

#[test]
fn a_spread_frame_reaches_across_the_spine_in_indesign() {
    let view = spread("A line on both pages.", json!({"page":{"backgroundColor":{"hex":"#fff4dd","model":"hex"}}}));
    let home =
        if view.page(1).unwrap().composed.as_ref().unwrap().frame("band").unwrap().facing.is_some() { 2 } else { 1 };
    let frame = view.page(home).unwrap().composed.as_ref().unwrap().frame("band").unwrap();
    // The second and the third page lie side by side: one frame.
    let all = items(&view, Spreads::Facing);
    assert_eq!(all.iter().filter(|i| i.text.contains("both pages")).count(), 1);
    let at = all.iter().position(|i| i.name == "band").unwrap();
    let band = &all[at];
    let trim = view.page(home).unwrap().trim.width * (home - 1) as f64;
    near(band.rect.x, pt(frame.rect.x + trim), 0.2);
    assert!(band.rect.x < 240. && band.rect.right() > 240.);
    assert!(all.iter().all(|i| i.tag != "Rectangle" || i.name == "Paper"), "{all:?}");
    assert!(all.iter().rposition(|i| i.name == "Paper" && i.spread == band.spread).unwrap() < at);
    // One page a spread: the other half is a picture.
    let all = items(&view, Spreads::Single);
    assert_eq!(all.iter().filter(|i| i.text.contains("both pages")).count(), 1);
    let copies = all.iter().filter(|i| i.tag == "Rectangle" && i.name != "Paper").collect::<Vec<_>>();
    let [copy] = &copies[..] else { panic!("{all:?}") };
    assert_eq!(copy.spread, 3 - home);
}

#[test]
fn a_story_runs_through_its_frames_and_says_where_it_goes_on() {
    let source = format!("::::page{{template=p}}\n{}\n::::", format!("{SENTENCE}\n\n").repeat(6));
    let mut left = frame("left", 0., 175.);
    left["width"] = px(300.);
    left["flow"] = true.into();
    left["overflow"] = json!({"continueIn":"#right"});
    left["fit"] = json!({"shrinkText":false});
    let mut right = left.clone();
    right["name"] = "right".into();
    right["placement"]["offset"]["x"] = px(340.);
    right["flow"] = false.into();
    right["overflow"] = json!({"continueIn":"next-page"});
    let view = compose(&source, json!([{"id":"p","frames":[left, right]}]), json!({}));
    let sheet = view.page(0).unwrap().composed.as_ref().unwrap();
    assert_eq!(sheet.frame("left").unwrap().continues_to.as_deref(), Some(&*sheet.frame("right").unwrap().id));
    let all = items(&view, Spreads::Auto);
    let first = |name: &str| all.iter().find(|i| i.name == name).unwrap();
    assert_eq!(first("left").next, first("right").id);
    assert_eq!(first("left").text, first("right").text);
    let marks = view
        .pages()
        .flat_map(|p| p.composed.iter())
        .flat_map(|c| c.frames.iter())
        .map(|f| f.marks.len())
        .sum::<usize>();
    assert!(marks > 0);
    let mark = &sheet.frames.iter().find(|f| !f.marks.is_empty()).unwrap().marks[0];
    let label = &mark.line.text;
    assert_eq!(all.iter().filter(|i| i.text == **label).count(), marks);
    let written = drawings(&word(&view).0);
    let written = written.iter().filter(|d| d.role == "label" && d.text == **label).collect::<Vec<_>>();
    assert_eq!(written.len(), marks);
    near(written[0].rect.x + 2., pt(mark.origin().x), 0.1);
}

#[test]
fn a_picture_across_a_spread_is_placed_on_both_pages() {
    let svg: &[u8] =
        br##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="20"><rect width="60" height="20" fill="#227799"/></svg>"##;
    let mut f = frame("band", 700., 189.);
    f["width"] = px(600.);
    f["crossGutter"] = true.into();
    let chapter = "::::page{template=p spread}\n:::frame{slot=band}\n::resource{id=\"f\"}\n:::\n::::";
    let preset = json!({"id":"b","version":2,"name":"Atlas","locale":"en","configVersion":postext_engine::CONFIG_VERSION,
        "config":{"page":{"width":px(1000.),"height":px(1400.),"dpi":DPI},"layout":{"layoutType":"single"},
            "pageTemplates":[{"id":"p","spread":true,"area":"trim","frames":[f]}]},
        "chapters":[{"file":"x.md","title":"One"}],
        "resources":[{"id":"f","typeId":"figure","kind":"svg","createdAt":0,"altText":"A river",
            "svg":{"fileId":"f.svg","width":60,"height":20}}]});
    let files = std::collections::BTreeMap::<String, std::sync::Arc<[u8]>>::from([
        ("preset.json".into(), serde_json::to_vec(&preset).unwrap().into()),
        ("x.md".into(), chapter.as_bytes().into()),
        ("f.svg".into(), svg.into()),
    ]);
    let doc = postext_engine::OpenOptions::default().from_provider(std::sync::Arc::new(files)).unwrap();
    let mut engine = Engine::new();
    for family in ["EB Garamond", "Open Sans"] {
        engine.register_font(family, FACE).unwrap();
    }
    let view = engine.compose(&doc).unwrap();
    let (xml, _) = word(&view);
    let all = drawings(&xml);
    let pictures = all.iter().filter(|d| d.role == "picture").collect::<Vec<_>>();
    // The caption stands on the first page only, and so do its words.
    assert_eq!(pictures.iter().map(|d| d.page).collect::<Vec<_>>(), [1, 2]);
    near(pictures[0].rect.width, pictures[1].rect.width, 0.01);
    near(pictures[0].rect.x - pictures[1].rect.x, pt(view.page(1).unwrap().trim.width), 0.1);
    // Described once, in the anchor and in the picture of the first page.
    assert_eq!(xml.matches(r#"descr="A river""#).count(), 2);
    for (spreads, count) in [(Spreads::Facing, 1), (Spreads::Single, 2)] {
        assert_eq!(items(&view, spreads).iter().filter(|i| i.name == "A river").count(), count);
    }
}

#[test]
fn a_vertical_frame_is_a_vertical_text_frame_in_its_place() {
    for page_mode in ["horizontal-tb", "vertical-rl"] {
        for mode in ["horizontal-tb", "vertical-rl"] {
            let mut body = frame("body", 100., 300.);
            body["flow"] = true.into();
            body["writingMode"] = mode.into();
            let source = format!("::::page{{template=p}}\n{SENTENCE}\n::::");
            let options = json!({"layout":{"writingMode":page_mode}});
            let view = compose(&source, json!([{"id":"p","frames":[body]}]), options);
            let frame = view.page(0).unwrap().composed.as_ref().unwrap().frame("body").unwrap();
            let all = items(&view, Spreads::Auto);
            let item = all.iter().find(|i| i.name == "body").unwrap();
            near(item.turn, 0., 0.01);
            let r = item.rect;
            let native = frame.rect;
            // The writer leaves some room after the last line.
            assert!((r.x - pt(native.x)).abs() < 12.1 && (r.y - pt(native.y)).abs() < 0.1, "{mode} {r:?} {native:?}");
            assert!((r.width - pt(native.width)).abs() < 12.1, "{mode} {r:?} {native:?}");
        }
    }
}

#[test]
fn the_decoration_of_a_template_stays_on_its_page() {
    // The band lies under the running foot. Both stand on the page itself,
    // since no other page repeats them.
    let place = |y: f64| json!({"anchor":{"to":"page","edge":"bottom-left"},"offset":{"x":px(0.),"y":px(y)}});
    let band = json!({"id":"band","kind":"box","style":{"backgroundColor":{"hex":"#ddeeff"}},
        "placement":{"anchor":{"to":"page","edge":"bottom-left"},"size":{"width":px(1000.),"height":px(200.)}}});
    let foot = json!({"id":"foot","kind":"text","content":"Rivers {pageNumber}","placement":place(-80.)});
    let mut body = frame("body", 100., 300.);
    body["flow"] = true.into();
    let template = json!({"id":"p","frames":[body],"footer":{"elements":[foot]},"decoration":{"elements":[band]}});
    let source = format!("{SENTENCE}\n\n::::page{{template=p}}\n{SENTENCE}\n::::\n\n{SENTENCE}");
    let view = compose(&source, json!([template]), json!({}));
    let page = view.pages().find(|p| p.composed.is_some()).unwrap();
    assert_eq!(page.running.iter().map(|e| e.source.element().unwrap().as_ref()).collect::<Vec<_>>(), ["band", "foot"]);
    assert!(page.running[1].config_path().ends_with("/footer/elements/0"));
    let bytes = write(&view, Format::Idml, Spreads::Single);
    let package = Package::open(&bytes).unwrap();
    let part = |start: &str| {
        let names = package.names().filter(|n| n.starts_with(start)).map(str::to_string).collect::<Vec<_>>();
        names.iter().map(|n| package.text(n).unwrap().unwrap().to_string()).collect::<String>()
    };
    let (masters, spreads) = (part("MasterSpreads/"), part("Spreads/"));
    assert!(!masters.contains("<TextFrame "), "{masters}");
    assert!(!masters.contains("<Rectangle ") && !masters.contains("<Polygon "));
    assert!(spreads.contains("<Rectangle ") || spreads.contains("<Polygon "));
    let stories = part("Stories/");
    let foot = stories.split("<Story ").find(|s| s.contains("<Content>Rivers</Content>")).unwrap();
    assert!(foot.contains("<Content>2</Content>"), "{foot}");
}
