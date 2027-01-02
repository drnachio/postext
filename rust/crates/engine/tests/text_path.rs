//! Curved names stay a single, shaped, searchable paragraph.
#[path = "common/pages.rs"]
mod pages;
#[cfg(feature = "pdf")]
#[path = "pdf/streams.rs"]
mod streams;

use postext_engine::{Affinity, Edit, Point, Position, Selection, Snapshot};
use serde_json::{Value, json};

fn frame(text: &str, data: &str, align: &str, fit: &str) -> Snapshot {
    let (source, config) = input(text, data, align, fit);
    pages::view(&source, config, &[])
}

fn input(text: &str, data: &str, align: &str, fit: &str) -> (String, Value) {
    let source = format!("::::page{{template=p}}\n:::frame{{slot=river}}\n{text}\n:::\n::::");
    let config = json!({"pageTemplates":[{"id":"p","area":"trim","frames":[
        {"name":"river","width":pages::px(36.),"path":data,"pathAlign":align,"pathFit":fit}
    ]}]});
    (source, config)
}

fn row(view: &Snapshot) -> &postext_engine::PlacedLine {
    let lines = view.pages().flat_map(|p| p.lines().map(|(_, l)| l)).collect::<Vec<_>>();
    assert_eq!(lines.len(), 1, "{:?}", view.diagnostics());
    assert!(lines[0].line.is_on_path(), "{:?}", view.diagnostics());
    lines[0]
}

const ARC: &str = "M 100 90 C 130 70 170 72 210 96";

#[test]
fn pointer_and_selection_follow_the_rotated_graphemes_after_an_edit() {
    let name = "office cafe\u{301}";
    let (source, config) = input(name, "M160 220v-100", "center", "shrink");
    let engine = pages::engine();
    let mut session = engine.session(pages::document(&source, config, &[])).unwrap();
    let view = session.compose().unwrap();
    let index = source.find(name).unwrap();
    let at = |i| Position::new(0, index + i);
    let selection = Selection::new(at(0), at(name.len()));
    assert_eq!(view.selected_source(selection, "").unwrap(), name);
    let start = view.caret(at(0), Affinity::Downstream).unwrap();
    let carets = view.carets(start.line).unwrap();
    assert_eq!(carets.len(), 12);
    assert!(row(&view).line.glyphs.iter().any(|g| g.cluster_end > g.cluster + 1));
    for caret in &carets {
        assert!((caret.start.y - caret.end.y).abs() < 1e-8);
        assert_eq!(view.caret_at(0, caret.center()).unwrap().position(), caret.position());
    }
    let highlights = view.highlights(&[selection]).unwrap();
    assert_eq!(highlights.len(), 11);
    for (piece, edges) in highlights.iter().zip(carets.windows(2)) {
        assert!((piece.bounds.y - edges[1].center().y).abs() < 1e-8);
        assert!((piece.bounds.bottom() - edges[0].center().y).abs() < 1e-8);
    }
    let edit = Edit::new(&view, 0, index..index + name.len(), "River Alba Blanca");
    let next = session.edit(edit).unwrap().snapshot;
    assert_eq!(row(&next).text(), "River Alba Blanca");
    assert_eq!(row(&view).text(), name);
    assert!(next.pages().eq(engine.compose(next.document()).unwrap().pages()));
}

#[test]
fn a_round_label_leaves_the_middle_available_to_the_map() {
    let name = "River Alba River Alba River Alba";
    let arc = "M 50 100 A 50 50 0 1 1 150 100 A 50 50 0 1 1 50 100";
    let v = frame(name, arc, "center", "tracking");
    let r = row(&v);
    let p = v.pages().next().unwrap();
    let f = p.composed.as_ref().unwrap().frame("river").unwrap();
    let center = p.columns[f.columns.start].bounds.origin() + Point::new(100., 100.);
    assert!(r.bounds.contains(center));
    assert!(v.caret_at(0, center).is_none());
    assert!(v.nearest_caret(0, center).is_some());
    let index = input(name, arc, "center", "tracking").0.find(name).unwrap();
    let mut c = v.caret(Position::new(0, index), Affinity::Downstream).unwrap();
    for k in 1..=name.len() {
        c = v.move_caret(c, postext_engine::Motion::Right).unwrap().caret;
        assert_eq!(c.position(), Position::new(0, index + k));
    }
}

