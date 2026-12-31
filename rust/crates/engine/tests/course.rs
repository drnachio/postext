#![cfg(feature = "course")]
use postext_compress::unzip;
use postext_engine::{
    CancellationToken, Chapter, Document, Engine, Error, ExportOptions, Format, Snapshot,
    publication::course::{CourseItem, CourseLayout, ScormVersion},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

type Archive = BTreeMap<String, Vec<u8>>;
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const SOURCE: &str = "# Nature\n\n## Plants\n\n:::exercise\nPick a plant.\n\n- [x] Moss\n- [ ] Wolf\n:::\n\n## Animals\n\n:::exercise {type=gaps #bird}\nComplete.\n\n1. A [[parrot]] sings.\n2. A [[cat]] eats.\n:::";
fn compose(md: &str, cfg: Value) -> Snapshot {
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    let d = Document::book("Nature & science", "en", vec![Chapter::new("one.md", "", md)], cfg).unwrap();
    e.compose(&d).unwrap()
}
fn sample() -> Snapshot {
    compose(SOURCE, json!({"layout":{"layoutType":"single"},"exercises":{"digital":{"passingScore":60}}}))
}
fn opts(layout: CourseLayout) -> ExportOptions {
    let mut o = ExportOptions { embed_fonts: false, ..Default::default() };
    o.course.layout = layout;
    o
}
fn course(s: &Snapshot, o: &ExportOptions) -> Archive {
    let z = s.export_with(Format::Scorm, o, &CancellationToken::new(), |_| {}).unwrap();
    let files = unzip(&z.bytes, 8_000_000).unwrap();
    let count = files.len();
    let map: Archive = files.into_iter().map(|m| (String::from_utf8(m.name).unwrap(), m.data)).collect();
    assert_eq!(map.len(), count);
    let mut listed = BTreeSet::new();
    for (name, bytes) in &map {
        if !(name.ends_with(".xml") || name.ends_with(".svg") || name.ends_with(".xhtml")) {
            continue;
        }
        let data = std::str::from_utf8(bytes).unwrap();
        let body = data.split_once("<!DOCTYPE html>").map_or(data, |(_, body)| body);
        let doc = roxmltree::Document::parse(body).unwrap_or_else(|e| panic!("{name} {e}"));
        let mut ids = BTreeSet::new();
        for n in doc.descendants().filter(|n| n.is_element()) {
            if let Some(id) = n.attribute("id") {
                assert!(ids.insert(id), "duplicate {name}#{id}")
            }
            if n.tag_name().name() == "file" {
                let target = n.attribute("href").unwrap();
                assert!(map.contains_key(target), "{target}");
                listed.insert(target.to_owned());
            }
        }
        for n in doc.descendants() {
            for a in n.attributes().filter(|a| a.name() == "href" && a.value().starts_with('#')) {
                assert!(ids.contains(&a.value()[1..]), "dangling fragment {} in {name}", a.value())
            }
        }
    }
    for path in map.keys().filter(|k| !k.ends_with(".xsd") && *k != "imsmanifest.xml") {
        assert!(listed.contains(path), "missing file {path}");
    }
    map
}
fn read<'a>(f: &'a Archive, key: &str) -> &'a str {
    std::str::from_utf8(&f[key]).unwrap()
}
fn launch(f: &Archive, n: usize) -> Value {
    let html = read(f, &format!("sco-{n}.html"));
    let v: Value =
        serde_json::from_str(html.split_once("id=\"pt-scorm\">").unwrap().1.split_once("</script>").unwrap().0)
            .unwrap();
    for entry in v["toc"].as_array().unwrap() {
        let (file, id) = entry["href"].as_str().unwrap().split_once('#').unwrap();
        assert!(read(f, file).contains(&format!("id=\"{id}\"")));
    }
    v
}
const LAYOUTS: [CourseLayout; 2] = [CourseLayout::Fixed, CourseLayout::Reflowable];
#[test]
fn outline_partitions_actual_source_and_rejects_bad_offsets() {
    let s = sample();
    let tree = s.course_outline();
    let root = &tree[0];
    assert_eq!(root.title, "Nature");
    assert_eq!(root.children.len(), 2);
    let a = &root.children[0];
    let b = &root.children[1];
    let mid = SOURCE.find("## Animals").unwrap();
    assert_eq!(a.range, Some(0..mid));
    assert_eq!(b.range, Some(mid..SOURCE.len()));
    let both = BTreeSet::from([a.id.clone(), b.id.clone()]);
    assert_eq!(root.select(&both), Some(root.unit()));
    assert_eq!(root.select(&BTreeSet::new()), None);
    let mut o = opts(CourseLayout::Reflowable);
    let single = root.select(&BTreeSet::from([b.id.clone()])).unwrap();
    o.course.items = Some(vec![single]);
    let f = course(&s, &o);
    let x = read(&f, "content/text/chapter-001.xhtml");
    assert!(x.contains("sings.") && !x.contains("Moss"));
    assert_eq!(launch(&f, 1)["exercises"][0]["key"], "text/chapter-001.xhtml:bird");
    o.course.items = Some(vec![]);
    assert!(matches!(s.export_with(Format::Scorm, &o, &CancellationToken::new(), |_| {}), Err(Error::Export(_))));
    let s = compose("a😀b", json!({}));
    for range in [2..4, 0..10] {
        o.course.items = Some(vec![CourseItem::Unit { chapter: 0, title: "x".into(), range: Some(range) }]);
        assert!(matches!(
            s.export_with(Format::Scorm, &o, &CancellationToken::new(), |_| {}),
            Err(Error::InvalidPosition)
        ));
    }
}
#[test]
fn only_the_lms_label_is_shortened_to_fit_the_scorm_12_schema() {
    let s = sample();
    let prefix = format!("{}&", "🌿".repeat(197));
    let exact = format!("{prefix}e\u{301}");
    let long = format!("{exact} and more");
    for version in [ScormVersion::V12, ScormVersion::V2004] {
        let mut o = opts(CourseLayout::Reflowable);
        o.metadata.title = long.clone();
        o.course.version = version;
        o.course.items = Some(vec![CourseItem::Group {
            title: long.clone(),
            children: [exact.clone(), long.clone()]
                .into_iter()
                .map(|title| CourseItem::Unit { title, chapter: 0, range: None })
                .collect(),
        }]);
        let f = course(&s, &o);
        let manifest = read(&f, "imsmanifest.xml");
        let label = if version == ScormVersion::V12 { format!("{prefix}…") } else { long.clone() };
        let xml = roxmltree::Document::parse(manifest).unwrap();
        let titles: Vec<_> = xml.descendants().filter(|n| n.has_tag_name("title")).map(|n| n.text().unwrap()).collect();
        assert_eq!(titles, [label.as_str(), &label, &exact, &label]);
        assert_eq!(launch(&f, 2)["title"], long);
    }
}

