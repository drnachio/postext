//! Inspect actual source windows, line placements and image commands in a
//! retained book. The reference data in migration/composed uses both 1.x hosts.
use postext_engine::{
    CancellationToken, Chapter, Command, Document, Edit, Engine, Error, OpenOptions, Result, Snapshot, Stage,
    vdt::{Fragment, Image, Object},
};
use serde_json::{Value, json};
use std::sync::Arc;

const FACE: &[u8] = include_bytes!("../../../../apps/web/public/presets/pepper-carrot/fonts/ComicNeue-Regular.woff2");
const BODY: &str = "Look :ref{id=\"wide\"}.\n\n:::strip{height=7cm}\n::panel\n::panel\n:::\n\n:::strip{height=11cm}\n::panel\n::panel\n:::";
fn engine() -> Result<Engine> {
    let mut engine = Engine::new();
    engine.register_font("Comic Neue", FACE)?;
    let mut bold = postext_engine::FontDescriptor::new("Comic Neue");
    bold.weight = 700;
    engine.register_font(
        bold,
        include_bytes!("../../../../apps/web/public/presets/pepper-carrot/fonts/ComicNeue-Bold.woff2").as_slice(),
    )?;
    Ok(engine)
}

fn picture() -> Value {
    json!({"id":"wide","kind":"bitmap","typeId":"figure","createdAt":0,"updatedAt":0,
        "altText":"Protected green panel","bitmap":{"fileId":"art.png","format":"png","width":3000,"height":1000},
        "safeArea":{"x":0.3,"y":0,"width":0.4,"height":1},"placement":{"position":"bottom"}})
}
fn config() -> Value {
    json!({"page":{"sizePreset":"17x24","dpi":144},
        "bodyText":{"fontFamily":"Comic Neue","hyphenation":{"enabled":false}},
        "comics":{"lettering":{"fontFamily":"Comic Neue"}},
        "captionStyle":{"fontFamily":"Comic Neue"},"layout":{"layoutType":"single"}})
}
fn book(text: &str, config: Value, resources: Vec<Value>, file: Option<Arc<[u8]>>) -> Result<Document> {
    let manifest = json!({"name":"Figures","version":1,"id":"art","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"en","markdown":"one.md","config":config,"resources":resources});
    OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("one.md", "", text)],
        file.into_iter().map(|bytes| ("art.png".into(), bytes)).collect(),
    )
}
fn art(v: &Snapshot) -> (&Fragment, &Image) {
    v.pages()
        .flat_map(|p| p.fragments.iter())
        .find_map(|f| match f.object.as_deref() {
            Some(Object::Image(img)) => Some((f, img)),
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_protected_float_spends_only_whole_rows_and_shares_its_clip_with_paint() -> Result<()> {
    let e = engine()?;
    let view = e.compose(&book(BODY, config(), vec![picture()], None)?)?;
    let (frame, img) = art(&view);
    assert!(frame.floating);
    assert_eq!(view.page_count(), 2);
    assert_eq!(img.bounds.height, 600.5669291338583);
    let crop = img.crop.unwrap();
    assert_eq!(crop.width, 0.44052863436123346);
    assert!(crop.x <= 0.3 && crop.right() >= 0.7);
    let col = &view.page(0).unwrap().columns[0];
    assert_eq!(col.flow_bounds.height, 467.43307086614163);
    assert!(col.used <= col.flow_bounds.height);
    assert!(col.flow_bounds.bottom() + 24. <= frame.bounds.y + 0.01);
    let images = view
        .display_list(0)?
        .commands
        .into_iter()
        .filter_map(|cmd| if let Command::Image(i) = cmd { Some(i) } else { None })
        .collect::<Vec<_>>();
    assert_eq!(images, [img]);
    for (field, settings) in [
        (Value::Null, config()),
        (picture()["safeArea"].clone(), {
            let mut cfg = config();
            cfg["headings"] = json!({"balancing":{"enabled":false}});
            cfg
        }),
    ] {
        let mut p = picture();
        p["safeArea"] = field;
        let natural = e.compose(&book(BODY, settings, vec![p], None)?)?;
        let (f, plain) = art(&natural);
        assert!(plain.crop.is_none());
        assert_eq!(img.bounds.height, plain.bounds.height + 14. * 24.);
        // Both hosts report these distinct line origins. The body
        // changes before its caption is translated to the foot.
        assert_eq!(frame.lines[0].bounds.y, 1217.3858267716535);
        assert_eq!(f.lines[0].bounds.y, 1217.3858267716537);
        assert_eq!(frame.lines[0].bounds.width, f.lines[0].bounds.width);
        assert_eq!(frame.lines[0].line, f.lines[0].line);
    }
    Ok(())
}

#[test]
fn growth_respects_the_authored_source_and_never_uses_a_forced_gap() -> Result<()> {
    let e = engine()?;
    let mut p = picture();
    p["crop"] = json!({"x":0.125,"y":0.0625,"width":0.75,"height":0.875});
    p["safeArea"] = json!({"x":0.3,"y":0.125,"width":0.4,"height":0.75});
    let view = e.compose(&book(BODY, config(), vec![p.clone()], None)?)?;
    let crop = art(&view).1.crop.unwrap();
    assert_eq!(crop.x, 0.29787702122978765);
    assert_eq!(crop.width, 0.4042459575404246);
    assert_eq!((crop.y, crop.height), (0.0625, 0.875));
    let before = BODY.replace(":::strip{height=11", ":::pagebreak\n\n:::strip{height=11");
    let plain = e.compose(&book(&before, config(), vec![p], None)?)?;
    let rect = art(&plain).1.crop.unwrap();
    assert_eq!((rect.x, rect.width), (0.125, 0.75));
    Ok(())
}

#[test]
fn cancelling_the_stretch_pass_keeps_the_prior_geometry_and_source_window() -> Result<()> {
    let e = engine()?;
    let mut r = picture();
    r["caption"] = "Sunrise.".into();
    r["note"] = "At low tide.".into();
    let mut session = e.session(book(BODY, config(), vec![r], None)?)?;
    let first = session.compose()?;
    let old = art(&first).1.clone();
    let at = BODY.find(":ref").unwrap();
    let prefix = "Look at the coastline. ".repeat(9);
    let edit = || Edit::new(&first, 0, at..at, &prefix);
    let cancel = CancellationToken::new();
    let mut rounds = 0;
    let stopped = session.edit_with(edit(), &cancel, |event| {
        if event.stage == Stage::Paginate && event.completed == 0 {
            rounds += 1;
            if rounds == 2 {
                cancel.cancel()
            }
        }
    });
    assert!(matches!(stopped, Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), first.revision());
    let after = session.edit(edit())?.snapshot;
    let (f, img) = art(&after);
    assert_eq!(img.bounds.height, 552.5669291338583);
    assert_eq!(old.bounds.height, img.bounds.height + 24.);
    assert!(img.crop.unwrap().width > old.crop.unwrap().width);
    assert_eq!(art(&first).1, &old);
    assert_eq!(f.lines.len(), 2);
    assert_eq!(f.lines[1].text(), "At low tide.");
    let fresh = e.compose(after.document())?;
    assert!(fresh.pages().eq(after.pages()));
    assert_eq!(after.diagnostics(), fresh.diagnostics());
    let reverted = session.edit(Edit::new(&after, 0, at..at + prefix.len(), ""))?.snapshot;
    assert!(reverted.pages().eq(first.pages()));
    Ok(())
}

#[test]
fn head_and_foot_reservations_debit_the_column_at_their_release() -> Result<()> {
    let mut e = engine()?;
    // The title and furniture defaults ask for Open Sans. Falling
    // back to Comic Neue changes a line break and the following cut.
    for (weight, bytes) in [
        (600, include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-600.ttf").as_slice()),
        (700, include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-700.ttf").as_slice()),
    ] {
        let mut face = postext_engine::FontDescriptor::new("Open Sans");
        face.weight = weight;
        e.register_font(face, bytes)?;
    }
    let sentence = "La composición tipográfica editorial exige columnas alineadas, rejilla base estable y márgenes consistentes en cada página del documento. ";
    let prose = |n| sentence.repeat(n).trim_end().to_owned();
    let mut body = format!("# Documento de prueba\n\n{}\n\n", prose(6));
    let mut pictures = Vec::new();
    for i in 1..=8 {
        let id = format!("fig-{i}");
        body += &format!(
            "## Sección {i}\n\n{}\n\n::resource{{id=\"{id}\"}}\n\n{}\n\n### Detalle {i}\n\n{}\n\n{}\n\n",
            prose(5),
            prose(4),
            prose(5),
            prose(3)
        );
        let mut p = picture();
        p["id"] = id.into();
        p["caption"] = format!("Figura {i}.").into();
        p["placement"]["position"] = "top".into();
        p["bitmap"]["height"] = 2000.into();
        p["bitmap"]["fileId"] = format!("f{i}").into();
        p["safeArea"]["x"] = 0.2.into();
        pictures.push(p);
    }
    let settings = json!({"bodyText":{"fontFamily":"Comic Neue"},"captionStyle":{"fontFamily":"Comic Neue"},
        "headings":{"balancing":{"enabled":true,"maxLinesPerHeading":0,"stretchAfterLists":false,
          "stretchAfterFloats":false,"looseParagraphs":false}}});
    let mut session = e.session(book(&body, settings.clone(), pictures.clone(), None)?)?;
    let view = session.compose()?;
    let at = body.find("::resource{id=\"fig-4\"}").unwrap();
    let changed = session.edit(Edit::new(&view, 0, at..at, &format!("{}\n\n", prose(2))))?.snapshot;
    // A cap trims the unspent height before the head figure on
    // one side, after it on the other. Keep both subtraction orders.
    for (v, six, col_height, used) in [
        (&view, 0, 1449.9999999999995, [1449.9999999999998; 2]),
        (&changed, 1, 1599.9999999999995, [1599.9999999999998, 1549.9999999999998]),
    ] {
        let mut slots = vec![];
        for page in v.pages() {
            for f in page.fragments.iter() {
                if let Some(Object::Image(img)) = f.object.as_deref() {
                    assert!(f.floating);
                    assert!(f.bounds.bottom() <= page.columns[f.column].flow_bounds.y + 0.01);
                    assert_eq!(&*img.id, format!("fig-{}", slots.len() + 1));
                    slots.push((page.index, f.column));
                }
            }
        }
        assert_eq!(slots, [(0, 1), (1, 1), (2, 0), (3, 0), (3, 1), (4, six), (5, 0), (5, 1)]);
        assert_eq!(v.page_count(), 6);
        for col in v.page(5).unwrap().columns.iter() {
            assert_eq!(col.flow_bounds.height, col_height);
            assert_eq!(col.used, used[col.index]);
        }
    }
    assert!(changed.pages().eq(e.compose(changed.document())?.pages()));

    // At the foot the figure is released *after* its citing paragraph.
    // The following heading must start on the same subpixel after undo.
    for p in &mut pictures {
        p["placement"]["position"] = "bottom".into();
    }
    let mut session = e.session(book(&body, settings, pictures, None)?)?;
    let view = session.compose()?;
    let check = |v: &Snapshot| {
        let page = v.page(4).unwrap();
        let col = &page.columns[1];
        assert_eq!(col.used, 1699.9999999999995);
        let title = col
            .fragments
            .iter()
            .map(|&n| &page.fragments[n])
            .find(|f| f.lines.first().is_some_and(|l| l.text() == "Detalle 7"))
            .unwrap();
        assert_eq!(title.bounds.y, 1661.2204724409448);
        assert_eq!(title.bounds.height, 124.99999999999977);
    };
    check(&view);
    let insert = format!("{}\n\n", prose(2));
    let changed = session.edit(Edit::new(&view, 0, at..at, &insert))?.snapshot;
    assert_eq!(changed.page(4).unwrap().columns[1].used, 1500.);
    assert!(changed.pages().eq(e.compose(changed.document())?.pages()));
    let undo = session.edit(Edit::new(&changed, 0, at..at + insert.len(), ""))?.snapshot;
    check(&undo);
    assert!(undo.pages().eq(view.pages()));
    Ok(())
}

#[cfg(feature = "raster")]
#[test]
fn the_protected_subject_reaches_cpu_pixels_and_publications() -> Result<()> {
    use postext_engine::{
        ExportOptions, Format,
        publication::{Bitmap, Rasterizer},
    };
    let left = [231, 51, 29, 255];
    let center = [23, 149, 47, 255];
    let right = [37, 68, 218, 255];
    let row = [left.repeat(270), center.repeat(360), right.repeat(270)].concat();
    let bytes: Arc<[u8]> =
        Bitmap { x: 0, y: 0, width: 900, height: 300, rgba: row.repeat(300) }.encode(Format::Png, 90)?.into();
    let e = engine()?;
    let cancel = CancellationToken::new();
    for adjust in [true, false] {
        let mut r = picture();
        r["bitmap"]["width"] = 900.into();
        r["bitmap"]["height"] = 300.into();
        let mut cfg = config();
        cfg["headings"]["balancing"]["enabled"] = adjust.into();
        let v = e.compose(&book(BODY, cfg, vec![r], Some(bytes.clone()))?)?;
        let img = art(&v).1;
        let b = img.bounds;
        let source = img.destination();
        assert_eq!(source.width > b.width, adjust);
        let options = ExportOptions { page: 0, dpi: 144., ..Default::default() };
        let surface = Rasterizer::new(&v).render(&options, &cancel)?;
        let samples = [0.1, 0.5, 0.9].map(|fraction| {
            let x = (b.x + fraction * b.width) as u32;
            let y = b.center().y as u32;
            let i = 4 * (y * surface.width + x) as usize;
            <[u8; 4]>::try_from(&surface.rgba[i..i + 4]).unwrap()
        });
        assert_eq!(samples, if adjust { [center; 3] } else { [left, center, right] });
        let svg = v.export_with(Format::Svg, &options, &cancel, |_| {})?;
        let markup = std::str::from_utf8(&svg.bytes).unwrap();
        assert!(markup.contains("Protected green panel") && markup.contains("data:image/png;base64,"));
        let capture = std::env::var_os("POSTEXT_PROTECTED_CAPTURE").map(|dir| {
            let dir = std::path::PathBuf::from(dir).join(if adjust { "grown" } else { "plain" });
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("picture.svg"), &svg.bytes).unwrap();
            std::fs::write(dir.join("picture.png"), surface.encode(Format::Png, 90).unwrap()).unwrap();
            dir
        });
        #[cfg(feature = "pdf")]
        for (profile, standards) in [("ua1", ["pdfa-2u", "pdfua-1"]), ("ua2", ["pdfa-4", "pdfua-2"])] {
            let mut opts = ExportOptions::default();
            opts.pdf.conformance = Some(standards.map(String::from).to_vec());
            let book = v.export_with(Format::Pdf, &opts, &cancel, |_| {})?;
            assert!(book.bytes.starts_with(b"%PDF-"));
            if let Some(dir) = &capture {
                std::fs::write(dir.join(format!("{profile}.pdf")), book.bytes).unwrap();
            }
        }
        #[cfg(not(feature = "pdf"))]
        drop(capture);
    }
    Ok(())
}