#[test]
fn cursive_tracking_leaves_the_joining_and_visual_order_intact() {
    let mut engine = pages::engine();
    let arabic =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf");
    engine.register_font("IBM Plex Sans Arabic", arabic.as_slice()).unwrap();
    let name = "البيت";
    let compose = |fit| {
        let (source, mut config) = input(name, ARC, "start", fit);
        // A right-anchored frame must have room to its right for the arc.
        config["pageTemplates"][0]["frames"][0]["width"] = pages::px(260.);
        config["direction"] = json!("rtl");
        config["bodyText"] = pages::config(json!({}))["bodyText"].take();
        config["bodyText"]["fontFamily"] = json!("IBM Plex Sans Arabic");
        engine.compose(&pages::document(&source, config, &[])).unwrap()
    };
    let plain = compose("none");
    let spaced = compose("tracking");
    let line = row(&spaced);
    assert!(line.line.runs.iter().all(|r| r.rtl()));
    assert_eq!(line.text(), name);
    assert_eq!(row(&plain).line.glyphs, line.line.glyphs);
    assert!(line.bounds.width < 90.);
    let index = input(name, ARC, "start", "tracking").0.find(name).unwrap();
    let begin = spaced.caret(Position::new(0, index), Affinity::Downstream).unwrap();
    let end = spaced.caret(Position::new(0, index + name.len()), Affinity::Upstream).unwrap();
    assert!(begin.center().x > end.center().x);
    for c in [begin, end] {
        assert_eq!(
            spaced.caret_at(0, c.center()).map(|hit| hit.position()),
            Some(c.position()),
            "{c:?} {:?}",
            line.bounds
        );
    }
}

#[test]
fn one_narrow_frame_one_reading_and_individual_clusters() {
    let view = frame("River **Alba**", ARC, "center", "tracking");
    let r = row(&view);
    assert_eq!(r.text(), "River Alba");
    let l = &r.line;
    assert!(l.runs.iter().any(|r| r.weight >= 600));
    assert!(l.runs.iter().all(|r| r.is_on_path()));
    let first = &l.glyphs[0];
    let last = l.glyphs.last().unwrap();
    let a = l.runs[0].cluster_transform(first).unwrap();
    let b = l.runs.last().unwrap().cluster_transform(last).unwrap();
    assert!(a.0[1] < 0. && b.0[1] > 0.);
    assert!(r.bounds.width > 84. && r.bounds.height > 24.);
    assert!(!l.overfull);
    let notices = view.setting_notices();
    assert!(notices.iter().all(|d| !d.path.contains("/path") && !d.path.contains(".path")), "{notices:?}");
}

#[test]
fn alignment_tracks_the_directed_path_and_the_frame_origin() {
    for (align, fraction) in [("start", 0.), ("center", 0.5), ("end", 1.)] {
        let v = frame("Alba", "M10 80h200", align, "none");
        let p = v.pages().next().unwrap();
        let f = p.composed.as_ref().unwrap().frame("river").unwrap();
        let r = row(&v);
        let pen = p.columns[f.columns.start].bounds.origin();
        let start = pen + Point::new(10. + (200. - r.line.advance) * fraction, 80.);
        let first = &r.line.glyphs[0];
        let axis = r.line.runs[0].cluster_transform(first).unwrap();
        let at = r.origin() + axis.apply(Point::new(0., r.line.baseline));
        assert!(at.distance_squared(start) < 1e-8, "{align} {at:?} {start:?}");
    }
}

