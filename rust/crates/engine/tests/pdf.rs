#![cfg(feature = "publication")]

#[cfg(feature = "pdf")]
use postext_engine::{CancellationToken, ExportOptions, Stage};
use postext_engine::{Chapter, Document, Engine, Error, Format, Snapshot};
use serde_json::{Value, json};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn view(markdown: &str, config: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let doc =
        Document::book("The (small) book & co.", "en", vec![Chapter::new("one.md", "", markdown)], config).unwrap();
    engine.compose(&doc).unwrap()
}

#[test]
#[cfg(not(feature = "pdf"))]
fn a_reader_only_build_cannot_silently_substitute_a_different_format() {
    assert!(matches!(view("Page.", json!({})).export(Format::Pdf), Err(Error::Unsupported(_))));
}

#[cfg(feature = "pdf")]
fn inspect(bytes: &[u8]) -> String {
    assert!(bytes.starts_with(b"%PDF-"));
    assert!(bytes.ends_with(b"\n%%EOF\n"));
    let footer = std::str::from_utf8(&bytes[bytes.len() - 32..]).unwrap();
    let start: usize = footer.split("startxref\n").last().unwrap().lines().next().unwrap().parse().unwrap();
    let mut table = std::str::from_utf8(&bytes[start..]).unwrap().lines();
    assert_eq!(table.next(), Some("xref"));
    let count: usize = table.next().unwrap().strip_prefix("0 ").unwrap().parse().unwrap();
    assert_eq!(table.next(), Some("0000000000 65535 f "));
    for i in 1..count {
        let line = table.next().unwrap();
        assert_eq!(line.len(), 19);
        let at: usize = line.strip_suffix(" 00000 n ").unwrap().parse().unwrap();
        assert!(bytes[at..].starts_with(format!("{i} 0 obj\n").as_bytes()), "xref to object {i}");
    }
    assert_eq!(table.next(), Some("trailer"));
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
#[cfg(feature = "pdf")]
fn deterministic_seekable_book_with_live_text_links_and_outlines() {
    let v = view(
        "# First\n\nOffice [a](https://a.com)[b](https://b.com) and [unsafe](javascript:alert).\n\n:::pagebreak\n\n## Second\n\nLast.",
        json!({}),
    );
    let a = v.export(Format::Pdf).unwrap();
    assert_eq!(a.format.mime(), "application/pdf");
    assert_eq!(a.bytes, v.export(Format::Pdf).unwrap().bytes);
    assert!(a.files.is_empty());
    let pdf = inspect(&a.bytes);
    assert_eq!(pdf.matches("/Type /Page ").count(), v.page_count());
    assert!(v.page_count() >= 2);
    for marker in [
        "%PDF-1.7",
        "/StructTreeRoot",
        "/ParentTree",
        "/ToUnicode",
        "/FontFile2",
        "/Outlines",
        "/Title (The \\(small\\) book & co.)",
        "https://a.com",
        "https://b.com",
        "/DisplayDocTitle true",
        "/Lang (en)",
    ] {
        assert!(pdf.contains(marker), "missing {marker}");
    }
    assert_eq!(pdf.matches("/Subtype /Link").count(), 2);
    assert!(!pdf.contains("/URI (javascript:"));
    assert!(!pdf.contains("/JavaScript"));
}

#[test]
#[cfg(feature = "pdf")]
fn a_printed_note_code_is_one_link_over_its_own_plate() {
    let url = "https://a.org/b";
    for (direction, side, show) in [("ltr", "end", "qr"), ("rtl", "end", "both"), ("ltr", "start", "both")] {
        let v = view(
            &format!("See [the site]({url})."),
            json!({
                "direction":direction,
                "page":{"dpi":150},
                "layout":{"layoutType":"single"},
                "footnotes":{"placement":"chapterEnd"},
                "links":{"print":"notes","show":show,"qr":{"side":side,"size":{"value":14,"unit":"mm"}}}
            }),
        );
        let (page, f, code) = v
            .pages()
            .find_map(|page| page.notes().find_map(|f| Some((page, f, f.generated.as_ref()?.code.as_deref()?))))
            .expect("placed QR code");
        let x = f.bounds.x + code.offset;
        let top = page.bounds.height - f.bounds.y;
        let square = [x, top - code.side, x + code.side, top].map(|v| v * 72. / 150.);
        for tagged in [true, false] {
            let mut options = ExportOptions::default();
            options.pdf.accessible = Some(tagged);
            let file = v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap();
            let pdf = inspect(&file.bytes);
            let mut plates = 0;
            for link in pdf.lines().filter(|l| l.contains("/Subtype /Link ") && l.contains(&format!("/URI ({url})"))) {
                let area = link.split_once("/Rect [").unwrap().1.split_once(']').unwrap().0;
                let rect = area.split_whitespace().map(|n| n.parse::<f64>().unwrap()).collect::<Vec<_>>();
                assert_eq!(rect.len(), 4);
                if rect.iter().zip(square).all(|(a, b)| (a - b).abs() < 0.002) {
                    assert!(link.contains(&format!("/Contents ({url})")));
                    assert_eq!(link.contains("/StructParent "), tagged);
                    plates += 1;
                }
            }
            assert_eq!(plates, 1, "{direction} {side} {show} {tagged} {square:?}");
            assert_eq!(pdf.matches("/S /Figure ").count(), usize::from(tagged));
            let alt: String = url.encode_utf16().map(|u| format!("{u:04X}")).collect();
            assert_eq!(pdf.matches(&format!("/Alt <FEFF{alt}>")).count(), usize::from(tagged));
            if tagged {
                assert_eq!(pdf.matches("/Type /OBJR ").count(), pdf.matches("/Subtype /Link ").count());
            }
        }
    }
}

#[test]
#[cfg(feature = "pdf")]
fn archival_source_and_tables_are_explicit_and_versioned() {
    let input = "## Notes\n\n| A | B |\n| --- | --- |\n| x | 22 |";
    let v = view(input, json!({"pdfGeneration":{"archive":{"attach":["source","config","data"]}}}));
    let mut options = ExportOptions::default();
    options.pdf.conformance = Some(vec!["pdfa-4f".into(), "pdfua-2".into()]);
    let a = v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap();
    let pdf = inspect(&a.bytes);
    for marker in [
        "%PDF-2.0",
        "/EmbeddedFiles",
        "/AFRelationship",
        "one.md",
        "postext.config.json",
        ".csv",
        "/GTS_PDFA1",
        "/StructTreeRoot",
        "pdfaid:part",
        "pdfuaid:part",
        "/SD [",
    ] {
        assert!(pdf.contains(marker), "missing {marker}");
    }
    assert!(!pdf.contains("/Info (The"));
    options.pdf.conformance = Some(vec!["pdfa-2b".into()]);
    options.pdf.accessible = Some(false);
    let b = v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap();
    assert!(b.diagnostics.iter().any(|d| d.code == "pdfConformanceConflict"));
    let pdf = inspect(&b.bytes);
    assert!(!pdf.contains("/EmbeddedFiles"));
    assert!(!pdf.contains("/StructTreeRoot"));
}

#[test]
#[cfg(feature = "pdf")]
fn conflicting_targets_and_unsupported_unembedded_fonts_are_errors() {
    let v = view("Page.", json!({"pdfGeneration":{"archive":{"onConflict":"error"}}}));
    let mut options = ExportOptions::default();
    for requested in [vec!["pdfa-1b", "pdfua-2"], vec!["pdfa-1b", "pdfa-2u"], vec!["unknown"]] {
        options.pdf.conformance = Some(requested.into_iter().map(str::to_string).collect());
        assert!(matches!(
            v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}),
            Err(Error::Configuration(_))
        ));
    }
    options.pdf.conformance = None;
    options.embed_fonts = false;
    assert!(matches!(
        v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}),
        Err(Error::Configuration(_))
    ));
}

