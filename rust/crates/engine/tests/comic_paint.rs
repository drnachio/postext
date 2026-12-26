//! Exercise actual painting, including a lazy image provider and a right leaf.
use postext_engine::{Command, Engine, OpenOptions, Owner, Rect, ResourceProvider, Result, Snapshot, Transform};
use std::collections::BTreeMap;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

const FACE: &[u8] = include_bytes!("../../../../apps/web/public/presets/pepper-carrot/fonts/ComicNeue-Regular.woff2");
const ROUGH: &str = r#":::page{split="45~55 | 55~45"}
::panel{art=port mirror pop=port}
Alex{style=thought}: Cloudy.
Alex{whisper}: Hush.
::panel{art=starboard}
Alex: Calm.
Alex: At last.
sfx{at="78% 30%" rotate=-8}: WHAM!
:::"#;
const SPREAD: &str = r#":::page{spread split="25 | 50 | *" gutter=2mm}
::panel
caption: A coast.
::panel{art=port}
Alex: Beside the sea.
::panel{art=starboard}
Ben: Where?
:::"#;
const CUT: &str = r#":::page{split="40~60 | 60~40"}
::panel{art=port mirror}
::panel{art=starboard}
:::"#;

struct Files {
    data: BTreeMap<String, Arc<[u8]>>,
    pictures: AtomicUsize,
}
impl ResourceProvider for Files {
    fn read(&self, key: &str) -> Result<Arc<[u8]>> {
        if key.ends_with(".png") {
            self.pictures.fetch_add(1, Ordering::Relaxed);
        }
        self.data.read(key)
    }
    fn file_size(&self, key: &str) -> Result<Option<usize>> {
        self.data.file_size(key)
    }
}
#[cfg(feature = "raster")]
fn pixels(port: bool) -> Arc<[u8]> {
    use postext_engine::{Format, publication::Bitmap};
    let mut rgba = vec![];
    for _ in 0..96 {
        for x in 0..96 {
            rgba.extend(if !port {
                [37u8, 68, 218, 255]
            } else if x < 48 {
                [217, 64, 16, 255]
            } else {
                [23, 149, 47, 255]
            });
        }
    }
    Bitmap { x: 0, y: 0, width: 96, height: 96, rgba }.encode(Format::Png, 90).unwrap().into()
}
#[cfg(not(feature = "raster"))]
fn pixels(_: bool) -> Arc<[u8]> {
    Arc::from(include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png").as_slice())
}
fn book(source: &str, missing: bool) -> Result<(Snapshot, Arc<Files>)> {
    use serde_json::json;
    let art = |id: &str, alt: &str| {
        json!({"kind":"bitmap","id":id,"typeId":"figure","alt":alt,"altText":alt,
        "bitmap":{"fileId":format!("{id}.png"),"width":96,"height":96,"format":"png"},
        "anchors":[{"id":"Alex","x":0.44,"y":0.71}]})
    };
    let config = json!({"page":{"sizePreset":"17x24","dpi":96},"locale":"en",
        "bodyText":{"fontFamily":"Comic Neue","hyphenation":{"enabled":false}},
        "comics":{"lettering":{"fontFamily":"Comic Neue"},
            "panel":{"borderStyle":"rough","background":{"hex":"#f9edda","model":"hex"},"borderColor":{"hex":"#183757","model":"hex"}},
            "balloonStyles":[{"id":"thought","double":true,"shape":"wavy","fill":{"hex":"#f9edda","model":"hex"}}]}});
    let manifest = json!({"name":"Coast","version":1,"id":"coast","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"en","markdown":"one.md","config":config,"resources":[art("port","West beach"),art("starboard","East cliff")]});
    let mut data = BTreeMap::from([
        ("preset.json".into(), Arc::from(manifest.to_string().as_bytes())),
        ("one.md".into(), Arc::from(source.as_bytes())),
    ]);
    if !missing {
        data.insert("port.png".into(), pixels(true));
        data.insert("starboard.png".into(), pixels(false));
    }
    let store = Arc::new(Files { data, pictures: AtomicUsize::new(0) });
    let doc = OpenOptions::default().from_provider(store.clone())?;
    let mut e = Engine::new();
    e.register_font("Comic Neue", FACE)?;
    Ok((e.compose(&doc)?, store))
}

#[test]
fn the_clip_is_local_to_the_art_and_sound_is_last() -> Result<()> {
    let (view, store) = book(ROUGH, false)?;
    let comic = view.page(0).unwrap().comic().unwrap();
    let list = view.display_list(0)?;
    let mut order = vec![];
    let mut depth = 0;
    let mut clip = None;
    let mut contours = vec![];
    let mut images = 0;
    let mut turned = 0;
    let mut dashed = 0;
    let mut halo = 0;
    let mut glyphs = 0;
    for op in list.commands {
        match op {
            Command::Push(g) => {
                depth += 1;
                if let Some((path, _)) = g.contour_clip() {
                    assert!(clip.replace(depth).is_none());
                    contours.push(path.as_ptr());
                }
                match g.owner {
                    Owner::ComicPanel(p) => order.push(format!("art{}", p.index)),
                    Owner::ComicOverlay(p) => order.push(format!("pop{}", p.index)),
                    Owner::Balloon(paint) => {
                        let (p, ink) = (paint.placed(), paint.letters);
                        order.push(p.balloon.plain_text().to_string());
                        assert_eq!(g.transform, p.transform());
                        assert!(p.paint_bounds(ink).intersects(p.bounds()));
                        if g.transform != Transform::IDENTITY {
                            turned += 1;
                        }
                    }
                    _ => {}
                }
            }
            Command::Pop => {
                if clip == Some(depth) {
                    clip = None;
                }
                depth -= 1;
            }
            Command::Image(i) => {
                assert_eq!(i.decorative, clip.is_none());
                images += 1;
            }
            Command::Dashed(d) => {
                assert!(d.lengths().count() >= 2);
                dashed += 1;
            }
            Command::Halo(l, _, w) => {
                assert!(w > 0.);
                halo += l.glyphs.len();
            }
            Command::Glyphs(l) => {
                assert_eq!(clip, None);
                glyphs += l.glyphs.len();
            }
            _ => {}
        }
    }
    assert_eq!(depth, 0);
    assert_eq!(images, 3);
    assert_eq!(contours.len(), 2);
    assert_eq!(turned, 1);
    assert_eq!(dashed, 1);
    assert!(halo > 0 && glyphs > halo);
    assert_eq!(order, ["art0", "art1", "pop0", "Cloudy.", "Hush.", "Calm.", "At last.", "WHAM!"]);
    assert_eq!(glyphs, comic.balloons().map(|(_, i)| i.glyphs().len()).sum::<usize>());
    let mut repeated = vec![];
    view.paint(0, None, |cmd| {
        if let Command::Push(group) = cmd
            && let Some((path, _)) = group.contour_clip()
        {
            repeated.push(path.as_ptr());
        }
        Ok(())
    })?;
    assert_eq!(contours, repeated);
    assert_eq!(store.pictures.load(Ordering::Relaxed), 0);
    Ok(())
}

#[test]
fn offscreen_panels_and_lettering_are_not_submitted() -> Result<()> {
    let (view, store) = book(ROUGH, false)?;
    let mut count = 0;
    view.paint(0, Some(Rect::new(0., 0., 1., 1.)), |cmd| {
        if matches!(cmd, Command::Image(_) | Command::Glyphs(_) | Command::Halo(..) | Command::Dashed(_)) {
            count += 1;
        }
        Ok(())
    })?;
    assert_eq!(count, 0);
    assert_eq!(store.pictures.load(Ordering::Relaxed), 0);
    Ok(())
}
#[test]
fn right_leaf_places_each_balloon_once() -> Result<()> {
    let (view, _) = book(SPREAD, false)?;
    let mut seen = vec![];
    for page in view.pages().filter(|p| p.comic().is_some()) {
        view.paint(page.index, None, |cmd| {
            if let Command::Push(g) = cmd
                && let Owner::Balloon(paint) = g.owner
            {
                let (p, ink) = (paint.placed(), paint.letters);
                assert!(page.bounds.intersects(p.paint_bounds(ink)));
                assert_eq!(p.transform(), g.transform);
                seen.push((p.balloon.plain_text().to_string(), p.offset.x));
            }
            Ok(())
        })?;
    }
    assert_eq!(seen.len(), 3);
    assert_eq!(seen[0].1, 0.);
    assert!(seen[2].1 < 0.);
    Ok(())
}

#[test]
fn a_mirror_is_applied_to_the_whole_uncut_picture() -> Result<()> {
    let (view, store) = book(CUT, false)?;
    let page = view.page(0).unwrap();
    let panel = &page.comic().unwrap().sheet().panels[0];
    let b = panel.art.as_ref().unwrap().placement.bounds;
    let mut images = 0;
    let mut flips = 0;
    view.paint(0, None, |cmd| {
        match cmd {
            Command::Push(g) if matches!(g.owner, Owner::ImageCrop) => {
                assert_eq!(g.transform, Transform([-1., 0., 0., 1., b.right(), b.y]));
                flips += 1;
            }
            Command::Image(i) => {
                if images == 0 {
                    assert_eq!(i.destination(), Rect::new(0., 0., b.width, b.height));
                }
                images += 1;
            }
            _ => {}
        }
        Ok(())
    })?;
    assert_eq!((images, flips), (2, 1));
    assert_eq!(store.pictures.load(Ordering::Relaxed), 0);
    Ok(())
}

#[cfg(feature = "publication")]
#[test]
fn svg_keeps_cuts_and_announces_each_utterance_once() -> Result<()> {
    use postext_engine::Format;
    let (view, store) = book(ROUGH, false)?;
    let bytes = view.export(Format::Svg)?.bytes;
    assert!(store.pictures.load(Ordering::Relaxed) >= 2);
    let source = std::str::from_utf8(&bytes).unwrap();
    let xml = roxmltree::Document::parse(source).unwrap();
    let images: Vec<_> = xml.descendants().filter(|n| n.has_tag_name("image")).collect();
    assert_eq!(images.len(), 3);
    assert_eq!(images[0].attribute("aria-label"), Some("West beach"));
    assert_eq!(images[1].attribute("aria-label"), Some("East cliff"));
    assert_eq!(images[2].attribute("aria-hidden"), Some("true"));
    let cuts = xml
        .descendants()
        .filter(|n| n.has_tag_name("clipPath") && n.children().any(|e| e.has_tag_name("path")))
        .count();
    assert_eq!(cuts, 2);
    assert!(xml.descendants().any(|n| n.has_attribute("stroke-dasharray")));
    for word in ["Cloudy.", "Hush.", "Calm.", "At last.", "WHAM!"] {
        assert_eq!(xml.descendants().filter(|n| n.attribute("aria-label") == Some(word)).count(), 1, "{word}");
    }
    Ok(())
}
#[cfg(feature = "publication")]
#[test]
fn a_missing_picture_leaves_a_grey_area_and_a_finding() -> Result<()> {
    let (view, store) = book(CUT, true)?;
    assert!(!view.display_list(0)?.commands.is_empty());
    assert_eq!(store.pictures.load(Ordering::Relaxed), 0);
    let page = view.export(postext_engine::Format::Svg)?;
    assert!(page.diagnostics.iter().any(|d| d.code == "missingImage" && d.page == Some(0)));
    Ok(())
}

#[cfg(feature = "raster")]
#[test]
fn rendered_regions_match_pixels_and_the_slanted_edge_has_no_art_leak() -> Result<()> {
    use postext_engine::{CancellationToken, ExportOptions, publication::Rasterizer};
    let cancel = CancellationToken::new();
    for script in [CUT, ROUGH] {
        let (view, _) = book(script, false)?;
        let mut renderer = Rasterizer::new(&view);
        for dpi in [96., 137.] {
            let mut opts = ExportOptions { dpi, ..Default::default() };
            let page = renderer.render(&opts, &cancel)?;
            let frame = view.page(0).unwrap().comic().unwrap().sheet().frame;
            let sample = |s: f64, t: f64| {
                let x = ((frame.x + s * frame.width) * dpi / 96.) as usize;
                let y = ((frame.y + t * frame.height) * dpi / 96.) as usize;
                let off = 4 * (x + y * page.width as usize);
                &page.rgba[off..off + 4]
            };
            if script == CUT {
                // Independent checks on each side of the mirror and divider.
                assert_eq!(sample(0.1, 0.5), [23, 149, 47, 255]);
                assert_eq!(sample(0.36, 0.5), [217, 64, 16, 255]);
                assert_eq!(sample(0.5, 0.08), [37, 68, 218, 255]);
                assert_eq!(sample(0.5, 0.92), [217, 64, 16, 255]);
            }
            opts.region = Some(Rect::new(frame.x + 11.5, frame.y + 8.25, frame.width * 0.91, frame.height * 0.74));
            let piece = renderer.render(&opts, &cancel)?;
            for row in 0..piece.height {
                let target = ((piece.y + row) * page.width + piece.x) as usize * 4;
                let len = piece.width as usize * 4;
                let begin = row as usize * len;
                assert!(
                    page.rgba[target..target + len] == piece.rgba[begin..begin + len],
                    "device row {}",
                    row + piece.y
                );
            }
        }
        assert!(renderer.cache_bytes() > 0);
    }
    Ok(())
}

#[cfg(all(feature = "pdf", feature = "raster"))]
#[test]
fn capture_page_art_and_tagged_publications() -> Result<()> {
    use postext_engine::{CancellationToken, ExportOptions, Format};
    let cancel = CancellationToken::new();
    let out = std::env::var_os("POSTEXT_COMIC_CAPTURE").map(std::path::PathBuf::from);
    for (name, script) in [("rough", ROUGH), ("cut", CUT), ("spread", SPREAD)] {
        let (view, _) = book(script, false)?;
        let dir = out.as_ref().map(|base| {
            let path = base.join(name);
            std::fs::create_dir(&path).unwrap();
            path
        });
        for (profile, standards) in [("ua1", ["pdfa-2u", "pdfua-1"]), ("ua2", ["pdfa-4", "pdfua-2"])] {
            let mut opts = ExportOptions::default();
            opts.pdf.conformance = Some(standards.map(String::from).to_vec());
            let book = view.export_with(Format::Pdf, &opts, &cancel, |_| {})?;
            assert!(!book.diagnostics.iter().any(|d| d.code == "pdfMissingAlt"));
            assert!(book.bytes.starts_with(b"%PDF-"));
            if let Some(dir) = &dir {
                std::fs::write(dir.join(format!("{profile}.pdf")), book.bytes).unwrap();
            }
        }
        let Some(dir) = dir else { continue };
        std::fs::write(dir.join("basic.pdf"), view.export(Format::Pdf)?.bytes).unwrap();
        for p in view.pages() {
            let Some(comic) = p.comic() else { continue };
            let index = p.index;
            let opts = ExportOptions { page: index, dpi: 96., ..Default::default() };
            for (ext, format) in [("png", Format::Png), ("svg", Format::Svg)] {
                let bytes = view.export_with(format, &opts, &cancel, |_| {})?.bytes;
                std::fs::write(dir.join(format!("{index}.{ext}")), bytes).unwrap();
            }
            let frame = comic.sheet().frame;
            let values = serde_json::json!({"frame":[frame.x,frame.y,frame.width,frame.height],
                "text":comic.balloons().map(|(p,_)|p.balloon.plain_text().to_string()).collect::<Vec<_>>()});
            std::fs::write(dir.join(format!("{index}.json")), values.to_string()).unwrap();
        }
    }
    Ok(())
}

#[test]
fn logical_order_includes_a_crossing_illustration_only_once() -> Result<()> {
    use postext_engine::ComicReading;
    for (script, expected) in [
        (SPREAD.into(), vec!["A coast.", "West beach", "Beside the sea.", "East cliff", "Where?"]),
        (
            ROUGH.replace(
                "Alex: Calm.\nAlex: At last.\nsfx{at=\"78% 30%\" rotate=-8}: WHAM!",
                "sfx{at=\"78% 30%\" rotate=-8}: WHAM!\nAlex: Calm.\nAlex: At last.",
            ),
            vec!["West beach", "Cloudy.", "Hush.", "East cliff", "WHAM!", "Calm.", "At last."],
        ),
    ] {
        let (view, _) = book(&script, false)?;
        let mut words = vec![];
        for c in view.pages().filter_map(|p| p.comic()) {
            for entry in c.reading_order() {
                words.push(match entry {
                    ComicReading::Illustration(p) => p.alternative().to_string(),
                    ComicReading::Balloon(p, _) => p.balloon.plain_text().to_string(),
                    _ => panic!("unknown comic reading"),
                });
            }
        }
        assert_eq!(words, expected);
    }
    Ok(())
}

#[test]
fn moving_a_rough_frame_across_a_rejoined_tail_reseeds_only_the_new_snapshot() -> Result<()> {
    use postext_engine::{Brush, Edit, Path};
    let mut engine = Engine::new();
    engine.register_font("Comic Neue", FACE)?;
    fn contour(view: &Snapshot) -> Result<Vec<postext_engine::PathElement>> {
        let i = view.pages().find(|p| p.comic().is_some()).unwrap().index;
        let mut path = vec![];
        view.paint(i, None, |cmd| {
            if let Command::Path(Path::Contours(c), Brush::RoundStroke(..)) = cmd {
                path.extend_from_slice(c)
            }
            Ok(())
        })?;
        assert!(!path.is_empty());
        Ok(path)
    }
    for spaces in [0, 20] {
        let source = format!("One.\n\n{}{CUT}", ":::pagebreak\n\nTail.\n\n".repeat(spaces));
        let (initial, _) = book(&source, false)?;
        let mut session = engine.session(initial.document().clone())?;
        let original = session.compose()?;
        let path = contour(&original)?;
        let leaf = original.pages().find(|p| p.comic().is_some()).unwrap().index;
        let cancel = postext_engine::CancellationToken::new();
        let aborted = session.edit_with(Edit::new(&original, 0, 0..3, "Preface"), &cancel, |progress| {
            if progress.page.is_some_and(|p| p.index == leaf) {
                cancel.cancel();
            }
        });
        assert!(matches!(aborted, Err(postext_engine::Error::Cancelled)));
        assert_eq!(session.document().revision(), original.document().revision());
        let same = session.edit(Edit::new(&original, 0, 0..3, "Oné"))?;
        assert!(same.damage.iter().all(|d| d.page == 0));
        assert!(std::ptr::eq(original.page(leaf).unwrap(), same.snapshot.page(leaf).unwrap()));
        let update = session.edit(Edit::new(&same.snapshot, 0, 0..4, "Preface"))?;
        assert_eq!(update.damage.iter().map(|d| d.page).collect::<Vec<_>>(), [0, leaf]);
        let shifted = update.snapshot;
        let expected = engine.compose(shifted.document())?;
        assert_ne!(path, contour(&expected)?);
        assert!(shifted.pages().eq(expected.pages()), "stale VDT after {spaces} breaks");
        assert!(contour(&shifted)? == contour(&expected)?);
        assert!(path == contour(&original)?);
    }
    Ok(())
}