#[test]
fn both_versions_keep_units_isolated_even_if_they_share_a_page() {
    let s = sample();
    assert_eq!(s.page_count(), 1);
    let units = s.course_outline()[0].children.iter().map(|n| n.unit()).collect::<Vec<_>>();
    for layout in LAYOUTS {
        for version in [ScormVersion::V12, ScormVersion::V2004] {
            let mut o = opts(layout);
            o.course.version = version;
            o.course.items = Some(vec![CourseItem::Group { title: "Group <one>".into(), children: units.clone() }]);
            let f = course(&s, &o);
            let m = read(&f, "imsmanifest.xml");
            assert!(m.contains("Group &lt;one&gt;"));
            if version == ScormVersion::V12 {
                assert_eq!(m.matches("<adlcp:masteryscore>60").count(), 2);
                assert!(f.contains_key("imscp_rootv1p1p2.xsd"));
            } else {
                assert!(m.contains("objectiveMeasureWeight=\"0.5\""));
                assert_eq!(m.matches("<imsss:minNormalizedMeasure>0.6").count(), 2);
                assert!(f.contains_key("imsss_v1p0.xsd"));
            }
            for n in [1, 2] {
                let v = launch(&f, n);
                assert_eq!(v["version"], version.name());
                assert_eq!(v["layout"], layout.name());
                assert_eq!(v["exercises"].as_array().unwrap().len(), 1);
                assert_eq!(v["exercises"][0]["points"], n);
                let content = read(&f, v["docs"][0]["href"].as_str().unwrap());
                let key = v["exercises"][0]["key"].as_str().unwrap().rsplit_once(':').unwrap().0;
                assert!(content.contains(&format!("{}:{key}\"", v["storageKey"].as_str().unwrap())));
                assert!(content.contains("pt-ex-slot"));
                if layout == CourseLayout::Fixed {
                    assert_eq!(f.keys().filter(|k| k.ends_with(".svg")).count(), 1);
                    assert!(content.contains("pt-board"));
                } else {
                    assert_eq!(content.contains("Moss"), n == 1)
                }
            }
        }
    }
}
#[test]
fn keyless_courses_do_not_distribute_or_grade_answers() {
    let s = compose(SOURCE, json!({"exercises":{"digital":{"keys":"omit","passingScore":60}}}));
    for layout in LAYOUTS {
        let f = course(&s, &opts(layout));
        let v = launch(&f, 1);
        assert!(v["passing"].is_null());
        assert_eq!(v["exercises"], json!([]));
        for (path, bytes) in &f {
            if path.ends_with(".xhtml") || path.ends_with(".svg") {
                let text = std::str::from_utf8(bytes).unwrap();
                assert!(!text.contains("parrot"), "{path}");
                assert!(!text.contains("\"accept\":"));
                assert!(!text.contains("\"correct\":["));
            }
        }
    }
}
#[test]
fn every_activity_publishes_all_referenced_controls_and_grid_boxes() {
    let v: Value = serde_json::from_str(include_str!("../../../migration/baseline/exercises.json")).unwrap();
    for r in v["cases"].as_array().unwrap() {
        let name = r["name"].as_str().unwrap();
        let s = compose(r["markdown"].as_str().unwrap(), r["config"].clone());
        for layout in LAYOUTS {
            let f = course(&s, &opts(layout));
            let joined = f.keys().filter(|p| p.ends_with(".xhtml")).map(|p| read(&f, p)).collect::<Vec<_>>().join("\n");
            let active = s.exercises().digital.interactive;
            assert_eq!(joined.contains("class=\"pt-exercises\""), active, "{name}/{layout:?}");
            if !active {
                continue;
            }
            for e in s.exercises().all() {
                for slot in &e.slots {
                    if let Some(area) = slot.area {
                        assert!(joined.contains(&format!("data-pt-box=\"{area}\"")), "{name}/{layout:?} area {area}");
                    } else if slot.kind != postext_engine::exercises::SlotKind::Pair {
                        for place in &slot.places {
                            assert!(
                                joined.contains(&format!("data-pt-slot=\"{}\"", place.key)),
                                "{name}/{layout:?} {}",
                                place.key
                            );
                        }
                    }
                }
                for grid in &e.grids {
                    assert!(joined.contains(&format!("data-pt-box=\"{}\"", grid.area)), "{name}/{layout:?} grid");
                }
            }
        }
    }
}
#[test]
fn markup_in_course_names_is_text_and_svg_pages_are_independent() {
    let s = compose("# One\n\nWords repeated.\n\n:::pagebreak\n\n# Two\n\nWords repeated.", json!({}));
    let mut o = opts(CourseLayout::Fixed);
    let name = "Books & </script><script>unexpected()</script>";
    o.course.items = Some(vec![CourseItem::Unit { chapter: 0, title: name.into(), range: None }]);
    let f = course(&s, &o);
    assert_eq!(launch(&f, 1)["title"], name);
    assert!(!read(&f, "sco-1.html").contains("</script><script>unexpected"));
    assert!(f.keys().filter(|p| p.ends_with(".svg")).count() > 1);
    assert!(!f.contains_key("content/scripts/exercises.js"));
    assert_eq!(f, course(&s, &o));
    let token = CancellationToken::new();
    assert!(matches!(s.export_with(Format::Scorm, &o, &token, |_| token.cancel()), Err(Error::Cancelled)));
}

