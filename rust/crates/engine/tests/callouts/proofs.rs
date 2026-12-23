//! Statement endings are part of the composed line. A display-only
//! gap or proof sign never extends the user's editable source.
use super::{Edit, Target, Value, book, id, json};
use postext_engine::{
    Affinity, Engine, FontDescriptor, Page, Point, Position, Selection, Snapshot,
    math::numbering::Numbering,
    vdt::{GeneratedKind, LineRole},
};

pub(super) fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", super::ROMAN).unwrap();
    e.register_font(FontDescriptor::new("Open Sans").style(700, false), super::BOLD).unwrap();
    for (italic, bytes) in [
        (false, include_bytes!("../../../../../packages/postext-cli/fonts/OpenSans-400.ttf").as_slice()),
        (true, include_bytes!("../../../../../packages/postext-cli/fonts/OpenSans-400i.ttf").as_slice()),
    ] {
        e.register_font(FontDescriptor::new("Open Sans").style(400, italic), bytes).unwrap();
    }
    e
}

pub(super) fn input(body: &str) -> String {
    format!("Marée.\n\n:::callout{{type=\"card\"}}\n{body}\n:::\n\nAfter.")
}

pub(super) fn config(width: usize, mark: &str) -> Value {
    json!({
        "page":{"dpi":72,"width":{"value":width,"unit":"pt"},"height":{"value":480,"unit":"pt"},
        "margins":{"top":{"value":20,"unit":"pt"},"bottom":{"value":20,"unit":"pt"},
            "left":{"value":20,"unit":"pt"},"right":{"value":20,"unit":"pt"}}},
        "bodyText":{"fontFamily":"Open Sans","fontSize":{"value":10,"unit":"pt"},
            "lineHeight":{"value":12,"unit":"pt"},"textAlign":"left","firstLineIndent":{"value":0,"unit":"pt"}},
        "calloutStyles":[{"id":"card","placement":"here","endMark":mark,
            "padding":{"left":{"value":9,"unit":"pt"},"right":{"value":9,"unit":"pt"},
                "top":{"value":12,"unit":"pt"},"bottom":{"value":9,"unit":"pt"}},
            "numbering":{"label":"Lemma","placement":"runIn"}}]
    })
}

fn check_end(view: &Snapshot, source: &str, wrap: bool) {
    let end = source.find("\n:::\n").unwrap();
    let start = source.find('🦉').unwrap();
    let unit = source[..end].encode_utf16().count();
    let before = Position::new(0, start);
    let after = Position::new(0, end);
    let body = view.reading_order().find(|r| r.id == id(2)).unwrap();
    let words = body.text.unwrap();
    let at = words.units();
    let block_end = body.first.lines.last().unwrap().line.source.end;
    assert_eq!(words.original(at), Some(block_end));
    assert_eq!(words.original_range(at - 2..at), Some(block_end..block_end));
    let last = body.first.lines.last().unwrap();
    let tip = last.line.glyphs.last().unwrap();
    assert_eq!(last.text() == "x", wrap);
    assert_eq!(tip.source(), block_end..block_end);
    assert_eq!(tip.pen + tip.advance, last.line.measure);
    if wrap {
        assert_eq!(view.line_source(body.first, last).unwrap().bytes(), end..end);
        let previous = &body.first.lines[body.first.lines.len() - 2];
        assert_eq!(view.line_source(body.first, previous).unwrap().end.utf16, unit);
    }
    for f in [0.1, 0.4, 0.6, 0.9] {
        let point = Point::new(last.origin().x + tip.pen + f * tip.advance, last.advance_bounds().center().y);
        let c = view.caret_at(0, point).unwrap();
        assert_eq!(c.position(), after);
        assert_eq!(c.offset.utf16, unit);
        assert_eq!(view.hit_test(0, point).unwrap().target, Target::Text(c));
    }
    let caret = view.caret(after, Affinity::Upstream).unwrap();
    let selected = Selection::new(before, after);
    assert_eq!(view.selected_source(selected, "").unwrap(), "🦉");
    let rects = view.highlights(&[selected]).unwrap();
    assert_eq!(rects.len(), 1);
    let r = rects[0].bounds;
    assert_eq!(r.width, 6.0009765625);
    assert_eq!(caret.start.x, r.x + r.width);
    assert_eq!(caret.start.y, r.y);
}

#[test]
fn the_mark_neither_selects_the_stretched_gap_nor_splits_an_astral_letter() {
    let engine = engine();
    let src = input("Inside🦉");
    for width in [143, 400] {
        let mut session = engine.session(book(&src, config(width, "x"))).unwrap();
        let initial = session.compose().unwrap();
        check_end(&initial, &src, width == 143);
        let start = src.find("Inside").unwrap();
        let next = session.edit(Edit::new(&initial, 0, start..start + 6, "A")).unwrap().snapshot;
        check_end(&next, &src.replace("Inside", "A"), false);
        assert!(next.pages().eq(engine.compose(next.document()).unwrap().pages()));
        check_end(&initial, &src, width == 143);
    }
}