#[test]
#[cfg(feature = "pdf")]
fn a_print_standard_that_is_not_known_is_none() {
    let export = |name: &str| {
        let v = view("Page.", json!({"print":{"standard":name},"pdfGeneration":{"conformance":["pdfa-4"]}}));
        let asked: Vec<_> = postext_engine::config::setting_notices(v.document().config())
            .into_iter()
            .map(|n| (n.kind, n.path))
            .collect();
        (asked, v.export(Format::Pdf).unwrap())
    };
    let ((none, plain), (told, pdf)) = (export("none"), export("pdfx9"));
    assert!(none.is_empty());
    // No other notice speaks of the standard as if it applied.
    assert_eq!(told, [("unknownConfigValue", "print.standard".to_owned())]);
    assert!(pdf.diagnostics.is_empty() && inspect(&pdf.bytes).contains("pdfaid:part"));
    assert!(!inspect(&pdf.bytes).contains("GTS_PDFX") && pdf.bytes.len() == plain.bytes.len());
}

#[test]
#[cfg(feature = "pdf")]
fn a_missing_glyph_is_a_conflict_with_an_archival_standard() {
    let export = |text: &str, targets: Value, conflict: &str| {
        view(text, json!({"pdfGeneration":{"conformance":targets,"archive":{"onConflict":conflict}}}))
            .export(Format::Pdf)
    };
    let told = |text: &str, targets: Value| {
        let found = export(text, targets, "fix").unwrap().diagnostics;
        let found: Vec<_> = found.into_iter().filter(|d| d.code == "pdfConformanceConflict").collect();
        found.into_iter().map(|d| d.message).collect::<Vec<_>>()
    };
    let text = "Snow \u{2744} and \u{732b}.";
    for target in ["pdfa-2b", "pdfa-4", "pdfua-1", "pdfua-2"] {
        let [message] = &told(text, json!([target]))[..] else { panic!("{target}") };
        assert!(message.starts_with("\"EB Garamond\" 400 has no glyph for 2 characters (\u{2744} \u{732b})"));
        assert!(matches!(export(text, json!([target]), "error"), Err(Error::Export(m)) if m.contains("\u{2744}")));
        assert!(told("Snow.", json!([target])).is_empty());
        export("Snow.", json!([target]), "error").unwrap();
    }
    // The first part of PDF/A has no rule about it.
    assert!(told(text, json!([])).is_empty() && told(text, json!(["pdfa-1b"])).is_empty());
}

