#[path = "readings/edits.rs"]
mod edits;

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

#[test]
fn the_display_list_borrows_each_positioned_reading_exactly_once() {
    use postext_engine::{Command, Owner};
    for mode in MODES {
        let (engine, book, _) = setup(mode, None);
        let v = engine.compose(&book).unwrap();
        let mut current = None;
        let mut part = None;
        let mut labels = Vec::new();
        let mut count = 0;
        for cmd in v.display_list(0).unwrap().commands {
            match cmd {
                Command::Push(g) => match g.owner {
                    Owner::Line(_, placed) => current = Some(placed),
                    Owner::Reading(i, r, p) => {
                        let l = current.unwrap();
                        assert!(std::ptr::eq(r, &l.line.readings()[i]));
                        assert!(l.line.runs.iter().any(|b| l.line.reading_index(b) == Some(i)));
                        assert!(r.runs.iter().any(|run| std::ptr::eq(run, p)));
                        part = Some(p);
                        labels.push(p.line.text.to_string());
                    }
                    _ => {}
                },
                Command::Glyphs(g) if part.is_some() => {
                    let p = part.unwrap();
                    assert!(std::ptr::eq(g.glyphs, p.line.run_glyphs(g.run).unwrap()));
                    assert_eq!(g.origin, current.unwrap().origin() + p.origin);
                    assert_eq!(g.text, p.line.run_text(g.run).unwrap());
                    assert!(g.glyphs.iter().all(|glyph| glyph.id != 0));
                    count += g.glyphs.len();
                }
                Command::Pop => part = None,
                _ => {}
            }
        }
        assert_eq!(labels, lines(&v));
        assert_eq!(count, 16);
    }
}

#[test]
fn regions_intersecting_only_the_overhang_still_receive_the_label() {
    use postext_engine::{Command, Owner, Rect};
    for turn in [0, 30, -15] {
        let v = turned(turn);
        let (f, l) = v.page(0).unwrap().lines().find(|(_, l)| !l.line.readings().is_empty()).unwrap();
        let at = f.transform.apply(l.reading_bounds(0).unwrap().center());
        let mark = Rect::new(at.x - 0.5, at.y - 0.5, 1., 1.);
        let includes = |area| {
            v.display_region(0, area)
                .unwrap()
                .commands
                .iter()
                .any(|c| matches!(c,Command::Push(g)if matches!(g.owner,Owner::Reading(..))))
        };
        assert!(includes(mark));
        assert!(!includes(Rect::new(1., 1., 3., 3.)));
    }
}

#[cfg(feature = "publication")]
#[test]
fn svg_exposes_the_authored_association_and_actual_glyph_paint() {
    use postext_engine::Format;
    for mode in MODES {
        let (e, b, _) = setup(mode, None);
        let svg = String::from_utf8(e.compose(&b).unwrap().export(Format::Svg).unwrap().bytes).unwrap();
        assert_eq!(svg.matches("data-reading=").count(), 6);
        assert!(svg.contains("data-rt=\"せんせい\""));
        assert_eq!(svg.matches("fill=\"#802742\"").count(), 6);
    }
}

#[cfg(feature = "pdf")]
#[test]
fn accessible_ruby_has_a_single_pair_per_base_including_the_link() {
    use postext_engine::Format;
    for mode in MODES {
        let (e, b, _) = setup(mode, None);
        let pdf = e.compose(&b).unwrap().export(Format::Pdf).unwrap();
        let data = String::from_utf8_lossy(&pdf.bytes);
        for kind in ["Ruby", "RB", "RT"] {
            assert_eq!(data.matches(&format!("/S /{kind} ")).count(), 6);
        }
        assert_eq!(data.matches("/Subtype /Link").count(), 1);
    }
}

#[cfg(feature = "pdf")]
#[test]
fn upright_vertical_fonts_share_subsets_and_cmaps_with_horizontal_runs() {
    use postext_engine::Format;
    for (mode, text, vertical) in [
        ("horizontal-tb", "本と先生。", false),
        ("vertical-rl", ":sideways[ABC]", false),
        ("vertical-rl", ":tcy[12]", false),
        ("vertical-rl", "本:tcy[12]の:sideways[ABC]本", true),
        ("vertical-lr", "本と先生。", true),
        ("vertical-rl", ":ruby[先生]{rt=\"せんせい\" group}", true),
    ] {
        let (e, b, _) = setup(mode, Some(text));
        let v = e.compose(&b).unwrap();
        let pdf = v.export(Format::Pdf).unwrap();
        let data = String::from_utf8_lossy(&pdf.bytes);
        assert_eq!(data.matches("/FontFile2 ").count(), 1, "{mode} {text}");
        assert_eq!(data.matches("/Encoding /Identity-H ").count(), 1);
        assert_eq!(data.matches("/Encoding /Identity-V ").count(), usize::from(vertical), "{mode} {text}");
        assert_eq!(data.matches("/DW2 [880 -1000]").count(), usize::from(vertical));
        let descendants =
            data.lines().filter_map(|s| s.split_once("/DescendantFonts ").map(|p| p.1)).collect::<Vec<_>>();
        assert_eq!(descendants.len(), 1 + usize::from(vertical));
        assert!(descendants.iter().all(|d| *d == descendants[0] && d.contains("/ToUnicode ")));
    }
}

#[cfg(feature = "pdf")]
#[test]
fn separate_links_keep_their_readings_across_unannotated_lines() {
    use postext_engine::Format;
    let raw = "先生の本。\n\n[{本|ほん}](https://one.example/)と[:ruby[先生]{rt=\"せんせい\" group}](https://two.example/)。\n\n私の本。";
    for mode in MODES {
        let (e, b, _) = setup(mode, Some(raw));
        let v = e.compose(&b).unwrap();
        assert_eq!(lines(&v), ["ほん", "せんせい"]);
        let pdf = v.export(Format::Pdf).unwrap();
        let data = String::from_utf8_lossy(&pdf.bytes);
        assert_eq!(data.matches("/Subtype /Link").count(), 2, "{mode}");
        assert_eq!(data.matches("/S /Link ").count(), 2);
        for kind in ["Ruby", "RB", "RT"] {
            assert_eq!(data.matches(&format!("/S /{kind} ")).count(), 2);
        }
        for uri in ["https://one.example/", "https://two.example/"] {
            assert_eq!(data.matches(uri).count(), 1);
        }
    }
}

#[test]
fn the_line_edge_has_one_zero_across_transports() {
    for mode in MODES {
        let (e, b, _) = setup(mode, Some("{本|ほんとう}を見た。"));
        let doc = e.compose(&b).unwrap();
        let (_, row) = doc.page(0).unwrap().lines().next().unwrap();
        let mark = &row.line.readings()[0].runs[0];
        assert_eq!(mark.dx.to_bits(), 0_f64.to_bits(), "{mode}");
        let (e, b, _) = setup(mode, Some("「{本|ほんとう}」と書いた。"));
        let doc = e.compose(&b).unwrap();
        let (_, row) = doc.page(0).unwrap().lines().next().unwrap();
        assert_eq!(row.line.readings()[0].runs[0].dx, -9., "{mode}");
    }
}