#[test]
fn a_mark_on_a_line_of_its_own_never_edits_a_link_destination() {
    let source = input("[Inside.](https://a.com)");
    let view = engine().compose(&book(&source, config(89, "x"))).unwrap();
    let (f, mark) = view.pages().flat_map(Page::lines).find(|(_, l)| l.text() == "x").unwrap();
    let end = source.find("\n:::\n").unwrap();
    assert_eq!(view.line_source(f, mark).unwrap().bytes(), end..end);
    assert_eq!(view.caret_at(0, mark.advance_bounds().center()).unwrap().position(), Position::new(0, end));
    for label in ["Lem-", "ma\u{a0}1."] {
        let (f, l) = view.pages().flat_map(Page::lines).find(|(_, l)| l.text() == label).unwrap();
        assert!(view.line_source(f, l).unwrap().bytes().is_empty());
    }
}

#[test]
fn letters_use_the_roman_face_and_only_a_complete_segment_is_aligned() {
    for (mark, flush) in [("end", true), ("Done here", false)] {
        let mut cfg = config(400, mark);
        cfg["calloutStyles"][0]["body"] = json!({"italic":true});
        let view = engine().compose(&book(&input("Inside."), cfg)).unwrap();
        let (_, line) = view.pages().flat_map(Page::lines).find(|(_, l)| l.text().ends_with(mark)).unwrap();
        let last = line.line.runs.last().unwrap();
        assert!(!last.italic);
        assert!(line.line.runs.iter().any(|r| r.italic && !r.space));
        assert_eq!(last.start + last.advance == line.line.measure, flush);
        assert!(line.line.glyphs[last.glyphs.clone()].iter().all(|g| g.source().is_empty()));
    }
}

#[test]
fn nested_and_empty_boxes_reserve_distinct_rows_at_the_closing_delimiters() {
    let source = input(":::callout{type=\"card\"}\n:::");
    let v = engine().compose(&book(&source, config(400, "x"))).unwrap();
    let items = v.reading_order().filter(|r| r.first.generated.is_some()).collect::<Vec<_>>();
    assert_eq!(items.len(), 3);
    let mut previous = None;
    let mut seen = std::collections::BTreeSet::new();
    for (r, expected) in items.iter().zip(["Lemma\u{a0}1.", "Lemma\u{a0}2.  x", "x"]) {
        let g = r.first.generated.as_ref().unwrap();
        assert!(g.before && matches!(g.kind, GeneratedKind::Statement));
        assert!(seen.insert(g.ordinal));
        assert_eq!(g.text.value.as_ref(), expected);
        let index = v.interchange_index(r.first);
        assert!(previous.is_none_or(|p| p < index));
        previous = Some(index);
        let line = &r.first.lines[0];
        let range = v.line_source(r.first, line).unwrap().bytes();
        assert!(range.is_empty() && source[range.start..].starts_with(":::"));
        let hit = v.hit_test(0, line.advance_bounds().center()).unwrap();
        assert_eq!(hit.target, Target::Auxiliary(LineRole::Generated));
    }
    let close = source.rfind("\n:::\n").unwrap() + 1;
    assert_eq!(v.fragment_source(items[2].first).unwrap().bytes(), close..close);
}

#[test]
fn existing_equation_numbers_and_user_tags_always_take_priority() {
    for (tex, tagged, standalone) in [
        (r"a+1", r"a+1\tag*{$\square$}", false),
        (r"a+1\tag{3}", r"a+1\tag{3}", true),
        (r"a+1\tag*{K}", r"a+1\tag*{K}", true),
        (r"a+1\label{sum}", r"a+1\tag*{(1)}", true),
    ] {
        let raw = input(&format!("$$\n{tex}\n$$"));
        let doc = book(&raw, config(400, "□"));
        let c = doc.parse(0).unwrap();
        let n = Numbering::from_chapters([&c], &doc.resolved_styles().unwrap());
        assert_eq!(n.tagged(id(2)).unwrap_or(tex), tagged);
        let v = engine().compose(&doc).unwrap();
        let signs = v
            .pages()
            .flat_map(Page::lines)
            .filter(|(_, l)| l.role == LineRole::Generated && l.text() == "\u{fffc}")
            .count();
        assert_eq!(signs, usize::from(standalone), "{tex}");
    }
}