#[test]
#[cfg(feature = "pdf")]
fn appearance_streams_and_viewer_code_have_separate_policies() {
    let v = view(
        r#"Price :chip[12.25]{style="field" field="row.price" format="currency"}.

:chip[ ]{style="field" field="total" calc="sum(row.price,2)"}.

:chip[ ]{style="field" field="box" kind="checkbox" on="ok/yes" tooltip="Accept (terms)"}.

Again :chip[12.25]{style="field" field="row.price" format="currency"}."#,
        json!({}),
    );
    let no_actions = |o: &ExportOptions| {
        let a = v.export_with(Format::Pdf, o, &CancellationToken::new(), |_| {}).unwrap();
        let s = inspect(&a.bytes);
        assert!(!s.contains("/JavaScript"));
        assert!(!s.contains("/AA <<"));
        assert!(s.contains("/AcroForm"));
        assert_eq!(s.matches("/Subtype /Widget").count(), 4);
        assert_eq!(s.matches("/T (price)").count(), 1);
        assert!(s.contains("/T (row)"));
        assert!(s.contains("/ok#2Fyes"));
        assert!(s.contains("/TU (Accept \\(terms\\))"));
        assert_eq!(s.matches("/AP << /N ").count(), 4);
        assert!(!s.contains("/AP << /D "));
    };
    let s = inspect(&v.export(Format::Pdf).unwrap().bytes);
    assert!(s.contains("/JavaScript"));
    assert!(s.contains("/CO ["));
    let mut options = ExportOptions::default();
    options.pdf.viewer_actions = Some(false);
    no_actions(&options);
    options.pdf.conformance = Some(vec!["pdfa-2u".into()]);
    options.pdf.viewer_actions = Some(true);
    no_actions(&options);
}