const SHEET: &str = "::::page{template=\"sheet\"}\nComplete the sheet.\n";
const OVER: &str = ":::exercise{#one overlay type=\"gaps\" bar=\"#bar\"}\n- a: [[oxygen | Oxygen]] {at=\"#blank\"}\n- b: [[water]] {rect=\"70mm 80mm 40mm 10mm\"}\n- c: [[iron]] {at=\"#turned\"}\n:::\n\n:::exercise{overlay type=\"choice\"}\n- [ ] A {rect=\"20mm 96mm 8mm 8mm\"}\n- [x] B {rect=\"36mm 96mm 8mm 8mm\"}\n:::\n\n:::exercise{overlay type=\"open\"}\n- t {at=\"#lines\" lines=\"3\"}\n\n:::solution\nPlants turn light into energy.\n:::\n:::\n";

fn sheet(inside: &str, keys: &str) -> Snapshot {
    let mm = |n: f64| json!({"value":n,"unit":"mm"});
    let frame = |name: &str, [x, y, w, h]: [f64; 4], rotate: f64| {
        json!({"name":name,"optional":true,"rotate":rotate,"width":mm(w),"height":mm(h),
            "placement":{"anchor":{"to":"page","edge":"top-left"},"offset":{"x":mm(x),"y":mm(y)}}})
    };
    let mut frames = vec![
        frame("main", [15., 15., 118., 50.], 0.),
        frame("blank", [20., 80., 40., 10.], 0.),
        frame("turned", [70., 100., 40., 10.], 90.),
        frame("lines", [20., 110., 100., 30.], 0.),
        frame("bar", [20., 150., 100., 10.], 0.),
    ];
    frames[0]["flow"] = true.into();
    let cfg = json!({
        "page":{"sizePreset":"custom","width":mm(148.),"height":mm(210.),"dpi":254},
        "layout":{"layoutType":"single"},"exercises":{"digital":{"keys":keys}},
        "pageTemplates":[{"id":"sheet","area":"trim","frames":frames}],
    });
    compose(&format!("{SHEET}\n{inside}::::\n"), cfg)
}