#[test]
fn fit_never_wraps_drops_or_silently_truncates() {
    let name = "River Alba Blanca";
    let measured = frame(name, "M0 30h300", "start", "none");
    let width = row(&measured).line.advance / 1.3;
    let data = format!("M20 50h{width}");
    for fit in ["none", "tracking", "shrink"] {
        let v = frame(name, &data, "start", fit);
        let r = row(&v);
        assert_eq!(r.text(), name);
        assert_eq!(r.line.overfull, fit == "none", "{fit}");
        assert_eq!(v.diagnostics().iter().any(|d| d.code == "frame-overflow"), fit == "none", "{fit}");
        let k = r.line.runs[0].cluster_transform(&r.line.glyphs[0]).unwrap().factor();
        assert!((k - if fit == "shrink" { 1. / 1.3 } else { 1. }).abs() < 1e-9);
    }
    for fit in ["none", "tracking", "shrink"] {
        let v = frame(name, "M0 30h12", "start", fit);
        let r = row(&v);
        assert_eq!(r.text(), name);
        assert!(r.line.overfull && r.bounds.width > 12.);
    }
}

#[test]
fn invalid_path_is_reported_and_does_not_remove_text() {
    let v = frame("Alba", "M0 0 L0 0", "center", "none");
    let notices = v.setting_notices();
    assert!(
        notices.iter().any(|d| d.kind == "unknownConfigValue" && d.path == "/pageTemplates/0/frames/0/path"),
        "{notices:?}"
    );
    assert!(v.pages().flat_map(|p| p.lines()).all(|(_, r)| !r.line.is_on_path()));
}

#[cfg(feature = "pdf")]
#[test]
fn tagged_pdf_svg_and_fixed_html_have_curved_ink_and_one_reading() {
    use postext_engine::Format;
    let v = frame("River **Alba**", ARC, "center", "tracking");
    let p = v.export(Format::Pdf).unwrap();
    let h = v.export(Format::Html).unwrap();
    let s = v.export(Format::Svg).unwrap();
    let svg = std::str::from_utf8(&s.bytes).unwrap();
    let html = std::str::from_utf8(&h.bytes).unwrap();
    for output in [svg, html] {
        assert_eq!(output.matches("aria-label=\"River Alba\"").count(), 1);
        assert_eq!(output.matches("<use xlink:href=").count(), 9);
    }

    // The PDF has one tagged reading across the change of face. Compare
    // actual page operators to the matrices sent to the Canvas renderer.
    let tree = serde_json::to_value(v.document_tree()).unwrap();
    let line = tree["pages"][0]["floats"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|f| f["lines"].as_array()?.iter().find(|l| l.get("textPath").is_some()))
        .unwrap();
    assert_eq!(line["text"], "River Alba");
    let canvas = line["textPath"]["glyphs"].as_array().unwrap().iter().filter(|g| g.get("outline").is_some());
    let mut pdf = vec![];
    let mut readings = 0;
    streams::visit(&p.bytes, |stream| {
        if !stream.contains("/ActualText (River Alba)") {
            return;
        }
        readings += stream.matches("/ActualText ").count();
        assert!(stream.contains("/MCID ") && stream.contains("3 Tr"));
        for line in stream.lines().filter_map(|line| line.strip_suffix(" cm")) {
            if line.starts_with("q ") {
                continue;
            }
            let m: Vec<f64> = line.split_whitespace().map(|n| n.parse().unwrap()).collect();
            if m[0].hypot(m[1]) < 0.01 {
                pdf.push(m);
            }
        }
    });
    assert_eq!(readings, 1);
    assert_eq!(pdf.len(), 9);
    assert_eq!(canvas.clone().count(), pdf.len());
    let scale = 72. / v.styles().page.dpi;
    for (g, m) in canvas.zip(pdf) {
        let mut matrix: [f64; 6] = serde_json::from_value(g["matrix"].clone()).unwrap();
        matrix[4] += line["bbox"]["x"].as_f64().unwrap();
        matrix[5] += line["bbox"]["y"].as_f64().unwrap();
        for (x, y) in matrix.iter().zip(m) {
            assert!((x - y / scale).abs() < 1e-5, "{x} vs {}", y / scale);
        }
    }
}