#[test]
#[cfg(feature = "pdf")]
fn cancellation_and_byte_limit_do_not_publish_truncated_data() {
    let v = view("A.\n\n:::pagebreak\n\nB.", json!({}));
    let token = CancellationToken::new();
    let result = v.export_with(Format::Pdf, &Default::default(), &token, |p| {
        assert_ne!(p.stage, Stage::Complete);
        if p.completed == 1 {
            token.cancel();
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    let all = v.export(Format::Pdf).unwrap();
    for max_bytes in [4, 100, all.bytes.len() - 1] {
        let o = ExportOptions { max_bytes, ..Default::default() };
        assert!(matches!(v.export_with(Format::Pdf, &o, &CancellationToken::new(), |_| {}), Err(Error::Limit(_))));
    }
    let o = ExportOptions { max_bytes: all.bytes.len(), ..Default::default() };
    assert_eq!(all.bytes, v.export_with(Format::Pdf, &o, &CancellationToken::new(), |_| {}).unwrap().bytes);
}

#[test]
#[cfg(feature = "pdf")]
fn bundled_illustration_uses_only_registered_media() {
    const BOOK: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
    let e = Engine::new();
    let v = e.compose(&e.open(BOOK).unwrap()).unwrap();
    let result = v.export(Format::Pdf);
    #[cfg(feature = "raster")]
    {
        let a = result.unwrap();
        let pdf = inspect(&a.bytes);
        assert_eq!(pdf.matches("/Type /Page ").count(), v.page_count());
        assert!(pdf.contains("/Figure") && pdf.contains("/Alt "));
        assert!(pdf.contains("/Subtype /Form ") && !pdf.contains("/Subtype /Image"));
        assert!(pdf.contains("/O /Layout /BBox [") && pdf.contains("/Placement /Block"));
        assert!(!a.diagnostics.iter().any(|d| d.code == "pdfRasterizedSvg"));
    }
    #[cfg(not(feature = "raster"))]
    assert!(matches!(result, Err(Error::Unsupported(_))));
}

#[test]
#[cfg(feature = "pdf")]
fn registration_proof_and_press_target_obey_the_sheet_coordinates() {
    let v = view(
        "# Proof\n\nType.",
        json!({"page":{"dpi":72,"width":300,"height":400,"cutLines":{"enabled":true,"bleed":9,"markOffset":6,"markLength":12}}}),
    );
    let mut options = ExportOptions::default();
    options.pdf.outlines = Some(false);
    options.pdf.page_negative = true;
    options.pdf.color_space = Some(postext_engine::publication::pdf::ColorSpace::Grayscale);
    let s = inspect(&v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap().bytes);
    for marker in [
        "/MediaBox [0 0 354 454]",
        "/TrimBox [27 27 327 427]",
        "/BleedBox [18 18 336 436]",
        "/Separation /All",
        "/BM /Difference",
        "/CS /DeviceGray",
    ] {
        assert!(s.contains(marker), "missing {marker}");
    }
    assert!(!s.contains("/Outlines"));
    options.pdf.conformance = Some(vec!["pdfa-1b".into()]);
    let a = v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap();
    assert!(a.diagnostics.iter().any(|d| d.code == "pageNegativeIgnored"));
    let output = inspect(&a.bytes);
    assert!(!output.contains("/Difference"));
    assert!(output.contains("/Tabs /S"));
    options.pdf.color_space = Some(postext_engine::publication::pdf::ColorSpace::Cmyk);
    options.pdf.output_profile = Some(vec![0; 130].into());
    assert!(v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).is_err());
}

#[test]
#[cfg(feature = "pdf")]
fn registration_uses_the_archive_profile_including_a_gray_preview_and_a_press_override() {
    use postext_engine::publication::pdf::ColorSpace;
    let config = json!({"page":{"cutLines":{"enabled":true}}});
    let sample = "One.\n\n:::pagebreak\n\nTwo.";
    let mut press = config.clone();
    press["print"] = json!({"standard":"pdfx4","outputProfile":"fogra39"});
    let ordinary = view(sample, config);
    let production = view(sample, press);
    let publish = |space, archive: Option<&str>, print: bool| {
        let v = if print { &production } else { &ordinary };
        let mut options = ExportOptions::default();
        options.pdf.color_space = Some(space);
        options.pdf.conformance = Some(archive.into_iter().map(str::to_string).collect());
        if space == ColorSpace::Cmyk || print {
            options.pdf.output_profile =
                Some(include_bytes!("../../../../apps/web/public/icc/fogra39.icc").as_slice().into());
        }
        let pdf = v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap();
        let data = inspect(&pdf.bytes);
        assert_eq!(data.matches("/Separation /All ").count(), 1);
        assert_eq!(data.matches("/Register ").count(), 1);
        data
    };
    for space in [ColorSpace::Rgb, ColorSpace::Grayscale] {
        assert!(publish(space, None, false).contains("/Separation /All /DeviceCMYK"));
        for profile in ["pdfa-1b", "pdfa-2u", "pdfa-3u", "pdfa-4"] {
            let data = publish(space, Some(profile), false);
            assert!(data.contains("/Separation /All /DeviceRGB"));
            assert!(data.contains("/C0 [1 1 1] /C1 [0 0 0] /N 1"));
            assert!(data.contains("/OutputConditionIdentifier (sRGB)"));
        }
    }
    let file = publish(ColorSpace::Cmyk, Some("pdfa-2u"), false);
    assert!(file.contains("/Separation /All /DeviceCMYK"));
    let file = publish(ColorSpace::Rgb, Some("pdfa-2u"), true);
    assert!(file.contains("/Separation /All /DeviceCMYK"));
    assert!(file.contains("/C0 [0 0 0 0] /C1 [1 1 1 1] /N 1"));
    assert!(file.contains("/S /GTS_PDFX") && file.contains("/S /GTS_PDFA1"));
}

#[test]
#[cfg(feature = "pdf")]
fn variations_are_instantiated_or_refused_explicitly() {
    use postext_engine::FontDescriptor;
    let vf: &[u8] =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/variable/roboto-flex-subset.ttf");
    let publish = |w| {
        let mut e = Engine::new();
        e.register_font(FontDescriptor::new("EB Garamond").axis(*b"wght", w), vf).unwrap();
        let v = e.compose(&Document::markdown("AVATAR")).unwrap();
        v.export(Format::Pdf)
    };
    #[cfg(feature = "pdf-variations")]
    {
        let light = publish(100.).unwrap();
        assert_ne!(light.bytes, publish(900.).unwrap().bytes);
        assert!(inspect(&light.bytes).contains("/FontFile2"));
    }
    #[cfg(not(feature = "pdf-variations"))]
    assert!(matches!(publish(100.), Err(Error::Unsupported(_))));
}

#[test]
#[cfg(feature = "pdf")]
fn task_stencils_share_an_embedded_mapping_and_one_tag_per_label() {
    let source = "- [ ] Record the tide\n- [x] Check the time\n- [ ] Record the weather";
    let v = view(source, json!({"unorderedLists":{"fontWeight":700}}));
    let data = v.export(Format::Pdf).unwrap();
    assert_eq!(data.bytes, v.export(Format::Pdf).unwrap().bytes);
    let pdf = inspect(&data.bytes);
    assert_eq!(pdf.matches("/S /Lbl ").count(), 3);
    assert_eq!(pdf.matches("/S /LBody ").count(), 3);
    assert_eq!(pdf.matches("/Subtype /Type3 ").count(), 1);
    for marker in [
        "/Name /Task700",
        "/FirstChar 1 /LastChar 2 /Widths [100 100]",
        "<01> <2610>",
        "<02> <2611>",
        "1 J 1 j\n22 52 m\n42 72 l\n78 28 l\nS",
    ] {
        assert!(pdf.contains(marker), "missing {marker}");
    }
    assert_eq!(pdf.matches("100 0 0 0 100 100 d1").count(), 2);
    let custom = view(source, json!({"unorderedLists":{"taskCheckboxChar":"O","taskCheckedChar":"X"}}));
    let pdf = inspect(&custom.export(Format::Pdf).unwrap().bytes);
    assert_eq!(pdf.matches("/S /Lbl ").count(), 3);
    assert!(!pdf.contains("/Subtype /Type3 "));
}

#[test]
#[cfg(feature = "pdf")]
fn reader_navigation_retains_literal_and_localized_page_labels() {
    let sheet = |attrs: &str| format!("::::page{{template=p {attrs}}}\n:::frame{{slot=body}}\nText.\n:::\n::::");
    let text = [
        sheet(""),
        sheet("label=\"\""),
        sheet("label=\"3\""),
        sheet("label=\"IV\""),
        sheet("label=\"Page (one)\""),
        sheet(""),
    ]
    .join("\n\n");
    for locale in ["ar", "fa", "en"] {
        let v = view(
            &text,
            json!({"locale":locale,"layout":{"layoutType":"single"},
            "pageTemplates":[{"id":"p","frames":[{"name":"body","width":{"value":480,"unit":"px"},"height":{"value":220,"unit":"px"}}]}],
            "header":{"elements":[]},"footer":{"elements":[]}}),
        );
        let pdf = inspect(&v.export(Format::Pdf).unwrap().bytes);
        let labels = pdf.split_once("/PageLabels << /Nums [").unwrap().1.split_once(']').unwrap().0;
        assert!(labels.contains(r"1 << /P () >> 2 << /P (3) >> 3 << /P (IV) >> 4 << /P (Page \(one\)) >>"), "{labels}");
        let (first, last) = match locale {
            "ar" => ("/P <FEFF0661>", "/P <FEFF0666>"),
            "fa" => ("/P <FEFF06F1>", "/P <FEFF06F6>"),
            _ => ("/S /D", "/S /D /St 6"),
        };
        assert!(labels.starts_with(&format!("0 << {first} >>")), "{labels}");
        assert!(labels.ends_with(&format!("5 << {last} >> ")), "{labels}");
    }
}

#[test]
#[cfg(feature = "pdf")]
fn toc_rows_own_one_physical_link_and_one_logical_target() {
    let src = ":::toc{levels=\"1,2\"}\n\n:::pagebreak\n\n:::toc{levels=\"1\"}\n\n:::pagebreak\n\n# Dawn\n\n## A bridge\n\n:::pagebreak\n\n# Dusk";
    for (profile, modern) in [(json!(["pdfa-2u", "pdfua-1"]), false), (json!(["pdfa-4", "pdfua-2"]), true)] {
        let v = view(
            src,
            json!({"layout":{"layoutType":"single"},"toc":{"levels":[{"level":1},{"level":2}]},
            "pdfGeneration":{"conformance":profile}}),
        );
        let pdf = inspect(&v.export(Format::Pdf).unwrap().bytes);
        assert_eq!(pdf.matches("/S /TOC ").count(), 2);
        for key in ["/S /TOCI ", "/S /Reference ", "/S /Link ", "/Subtype /Link ", "/Type /OBJR "] {
            assert_eq!(pdf.matches(key).count(), 5, "{key}");
        }
        assert_eq!(pdf.matches("/Ref [").count(), if modern { 5 } else { 0 });
        if modern {
            assert!(pdf.matches("/SD [").count() >= 5);
        }
        assert_eq!(pdf.matches("/Contents (Dawn ").count(), 2);
        assert_eq!(pdf.matches("/Contents (A bridge ").count(), 1);
    }
}

#[test]
#[cfg(feature = "pdf")]
fn marked_openings_name_whole_words_and_preserve_both_parts_of_a_link() {
    let config = json!({"layout":{"layoutType":"single"},
        "paragraphStyles":[{"id":"start","dropCap":{"lines":2,"each":true,"punctuation":"text"}}],
        "pdfGeneration":{"conformance":["pdfa-2u","pdfua-1"]}});
    let doc = view(
        ":::paragraphs{style=start}\n[Riverside](https://example.org/river) station is near the bridge.\n\nA small child waits there.\n\n«Inside the station is a model train.»\n\nB\n:::",
        config,
    );
    let bytes = doc.export(Format::Pdf).unwrap().bytes;
    assert_eq!(bytes, doc.export(Format::Pdf).unwrap().bytes);
    let data = inspect(&bytes);
    let spans =
        data.lines().filter(|line| line.contains("/S /Span ") && line.contains("/ActualText ")).collect::<Vec<_>>();
    assert_eq!(spans.len(), 3);
    for word in ["(Riverside)", "(A )", "<FEFF00AB0049006E0073006900640065>"] {
        let hit = spans.iter().find(|line| line.contains(&format!("/ActualText {word}"))).expect("a marked first word");
        assert!(hit.contains("/MCID"));
    }
    assert_eq!(data.matches("/Subtype /Link").count(), 2);
    assert_eq!(data.matches("/S /Link ").count(), 1);
    assert_eq!(data.matches("/URI (https://example.org/river)").count(), 2);
}
#[test]
#[cfg(feature = "pdf")]
fn conflicting_initials_can_share_every_embedded_outline() {
    // All four restored words use the same second glyph. The second
    // occurrence of each prefix must reuse the corresponding mapping.
    let doc = view(
        ":::paragraphs{style=start}\nBall comes first.\n\nHall comes next.\n\nBall again.\n\nHall again.\n:::",
        json!({
            "paragraphStyles":[{"id":"start","dropCap":{"lines":2,"each":true}}],
            "pdfGeneration":{"conformance":["pdfa-2u","pdfua-1"]}
        }),
    );
    let bytes = doc.export(Format::Pdf).unwrap().bytes;
    let data = inspect(&bytes);
    assert_eq!(data.matches("/ActualText (Ball)").count(), 2);
    assert_eq!(data.matches("/ActualText (Hall)").count(), 2);
    assert_eq!(data.matches("/Subtype /Type0 ").count(), 3);
    assert_eq!(data.matches("/Subtype /CIDFontType2 ").count(), 1);
    assert_eq!(data.matches("/FontFile2 ").count(), 1);
}

#[test]
#[cfg(feature = "pdf")]
fn replacement_text_cannot_extend_a_hyperlink_beyond_the_authored_span() {
    let doc = view(
        ":::paragraphs{style=start}\n[River](https://example.net/)side is near a bridge.\n\nTrain[side](https://example.net/) is another name.\n\nA red train arrived.\n:::",
        json!({
            "paragraphStyles":[{"id":"start","dropCap":{"lines":2,"each":true}}],
            "pdfGeneration":{"conformance":["pdfa-2u","pdfua-1"]}
        }),
    );
    let bytes = doc.export(Format::Pdf).unwrap().bytes;
    let data = inspect(&bytes);
    let structure = data.lines().filter(|s| s.contains("/Type /StructElem ")).collect::<Vec<_>>();
    let actual = |word: &str| structure.iter().filter(|s| s.contains(&format!("/ActualText ({word})"))).count();
    assert_eq!(actual("River"), 1);
    assert_eq!(actual("Train"), 1);
    assert_eq!(actual("side"), 2);
    assert_eq!(actual("Riverside"), 0);
    assert_eq!(actual("Trainside"), 0);
    assert_eq!(actual("A "), 1);
    assert_eq!(data.matches("/S /Link ").count(), 2);
}

#[test]
#[cfg(feature = "pdf")]
fn caller_owned_storage_obeys_limits_and_final_cancellation() {
    let v = view("First page.\n\n:::pagebreak\n\nLast page.", json!({}));
    let short = view("A.", json!({}));
    let original = v.export(Format::Pdf).unwrap();
    let mut buffer = vec![b'X'; original.bytes.len() * 2];
    let capacity = buffer.capacity();
    let allocation = buffer.as_ptr();
    for doc in [&v, &short, &v] {
        let expected = doc.export(Format::Pdf).unwrap();
        let mut stages = Vec::new();
        let options = ExportOptions { max_bytes: expected.bytes.len(), ..Default::default() };
        let log =
            doc.export_pdf_into(&mut buffer, &options, &CancellationToken::new(), |p| stages.push(p.stage)).unwrap();
        assert_eq!(stages.first(), Some(&Stage::Export));
        assert_eq!(stages.last(), Some(&Stage::Complete));
        assert_eq!(log, expected.diagnostics);
        assert_eq!(buffer, expected.bytes);
        assert_eq!(buffer.capacity(), capacity);
        assert_eq!(buffer.as_ptr(), allocation);
        inspect(&buffer);
    }
    for max_bytes in [0, 16, original.bytes.len() - 1] {
        buffer.resize(capacity, b'X');
        let options = ExportOptions { max_bytes, ..Default::default() };
        assert!(matches!(
            v.export_pdf_into(&mut buffer, &options, &CancellationToken::new(), |_| {}),
            Err(Error::Limit(_))
        ));
        assert!(buffer.is_empty());
    }
    for when in [None, Some(Stage::Export), Some(Stage::Complete)] {
        buffer.extend_from_slice(b"old");
        let token = CancellationToken::new();
        if when.is_none() {
            token.cancel();
        }
        let result = v.export_pdf_into(&mut buffer, &Default::default(), &token, |p| {
            if Some(p.stage) == when && p.completed == 1 {
                token.cancel();
            }
        });
        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(buffer.is_empty());
    }
    buffer.extend_from_slice(b"old");
    let bad = ExportOptions { embed_fonts: false, ..Default::default() };
    assert!(matches!(
        v.export_pdf_into(&mut buffer, &bad, &CancellationToken::new(), |_| {}),
        Err(Error::Configuration(_))
    ));
    assert!(buffer.is_empty());
    v.export_pdf_into(&mut buffer, &Default::default(), &CancellationToken::new(), |_| {}).unwrap();
    assert_eq!(original.bytes, buffer);
}

#[test]
#[cfg(feature = "pdf")]
fn simultaneous_proofs_share_a_revision_and_own_their_buffers() {
    let v = view("Page one.\n\n:::pagebreak\n\nPage two.", json!({}));
    let expected = v.export(Format::Pdf).unwrap();
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                let mut out = Vec::new();
                for _ in 0..3 {
                    v.export_pdf_into(&mut out, &Default::default(), &CancellationToken::new(), |_| {}).unwrap();
                    assert_eq!(out, expected.bytes);
                }
            });
        }
    });
}

