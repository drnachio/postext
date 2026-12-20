//! Publish a list with no dependency on a face containing checkbox glyphs.
//! With the pdf feature, pass a fresh directory to keep the files for
//! an external reader. With no arguments this example runs in memory.
#[cfg(feature = "pdf")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CancellationToken, Chapter, Document, Engine, ExportOptions, Format};
    use serde_json::json;
    use std::{env, fs, path::PathBuf};
    let out = env::args_os().nth(1).map(PathBuf::from);
    if let Some(dir) = &out {
        fs::create_dir(dir)?;
    }
    let mut engine = Engine::new();
    engine.register_font(
        "EB Garamond",
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..],
    )?;
    for (name, dir, writing) in
        [("horizontal", "ltr", "horizontal-tb"), ("rtl", "rtl", "horizontal-tb"), ("vertical", "ltr", "vertical-rl")]
    {
        let config = json!({
          "direction":dir,"layout":{"layoutType":"single","writingMode":writing},
          "page":{"dpi":150},"header":{"elements":[]},"footer":{"elements":[]},
          "bodyText":{"fontFamily":"EB Garamond","fontSize":{"value":32,"unit":"px"}},
          "unorderedLists":{"fontWeight":700,"color":{"model":"hex","hex":"#234896"}}
        });
        let source = "- [ ] Record the tide\n- [x] Check the time";
        let document = Document::book(
            "Field notes",
            "en",
            vec![
                Chapter::new("one.md", "Observations", source),
                Chapter::new("two.md", "Credits", "Collected by the harbour."),
            ],
            config,
        )?;
        let view = engine.compose(&document)?;
        let mut boxes = 0;
        for (_, l) in view.page(0).ok_or("missing first page")?.lines() {
            if let Some(label) = l.task_box() {
                println!("{name} {} {:?} stroke {}", l.text(), label.bounds, label.stroke);
                assert!(l.line.glyphs.is_empty());
                boxes += 1;
            }
        }
        assert_eq!(boxes, 2);
        let mut options = ExportOptions::default();
        options.pdf.viewer_actions = Some(false);
        options.pdf.conformance = Some(vec!["pdfa-2u".into(), "pdfua-1".into()]);
        let cancel = CancellationToken::new();
        for (suffix, format) in [
            ("pdf", Format::Pdf),
            ("svg", Format::Svg),
            #[cfg(feature = "raster")]
            ("png", Format::Png),
            ("html", Format::HtmlReflowable),
            ("fixed.html", Format::Html),
            ("epub", Format::Epub),
            ("fixed.epub", Format::EpubFixed),
        ] {
            let publication = view.export_with(format, &options, &cancel, |_| {})?;
            assert!(!publication.bytes.is_empty());
            for issue in &publication.diagnostics {
                eprintln!("{name}.{suffix} {issue:?}");
            }
            if let Some(dir) = &out {
                fs::write(dir.join(format!("{name}.{suffix}")), publication.bytes)?;
            }
        }
    }
    Ok(())
}

#[cfg(not(feature = "pdf"))]
fn main() {
    eprintln!("Enable pdf to run the task label example")
}