#[test]
fn square_aliases_use_math_paths_only_when_enabled() {
    let e = engine();
    for (sign, tex) in [
        ("□", r"\square"),
        ("◻", r"\square"),
        ("▫", r"\square"),
        ("∎", r"\blacksquare"),
        ("■", r"\blacksquare"),
        ("▪", r"\blacksquare"),
    ] {
        for enabled in [true, false] {
            let mut cfg = config(400, sign);
            cfg["math"] = json!({"enabled":enabled});
            cfg["calloutStyles"][0].as_object_mut().unwrap().remove("numbering");
            let v = e.compose(&book(&input("Inside."), cfg)).unwrap();
            let (_, l) = v.pages().flat_map(Page::lines).find(|(_, l)| l.text().starts_with("Inside.")).unwrap();
            let last = l.line.runs.last().unwrap();
            assert_eq!(last.equation.as_ref().map(|q| q.formula.tex()), enabled.then_some(tex));
            assert_eq!(l.line.run_text(last), Some(if enabled { "\u{fffc}" } else { sign }));
            assert_eq!(last.start + last.advance, l.line.measure);
        }
    }
}

#[test]
#[cfg(feature = "publication")]
fn the_closing_letter_wraps_alone_without_moving_the_authored_word_in_word() {
    use postext_engine::{CancellationToken, ExportOptions, Format, publication::word::WordDocument};

    let source = input("Inside🦉");
    let e = engine();
    let view = e.compose(&book(&source, config(143, "x"))).unwrap();
    check_end(&view, &source, true);
    let opt = ExportOptions { embed_fonts: false, ..Default::default() };
    let bytes = view.export_with(Format::DocxFacsimile, &opt, &CancellationToken::new(), |_| {}).unwrap().bytes;
    let story = postext_compress::unzip(&bytes, 32 << 20)
        .unwrap()
        .into_iter()
        .find(|f| f.name == b"word/document.xml")
        .unwrap();
    let xml = std::str::from_utf8(&story.data).unwrap();
    let start = xml.find(">Inside").unwrap();
    let end = xml.find(">x</w:t>").unwrap();
    let head = &xml[xml[..start].rfind("<w:p>").unwrap()..start];
    let closing = &xml[xml[..end].rfind("<w:p>").unwrap()..end];
    assert!(head.contains(r#"<w:jc w:val="left"/>"#));
    assert!(closing.contains(r#"<w:jc w:val="right"/>"#), "{closing}");
    assert!(!closing.contains("<w:tab/>") && !closing.contains("Inside"));
    let word = WordDocument::open(bytes).unwrap();
    assert!(word.apply(view.document()).unwrap().changes.is_empty());
}

#[test]
fn latin_closing_lines_keep_their_full_measure_in_a_mirrored_frame() {
    let engine = engine();
    let src = input("Inside🦉");
    for width in [143, 400] {
        let mut cfg = config(width, "x");
        cfg["direction"] = json!("rtl");
        cfg["bodyText"]["textAlign"] = json!("start");
        let mut session = engine.session(book(&src, cfg)).unwrap();
        let initial = session.compose().unwrap();
        check_end(&initial, &src, width == 143);
        let start = src.find("Inside").unwrap();
        let next = session.edit(Edit::new(&initial, 0, start..start + 6, "A")).unwrap().snapshot;
        check_end(&next, &src.replace("Inside", "A"), false);
        assert!(next.pages().eq(engine.compose(next.document()).unwrap().pages()));
        check_end(&initial, &src, width == 143);
    }
}

#[test]
fn an_isolated_arabic_sign_can_fill_the_line_but_reordered_words_keep_their_spaces() {
    let mut engine = engine();
    let arabic =
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf");
    engine.register_font("IBM Plex Sans Arabic", arabic.as_slice()).unwrap();
    let source = input("البيت");
    for direction in ["ltr", "rtl"] {
        for width in [88, 400] {
            let mut cfg = config(width, "س");
            cfg["direction"] = json!(direction);
            cfg["locale"] = json!("ar");
            cfg["bodyText"]["fontFamily"] = json!("IBM Plex Sans Arabic");
            cfg["bodyText"]["textAlign"] = json!("start");
            cfg["calloutStyles"][0].as_object_mut().unwrap().remove("numbering");
            let view = engine.compose(&book(&source, cfg)).unwrap();
            let body = view.reading_order().find(|r| r.id == id(2)).unwrap();
            let last = body.first.lines.last().unwrap();
            if width == 88 {
                assert_eq!(last.text(), "س");
                assert!((last.line.advance - last.line.measure).abs() < 1e-8);
                let g = last.line.glyphs.last().unwrap();
                assert!((g.pen + g.advance - last.line.measure).abs() < 1e-8);
            } else {
                assert_eq!(last.text(), "البيت س");
                assert!(last.line.advance < last.line.measure / 2.);
                assert_eq!(last.line.glyphs[0].pen, 0.);
            }
        }
    }
}
