//! Atomic strips share grid, lettering, figure counters and text flow.
use postext_engine::{
    CancellationToken, Command, Document, Edit, Engine, Error, OpenOptions, Owner, Result, Snapshot, vdt::LineRole,
};
use serde_json::json;
use std::{collections::BTreeMap, sync::Arc};

const FACE: &[u8] = include_bytes!("../../../../apps/web/public/presets/pepper-carrot/fonts/ComicNeue-Regular.woff2");
const STRIP: &str = r#":::strip{split="* | * | *" width=72% align=end type=figure id=daily caption="On the way."}
::panel
Ana: Morning!
::panel
::panel
:::"#;
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("Comic Neue", FACE).unwrap();
    e
}
fn settings(two: bool) -> serde_json::Value {
    json!({
        "page":{"sizePreset":"17x24","dpi":144},
        "bodyText":{"fontFamily":"Comic Neue","hyphenation":{"enabled":false}},
        "comics":{"lettering":{"fontFamily":"Comic Neue"}},
        "captionStyle":{"fontFamily":"Comic Neue","backgroundEnabled":true,
            "background":{"hex":"#eeeeee","model":"hex"},"position":"above"},
        "layout":{"layoutType":if two{"double"}else{"single"}}
    })
}
fn book(raw: &str, two: bool) -> Result<Document> {
    Document::markdown(raw).with_config(settings(two))
}

#[test]
fn the_local_grid_and_its_ink_follow_the_measured_slot() -> Result<()> {
    let raw = format!("Before. 🐦\n\n{STRIP}\n\nAfter.");
    let view = engine().compose(&book(&raw, false)?)?;
    assert_eq!(view.page_count(), 1);
    let p = view.page(0).unwrap();
    assert!(p.comic().is_none() && p.facing_page().is_none());
    let (f, board) = p.strips().next().unwrap();
    assert!(!f.floating);
    assert_eq!(&raw[view.source(f.block).unwrap().bytes()], STRIP);
    assert_eq!(view.reference_target("daily").unwrap().block, f.block);
    let s = board.strip().unwrap();
    assert!(s.caption_above && s.slot.x > 0. && s.slot.y > 0.);
    assert_eq!(s.flow_bounds, f.bounds);
    assert_eq!(s.offset, f.bounds.origin());
    assert_eq!(board.sheet().frame, s.slot.translate(s.offset));
    assert_eq!(s.local.frame, s.slot);
    assert_eq!(s.caption.len(), 1);
    assert_eq!(f.lines[0].role, LineRole::Caption);
    assert_eq!(f.lines[0].bounds, s.caption[0].bounds.translate(s.offset));
    assert!(f.caption_background.as_ref().unwrap().0.bottom() <= board.sheet().frame.y);
    for (a, b) in s.local.panels.iter().zip(&board.sheet().panels) {
        assert_eq!(a.bounds.translate(s.offset), b.bounds);
        assert_eq!(board.sheet().hit(b.bounds.center()), Some(b));
    }
    let (placed, ink) = board.balloons().next().unwrap();
    assert_eq!(placed.offset, s.offset);
    assert_eq!(placed.balloon.plain_text(), "Morning!");
    assert!(board.sheet().frame.intersects(placed.bounds()));
    let list = view.display_list(0)?;
    let mut spoken = 0;
    for op in list.commands {
        if let Command::Push(g) = op
            && let Owner::Balloon(owner) = g.owner
        {
            spoken += 1;
            assert_eq!(g.transform, placed.transform());
            assert!(std::ptr::eq(ink, owner.letters));
        }
    }
    assert_eq!(spoken, 1);
    Ok(())
}

#[test]
fn a_float_only_group_keeps_its_anchor_and_its_unsnapped_height() -> Result<()> {
    for mode in ["top", "bottom", "auto"] {
        let raw = format!(
            "Before.\n\n:::pagebreak\n\n{}",
            STRIP.replace("width=72%", &format!("placement={mode} width=45%"))
        );
        let view = engine().compose(&book(&raw, true)?)?;
        let p = view.page(1).unwrap();
        let (f, c) = p.strips().next().unwrap();
        assert!(f.floating);
        let s = c.strip().unwrap();
        assert_eq!(s.flow_bounds.height, s.slot.bottom());
        assert_eq!(view.reference_location("daily").unwrap().page, 1);
        assert_eq!(s.slot.translate(f.bounds.origin()), c.sheet().frame);
        if mode == "bottom" {
            assert!(p.content.bottom() - f.bounds.bottom() < 24.);
        } else {
            assert_eq!(f.bounds.y, p.content.y);
        }
    }
    Ok(())
}

