#![cfg(feature = "publication")]
use postext_engine::{
    CancellationToken, Chapter, Document, Engine, Error, ExportOptions, FontDescriptor, Format, OpenOptions, Snapshot,
    Stage,
    publication::idml::{self, Layout, LineBreaks, Spreads, TextMode},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const ARABIC: &[u8] = include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf");
const JAPANESE: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
const PNG: &[u8] = include_bytes!("../../../../packages/postext/src/__tests__/raster/fixtures/src.png");
const BOOK: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");

fn engine() -> Engine {
    let mut e = Engine::new();
    for (name, data) in [("EB Garamond", LATIN), ("Open Sans", LATIN), ("Amiri", ARABIC), ("Noto", JAPANESE)] {
        e.register_font(name, data).unwrap();
    }
    e
}
fn view(text: &str, lang: &str, config: Value) -> Snapshot {
    let d = Document::book("An & edition", lang, vec![Chapter::new("one.md", "First", text)], config).unwrap();
    engine().compose(&d).unwrap()
}
fn write(v: &Snapshot, options: &ExportOptions) -> postext_engine::Publication {
    v.export_with(Format::Idml, options, &CancellationToken::new(), |_| {}).unwrap()
}
fn check(bytes: &[u8], pages: usize) -> idml::Document {
    let pkg = idml::Package::open(bytes).unwrap();
    assert_eq!(pkg.names().next(), Some("mimetype"));
    assert_eq!(pkg.mimetype(), Some(Format::Idml.mime()));
    for name in pkg.names().filter(|s| s.ends_with(".xml")) {
        let xml = pkg.text(name).unwrap().unwrap();
        roxmltree::Document::parse(&xml).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    let doc = idml::Document::read(bytes).unwrap();
    assert_eq!(doc.layout.pages().count(), pages);
    assert!(doc.warnings.is_empty(), "{:?}", doc.warnings);
    doc
}
fn words(doc: &idml::Document) -> String {
    doc.stories.values().map(|s| s.plain_text()).collect::<Vec<_>>().join("\n")
}
fn xml(bytes: &[u8]) -> String {
    let pkg = idml::Package::open(bytes).unwrap();
    pkg.names().filter(|s| s.ends_with(".xml")).map(|p| pkg.text(p).unwrap().unwrap().to_string()).collect()
}
#[test]
fn editable_stories_preserve_links_content_and_document_title() {
    let v = view(
        "# An opening\n\nRésumé & <types> with **emphasis** and [source](https://example.org/a?x=1&b=2).\n\nA second paragraph.",
        "en",
        json!({}),
    );
    let layout = Layout::from_snapshot(&v).unwrap();
    assert_eq!(layout.len(), v.page_count());
    assert!(!layout.is_empty());
    assert!(!Format::Idml.supports_manuscript());
    let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
    let mut counts = vec![];
    for mode in [TextMode::Thread, TextMode::Frames] {
        options.idml.text = mode;
        for breaks in [LineBreaks::Keep, LineBreaks::Reflow] {
            options.idml.line_breaks = breaks;
            let p = write(&v, &options);
            assert_eq!(p.format, Format::Idml);
            assert!(p.files.is_empty());
            let again = layout.export(&options, &CancellationToken::new(), |_| {}).unwrap();
            assert_eq!(p.bytes, again.bytes);
            assert_eq!(p.diagnostics, again.diagnostics);
            let d = check(&p.bytes, v.page_count());
            let text = words(&d);
            for s in ["An opening", "Résumé", "emphasis", "source", "A second paragraph."] {
                assert_eq!(text.matches(s).count(), 1, "{text:?}");
            }
            assert!(xml(&p.bytes).contains("https://example.org/a?x=1&amp;b=2"));
            assert!(xml(&p.bytes).contains("An &amp; edition"));
            counts.push(d.stories.len());
        }
    }
    assert!(counts[0] < counts[2], "{counts:?}");
}
#[test]
fn book_keeps_page_count_and_content_across_spread_policies() {
    let e = engine();
    let v = e.compose(&e.open(BOOK).unwrap()).unwrap();
    assert!(v.page_count() > 1);
    let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
    let mut sizes = vec![];
    let mut texts = vec![];
    for spreads in [Spreads::Single, Spreads::Facing] {
        options.idml.spreads = spreads;
        let p = write(&v, &options);
        let d = check(&p.bytes, v.page_count());
        sizes.push(d.layout.spreads.len());
        texts.push(words(&d));
    }
    assert_eq!(sizes[0], v.page_count());
    assert_eq!(sizes[1], 1 + v.page_count() / 2);
    assert_eq!(texts[0], texts[1]);
    assert!(texts[0].len() > 100);
}
#[test]
fn limits_and_late_cancellation_never_return_a_partial_package() {
    let v = view("# A\n\nB", "en", json!({}));
    let token = CancellationToken::new();
    let options = ExportOptions { max_bytes: 42, ..Default::default() };
    assert!(matches!(v.export_with(Format::Idml, &options, &token, |_| {}), Err(Error::Limit(_))));
    let mut passes = vec![];
    let result = v.export_with(Format::Idml, &ExportOptions::default(), &token, |p| {
        if p.stage == Stage::Export && p.total == Some(v.page_count()) && p.completed == v.page_count() {
            passes.push(p.pass);
            if p.pass == 2 {
                token.cancel()
            }
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(passes, vec![1, 2]);
    assert!(matches!(Layout::from_snapshot_with(&v, &options, &token), Err(Error::Cancelled)));
    check(&v.export(Format::Idml).unwrap().bytes, v.page_count());
}
#[test]
fn vertical_and_rtl_stories_have_explicit_writing_axes() {
    for (text, lang, config, attr) in [
        (
            "中文日本語",
            "ja",
            json!({"bodyText":{"fontFamily":"Noto"},"layout":{"writingMode":"vertical-rl"}}),
            "StoryOrientation=\"Vertical\"",
        ),
        (
            "سلام العالم",
            "ar",
            json!({"bodyText":{"fontFamily":"Amiri"},"direction":"rtl"}),
            "StoryDirection=\"RightToLeftDirection\"",
        ),
    ] {
        let v = view(text, lang, config);
        let p = v.export(Format::Idml).unwrap();
        let d = check(&p.bytes, v.page_count());
        let visible = words(&d);
        assert!(visible.contains(text), "{visible:?}");
        assert!(xml(&p.bytes).contains(attr), "{attr}");
    }
}

#[test]
fn japanese_reflow_declares_the_selected_table_and_kept_lines_stay_fixed() {
    for (level, table) in [
        (None, Some("HardKinsoku")),
        (Some("ja-strict"), Some("HardKinsoku")),
        (Some("ja-loose"), Some("SoftKinsoku")),
        (Some("none"), None),
        (Some("gb"), None),
    ] {
        let mut config = json!({"bodyText":{"fontFamily":"Noto"},"layout":{"writingMode":"vertical-rl"}});
        if let Some(level) = level {
            config["cjk"] = json!({"lineBreak":level});
        }
        let v = view("中文日本語", "ja", config);
        let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
        for breaks in [LineBreaks::Keep, LineBreaks::Reflow] {
            options.idml.line_breaks = breaks;
            let file = write(&v, &options);
            let opened = check(&file.bytes, 1);
            assert!(words(&opened).contains("日本語"));
            let data = xml(&file.bytes);
            let chosen = if breaks == LineBreaks::Keep { Some("Nothing") } else { table };
            assert_eq!(
                data.matches("<KinsokuTable ").count(),
                usize::from(chosen.is_some_and(|s| s != "Nothing")),
                "{level:?} {breaks:?}"
            );
            if let Some(name) = chosen {
                assert!(data.contains(&format!(r#"<KinsokuSet type="enumeration">{name}</KinsokuSet>"#)));
                if name != "Nothing" {
                    assert!(data.contains(&format!(
                        r#"<KinsokuTable Self="KinsokuTable/$ID/k{name}Name" Name="$ID/k{name}Name"/>"#
                    )));
                }
            } else {
                assert!(!data.contains("<KinsokuSet "));
            }
        }
    }
}

#[test]
fn the_vertical_safety_margin_is_not_an_ending_inset() {
    let v = view("中文日本語", "ja", json!({"bodyText":{"fontFamily":"Noto"},"layout":{"writingMode":"vertical-rl"}}));
    let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
    for breaks in [LineBreaks::Keep, LineBreaks::Reflow] {
        options.idml.line_breaks = breaks;
        let file = write(&v, &options);
        let data = xml(&file.bytes);
        let inset = data.split_once("<InsetSpacing ").unwrap().1.split_once("</InsetSpacing>").unwrap().0;
        let end = inset.split("<ListItem type=\"unit\">").nth(3).unwrap().split('<').next();
        assert_eq!(end, Some("0"), "{inset}");
    }
}

#[test]
fn arabic_paragraphs_reopen_in_logical_order_with_both_line_modes() {
    let source = "سلام 12 AB العالم";
    let view = view(source, "ar", json!({"bodyText":{"fontFamily":"Amiri"},"direction":"rtl"}));
    let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
    for text in [TextMode::Frames, TextMode::Thread] {
        options.idml.text = text;
        for breaks in [LineBreaks::Keep, LineBreaks::Reflow] {
            options.idml.line_breaks = breaks;
            let file = write(&view, &options);
            let d = check(&file.bytes, view.page_count());
            let story = d.stories.values().find(|s| s.plain_text().contains("سلام")).unwrap();
            assert!(story.plain_text().contains(source), "{:?}", story.plain_text());
            let attrs = &story.paragraphs[0].props.attrs;
            assert_eq!(attrs.get("ParagraphDirection").map(String::as_str), Some("RightToLeftDirection"), "{attrs:?}");
            assert_eq!(attrs.get("Composer").map(String::as_str), Some("$ID/HL Single Optyca"));
            assert!(file.diagnostics.iter().all(|w| w.code != "text.rtl"));
        }
    }
}

#[test]
fn exported_fonts_require_redistribution_rights() {
    for allowed in [false, true] {
        let mut engine = Engine::new();
        let mut descriptor = FontDescriptor::new("EB Garamond");
        descriptor.redistributable = allowed;
        engine.register_font(descriptor, LATIN).unwrap();
        let v = engine.compose(&Document::markdown("A printed page.")).unwrap();
        let p = write(&v, &ExportOptions { embed_fonts: true, ..Default::default() });
        assert_eq!(p.files.len(), usize::from(allowed));
        if allowed {
            assert!(p.files[0].name.starts_with("Document fonts/"));
            assert_eq!(p.files[0].bytes, LATIN);
        } else {
            let restricted = p.diagnostics.iter().find(|d| d.code == "idml.font.restricted").unwrap();
            assert_eq!(restricted.details.as_ref().unwrap()["family"], "EB Garamond");
        }
    }
}
#[test]
fn linked_images_use_the_print_master_only_when_requested() {
    let press = include_bytes!("../../../../packages/postext/src/__tests__/bundle/fixtures/tiff-300-le.tif");
    for mut image in [
        json!({"file":"page.png","printFile":"press.tif","width":20,"height":10}),
        json!({"bitmap":{"fileId":"page.png","printFileId":"press.tif","width":20,"height":10,"format":"png"}}),
    ] {
        image["id"] = "p".into();
        image["typeId"] = "figure".into();
        image["kind"] = "bitmap".into();
        let preset = json!({"id":"art","version":2,"name":"Art","locale":"en-us",
            "configVersion":postext_engine::CONFIG_VERSION,"config":{},
            "chapters":[{"file":"art.md","title":"Art"}],"resources":[image]});
        let mut files = BTreeMap::<String, Arc<[u8]>>::new();
        files.insert("preset.json".into(), serde_json::to_vec(&preset).unwrap().into());
        files.insert("art.md".into(), b"::resource{id=\"p\"}".as_slice().into());
        files.insert("page.png".into(), PNG.into());
        files.insert("press.tif".into(), press.as_slice().into());
        let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
        let v = engine().compose(&doc).unwrap();
        let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
        options.idml.link_images = true;
        for (originals, name, bytes) in [(true, "Links/press.tif", press.as_slice()), (false, "Links/page.png", PNG)] {
            options.idml.originals = originals;
            let p = write(&v, &options);
            assert_eq!(p.files.len(), 1);
            assert_eq!(p.files[0].name, name);
            assert_eq!(p.files[0].bytes, bytes);
        }
    }
}

#[test]
fn linked_and_embedded_images_are_deduplicated_and_keep_their_crop() {
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    let preset = json!({"id":"art","version":2,"name":"Art","locale":"en-us",
        "configVersion":postext_engine::CONFIG_VERSION,"config":{"layout":{"layoutType":"single"}},
        "chapters":[{"file":"art.md","title":"Art"}],"resources":[
            {"id":"p","kind":"bitmap","typeId":"figure","altText":"blue & green",
             "placement":{"position":"here"},"caption":"A detail.",
             "bitmap":{"width":20,"height":10,"fileId":"page.png","format":"png"},
             "crop":{"x":0.25,"y":0.125,"width":0.625,"height":0.75}}]});
    files.insert("preset.json".into(), serde_json::to_vec(&preset).unwrap().into());
    files.insert("page.png".into(), PNG.into());
    files.insert(
        "art.md".into(),
        b"Before.\n\n::resource{id=\"p\"}\n\nAfter.\n\n::resource{id=\"p\"}".as_slice().into(),
    );
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let v = engine().compose(&doc).unwrap();
    let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
    for linked in [false, true] {
        options.idml.link_images = linked;
        let p = write(&v, &options);
        let d = check(&p.bytes, v.page_count());
        assert_eq!(p.files.len(), usize::from(linked));
        if linked {
            assert_eq!(p.files[0].name, "Links/page.png");
            assert_eq!(p.files[0].bytes, PNG);
        }
        let markup = xml(&p.bytes);
        assert_eq!(markup.matches(r#"Name="blue &amp; green""#).count(), 2);
        assert_eq!(markup.matches(r#"CustomAltText="blue &amp; green""#).count(), 2);
        assert_eq!(
            d.item_index().iter().filter(|(_, i)| i.item.alt_text.as_deref() == Some("blue & green")).count(),
            2
        );
        assert_eq!(markup.contains("StoredState=\"Embedded\""), !linked);
        assert!(words(&d).contains("A detail."));
        let index = d.item_index();
        let crops: Vec<_> = index.iter().filter_map(|(_, item)| item.item.graphic_crop()).collect();
        assert_eq!(crops.len(), 2);
    }
}
#[test]
fn picture_names_and_authored_descriptions_are_independent() {
    for (alt, decorative, description) in [
        (" Q &amp; ☀\n\t<sea>\" ", false, true),
        ("", false, false),
        (" \n ", false, false),
        ("$ID/", false, false),
        ("A label", true, false),
    ] {
        let project = json!({"id":"plate","version":1,"name":"Art","locale":"en",
            "configVersion":postext_engine::CONFIG_VERSION, "config":{},"markdown":"art.md","resources":[
              {"id":"p","kind":"bitmap","typeId":"figure","altText":alt,"decorative":decorative,
               "placement":{"position":"here"},"caption":"A detail.",
               "bitmap":{"width":20,"height":10,"fileId":"page.png","format":"png"}}]});
        let mut files = BTreeMap::<String, Arc<[u8]>>::new();
        files.insert("preset.json".into(), serde_json::to_vec(&project).unwrap().into());
        files.insert("page.png".into(), PNG.into());
        files.insert("art.md".into(), b"::resource{id=\"p\"}".as_slice().into());
        let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
        let v = engine().compose(&doc).unwrap();
        let p = v.export(Format::Idml).unwrap();
        let d = check(&p.bytes, v.page_count());
        let index = d.item_index();
        let item = &index.iter().find(|(_, i)| i.item.graphic_crop().is_some()).unwrap().1.item;
        assert_eq!(item.alt_text.as_deref(), description.then_some(alt));
        let spread = xml(&p.bytes);
        assert_eq!(spread.matches("<ObjectExportOption ").count(), usize::from(description));
        if decorative {
            assert!(spread.contains(r#"Name="A label""#));
        }
        if alt.is_empty() {
            assert!(spread.contains(r#"Name="page.png""#));
        }
    }
}

#[test]
fn the_same_table_picture_keeps_only_the_authored_alternative() {
    let spot = |id: &str| {
        json!({"id":id,"kind":"bitmap","typeId":"figure","caption":"Caption",
        "bitmap":{"width":20,"height":10,"fileId":"page.png","format":"png"}})
    };
    let mut described = spot("described");
    described["altText"] = "At dawn".into();
    let table = json!({"id":"t","kind":"table","typeId":"table","caption":"Hours",
        "table":{"model":{"headerRowCount":1,"rows":[[{"content":"Site"},{"content":"Photo"}],
        [{"content":"A","image":{"resourceId":"one"}},{"content":"B","image":{"resourceId":"described"}}]]}}});
    let preset = json!({"id":"book","version":1,"name":"Art","locale":"en",
        "configVersion":postext_engine::CONFIG_VERSION, "config":{},"markdown":"art.md",
        "resources":[table,spot("one"),described]});
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    files.insert("preset.json".into(), serde_json::to_vec(&preset).unwrap().into());
    files.insert("page.png".into(), PNG.into());
    files.insert("art.md".into(), br#"::resource{id="t"}"#.as_slice().into());
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let v = engine().compose(&doc).unwrap();
    let p = v.export(Format::Idml).unwrap();
    let spread = xml(&p.bytes);
    assert!(spread.contains(r#"Name="Caption""#));
    assert!(spread.contains(r#"Name="At dawn""#));
    assert!(spread.contains(r#"CustomAltText="At dawn""#));
    assert_eq!(spread.matches("<ObjectExportOption ").count(), 1);
    check(&p.bytes, v.page_count());
}

#[test]
fn math_and_table_content_survive_the_writer_and_reader() {
    let v = view("Inline $x$.\n\n$$x^2$$\n\n| Item | Term |\n| --- | --- |\n| Summer | 17:00 |", "en", json!({}));
    let p = v.export(Format::Idml).unwrap();
    let d = check(&p.bytes, v.page_count());
    let markup = xml(&p.bytes);
    assert!(markup.contains("<Table "));
    assert_eq!(markup.matches("<Cell ").count(), 4);
    assert_eq!(markup.matches("StoredState=\"Embedded\"").count(), 2);
    assert_eq!(markup.matches("Summer").count(), 1);
    assert!(words(&d).contains("Inline"));
}

#[test]
fn short_lines_keep_the_composed_measure_for_later_edits() {
    let pt = |v| json!({"value":v,"unit":"pt"});
    for align in ["left", "right", "center", "justify"] {
        let v = view(
            "Short.\n\nA different last line.",
            "en",
            json!({
                "page":{"dpi":72}, "bodyText":{"textAlign":align, "firstLineIndent":pt(12)}
            }),
        );
        let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
        for mode in [TextMode::Thread, TextMode::Frames] {
            options.idml.text = mode;
            for breaks in [LineBreaks::Keep, LineBreaks::Reflow] {
                options.idml.line_breaks = breaks;
                let file = write(&v, &options);
                let book = check(&file.bytes, 1);
                assert!(words(&book).contains("A different last line."));
                let data = xml(&file.bytes);
                assert!(data.contains(r#"FirstLineIndent="12""#), "{mode:?} {breaks:?} {align}");
                assert!(!data.contains(" RightIndent="), "{mode:?} {breaks:?} {align}");
            }
        }
    }
}

#[test]
fn the_end_inset_survives_a_short_final_line() {
    let pt = |v| json!({"value":v,"unit":"pt"});
    let v = view(
        "Unindented.\n\n:::paragraphs{style=asymmetric}\nInset.\n:::",
        "en",
        json!({
            "page":{"dpi":72}, "bodyText":{"textAlign":"left","firstLineIndent":pt(0)},
            "paragraphStyles":[{"id":"asymmetric","indent":pt(23),"endIndent":pt(41)}]
        }),
    );
    let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
    for breaks in [LineBreaks::Keep, LineBreaks::Reflow] {
        options.idml.line_breaks = breaks;
        let file = write(&v, &options);
        let book = check(&file.bytes, 1);
        assert!(words(&book).contains("Inset."));
        let data = xml(&file.bytes);
        assert!(data.contains(r#"RightIndent="41""#), "{breaks:?}");
        // The paragraph names the style that its fence gives it.
        assert!(data.contains(r#"AppliedParagraphStyle="ParagraphStyle/asymmetric"#), "{breaks:?}");
    }
}

#[test]
fn the_inline_axis_controls_indents_in_shaped_text() {
    let pt = |v| json!({"value":v,"unit":"pt"});
    for (text, lang, font, mode, dir, expected) in [
        ("中文日本語", "ja", "Noto", "vertical-rl", "ltr", r#"FirstLineIndent="12""#),
        // The kept-line writer measures a single RTL line from its
        // physical right edge. A subsequent row supplies a turnover.
        ("سلام العالم", "ar", "Amiri", "horizontal-tb", "rtl", r#"RightIndent="12""#),
    ] {
        let v = view(
            &format!("{text}\n\n{text}"),
            lang,
            json!({"page":{"dpi":72},
            "bodyText":{"fontFamily":font,"firstLineIndent":pt(12)},
            "direction":dir,"layout":{"writingMode":mode}}),
        );
        let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
        options.idml.line_breaks = LineBreaks::Keep;
        for layout in [TextMode::Thread, TextMode::Frames] {
            options.idml.text = layout;
            let file = write(&v, &options);
            let d = check(&file.bytes, 1);
            assert_eq!(words(&d).matches(text).count(), 2);
            let data = xml(&file.bytes);
            assert!(data.contains(expected), "{layout:?} {lang}");
            assert!(!data.contains(" LeftIndent="));
            if dir == "ltr" {
                assert!(!data.contains(" RightIndent="));
            }
        }
    }

    let v = view(
        &"سلام العالم ".repeat(32),
        "ar",
        json!({
            "page":{"dpi":72},"bodyText":{"fontFamily":"Amiri","firstLineIndent":pt(12)},
            "direction":"rtl","layout":{"layoutType":"single"}
        }),
    );
    assert!(v.page(0).unwrap().fragments[0].lines.len() > 1);
    let p = v.export(Format::Idml).unwrap();
    let data = xml(&p.bytes);
    assert!(data.contains(r#"FirstLineIndent="12""#));
    assert!(!data.contains(" RightIndent="));
}

#[test]
fn the_excluded_span_remains_narrow_on_a_short_line() {
    let pt = |v| json!({"value":v,"unit":"pt"});
    let place = |x| json!({"anchor":{"to":"container","edge":"top-left"},"offset":{"x":pt(x),"y":pt(80)}});
    let v = view(
        "::::page{template=p}\n:::frame{slot=body}\nInset.\n\nPlain.\n:::\n::::",
        "en",
        json!({
            "page":{"dpi":72,"width":pt(700),"height":pt(780)},
            "layout":{"layoutType":"single","wrap":{"gap":pt(0)}},
            "bodyText":{"textAlign":"left","firstLineIndent":pt(0),"fontSize":pt(14),"lineHeight":pt(22),"snapToGrid":false},
            "pageTemplates":[{"id":"p","area":"trim","frames":[
                {"name":"body","width":pt(500),"height":pt(550),"placement":place(72)},
                {"name":"mask","width":pt(134),"height":pt(21),"placement":place(438),"exclude":"push","layer":2}
            ]}]
        }),
    );
    let body = v.page(0).unwrap().frame_content("body").unwrap();
    assert_eq!(body[0].lines[0].line.measure, 366.);
    assert_eq!(body[1].lines[0].line.measure, 500.);
    let mut options = ExportOptions { embed_fonts: false, ..Default::default() };
    for breaks in [LineBreaks::Keep, LineBreaks::Reflow] {
        options.idml.line_breaks = breaks;
        let file = write(&v, &options);
        let book = check(&file.bytes, 1);
        assert!(words(&book).contains("Inset."));
        let data = xml(&file.bytes);
        assert!(data.contains(r#"RightIndent="134""#), "{breaks:?}");
    }
}

#[test]
fn a_registered_bold_heading_uses_the_bold_outlines() {
    let mut e = engine();
    e.register_font(
        FontDescriptor::new("EB Garamond").style(700, false),
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf").as_slice(),
    )
    .unwrap();
    let d = Document::book(
        "Short headings",
        "en",
        vec![Chapter::new("one.md", "First", "## A title\n\nText.")],
        json!({"page":{"dpi":72},"headings":{"fontFamily":"EB Garamond","fontWeight":700}}),
    )
    .unwrap();
    let v = e.compose(&d).unwrap();
    let file = write(&v, &ExportOptions { embed_fonts: false, ..Default::default() });
    let data = xml(&file.bytes);
    assert!(data.contains(r#"FontStyle="Bold""#));
    assert!(data.contains("EBGaramond-Bold"));
    assert!(!data.contains(" RightIndent="));
}
