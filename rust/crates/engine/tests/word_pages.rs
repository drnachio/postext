#![cfg(feature = "publication")]
#[path = "word_pages/callouts.rs"]
mod callouts;
#[path = "word_pages/figures.rs"]
mod figures;
#[path = "word_pages/proofs.rs"]
mod proofs;
#[path = "word_pages/sections.rs"]
mod sections;
#[path = "common/words.rs"]
mod words;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use postext_engine::{
    CONFIG_VERSION, CancellationToken, Chapter, Document, Engine, Error, ExportOptions, Format, OpenOptions, Snapshot,
    Stage,
    publication::word::{self, WordDocument, WordVariant},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const PNG: &[u8] = include_bytes!("../../../../packages/postext/src/__tests__/raster/fixtures/src.png");
const SVG:&[u8]=br##"<svg xmlns="http://www.w3.org/2000/svg" width="70" height="35"><rect width="70" height="35" fill="#227799"/></svg>"##;
const FONT: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
const SOURCE: &str = "Before.\n\n::resource{id=\"a\"}\n\n::resource{id=\"b\"}\n\nAfter.";
const DESIGNS: [Format; 3] = [Format::DocxSemantic, Format::Docx, Format::DocxFacsimile];

fn project(bytes: Option<&'static [u8]>, vector: bool) -> Document {
    project_text(bytes, vector, SOURCE)
}

fn project_text(bytes: Option<&'static [u8]>, vector: bool, source: &str) -> Document {
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    if let Some(b) = bytes {
        files.insert("asset".into(), b.into());
    }
    let mut resources = vec![];
    for key in ["a", "b"] {
        let mut r = json!({"id":key,"typeId":"figure","altText":"blue & \"sky\" <panel>",
            "placement":{"position":"here","align":"left"},"createdAt":0,"updatedAt":0});
        if key == "a" {
            r["caption"] = json!("One *red* spot 🏮.");
        }
        if vector {
            r["kind"] = json!("svg");
            r["svg"] = json!({"width":70,"height":35,"fileId":"asset"});
        } else {
            r["kind"] = json!("bitmap");
            r["bitmap"] = json!({"width":20,"height":10,"fileId":"asset","format":"png"});
            if key == "a" {
                r["crop"] = json!({"x":0.25,"y":0.125,"width":0.625,"height":0.75});
            }
        }
        resources.push(r);
    }
    let preset = json!({"id":"pictures","version":2,"name":"Illustrations","locale":"en-us",
        "configVersion":CONFIG_VERSION,"config":{"layout":{"layoutType":"single"}},
        "chapters":[{"file":"chapter.md","title":"Dawn"}],"resources":resources});
    files.insert("preset.json".into(), serde_json::to_vec(&preset).unwrap().into());
    files.insert("chapter.md".into(), source.as_bytes().into());
    OpenOptions::default().from_provider(Arc::new(files)).unwrap()
}

fn compose(doc: &Document) -> Snapshot {
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans", "Source Code Pro"] {
        engine.register_font(family, FONT).unwrap();
    }
    engine.compose(doc).unwrap()
}

struct Package(BTreeMap<String, Vec<u8>>);
impl Package {
    fn new(bytes: &[u8]) -> Self {
        let mut files = BTreeMap::new();
        for entry in postext_compress::unzip(bytes, 32 << 20).unwrap() {
            let name = String::from_utf8(entry.name).unwrap();
            if name.ends_with(".xml") || name.ends_with(".rels") {
                roxmltree::Document::parse(std::str::from_utf8(&entry.data).unwrap()).unwrap();
            }
            assert!(files.insert(name, entry.data).is_none());
        }
        Self(files)
    }
    fn xml(&self, name: &str) -> &str {
        std::str::from_utf8(&self.0[name]).unwrap()
    }
    fn story(&self) -> &str {
        self.xml("word/document.xml")
    }
    fn map(&self) -> Value {
        let xml = roxmltree::Document::parse(self.xml("customXml/item1.xml")).unwrap();
        let data = STANDARD.decode(xml.root_element().text().unwrap()).unwrap();
        serde_json::from_slice(&postext_compress::inflate_raw(&data, 16 << 20).unwrap()).unwrap()
    }
    fn pictures(&self) -> usize {
        self.0.keys().filter(|n| n.starts_with("word/media/")).count()
    }
}