#[test]
fn a_span_can_follow_a_successful_cut_but_never_skips_an_uneven_band() -> Result<()> {
    for (aspect, pages) in [("3", 1), ("2.4", 1), ("2.1", 2), ("1", 2)] {
        let raw = format!(
            ":::strip{{aspect={aspect}}}\n::panel\n::panel\n:::\n\n:::strip{{span=page}}\n::panel\n::panel\n:::\n\nAfter."
        );
        let view = engine().compose(&book(&raw, true)?)?;
        assert_eq!(view.page_count(), pages, "{aspect}");
        let last = view.page(pages - 1).unwrap();
        assert_eq!(last.columns.len(), 5);
        let (f, c) = last.strips().last().unwrap();
        assert_eq!(f.column, 2);
        assert!(last.columns[2].spanning);
        assert_eq!(c.sheet().frame.width, last.content.width);
        if pages == 2 {
            assert_eq!(f.bounds.y, last.content.y)
        }
    }
    Ok(())
}

fn prose(n: usize, prefix: &str) -> String {
    (0..n).map(|i| format!("{prefix} {i} lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.")).collect::<Vec<_>>().join("\n\n")
}

#[test]
fn closing_the_upper_band_leaves_the_columns_below_the_strip_available() -> Result<()> {
    let raw =
        format!("{}\n\n:::strip{{span=page}}\n::panel\n::panel\n:::\n\n{}", prose(3, "Paragraph"), prose(40, "After"));
    let view = engine().compose(&book(&raw, true)?)?;
    let p = view.page(0).unwrap();
    let cols = &p.columns;
    assert_eq!(cols.len(), 5);
    assert_eq!((cols[0].used, cols[1].used), (144., 72.));
    assert_eq!((cols[2].band, cols[2].used), (0, 456.));
    for col in &cols[3..] {
        assert_eq!((col.band, col.used), (1, 504.));
        assert_eq!(col.flow_bounds.y, cols[2].flow_bounds.bottom());
        assert_eq!(col.flow_bounds.bottom(), p.content.bottom());
        assert!(col.used <= col.flow_bounds.height);
    }
    Ok(())
}

#[test]
fn a_moved_heading_returns_its_box_and_keeps_the_before_space() -> Result<()> {
    let raw = format!(
        "{}\n\n## Comic\n\n:::strip{{height=9cm}}\n::panel\n::panel\n:::\n\n{}",
        prose(11, "Paragraph"),
        prose(4, "After")
    );
    let view = engine().compose(&book(&raw, true)?)?;
    let p = view.page(0).unwrap();
    assert_eq!(p.columns[0].fragments.len(), 11);
    assert_eq!(p.columns[0].used, 11. * 72. + 45.);
    assert_eq!(p.strips().next().unwrap().0.column, 1);
    Ok(())
}

fn illustration(raw: &str) -> Result<Document> {
    let spec = json!({"name":"Coast","version":1,"id":"coast","configVersion":postext_engine::CONFIG_VERSION,
       "locale":"en","markdown":"one.md","config":settings(false),
       "resources":[{"kind":"bitmap","id":"sea","typeId":"figure","alt":"Blue water",
            "bitmap":{"fileId":"sea.png","width":3000,"height":1000,"format":"png"},
            "safeArea":{"x":0.3,"y":0.0,"width":0.4,"height":1.0}}]});
    let store = BTreeMap::<String, Arc<[u8]>>::from([
        ("preset.json".into(), Arc::from(spec.to_string().as_bytes())),
        ("one.md".into(), Arc::from(raw.as_bytes())),
    ]);
    OpenOptions::default().from_provider(Arc::new(store))
}

#[test]
fn counters_advance_at_the_fence_and_respect_first_names_and_real_resources() -> Result<()> {
    let mut raw = String::from("See :ref{id=\"daily\"}.\n\n");
    for id in ["", "id=daily", "id=daily", "id=sea", "id=last"] {
        raw += &format!(":::strip{{width=30% type=figure {id} caption=\"Sea.\"}}\n::panel\n::panel\n:::\n\n");
    }
    raw += "See :ref{id=\"daily\"} or :ref{id=\"last\"}.";
    let view = engine().compose(&illustration(&raw)?)?;
    let strips: Vec<_> = view.pages().flat_map(|p| p.strips()).collect();
    let numbers: Vec<_> =
        strips.iter().map(|(_, b)| b.strip().unwrap().label.as_ref().map(|l| l.number.as_ref())).collect();
    assert_eq!(numbers, [Some("1"), Some("2"), None, None, Some("3")]);
    let target = view.reference_target("daily").unwrap();
    assert_eq!(target.block, strips[1].0.block);
    assert_eq!(target.title.as_ref(), "Sea.");
    assert_eq!(view.reference_target("last").unwrap().block, strips[4].0.block);
    assert_ne!(view.reference_target("sea").map(|v| v.block), Some(strips[3].0.block));
    let first = &view.page(0).unwrap().fragments[0].lines[0];
    assert_eq!(first.line.text.as_ref(), "See Fig.\u{a0}2.");
    Ok(())
}

