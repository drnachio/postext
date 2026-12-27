//! Highlights, underlines, strikes and marks beside characters, and the look
//! of the links in each output.
#![cfg(feature = "publication")]
use postext_engine::{
    Brush, Chapter, Color, Command, Document, Engine, Format, LineMarkKind, Medium, Path, Snapshot, Winding,
};
use serde_json::{Value, json};

const FONT: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn view(markdown: &str, config: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FONT).unwrap();
    let doc = Document::book("Book", "en-us", vec![Chapter::new("a.md", "", markdown)], config).unwrap();
    engine.compose(&doc).unwrap()
}

/// Line number, kind and extent along the line of every mark.
fn marks(v: &Snapshot, kind: LineMarkKind) -> Vec<(usize, f64, f64)> {
    let lines = v.pages().flat_map(|p| p.lines().map(|(_, l)| &l.line).collect::<Vec<_>>());
    let of = |(i, l): (usize, &std::sync::Arc<postext_engine::Line>)| {
        let all = l.highlights().iter().chain(l.marks()).filter(|m| m.kind == kind);
        all.map(|m| (i, m.bounds.x, m.bounds.right())).collect::<Vec<_>>()
    };
    lines.enumerate().flat_map(of).collect()
}

/// Extent of the words of the first line, spaces left out.
fn words(v: &Snapshot, text: &str) -> (f64, f64) {
    let line = &v.page(0).unwrap().lines().next().unwrap().1.line;
    let from = line.text.find(text).unwrap();
    let glyph = |at: usize| line.glyphs.iter().find(|g| g.cluster as usize == at).unwrap();
    let last = glyph(from + text.len() - 1);
    (glyph(from).pen, last.pen + last.advance)
}

const LONG: &str = "Some text before :mark[a phrase that is marked and long enough to need several lines of the \
     page, because the words go on and on until the measure of the column has been filled more than once and the \
     phrase still goes on for a while] and after it.";

#[test]
fn a_band_covers_the_phrase_and_leaves_the_lines_alone() {
    let marked = view(LONG, json!({}));
    let plain = view(&LONG.replace(":mark[", "").replace(']', ""), json!({}));
    let text = |v: &Snapshot| {
        v.page(0).unwrap().lines().map(|(_, l)| (l.line.text.clone(), l.line.advance)).collect::<Vec<_>>()
    };
    assert_eq!(text(&marked), text(&plain));
    let bands = marks(&marked, LineMarkKind::Highlight);
    assert!(bands.len() > 1, "{bands:?}");
    assert!(bands.windows(2).all(|b| b[1].0 == b[0].0 + 1), "one on each line: {bands:?}");
    assert!(marks(&plain, LineMarkKind::Highlight).is_empty());
    assert!(marks(&view(LONG, json!({"markStyles":[]})), LineMarkKind::Highlight).is_empty());
}

