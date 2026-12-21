use postext_engine::{Chapter, Document, Edit, Engine, Position, Selection, Snapshot, Target};
use serde_json::{Value, json};

const BOOK: &str = include_str!("../../../migration/reading-book.json");
const JP: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");

fn setup(mode: &str, text: Option<&str>) -> (Engine, Document, String) {
    let v: Value = serde_json::from_str(BOOK).unwrap();
    let mut cfg = v["config"].clone();
    cfg["layout"]["writingMode"] = json!(mode);
    let raw = text.unwrap_or_else(|| v["markdown"].as_str().unwrap()).to_owned();
    let mut engine = Engine::new();
    engine.register_font("Noto Serif JP", JP).unwrap();
    let book = Document::book("Ruby", "ja", vec![Chapter::new("x.md", "", raw.clone())], cfg).unwrap();
    (engine, book, raw)
}

fn lines(v: &Snapshot) -> Vec<String> {
    v.pages().flat_map(|p| p.lines()).flat_map(|(_, l)| l.line.readings()).map(|r| r.text.to_string()).collect()
}

const MODES: [&str; 3] = ["horizontal-tb", "vertical-rl", "vertical-lr"];

#[test]
fn the_reading_is_a_target_for_its_base_without_extra_caret_stops() {
    for mode in MODES {
        let (engine, book, source) = setup(mode, None);
        let v = engine.compose(&book).unwrap();
        assert_eq!(lines(&v), ["せん", "せい", "ほん", "ほん", "せんせい", "なんにん"]);
        let mut bases = vec![];
        for page in v.pages() {
            for (f, l) in page.lines() {
                for (i, r) in l.line.readings().iter().enumerate() {
                    let span = v.reading_source(f, l, i).unwrap();
                    bases.push(&source[span.start.utf8..span.end.utf8]);
                    let rect = f.transform.bounds(l.reading_bounds(i).unwrap());
                    let at = rect.center();
                    let found = v.hit_test(page.index, at).unwrap();
                    assert_eq!(found.source, span, "{mode} {} {at:?}", r.text);
                    assert_eq!(found.bounds, rect);
                    let Target::Text(caret) = found.target else { panic!("editable base") };
                    let start = Position::new(0, span.start.utf8);
                    let end = Position::new(0, span.end.utf8);
                    assert!((start..=end).contains(&caret.position()));
                    assert_eq!(v.caret_at(page.index, at), Some(caret));
                    assert_eq!(v.nearest_caret(page.index, at), Some(caret));
                    assert_eq!(v.chapter_position_at(page.index, at), Some(caret.position()));
                    let regions = v.highlights(&[Selection::new(end, start)]).unwrap();
                    assert!(
                        regions.iter().any(|e| e.source == span && e.bounds.contains(at)),
                        "{mode} {span:?} {regions:?}"
                    );
                    assert!(v.carets(caret.line).unwrap().iter().all(|edge| {
                        let j = edge.position().byte;
                        source.match_indices(&*r.text).all(|(at, label)| j < at || j >= at + label.len())
                    }));
                }
                assert!(v.reading_source(f, l, l.line.readings().len()).is_none());
            }
        }
        assert_eq!(bases, ["先", "生", "本", "本", "先生", "何人"]);
    }
}

#[test]
fn an_edit_to_a_pronunciation_preserves_the_old_snapshot_and_damages_the_changed_ink() {
    for mode in MODES {
        let (engine, book, source) = setup(mode, Some("私の{先生|せん|せい}。\n\n私の本。"));
        let mut r = engine.session(book).unwrap();
        let before = r.compose().unwrap();
        let old = before.page(0).unwrap().lines().next().unwrap().1.reading_bounds(0).unwrap();
        let at = source.find("せん").unwrap();
        let update = r.edit(Edit::new(&before, 0, at..at + "せん".len(), "せい")).unwrap();
        let now = &update.snapshot;
        assert_eq!(lines(&before), ["せん", "せい"]);
        assert_eq!(lines(now), ["せい", "せい"]);
        assert!(update.damage.iter().any(|d| d.page == 0 && d.bounds.contains(old.center())));
        let clean = engine.compose(now.document()).unwrap();
        assert!(now.pages().eq(clean.pages()));
        assert_eq!(now.diagnostics(), clean.diagnostics());
    }
}

fn turned(degrees: i32) -> Snapshot {
    let v: Value = serde_json::from_str(BOOK).unwrap();
    let mut cfg = v["config"].clone();
    cfg["bodyText"]["lineHeight"] = json!({"value":18,"unit":"pt"});
    cfg["pageTemplates"] = json!([{"id":"p","frames":[{"name":"a","rotate":degrees,
        "width":{"unit":"px","value":300},"height":{"unit":"px","value":150},
        "placement":{"offset":{"x":{"unit":"px","value":50},"y":{"unit":"px","value":100}}}}]}]);
    let raw = "::::page{template=p}\n:::frame{slot=a}\n本:ruby[先]{rt=\"せいせい\"}本\n:::\n::::";
    let mut e = Engine::new();
    e.register_font("Noto Serif JP", JP).unwrap();
    e.compose(&Document::book("Ruby", "ja", vec![Chapter::new("x.md", "", raw)], cfg).unwrap()).unwrap()
}

#[test]
fn overhanging_ink_remains_editable_beyond_the_box_in_a_rotated_frame() {
    for turn in [0, 30, -15] {
        let v = turned(turn);
        let (f, l) = v.page(0).unwrap().lines().find(|(_, l)| !l.line.readings().is_empty()).unwrap();
        let ink = l.reading_bounds(0).unwrap();
        let at = ink.center();
        assert!(!l.advance_bounds().contains(at));
        let p = f.transform.apply(at);
        let hit = v.hit_test(0, p).unwrap();
        let range = v.reading_source(f, l, 0).unwrap();
        assert_eq!(hit.source, range);
        assert!(hit.bounds.contains(p));
        assert_eq!(hit.bounds, f.transform.bounds(ink));
        let c = v.caret_at(0, p).unwrap();
        assert_eq!(hit.target, Target::Text(c));
        assert!(c.offset == range.start || c.offset == range.end);
        assert!(v.page(0).unwrap().visible(hit.bounds).any(|x| std::ptr::eq(x, f)));
    }
}