#[test]
fn physical_placement_keeps_vertical_and_mirrored_captions_attached() -> Result<()> {
    for (mode, dir) in [("vertical-rl", "ltr"), ("vertical-lr", "ltr"), ("horizontal-tb", "rtl")] {
        let mut cfg = settings(false);
        cfg["layout"]["writingMode"] = mode.into();
        cfg["direction"] = dir.into();
        let raw = STRIP.replace("width=72%", "width=45% aspect=0.5");
        let view = engine().compose(&Document::markdown(raw).with_config(cfg)?)?;
        let p = view.page(0).unwrap();
        let (f, c) = p.strips().next().unwrap();
        let s = c.strip().unwrap();
        let page = &view.styles().page;
        let map = page.flow_to_page(page.trim());
        assert_eq!(map.bounds(s.flow_bounds), f.bounds);
        let project = |r: postext_engine::Rect| map.bounds(r.translate(s.flow_bounds.origin()));
        let art = project(s.slot);
        assert!((c.sheet().frame.x - art.x).abs() < 1e-10);
        assert!((c.sheet().frame.y - art.y).abs() < 1e-10);
        assert_eq!(f.caption_background.as_ref().unwrap().0, project(s.background.as_ref().unwrap().0));
        let caption = project(s.caption[0].bounds);
        if dir == "rtl" {
            // The words end where the strip does, at the right.
            assert!((f.lines[0].advance_bounds().right() - caption.right()).abs() < 1e-9);
            assert_eq!(f.lines[0].bounds.y, caption.y);
        } else {
            assert_eq!(f.lines[0].bounds, caption);
        }
        assert_eq!(f.lines[0].line.writing, page.writing);
        assert!(!art.intersects(f.lines[0].bounds));
    }
    Ok(())
}

fn fresh(e: &Engine, s: &Snapshot) -> Result<()> {
    let full = e.compose(s.document())?;
    assert!(full.pages().eq(s.pages()));
    assert_eq!(full.diagnostics(), s.diagnostics());
    for (i, p) in s.pages().enumerate() {
        for (f, _) in p.strips() {
            assert_eq!(full.source(f.block), s.source(f.block));
            assert_eq!(full.locations(f.block), s.locations(f.block));
            assert_eq!(full.display_list(i)?.commands.len(), s.display_list(i)?.commands.len());
        }
    }
    Ok(())
}