#[test]
fn a_band_is_painted_before_the_letters_and_a_line_after_them() {
    let config = json!({"markStyles":[{"id":"both","background":{"hex":"#ffee00"},"opacity":100,
        "line":{"style":"solid","color":{"hex":"#ff0000"}}}]});
    let v = view("One :mark[marked] word.", config);
    let mut order = vec![];
    v.paint(0, None, |c| {
        match c {
            Command::Glyphs(g) if g.text.contains("marked") => order.push("text"),
            Command::Path(_, Brush::Fill(ink, Winding::NonZero)) if ink == Color::rgb(255, 238, 0) => {
                order.push("band")
            }
            Command::Path(_, Brush::Fill(ink, _)) if ink == Color::rgb(255, 0, 0) => order.push("line"),
            _ => {}
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(order, ["band", "text", "line"]);
}

#[test]
fn an_underline_joins_its_words_and_a_strike_stops_at_its_own() {
    let v = view("a ++two words++ b ~~gone~~ c", json!({"bodyText":{"plusUnderline":true}}));
    let near = |a: &[(usize, f64, f64)], b: (f64, f64)| {
        assert_eq!(a.len(), 1, "{a:?}");
        assert!((a[0].1 - b.0).abs() < 0.01 && (a[0].2 - b.1).abs() < 0.01, "{a:?} {b:?}");
    };
    near(&marks(&v, LineMarkKind::Underline), words(&v, "two words"));
    near(&marks(&v, LineMarkKind::Strike), words(&v, "gone"));
}

#[test]
fn each_letter_has_a_dot_and_spaces_and_stops_have_none() {
    let v = view("x :dots[ab, c.] :sideline[wavy one]{style=wavy}", json!({}));
    assert_eq!(marks(&v, LineMarkKind::Emphasis).len(), 3);
    let side = marks(&v, LineMarkKind::Sideline);
    let (from, to) = words(&v, "wavy one");
    assert_eq!(side.len(), 1);
    assert!((side[0].1 - from).abs() < 0.01 && (side[0].2 - to).abs() < 0.01);
}

const LINKED: &str = "See [the page](https://a.org/x) and ++all [of it](https://b.org) now++.";

fn linked(style: Value) -> Snapshot {
    view(LINKED, json!({"bodyText":{"plusUnderline":true},"links":{"style":style}}))
}

/// Ink of the linked words, the strokes and the underlines of one output.
fn output(v: &Snapshot, medium: Medium) -> (Vec<Color>, usize, usize) {
    let (mut inks, mut strokes, mut fills) = (vec![], 0, 0);
    v.paint_for(medium, 0, None, |c| {
        match c {
            Command::Glyphs(g) if g.run.hyperlink_span().is_some() && !g.run.space => inks.push(g.color),
            Command::Path(Path::Rule(..), Brush::Stroke(..) | Brush::RoundStroke(..)) => strokes += 1,
            Command::Path(Path::Contours(_), Brush::Fill(..)) => fills += 1,
            _ => {}
        }
        Ok(())
    })
    .unwrap();
    (inks, strokes, fills)
}

#[test]
fn links_change_only_in_the_outputs_of_their_style() {
    let blue = Color::rgb(0x1a, 0x5f, 0xb4);
    let v = linked(json!({"color":{"hex":"#1a5fb4"},"underline":"solid","outputs":["pdf"]}));
    let (inks, strokes, fills) = output(&v, Medium::Pdf);
    assert!(inks.len() >= 4 && inks.iter().all(|c| *c == blue), "{inks:?}");
    // The underline of the text stops where the link has its own.
    assert_eq!((strokes, fills), (2, 2));
    let (inks, strokes, fills) = output(&v, Medium::Screen);
    assert!(inks.iter().all(|c| *c != blue));
    assert_eq!((strokes, fills), (0, 3));
    let dashed = linked(json!({"underline":"dashed","outputs":["canvas"]}));
    assert!(output(&dashed, Medium::Screen).1 > 6);
}

#[test]
fn a_link_line_covers_the_link_only() {
    let v = linked(json!({"underline":"dotted"}));
    let line = &v.page(0).unwrap().lines().next().unwrap().1.line;
    let own = line.link_underlines();
    assert_eq!(own.len(), 2);
    for (u, text) in own.iter().zip(["the page", "of it"]) {
        let (from, to) = words(&v, text);
        assert!((u.start - from).abs() < 0.01 && (u.start + u.length - to).abs() < 0.01, "{u:?} {from} {to}");
    }
}

#[cfg(feature = "publication")]
#[test]
fn readers_write_the_look_of_the_links_as_a_rule_of_their_own() {
    let html = |v: &Snapshot| String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    let styled = html(&linked(json!({"color":{"hex":"#1a5fb4"},"underline":"dotted"})));
    assert!(styled.contains("a.link{color:#1a5fb4;text-decoration:underline dotted;"), "{styled}");
    assert_eq!(styled.matches("class=\"link\"").count(), 2);
    let plain = html(&linked(json!({"color":{"hex":"#1a5fb4"},"outputs":["pdf"]})));
    assert!(!plain.contains("a.link") && !plain.contains("class=\"link\""));
}

#[test]
fn a_character_style_can_name_a_highlight() {
    let source = "See :span[these **two**]{style=\"c\"} words, :span[not]{style=\"d\"} these.";
    let config = json!({"markStyles": [{"id": "y", "background": {"hex": "#ffee00"}}],
        "characterStyles": [{"id": "c", "mark": "y"}, {"id": "d", "mark": "missing"}]});
    let v = view(source, config);
    let found = marks(&v, LineMarkKind::Highlight);
    let (from, to) = words(&v, "these two");
    assert!(!found.is_empty() && found.iter().all(|m| m.1 < to && m.2 > from), "{found:?}");
    let html = String::from_utf8(v.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
    // Its rule and the passage, which holds the bold word too.
    assert_eq!(html.matches("pt-mk-y").count(), 2, "{html}");
}