#[cfg(feature = "pdf")]
#[path = "pdf/streams.rs"]
mod streams;

// The VDT stays in document pixels. A PDF reader can use single
// precision, so the stream must specify the physical em directly.
#[cfg(feature = "pdf")]
#[test]
fn the_text_matrix_has_one_physical_size_across_layout_densities() {
    for dpi in [72, 90, 96, 120, 127, 144, 150, 192, 203, 240, 254, 300, 360, 600, 720, 1200] {
        let v = view(
            "Riverside",
            json!({
                "page":{"dpi":dpi,"width":{"value":320,"unit":"pt"},"height":{"value":700,"unit":"pt"}},
                "header":{"elements":[]},"footer":{"elements":[]},
                "bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":11,"unit":"pt"},
                "lineHeight":{"value":16,"unit":"pt"},"firstLineIndent":{"value":0,"unit":"pt"}}
            }),
        );
        let line = v.page(0).unwrap().lines().next().unwrap().1;
        let size = line.line.runs[0].size;
        assert!((size - 11. * f64::from(dpi) / 72.).abs() < 1e-8);
        let bytes = v.export(Format::Pdf).unwrap().bytes;
        let _ = inspect(&bytes);
        let mut pdf = String::new();
        streams::visit(&bytes, |stream| {
            if stream.contains("BT /F") {
                pdf.push_str(stream)
            }
        });
        let fonts: Vec<_> = pdf.lines().filter(|l| l.starts_with("BT /F") && l.ends_with(" Tf")).collect();
        assert!(!fonts.is_empty());
        assert!(fonts.iter().all(|l| l.ends_with(" 11 Tf")), "{dpi} {fonts:?}");
        assert!(pdf.contains("q 1 0 0 -1 0 700 cm"), "{dpi}");
    }
}