#[test]
fn captions_keep_inline_marks_and_project_relative_utf16_sources() {
    let doc = project(Some(PNG), false).with_config(json!({"layout":{"layoutType":"single"}})).unwrap();
    assert_eq!(doc.resource_type("figure").unwrap()["captionPrefix"], "Figure");
    assert!(doc.with_config(json!({"resourceTypes":[]})).unwrap().resource_type("figure").is_none());
    let pages = compose(&doc);
    let caption = pages.pages().flat_map(|p| p.fragments.iter()).find_map(|f| f.caption.as_deref()).unwrap();
    assert_eq!(&*caption.value, "Figure\u{a0}1. One red spot 🏮.");
    assert!(caption.spans[0].marks.bold);
    assert_eq!(caption.spans[0].replacement, Some(0..0));
    let red = caption.spans.iter().find(|s| s.marks.italic).unwrap();
    assert_eq!(caption.original_range(red.range.clone()), Some(5..8));
    for format in DESIGNS {
        let publication = pages.export(format).unwrap();
        // The licence of the faces of this test is not known.
        let known = publication.diagnostics.iter().all(|d| d.code == "font-withheld");
        assert!(known, "{:?}", publication.diagnostics);
        assert_eq!(pages.export(format).unwrap().bytes, publication.bytes);
        let pkg = Package::new(&publication.bytes);
        assert_eq!(pkg.pictures(), 1);
        assert_eq!(pkg.0["word/media/image1.png"], PNG);
        assert_eq!(pkg.xml("word/_rels/document.xml.rels").matches("/image\"").count(), 1);
        assert_eq!(pkg.story().matches("r:embed=\"rIdImg1\"").count(), 2);
        assert!(pkg.story().contains("blue &amp; &quot;sky&quot; &lt;panel&gt;"));
        let m = pkg.map();
        let caption = m["fragments"].as_array().unwrap().iter().find(|f| f["role"] == "caption").unwrap();
        assert_eq!(caption["target"], json!({"kind":"resource","resourceId":"a","field":"caption"}));
        assert_eq!(caption["range"], json!([0, 18]));
        assert_eq!(m["snapshot"]["resources"]["a"]["caption"], "One *red* spot 🏮.");
        if format == Format::DocxFacsimile {
            assert_eq!(caption["m"], json!([-1, 10, 0, 4, 5, 3, 9, 9]));
            assert!(pkg.story().contains(r#"<a:srcRect l="25000" t="12500" r="12500" b="12500"/>"#));
            assert!(m["snapshot"]["resources"].get("b").is_none());
        } else {
            assert_eq!(caption["m"], json!([0, 4, 5, 3, 9, 9]));
            assert_eq!(pkg.story().matches(" SEQ figure ").count(), 2);
            assert!(pkg.story().contains("ptx:figure:a"));
            assert!(m["snapshot"]["resources"].get("b").is_some());
        }
        let revision = WordDocument::open(publication.bytes).unwrap().apply(&doc).unwrap();
        assert!(!revision.changed());
        assert_eq!(revision.document.chapter(0).unwrap().source.text(), SOURCE);
    }
}

#[test]
fn unsupported_missing_or_active_pictures_never_hide_the_caption() {
    for (bytes, vector, reason) in [
        (None, false, "missing"),
        (Some(&b"abc"[..]), false, "format"),
        (Some(&br#"<svg xmlns="http://www.w3.org/2000/svg"><script>bad()</script></svg>"#[..]), true, "format"),
    ] {
        let view = compose(&project(bytes, vector));
        for format in DESIGNS {
            let out = view.export(format).unwrap();
            assert!(
                out.diagnostics.iter().any(|d| d.code.to_ascii_lowercase().contains(reason)),
                "{:?}",
                out.diagnostics
            );
            let pkg = Package::new(&out.bytes);
            assert_eq!(pkg.pictures(), 0);
            assert!(!pkg.story().contains("rIdImg"));
            assert!(pkg.story().contains("red"));
            assert!(!pkg.xml("word/_rels/document.xml.rels").contains("TargetMode=\"External\""));
        }
    }
}

#[test]
fn optional_previews_are_local_and_bounded() {
    let view = compose(&project(Some(SVG), true));
    for format in DESIGNS {
        let out = view.export(format).unwrap();
        let pkg = Package::new(&out.bytes);
        if cfg!(feature = "raster") || format == Format::DocxFacsimile {
            assert_eq!(pkg.pictures(), 2);
            assert!(pkg.0.values().any(|v| v == SVG));
            let png = pkg.0.iter().find(|(k, _)| k.ends_with(".png")).unwrap().1;
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
            assert_eq!(w == 1, !cfg!(feature = "raster"));
            if !cfg!(feature = "raster") {
                // Our static one-pixel preview uses one IDAT chunk and a
                // single unfiltered RGBA row. Never cover the page in blue.
                let start = png.windows(4).position(|k| k == b"IDAT").unwrap();
                let len = u32::from_be_bytes(png[start - 4..start].try_into().unwrap()) as usize;
                let row = postext_compress::unzlib(&png[start + 4..start + 4 + len], 5).unwrap();
                assert_eq!(row[4], 0);
            }
            assert_eq!(pkg.story().matches("asvg:svgBlip").count(), 2);
        } else {
            assert_eq!(pkg.pictures(), 0);
            assert!(out.diagnostics.iter().any(|d| d.code == "svgWithoutFallback"));
        }
        if cfg!(feature = "raster") {
            let o = ExportOptions { max_pixels: 3, ..Default::default() };
            assert!(matches!(view.export_with(format, &o, &CancellationToken::new(), |_| {}), Err(Error::Limit(_))));
        }
    }
}

#[test]
fn a_private_facsimile_can_omit_its_entire_review_map() {
    let view = compose(&project(Some(PNG), false));
    let mut o = ExportOptions::default();
    o.word.include_source = false;
    let out = view.export_with(Format::DocxFacsimile, &o, &CancellationToken::new(), |_| {}).unwrap();
    let pkg = Package::new(&out.bytes);
    assert!(!pkg.0.keys().any(|k| k.starts_with("customXml/") || k == "docProps/custom.xml"));
    assert!(!pkg.story().contains("_ptx_"));
    assert!(!pkg.story().contains("::resource"));
    assert_eq!(pkg.pictures(), 1);
    let o = ExportOptions { max_bytes: PNG.len() - 1, ..Default::default() };
    assert!(matches!(
        view.export_with(Format::DocxFacsimile, &o, &CancellationToken::new(), |_| {}),
        Err(Error::Limit(_))
    ));
}

#[test]
fn independent_volumes_have_unique_review_names_and_atomic_cancellation() {
    let volume = |file: &str, src: &str| {
        Document::book("Stories", "en", vec![Chapter::new(file, "Story", src)], json!({})).unwrap()
    };
    let a = volume("a.md", "First word.");
    let b = volume("b.md", "Last *word*.");
    let one = compose(&a);
    let two = compose(&b);
    let o = ExportOptions::default();
    let cancel = CancellationToken::new();
    assert!(word::facsimile(&[], &o, &cancel, |_| {}).is_err());
    assert!(word::facsimile(&[one.clone(), one.clone()], &o, &cancel, |_| {}).is_err());
    let books = [one, two];
    let mut progress = vec![];
    let result = word::facsimile(&books, &o, &cancel, |p| {
        if p.stage == Stage::Export {
            progress.push(p.completed);
            if p.completed == 1 {
                cancel.cancel();
            }
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(progress, vec![0, 1]);
    let out = word::facsimile(&books, &o, &CancellationToken::new(), |_| {}).unwrap();
    let pkg = Package::new(&out.bytes);
    let map = pkg.map();
    assert_eq!(map["snapshot"]["chapters"].as_array().unwrap().len(), 2);
    assert!(pkg.story().matches("<w:sectPr>").count() >= 2);
    let source =
        Document::book("Stories", "en", vec![a.chapter(0).unwrap().clone(), b.chapter(0).unwrap().clone()], json!({}))
            .unwrap();
    let rev = WordDocument::open(out.bytes).unwrap().apply(&source).unwrap();
    assert_eq!(rev.variant, WordVariant::Facsimile);
    assert!(!rev.changed());
}

#[test]
fn flow_media_types_follow_actual_bytes_and_report_mismatched_declarations() {
    const JPEG: &[u8] = include_bytes!("../../../../packages/postext/src/__tests__/bundle/fixtures/jfif-300.jpg");
    for bytes in [JPEG, SVG] {
        let doc = project(Some(bytes), false);
        for f in [Format::DocxSemantic, Format::Docx] {
            let out = doc.manuscript().unwrap().export(f).unwrap();
            assert_eq!(out.diagnostics.iter().filter(|d| d.code == "pictureFormat").count(), 2);
            let pkg = Package::new(&out.bytes);
            if bytes == JPEG {
                assert_eq!(pkg.pictures(), 1);
                assert_eq!(pkg.0["word/media/image1.jpeg"], JPEG);
                assert!(pkg.xml("[Content_Types].xml").contains("image/jpeg"));
            } else {
                assert_eq!(pkg.pictures(), 0);
            }
            assert!(pkg.story().contains("red"));
        }
    }
}

#[test]
fn the_lantern_keeps_floats_numbers_and_addressable_cells_in_all_designs() {
    let source = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
    let doc = Document::from_bundle(source).unwrap();
    let pages = compose(&doc);
    for design in DESIGNS {
        let options = ExportOptions { embed_fonts: false, ..Default::default() };
        let result = pages.export_with(design, &options, &CancellationToken::new(), |_| {}).unwrap();
        assert!(!result.diagnostics.iter().any(|d| d.code == "docxLink"));
        let p = Package::new(&result.bytes);
        let map = p.map();
        let fragments = map["fragments"].as_array().unwrap();
        if cfg!(feature = "raster") || design == Format::DocxFacsimile {
            assert_eq!(p.pictures(), 2);
        } else {
            assert_eq!(p.pictures(), 0);
            assert!(result.diagnostics.iter().any(|d| d.code == "svgWithoutFallback"));
        }
        assert!(p.story().contains("<w:tbl>"));
        assert_eq!(fragments.iter().filter(|f| f["role"] == "cell").count(), 6);
        let hour = fragments.iter().find(|f| f["text"] == "21:30").unwrap();
        assert_eq!(hour["target"], json!({"kind":"resource","resourceId":"hours","field":"cell","row":2,"col":1}));
        assert_eq!(map["snapshot"]["resources"]["hours"]["table"]["model"]["headerRowCount"], 1);
        assert_eq!(map["snapshot"]["resources"]["lantern"]["caption"], "The lantern by the door.");
        if design == Format::DocxFacsimile {
            let heights: Vec<_> = p
                .story()
                .split(r#"<w:trHeight w:val=""#)
                .skip(1)
                .map(|s| s.split('"').next().unwrap().parse::<u32>().unwrap())
                .collect();
            // The anchor is page-relative, the 472.5-twip rows are relative to the table.
            assert_eq!(heights, [473, 472, 473]);
        } else {
            assert_eq!(fragments.iter().filter(|f| f["role"] == "number").count(), 2);
            assert_eq!(fragments[0]["text"], "Chapter 1 ");
            assert_eq!(fragments[0]["target"]["kind"], "generated");
            assert!(p.story().contains("<w:tblHeader/>"));
        }
        let review = WordDocument::open(result.bytes).unwrap().apply(&doc).unwrap();
        assert!(!review.changed());
    }
}

fn table_project(markdown: &str, table: Value) -> Document {
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    let preset = json!({"id":"data","version":2,"name":"Data","locale":"en-us",
        "configVersion":CONFIG_VERSION,"config":{"layout":{"layoutType":"single"}},
        "chapters":[{"file":"sample.md","title":"Sample"}],"resources":[table]});
    files.insert("preset.json".into(), serde_json::to_vec(&preset).unwrap().into());
    files.insert("sample.md".into(), markdown.as_bytes().into());
    OpenOptions::default().from_provider(Arc::new(files)).unwrap()
}

#[test]
fn explicit_and_cited_tables_respect_spans_and_placement() {
    let table = json!({"id":"hours","kind":"table","typeId":"table","caption":"Hours",
    "table":{"model":{"headerRowCount":1,"rows":[
        [{"content":"Days","colSpan":2},{"content":"","hiddenBy":{"row":0,"col":0}},{"content":"Lit"}],
        [{"content":"Winter","rowSpan":2},{"content":"Fri"},{"content":"5"}],
        [{"content":"","hiddenBy":{"row":1,"col":0}},{"content":"Sat"},{"content":"6"}]
    ]}}});
    let cite = "See :ref{id=\"hours\"}.";
    let block = "::resource{id=\"hours\"}";
    for (markdown, position, flow_count, page_count) in [
        (format!("{cite}\n\n{cite}"), "bottom", 1, 1),
        (format!("{cite}\n\n{block}"), "bottom", 1, 1),
        (format!("{block}\n\n{block}"), "bottom", 2, 1),
        (cite.into(), "here", 0, 0),
        (format!("{block}\n\n{block}"), "here", 2, 2),
        ("No reference.".into(), "bottom", 0, 0),
    ] {
        let mut resource = table.clone();
        resource["placement"] = json!({"position":position});
        let doc = table_project(&markdown, resource);
        let view = compose(&doc);
        assert_eq!(view.pages().flat_map(|p| p.tables()).count(), page_count);
        for table in view.pages().flat_map(|p| p.tables()) {
            assert_eq!((table.rows, table.columns, table.cells.len()), (3, 3, 7));
            assert_eq!(&*table.cells[1].content, "Lit");
            assert_eq!(&*table.cells[6].content, "6");
            assert_eq!(table.cells[6].column, 2);
        }
        for design in DESIGNS {
            let expected = if design == Format::DocxFacsimile { page_count } else { flow_count };
            let published = view.export(design).unwrap();
            let pkg = Package::new(&published.bytes);
            assert_eq!(pkg.story().matches("<w:tbl>").count(), expected, "{design:?} {markdown}");
            assert_eq!(pkg.story().matches("<w:gridSpan ").count(), expected);
            assert_eq!(pkg.story().matches("<w:vMerge/>").count(), expected);
            assert_eq!(
                pkg.map()["fragments"].as_array().unwrap().iter().filter(|f| f["role"] == "cell").count(),
                7 * expected
            );
        }
    }
}

#[test]
fn resource_fields_keep_their_own_rich_text_maps_and_links() {
    use postext_engine::vdt::{LineRole, Role};
    let doc = table_project(
        r#"::resource{id="hours"}"#,
        json!({
            "id":"hours","kind":"table","typeId":"table","caption":"[Hours](https://caption.example)",
            "note":"Data from **2026**.",
            "table":{"model":{"headerRowCount":1,"rows":[
                [{"content":"Site"},{"content":"Time"}],
                [{"content":"A **bold** word"},{"content":"[Link](https://cell.example)"}],
                [{"content":"Plain"},{"content":"[Home](https://home.example)"}]
            ]}}
        }),
    );
    let view = compose(&doc);
    let read = view.reading_order().find(|r| matches!(r.first.role, Role::Table)).unwrap();
    let f = read.first;
    let note = read.line_text(LineRole::ResourceNote).unwrap();
    assert_eq!(&*note.value, "Data from 2026.");
    assert_eq!(note.original_range(10..14), Some(12..16));
    let line = f.lines.last().unwrap();
    assert_eq!(line.role, LineRole::ResourceNote);
    assert_eq!(line.text(), "Data from 2026.");
    let cell = read.line_text(LineRole::Cell(1, 0)).unwrap();
    assert_eq!(&*cell.value, "A bold word");
    assert_eq!(cell.original_range(2..6), Some(4..8));
    assert!(cell.spans.iter().any(|s| s.marks.bold));
    assert!(read.line_text(LineRole::Cell(0, 0)).is_none());
    assert!(f.resource_text(LineRole::Cell(88, 0)).is_none());
    for design in DESIGNS {
        let pkg = Package::new(&view.export(design).unwrap().bytes);
        let map = pkg.map();
        let fragment = |text: &str| map["fragments"].as_array().unwrap().iter().find(|v| v["text"] == text).unwrap();
        let note = fragment("Data from 2026.");
        assert_eq!(note["target"], json!({"kind":"resource","resourceId":"hours","field":"note"}));
        assert_eq!(note["m"], json!([0, 10, 12, 4, 18, 1]));
        let link = fragment("Link");
        assert_eq!(link["formats"][0]["href"], "https://cell.example");
        assert_eq!(link["m"], json!([1, 4]));
        let expected = if design == Format::DocxFacsimile {
            json!([1, 5])
        } else {
            json!([0, "[Link](https://cell.example)".len()])
        };
        assert_eq!(link["range"], expected);
    }
    for format in [Format::Html, Format::HtmlReflowable] {
        let html = String::from_utf8(view.export(format).unwrap().bytes).unwrap();
        for link in ["cell", "caption", "home"] {
            assert_eq!(html.matches(&format!(r#"href="https://{link}.example""#)).count(), 1, "{format:?} {link}");
        }
        assert!(words::joined(&html).contains("<strong>2026</strong>"), "{format:?}");
        assert!(!html.contains("**bold**"));
    }
    #[cfg(feature = "pdf")]
    {
        let pdf = view.export(Format::Pdf).unwrap();
        let raw = String::from_utf8_lossy(&pdf.bytes);
        assert_eq!(raw.matches("/Subtype /Link").count(), 3);
    }
}

#[test]
fn one_cell_image_survives_placement_paint_and_accessible_publication() {
    use postext_engine::{
        Command, Owner,
        vdt::{LineRole, TableRules},
    };
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    let table = json!({"id":"hours","kind":"table","typeId":"table","caption":"Hours",
    "table":{"styleId":"academic","model":{"headerRowCount":1,"rows":[
        [{"content":"Site"},{"content":"Photo"}],
        [{"content":"End","verticalAlign":"bottom"},{"content":"Blue\nshape","align":"right","image":{"resourceId":"spot","width":0.5}}],
        [{"content":"Next"},{"content":"No picture","image":{"resourceId":"absent"}}]
    ]}}});
    let image = json!({"id":"spot","kind":"bitmap","typeId":"figure","altText":"A red & blue dot",
        "bitmap":{"width":20,"height":10,"fileId":"spot.png","format":"png"},
        "crop":{"x":0.5,"y":0,"width":0.5,"height":1}});
    let preset = json!({"id":"data","version":2,"name":"Data","locale":"en-us","configVersion":CONFIG_VERSION,
        "config":{"layout":{"layoutType":"single"},"tableStyles":[{"id":"academic","rules":"booktabs",
            "bodyAlternateBackgroundEnabled":true, "bodyAlternateBackground":{"hex":"#e2f8ee","model":"hex"}}]},
        "chapters":[{"file":"sample.md","title":"Sample"}],"resources":[table,image]});
    files.insert("preset.json".into(), serde_json::to_vec(&preset).unwrap().into());
    files.insert("sample.md".into(), br#"::resource{id="hours"}"#.as_slice().into());
    files.insert("spot.png".into(), PNG.into());
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let view = compose(&doc);
    let page = view.pages().find(|p| p.tables().next().is_some()).unwrap();
    let table = page.tables().next().unwrap();
    let TableRules::Booktabs(rules) = &table.rules else { panic!("missing rules") };
    assert_eq!(rules.len(), 3);
    assert_eq!(rules[0].center().y, table.bounds.y);
    assert_eq!(rules[2].center().y, table.bounds.bottom());
    assert!(rules[1].height < rules[0].height);
    let cell = &table.cells[3];
    let img = cell.image.as_ref().unwrap();
    assert_eq!(img.bounds.width, img.bounds.height);
    assert!(cell.bounds.contains(img.bounds.center()));
    assert_eq!(cell.lines.len(), 2);
    assert_eq!(&*cell.content, "Blue\nshape");
    let other = &table.cells[5];
    assert!(other.image.is_none());
    assert_eq!(other.fill, postext_engine::Color::rgb(226, 248, 238));
    let f = page.fragments.iter().find(|f| f.anchor.as_deref() == Some("hours")).unwrap();
    let first = &f.lines[cell.lines.start];
    assert_eq!(first.role, LineRole::Cell(1, 1));
    assert!(first.bounds.y > img.bounds.bottom());
    assert_eq!(f.lines[table.cells[2].lines.start].bounds.y, f.lines[cell.lines.end - 1].bounds.y);
    let mut owners = 0;
    let mut seen = 0;
    view.display_list(page.index)
        .unwrap()
        .replay(|op| -> Result<(), ()> {
            match op {
                Command::Push(g) if matches!(g.owner, Owner::CellImage(1, 1)) => owners += 1,
                Command::Image(i) if i.id.as_ref() == "spot" => {
                    assert_eq!(i.bounds, img.bounds);
                    seen += 1;
                }
                _ => (),
            }
            Ok(())
        })
        .unwrap();
    assert_eq!((owners, seen), (1, 1));
    let word = Package::new(&view.export(Format::DocxFacsimile).unwrap().bytes);
    assert_eq!(word.pictures(), 1);
    assert!(word.story().contains(r#"<a:srcRect l="50000""#));
    assert!(word.story().contains(r#"descr="A red &amp; blue dot""#));
    let map = word.map();
    let cells = map["fragments"].as_array().unwrap();
    let blue = cells.iter().find(|v| v["target"]["row"] == 1 && v["target"]["col"] == 1).unwrap();
    assert_eq!(blue["text"], "Blue\nshape");
    assert_eq!(blue["m"], json!([0, 4, -1, 1, 5, 5]));
    for format in [Format::Html, Format::HtmlReflowable] {
        let html = String::from_utf8(view.export(format).unwrap().bytes).unwrap();
        assert!(html.contains("A red &amp; blue dot"), "{format:?}");
    }
    let epub = Package::new(&view.export(Format::Epub).unwrap().bytes);
    assert_eq!(epub.0.values().filter(|b| b.as_slice() == PNG).count(), 1);
    #[cfg(all(feature = "pdf", not(feature = "raster")))]
    assert!(matches!(view.export(Format::Pdf),Err(Error::Unsupported(msg)) if msg.contains("raster")));
    #[cfg(all(feature = "pdf", feature = "raster"))]
    {
        let pdf = view.export(Format::Pdf).unwrap();
        let raw = String::from_utf8_lossy(&pdf.bytes);
        assert!(raw.contains("/S /Figure"));
        assert!(raw.contains("/Alt <FEFF"));
    }
}

#[test]
fn editable_font_parts_require_authorization_and_an_active_style() {
    use postext_engine::FontDescriptor;
    let doc = Document::markdown("# An office\n\nA night **lamp**.");
    let mut engine = Engine::new();
    let mut approved = FontDescriptor::new("Unused");
    approved.redistributable = true;
    engine.register_font(approved.clone(), FONT).unwrap();
    engine.register_font("EB Garamond", FONT).unwrap();
    let first = engine.session(doc.clone()).unwrap();
    let before = first.manuscript().unwrap().export(Format::Docx).unwrap();
    let check_empty = |package: &Package| {
        assert!(!package.0.keys().any(|n| n.ends_with(".odttf")));
        assert!(!package.0.contains_key("word/_rels/fontTable.xml.rels"));
        assert!(!package.xml("word/settings.xml").contains("embedTrueTypeFonts"));
        assert!(!package.xml("word/styles.xml").contains(" PTX"));
    };
    check_empty(&Package::new(&before.bytes));
    approved.family = "EB Garamond".into();
    let mut engine = Engine::new();
    engine.register_font(approved, FONT).unwrap();
    let session = engine.session(doc.clone()).unwrap();
    let source = session.manuscript().unwrap();
    let output = source.export(Format::Docx).unwrap();
    assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
    assert_eq!(doc.manuscript().unwrap().with_fonts(engine.fonts()).export(Format::Docx).unwrap().bytes, output.bytes);
    let package = Package::new(&output.bytes);
    assert_eq!(package.0.keys().filter(|n| n.ends_with(".odttf")).count(), 1);
    let table = package.xml("word/fontTable.xml");
    assert!(table.contains(r#"<w:font w:name="EB Garamond PTX">"#));
    assert!(table.contains(r#"<w:embedRegular r:id="rId1" w:fontKey="{"#));
    assert!(package.xml("word/_rels/fontTable.xml.rels").contains(r#"Target="fonts/font1.odttf""#));
    assert!(package.xml("[Content_Types].xml").contains("officedocument.obfuscatedFont"));
    assert!(package.xml("word/settings.xml").contains("<w:embedTrueTypeFonts/>"));
    assert!(package.xml("word/styles.xml").contains("EB Garamond PTX"));
    assert!(package.0["word/fonts/font1.odttf"].len() > 1000);
    check_empty(&Package::new(&source.export(Format::DocxSemantic).unwrap().bytes));
    let opts = ExportOptions { embed_fonts: false, ..Default::default() };
    let without = source.export_with(Format::Docx, &opts, &CancellationToken::new(), |_| {}).unwrap();
    check_empty(&Package::new(&without.bytes));
    assert_eq!(without.bytes, before.bytes);
    assert_eq!(package.map(), Package::new(&without.bytes).map());
    let limited = ExportOptions { max_bytes: FONT.len() / 2, ..Default::default() };
    assert!(matches!(
        source.export_with(Format::Docx, &limited, &CancellationToken::new(), |_| {}),
        Err(Error::Limit(_))
    ));
    assert_eq!(source.export(Format::Docx).unwrap().bytes, output.bytes);
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn word_facsimile_uses_fitted_embedded_faces_without_changing_review_content() {
    let doc = Document::markdown("# Night\n\nThe office has an *oil* **lamp** 🏮. A [reference](https://example.net).");
    let engine = Engine::with_bundled_fonts().unwrap();
    let view = engine.compose(&doc).unwrap();
    let opt = ExportOptions { embed_fonts: false, ..Default::default() };
    let plain = view.export_with(Format::DocxFacsimile, &opt, &CancellationToken::new(), |_| {}).unwrap();
    let out = view.export(Format::DocxFacsimile).unwrap();
    let a = Package::new(&plain.bytes);
    let b = Package::new(&out.bytes);
    assert_eq!(b.map(), a.map());
    assert_eq!(b.0.keys().filter(|n| n.ends_with(".odttf")).count(), 9);
    assert!(b.story().contains(r#"<w:kern w:val="0"/>"#));
    assert!(!a.story().contains(r#"<w:kern w:val="0"/>"#));
    assert!(b.story().contains("Open Sans SemiBold PTX"));
    assert!(b.story().contains("Segoe UI Symbol"));
    assert!(b.story().contains("EB Garamond PTX"));
    assert_eq!(b.story().matches("<w:hyperlink ").count(), 1);
    assert_eq!(b.story().matches("</w:hyperlink>").count(), 1);
    assert_eq!(b.xml("word/_rels/document.xml.rels").matches("https://example.net").count(), 1);
    assert!(b.xml("word/fontTable.xml").contains("embedBoldItalic"));
    let rev = WordDocument::open(out.bytes).unwrap().apply(&doc).unwrap();
    assert!(!rev.changed());
}

#[test]
fn reader_proofing_language_is_explicit_and_independent_of_fallback_metadata() {
    for (config, lang) in [(json!({}), None), (json!({"locale":"en-GB"}), Some("en-GB"))] {
        let doc = Document::book("Test", "en", vec![Chapter::new("x.md", "Chapter", "One.")], config).unwrap();
        let pages = compose(&doc);
        for design in DESIGNS {
            let result = pages.export(design).unwrap();
            let pack = Package::new(&result.bytes);
            let styles = pack.xml("word/styles.xml");
            if let Some(lang) = lang {
                assert!(styles.contains(&format!(r#"<w:lang w:val="{lang}""#)));
            } else {
                assert!(!styles.contains("<w:lang "));
            }
            let settings = pack.xml("word/settings.xml");
            assert!(settings.contains("overrideTableStyleFontSizeAndJustification"));
            assert!(settings.contains("differentiateMultirowTableHeaders"));
            assert_eq!(settings.contains("enableOpenTypeFeatures"), design == Format::DocxFacsimile);
        }
    }
}

#[test]
fn quarter_turn_keeps_local_table_content_and_uses_a_single_sheet_transform() {
    for (direction, rotation) in [("cw", 5400000), ("ccw", -5400000)] {
        let doc=table_project("Start.\n\n::resource{id=\"hours\"}\n\nEnd.",json!({
            "kind":"table","typeId":"table","id":"hours","caption":"Map.",
            "placement":{"rotate":direction,"position":"auto"},
            "table":{"model":{"rows":[[{"content":"Season"},{"content":"Time"}],[{"content":"Summer"},{"content":"17:00"}]]}}
        })).with_config(json!({"layout":{"layoutType":"double"}})).unwrap();
        let pages = compose(&doc);
        assert_eq!(pages.page_count(), 2);
        for design in DESIGNS {
            let result = pages.export(design).unwrap();
            let package = Package::new(&result.bytes);
            let xml = roxmltree::Document::parse(package.story()).unwrap();
            let table = xml.descendants().find(|e| e.tag_name().name() == "tbl").unwrap();
            assert_eq!(table.descendants().filter(|e| e.tag_name().name() == "tc").count(), 4);
            let in_shape = table.ancestors().find(|e| e.tag_name().name() == "wsp");
            if design == Format::DocxFacsimile {
                let frame = in_shape.expect("a rotated table must be an editable DrawingML box");
                assert!(!table.descendants().any(|e| e.tag_name().name() == "tblpPr"));
                let turn = frame.descendants().find(|e| e.tag_name().name() == "xfrm").unwrap();
                assert_eq!(turn.attribute("rot").unwrap().parse::<i64>().unwrap(), rotation);
            } else {
                assert!(in_shape.is_none());
                let sections = xml.descendants().filter(|e| e.tag_name().name() == "cols").count();
                assert_eq!(sections, if design == Format::Docx { 4 } else { 1 });
            }
            assert!(!WordDocument::open(result.bytes).unwrap().apply(&doc).unwrap().changed());
        }
    }
}

#[test]
fn full_width_word_sections_coalesce_and_restore_the_chapter_columns() {
    let one = r#"::resource{id="hours"}"#;
    let table = json!({"id":"hours","kind":"table","typeId":"table","placement":{"position":"here","span":"page"},
        "table":{"model":{"rows":[[{"content":"One"}]]}}});
    for (source, expected) in [
        (one.to_owned(), vec![1]),
        (format!("{one}\n\n{one}"), vec![1]),
        (format!("Lead.\n\n{one}"), vec![2, 1]),
        (format!("{one}\n\nClose."), vec![1, 2, 1]),
        (format!("Lead.\n\n{one}\n\n{one}\n\nClose."), vec![2, 1, 2, 1]),
    ] {
        let doc = table_project(&source, table.clone()).with_config(json!({"layout":{"layoutType":"double"}})).unwrap();
        let pages = compose(&doc);
        let result = pages.export(Format::Docx).unwrap();
        let p = Package::new(&result.bytes);
        let xml = roxmltree::Document::parse(p.story()).unwrap();
        let columns: Vec<u32> = xml
            .descendants()
            .filter(|e| e.tag_name().name() == "cols")
            .map(|e| e.attributes().find(|a| a.name() == "num").map_or(1, |a| a.value().parse().unwrap()))
            .collect();
        assert_eq!(columns, expected, "{source}");
        assert!(!WordDocument::open(result.bytes).unwrap().apply(&doc).unwrap().changed());
    }
}

#[test]
fn literal_tables_keep_authored_prose_and_synthetic_review_handles() {
    for newline in ["\n", "\r\n"] {
        let input = "Lead 🌐.\n\nTable: *At home* {#hours}\n\n| Time | Place |\n| :--- | ---: |\n| 8 | **Home** |\n| 10 | Street |\n\nClose.".replace('\n',newline);
        let doc = Document::markdown(input.clone());
        let pages = compose(&doc);
        for design in DESIGNS {
            let result = pages.export(design).unwrap();
            let package = Package::new(&result.bytes);
            let map = package.map();
            let list = map["fragments"].as_array().unwrap();
            assert!(map["snapshot"].get("resources").is_none());
            if design == Format::DocxFacsimile {
                let cells = list.iter().filter(|v| v["target"]["field"] == "cell").collect::<Vec<_>>();
                assert_eq!(cells.len(), 6);
                assert_eq!(cells[3]["target"]["resourceId"], "hours");
                assert_eq!(cells[3]["text"], "Home");
                assert!(
                    list.iter().any(|v| v["target"]["field"] == "caption"
                        && v["text"].as_str().is_some_and(|s| s.ends_with("At home")))
                );
            } else {
                // Each cell stands where the author wrote it.
                let cells = list.iter().filter(|v| v["role"] == "cell").collect::<Vec<_>>();
                assert_eq!(cells.len(), 6);
                assert_eq!((&cells[3]["text"], &cells[3]["target"]["kind"]), (&json!("Home"), &json!("markdown")));
                let at = input.find("**Home**").unwrap();
                assert_eq!(cells[3]["range"][0], input[..at].encode_utf16().count());
                assert!(cells[3]["formats"].as_array().unwrap().iter().any(|v| v["flags"] == "b"));
                assert!(list.iter().any(|v| v["role"] == "caption:table" && v["text"] == "At home"));
            }
            assert!(!WordDocument::open(result.bytes).unwrap().apply(&doc).unwrap().changed());
        }
    }
}

#[test]
fn facsimile_preserves_math_ink_and_source_without_editable_omml() {
    let source = "A $x$$y$ and $x$.\n\n$$x$$";
    let doc = Document::markdown(source);
    let view = compose(&doc);
    let printed = view.export(Format::DocxFacsimile).unwrap();
    let pkg = Package::new(&printed.bytes);
    assert!(!pkg.story().contains("<m:oMath"));
    assert_eq!(pkg.story().matches("name=\"ptx math ").count(), 4);
    assert_eq!(pkg.story().matches("\u{a0}").count(), 4);
    let pictures: Vec<_> = pkg.0.keys().filter(|k| k.ends_with(".svg")).collect();
    // Two occurrences of inline x share a part. Its display occurrence
    // needs different MathML semantics even when the outlines coincide.
    assert_eq!(pictures.len(), 3);
    let mut display = 0;
    for name in pictures {
        let xml = roxmltree::Document::parse(pkg.xml(name)).unwrap();
        let root = xml.root_element();
        assert_eq!(root.attribute("role"), Some("math"));
        assert!(root.descendants().any(|n| n.has_tag_name("path")));
        let math = root.descendants().find(|n| n.has_tag_name("math")).unwrap();
        assert_eq!(math.tag_name().namespace(), Some("http://www.w3.org/1998/Math/MathML"));
        let tex = math.descendants().find(|n| n.has_tag_name("annotation")).unwrap();
        assert_eq!(tex.text(), root.attribute("aria-label"));
        display += usize::from(math.attribute("display") == Some("block"));
    }
    assert_eq!(display, 1);
    let map = pkg.map();
    let fragments = map["fragments"].as_array().unwrap();
    assert_eq!(fragments.len(), 1);
    assert_eq!(fragments[0]["text"], "A \u{a0}\u{a0} and \u{a0}.");
    assert_eq!(
        fragments[0]["atoms"],
        json!([
            {"at":2,"start":2,"end":5,"kind":"math"},
            {"at":3,"start":5,"end":8,"kind":"math"},
            {"at":9,"start":13,"end":16,"kind":"math"},
        ])
    );
    assert_eq!(fragments[0]["m"], json!([0, 3, 5, 1, 8, 6, 16, 1]));
    for (name, bytes) in &pkg.0 {
        if name.ends_with(".png") {
            let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
            assert_eq!(w > 1, cfg!(feature = "raster"));
        }
    }
    assert_eq!(printed.bytes, view.export(Format::DocxFacsimile).unwrap().bytes);
    assert!(!WordDocument::open(printed.bytes).unwrap().apply(&doc).unwrap().changed());
}

#[test]
fn disabled_inline_math_maps_literal_units_in_the_facsimile() {
    let raw = "Text $x+3$.";
    let doc = Document::book("Math", "en-us", vec![Chapter::new("one.md", "", raw)], json!({"math":{"enabled":false}}))
        .unwrap();
    let view = compose(&doc);
    let pkg = Package::new(&view.export(Format::DocxFacsimile).unwrap().bytes);
    let map = pkg.map();
    assert_eq!(map["fragments"][0]["text"], raw);
    assert_eq!(map["fragments"][0]["m"], json!([0, 11]));
    assert_eq!(pkg.pictures(), 0);
}
#[test]
fn word_caption_without_a_number_keeps_one_stop_and_no_sequence_field() {
    for (ty, expected) in [
        (json!({"id":"figure","numberingTemplate":"","captionPrefix":"Plate:"}), "Plate: One red spot 🏮."),
        (json!({"id":"figure","captionPrefix":""}), "One red spot 🏮."),
        (json!({"id":"map"}), "One red spot 🏮."),
    ] {
        let d = project(Some(PNG), false).with_config(json!({"resourceTypes":[ty]})).unwrap();
        let pages = compose(&d);
        let caption = pages.pages().flat_map(|p| p.fragments.iter()).find_map(|f| f.caption.as_deref()).unwrap();
        assert_eq!(&*caption.value, expected);
        for format in DESIGNS {
            let pkg = Package::new(&pages.export(format).unwrap().bytes);
            let xml = roxmltree::Document::parse(pkg.story()).unwrap();
            let text: String = xml.descendants().filter(|n| n.has_tag_name("t")).filter_map(|n| n.text()).collect();
            assert!(text.contains(expected), "{format:?} {text}");
            assert!(!pkg.story().contains("SEQ figure"));
            assert_eq!(pkg.map()["snapshot"]["resources"]["a"]["caption"], "One *red* spot 🏮.");
        }
    }
}

#[test]
fn flowing_references_have_one_bookmark_each_and_reopen_unchanged() {
    let source = "See :ref{id=\"fig:a\" style=page}, :ref{id=\"port\" style=pageNumber} and :ref{id=\"dock\"}.\n\nThe [dock]{#dock} in the [port]{#port}.\n\n::resource{id=\"a\"}\n\nAgain :ref{id=\"a\"}.";
    let doc = project_text(Some(PNG), false, source);
    let view = compose(&doc);
    for format in [Format::DocxSemantic, Format::Docx] {
        let publication = view.export(format).unwrap();
        let package = Package::new(&publication.bytes);
        let text = package.story();
        for (name, count) in [("a", 2), ("port", 1), ("dock", 1)] {
            assert_eq!(text.matches(&format!(r#"w:name="{name}""#)).count(), 1, "{format:?} {name}");
            assert_eq!(text.matches(&format!(r#"w:anchor="{name}""#)).count(), count, "{format:?} {name}");
        }
        assert_eq!(text.matches(" PAGEREF ").count(), 1);
        assert!(text.contains(" PAGEREF port "));
        assert!(!text.contains(">?<"));
        let revision = WordDocument::open(publication.bytes).unwrap().apply(&doc).unwrap();
        assert!(!revision.changed());
        assert_eq!(revision.document.chapter(0).unwrap().source.text(), source);
    }
}