#[test]
fn a_label_on_a_picture_has_a_halo_and_keeps_styled_text() {
    use postext_engine::vdt::Object;
    let text = r#":::figure{resource="bee"}
::label[River *Alba*]{path="M 10 60 Q 80 10 190 60" pathAlign="center" style="sea"}
::label[Longer river]{at="30% 45%" path="M0 0h8" pathFit="shrink" style="sea"}
:::"#;
    let options: Value = json!({"labelStyles":[{"id":"sea","fontSize":pages::px(14.),"halo":{"width":pages::px(2.),"color":{"model":"hex","hex":"#FFFFFF"}}}]});
    let v = pages::view(text, options, &[]);
    let image = v
        .pages()
        .flat_map(|p| p.fragments.iter())
        .find_map(|f| match f.object.as_deref() {
            Some(Object::Image(i)) => Some(i),
            _ => None,
        })
        .unwrap();
    let labels = &image.labels.as_ref().unwrap().items;
    assert_eq!(labels.len(), 2);
    assert_eq!(labels[0].reading(), "River Alba");
    assert!(labels[0].halo.is_some());
    assert!(labels[0].lines[0].line.runs.iter().any(|r| r.italic));
    assert!(labels.iter().all(|l| l.lines.len() == 1 && l.lines[0].line.is_on_path()));
    assert!(!labels[0].overflow && labels[1].overflow);
    assert!(v.label_notices().iter().any(|n| n.concern.code() == "labelOverflow"));
    let mut scaled = false;
    for command in v.display_list(0).unwrap().commands {
        if let postext_engine::Command::Halo(letters, _, width) = command {
            let first = &letters.glyphs[0];
            let factor = letters.placement(first).factor();
            let fit = letters.run.cluster_transform(first).unwrap().factor();
            // The label scales its halo once. Painting must not scale it twice.
            assert!((width - 4. * fit).abs() < 1e-7);
            assert!((letters.outline_width(width) * factor - width).abs() < 1e-7);
            scaled |= fit < 0.71;
        }
    }
    assert!(scaled);
}

#[test]
fn brackets_are_measured_before_an_uneven_scale_or_reversal() {
    let (source, mut cfg) = input("A", "M0 0h200", "start", "none");
    for (reverse, first, sign) in [(false, 170., -1.), (true, 50., 1.)] {
        cfg["pageTemplates"][0]["frames"][0]["pathSegment"] = json!({
            "start":80, "end":20, "reverse":reverse, "transform":[2,0,0,1,10,60]
        });
        let view = pages::view(&source, cfg.clone(), &[]);
        let p = view.pages().next().unwrap();
        let f = p.composed.as_ref().unwrap().frame("river").unwrap();
        let at = p.columns[f.columns.start].bounds.origin();
        let r = row(&view);
        let axes = r.line.runs[0].cluster_transform(&r.line.glyphs[0]).unwrap();
        let point = r.origin() + axes.apply(Point::new(0., r.line.baseline));
        assert!(point.distance_squared(at + Point::new(first, 60.)) < 1e-8);
        assert!((r.line.measure - 120.).abs() < 1e-8);
        assert!((axes.0[0] - sign).abs() < 1e-8);
    }
    cfg["pageTemplates"][0]["frames"][0]["pathSegment"] = json!({"start":10, "end":10});
    let view = pages::view(&source, cfg, &[]);
    assert!(view.setting_notices().iter().any(|d| d.path.ends_with("/pathSegment")));
}