#[cfg(feature = "pdf")]
#[test]
fn the_field_border_and_its_annotation_share_a_physical_origin() {
    // At 300 dpi this placement is fractional in both systems.
    // The top edge must go through the same unit conversion as the widget.
    let pt = |n| json!({"value":n,"unit":"pt"});
    for dpi in [96, 127, 300, 720] {
        let v = view(
            r#":chip[Ana]{style="field" field="entry" tooltip="Your name"}."#,
            json!({
                "page":{"dpi":dpi,"width":pt(300),"height":pt(400),
                    "margins":{"top":pt(24),"bottom":pt(24),"left":pt(24),"right":pt(24)}},
                "bodyText":{"fontFamily":"EB Garamond","fontSize":pt(8),"lineHeight":pt(12)},
                "chipStyles":[{"id":"field","backgroundEnabled":false,
                    "borderColor":{"hex":"#999999","model":"hex"},"borderWidth":{"value":0.5,"unit":"pt"},
                    "borderRadius":pt(0),"minWidth":pt(60)}]
            }),
        );
        let bytes = v.export(Format::Pdf).unwrap().bytes;
        let file = inspect(&bytes);
        let widget = file.split_once("/Subtype /Widget ").unwrap().1;
        let rect = widget.split_once("/Rect [").unwrap().1.split_once(']').unwrap().0;
        let coords: Vec<_> = rect.split_ascii_whitespace().collect();
        assert_eq!(coords.len(), 4);
        let placement = format!("1 0 0 -1 {} {} cm", coords[0], coords[3]);
        let mut anchored = 0;
        streams::visit(&bytes, |stream| anchored += stream.lines().filter(|l| *l == placement).count());
        assert_eq!(anchored, 1, "{dpi} {placement}");
    }
}