#[test]
fn an_exercise_over_a_page_prints_nothing_and_answers_on_its_regions() {
    let (plain, over) = (sheet("", "include"), sheet(OVER, "include"));
    let text = |s: &Snapshot| s.pages().map(|p| (p.fragments.len(), p.columns.len())).collect::<Vec<_>>();
    assert_eq!(text(&plain), text(&over));
    assert_eq!(over.exercises().all().len(), 3);
    assert!(over.overlays().1.is_empty(), "{:?}", over.overlays().1);

    let files = course(&over, &opts(CourseLayout::Fixed));
    let page = files.iter().find(|(_, b)| String::from_utf8_lossy(b).contains("class=\"pt-exercises\"")).unwrap().1;
    let page = std::str::from_utf8(page).unwrap();
    let data = page.split_once("class=\"pt-exercises\"").unwrap().1.split_once('>').unwrap().1;
    let data: Value = serde_json::from_str(data.split_once("</script>").unwrap().0).unwrap();
    let list = data["exercises"].as_array().unwrap();
    // One millimetre is ten pixels.
    let near = |v: &Value, expected: [f64; 4]| {
        for (key, n) in ["x", "y", "width", "height"].into_iter().zip(expected) {
            assert!((v[key].as_f64().unwrap() - n).abs() < 1e-6, "{key} {n} {v}");
        }
    };
    assert_eq!(list[0]["overlay"]["pageIndex"], 0);
    near(&list[0]["overlay"]["bbox"], [200., 1500., 1000., 100.]);
    near(&list[0]["slots"][0]["region"], [200., 800., 400., 100.]);
    assert_eq!(list[0]["slots"][0]["key"], "a");
    assert_eq!(list[0]["slots"][0]["accept"], json!(["oxygen", "Oxygen"]));
    near(&list[0]["slots"][1]["region"], [700., 800., 400., 100.]);
    assert!(list[0]["slots"][1]["region"].get("matrix").is_none());
    assert!(list[0]["slots"][2]["region"]["matrix"].is_array());
    assert_eq!(list[1]["slots"][0]["correct"], json!([2]));
    near(&list[1]["slots"][0]["regions"]["q1o2"], [360., 960., 80., 80.]);
    let lines = list[2]["slots"][0]["linePt"].as_f64().unwrap();
    assert!((lines - 100. * 72. / 254.).abs() < 1e-6, "{lines}");
    for key in ["a", "b", "c", "q1o1", "q1o2"] {
        assert_eq!(page.matches(&format!("data-pt-slot=\"{key}\"")).count(), 1, "{key}");
    }
    assert!(page.contains(&format!("data-pt-box=\"{}\"", list[2]["slots"][0]["box"])));
    // The third frame turns around its centre, at 90 by 105 mm: the corner
    // on the left of its top goes to 95 by 85 mm.
    assert!(page.contains("left:700px;top:1000px;width:400px;height:100px;transform-origin:0 0;"), "{page}");
    assert!(page.contains("transform:matrix(0,1,-1,0,250,-150)"), "{page}");
    assert_eq!(launch(&files, 1)["exercises"].as_array().unwrap().len(), 2);

    let hidden = course(&sheet(OVER, "omit"), &opts(CourseLayout::Fixed));
    for (name, bytes) in &hidden {
        let text = String::from_utf8_lossy(bytes);
        assert!(!text.contains("oxygen") && !text.contains("into energy"), "{name}");
    }
    // The text of a reflowable course has no page to answer on.
    let flow = course(&over, &opts(CourseLayout::Reflowable));
    assert!(flow.values().all(|b| !String::from_utf8_lossy(b).contains("oxygen")));
    assert!(launch(&flow, 1)["exercises"].as_array().unwrap().is_empty());
}