#[test]
fn retained_dialogue_and_width_edits_are_transactional() -> Result<()> {
    let e = engine();
    let mut config = settings(true);
    config["comics"]["panel"] = json!({"borderStyle":"rough"});
    let raw = format!("Short.\n\nOne.\n\n:::pagebreak\n\n{STRIP}\n\nAfter.");
    let mut session = e.session(Document::markdown(raw.as_str()).with_config(config)?)?;
    let mut view = session.compose()?;
    for (a, b) in
        [("Short", "Préface"), ("Morning!", "Good evening!"), ("72%", "55%"), ("align=end", "placement=bottom")]
    {
        let at = view.document().chapter(0).unwrap().source.text().find(a).unwrap();
        view = session.edit(Edit::new(&view, 0, at..at + a.len(), b))?.snapshot;
        fresh(&e, &view)?;
    }
    let (f, _) = view.pages().flat_map(|p| p.strips()).next().unwrap();
    assert!(f.floating);
    let at = view.source(f.block).unwrap().start.utf8;
    let stop = CancellationToken::new();
    let result = session.edit_with(Edit::new(&view, 0, at..at, "A new paragraph.\n\n"), &stop, |s| {
        if s.page.is_some_and(|p| p.strips().next().is_some()) {
            stop.cancel()
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), view.revision());
    assert!(session.snapshot().unwrap().pages().eq(view.pages()));
    Ok(())
}

#[test]
fn a_cropped_strip_reports_its_physical_warning_after_a_page_break() -> Result<()> {
    let raw = "First.\n\n:::pagebreak\n\n:::strip{aspect=0.6}\n::panel{art=sea}\n:::";
    let e = engine();
    let view = e.compose(&illustration(raw)?)?;
    let (f, c) = view.page(1).unwrap().strips().next().unwrap();
    assert_eq!(c.sheet().warnings.len(), 1);
    assert_eq!(c.strip().unwrap().local.warnings, c.sheet().warnings);
    assert_eq!(view.source(f.block).unwrap().start.utf8, raw.find(":::strip").unwrap());
    assert!(!view.diagnostics().iter().any(|d| d.code == "missing-resource"));
    Ok(())
}

#[cfg(all(feature = "pdf", feature = "raster"))]
#[test]
fn print_and_accessible_output_keep_both_the_caption_and_the_utterance() -> Result<()> {
    use postext_engine::{ExportOptions, Format};
    let out = std::env::var_os("POSTEXT_STRIP_CAPTURE").map(std::path::PathBuf::from);
    let cancel = CancellationToken::new();
    for position in ["above", "below"] {
        let mut cfg = settings(false);
        cfg["captionStyle"]["position"] = position.into();
        let doc = Document::markdown(format!("Before.\n\n{STRIP}\n\nAfter.")).with_config(cfg)?;
        let view = engine().compose(&doc)?;
        let dir = out.as_ref().map(|base| {
            let path = base.join(position);
            std::fs::create_dir(&path).unwrap();
            path
        });
        let svg = String::from_utf8(view.export(Format::Svg)?.bytes).unwrap();
        assert!(svg.contains("Morning!") && svg.contains("On the way."));
        if let Some(dir) = &dir {
            std::fs::write(dir.join("strip.svg"), svg).unwrap();
            std::fs::write(dir.join("strip.png"), view.export(Format::Png)?.bytes).unwrap();
        }
        for (profile, standards) in [("ua1", ["pdfa-2u", "pdfua-1"]), ("ua2", ["pdfa-4", "pdfua-2"])] {
            let mut opts = ExportOptions::default();
            opts.pdf.conformance = Some(standards.map(String::from).to_vec());
            let book = view.export_with(Format::Pdf, &opts, &cancel, |_| {})?;
            assert!(book.bytes.starts_with(b"%PDF-"));
            if let Some(dir) = &dir {
                std::fs::write(dir.join(format!("{profile}.pdf")), book.bytes).unwrap();
            }
        }
    }
    Ok(())
}

#[test]
fn the_figure_label_preserves_real_glyphs_when_the_requested_face_has_no_arabic() -> Result<()> {
    use postext_engine::FontDescriptor;
    let mut e = engine();
    for (name, data) in [
        (
            "Comic Neue",
            include_bytes!("../../../../apps/web/public/presets/pepper-carrot/fonts/ComicNeue-Bold.woff2").as_slice(),
        ),
        (
            "Playpen Sans Arabic",
            include_bytes!("../../../../apps/web/public/presets/pepper-carrot/fonts/PlaypenSansArabic-Bold.woff2")
                .as_slice(),
        ),
    ] {
        let mut f = FontDescriptor::new(name);
        f.weight = 700;
        e.register_font(f, data)?;
    }
    e.register_font(
        "Playpen Sans Arabic",
        include_bytes!("../../../../apps/web/public/presets/pepper-carrot/fonts/PlaypenSansArabic-Regular.woff2")
            .as_slice(),
    )?;
    let mut cfg = settings(false);
    cfg["bodyText"]["fontFamily"] = "Playpen Sans Arabic".into();
    cfg["direction"] = "rtl".into();
    cfg["locale"] = "ar".into();
    let raw = "قبل.\n\n:::strip{align=start width=40% caption=\"On the way.\" type=figure id=daily}\n::panel\n::panel\n:::\n\nبعد.";
    let view = e.compose(&Document::markdown(raw).with_config(cfg)?)?;
    let (f, board) = view.page(0).unwrap().strips().next().unwrap();
    let line = &f.lines[0].line;
    assert_eq!(line.text.as_ref(), "شكل\u{a0}١. On the way.");
    assert!(line.glyphs.iter().all(|g| g.id != 0));
    let ids = line
        .runs
        .iter()
        .filter(|r| view.fonts().get(r.font).unwrap().descriptor().family.as_ref() == "Playpen Sans Arabic")
        .flat_map(|r| line.glyphs[r.glyphs.clone()].iter().map(|g| g.id))
        .collect::<Vec<_>>();
    // The WOFF2 subset renumbers these glyphs. Independent shaping of
    // this file gives advances 355, 703, 372 and 756 in 1000 em units.
    assert_eq!(ids, [1392, 1223, 1196, 1091]);
    assert_eq!(board.strip().unwrap().caption[0].bounds.width, 127.39199999999997);
    Ok(())
}