#[test]
#[cfg(feature = "pdf")]
fn inherited_and_explicit_pdf_languages_are_separate_from_the_dictionary() {
    // All ordinary paragraphs inherit pt-BR. The first marked passage
    // deliberately declares the same language as the dictionary.
    let v = view(
        "---\nlang: pt_br\n---\n\nText.\n\n:::paragraphs{lang=de}\nDeutsch.\n:::\n\n:::paragraphs{lang=es_mx}\nHola.\n:::",
        json!({"bodyText":{"hyphenation":{"locale":"de"}}}),
    );
    let pdf = inspect(&v.export(Format::Pdf).unwrap().bytes);
    assert_eq!(pdf.matches("/Lang (pt-BR)").count(), 1);
    assert_eq!(pdf.matches("/Lang (de)").count(), 1);
    assert_eq!(pdf.matches("/Lang (es-MX)").count(), 1);
    assert_eq!(pdf.matches("/Lang (").count(), 3);
    assert!(pdf.contains("<rdf:li>pt-BR</rdf:li>"));
}

#[test]
#[cfg(feature = "pdf")]
fn pdf_language_uses_hyphens_and_keeps_private_use_and_extensions() {
    for (given, expected) in [
        ("es_mx", "es-MX"),
        ("zh_hant_tw", "zh-Hant-TW"),
        ("es_419", "es-419"),
        ("en_us_u_nu_arab", "en-US-u-nu-arab"),
        ("en_CA_x_ca", "en-CA-x-ca"),
    ] {
        let v = view("One.", json!({"locale":given}));
        let pdf = inspect(&v.export(Format::Pdf).unwrap().bytes);
        assert!(pdf.contains(&format!("/Lang ({expected})")), "{given}");
        assert_eq!(pdf.matches("/Lang (").count(), 1, "{given}");
        assert!(pdf.contains(&format!("<rdf:li>{expected}</rdf:li>")), "{given}");
    }
}

#[test]
#[cfg(feature = "pdf")]
fn swatches_own_a_figure_and_outer_links_own_the_box_without_claiming_inner_text_twice() {
    let source = r#"Key [:swatch{color=#18ac size=11pt gap=9pt}](https://example.net/map) and [:chip[**H** & *C*]](https://example.net/city).

[:chip[forbidden]](javascript:bad) :swatch{color=missing} :swatch{color=#0000 border=none}.

[:chip[ ]{field=q}](https://example.net/widget)"#;
    for conformance in [json!(["pdfua-1", "pdfa-2u"]), json!(["pdfua-2", "pdfa-4"])] {
        let v = view(source, json!({"pdfGeneration":{"conformance":conformance}}));
        let bytes = v.export(Format::Pdf).unwrap().bytes;
        assert_eq!(bytes, v.export(Format::Pdf).unwrap().bytes);
        let pdf = inspect(&bytes);
        for term in ["/Subtype /Link ", "/S /Link ", "/URI (https://example.net/"] {
            assert_eq!(pdf.matches(term).count(), 2, "{term}");
        }
        for term in ["/S /Figure ", "/Placement /Inline", "/Type /OBJR "] {
            assert_eq!(pdf.matches(term).count(), 3, "{term}");
        }
        for term in ["/Contents (#1188aacc)", "/Contents (H & C)", "/Subtype /Widget ", "/S /Form ", "/Alt <FEFF003F>"]
        {
            assert_eq!(pdf.matches(term).count(), 1, "{term}");
        }
        assert!(!pdf.contains("/URI (javascript:") && !pdf.contains("/URI (https://example.net/widget)"));
    }
}

#[test]
#[cfg(feature = "pdf")]
fn spread_notes_keep_footnote_semantics_in_both_pdf_generations() {
    let source = "One[^a].\n\n:::pagebreak\n\nShore[^b].\n\n:::pagebreak\n\nAfter.\n\n[^a]: First.\n\n[^b]: Second.";
    for mode in ["horizontal-tb", "vertical-rl"] {
        for (profile, modern) in [(json!(["pdfa-2u", "pdfua-1"]), false), (json!(["pdfa-4", "pdfua-2"]), true)] {
            let build = |settings| {
                view(
                    source,
                    json!({"footnotes":settings,
                "layout":{"layoutType":"single","writingMode":mode},"pdfGeneration":{"conformance":profile}}),
                )
            };
            let v = build(json!({"placement":"spread"}));
            let bytes = v.export(Format::Pdf).unwrap().bytes;
            let pdf = inspect(&bytes);
            assert_eq!(pdf.matches("/Type /Page ").count(), 3);
            let name = if modern { "/S /FENote " } else { "/S /Note " };
            assert_eq!(pdf.matches(name).count(), 2);
            assert_eq!(pdf.matches("/NoteType /Footnote").count(), if modern { 2 } else { 0 });
            assert!(!pdf.contains("/NoteType /Endnote"));
            if mode == "horizontal-tb" {
                let explicit = build(json!({"placement":"column","numbering":"page"}));
                assert!(bytes == explicit.export(Format::Pdf).unwrap().bytes);
            }
        }
    }
}
