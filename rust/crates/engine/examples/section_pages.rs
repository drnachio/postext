//! Direct project, VDT and display comparisons for section opening pages.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::paint::Command;
use postext_engine::vdt::{BlankReason, Decoration, DecorationSource, Role};
use postext_engine::{Document, Engine, FontDescriptor, FontMatching, OpenOptions, Page, Rect, Snapshot};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{self, BufRead};
use std::path::Path;
use std::sync::Arc;
use std::{env, fs};
use timings::Recorder;

fn rect(r: Rect) -> [f64; 4] {
    [r.x, r.y, r.width, r.height]
}

fn running(page: &Page, top: bool) -> Vec<Value> {
    use postext_engine::vdt::RunningKind;
    let mut result = Vec::new();
    for element in page.running.iter() {
        let id = match &element.source {
            DecorationSource::Header(id) if top => id,
            DecorationSource::Footer(id) if !top => id,
            _ => continue,
        };
        let mut lines = vec![];
        let mut file = None;
        for item in &page.decorations[element.decorations.clone()] {
            match item {
                Decoration::Text(l) => {
                    lines.push(json!([l.line.text.as_ref(), l.origin().x, l.baseline(), l.line.natural]))
                }
                Decoration::Image(img) => file = img.file.as_deref(),
                _ => (),
            }
        }
        let kind = match element.kind {
            RunningKind::Text => "text",
            RunningKind::Image => "image",
            RunningKind::Box => "box",
            RunningKind::Rule => "rule",
            RunningKind::Drawing => "path",
        };
        result.push(json!({
            "id":id.as_deref(),"kind":kind,"bounds":rect(element.bounds),
            "path":element.config_path(),"lines":lines,"image":file,"clip":element.clip
        }));
    }
    result
}

fn projection(view: &Snapshot, page: &Page) -> Value {
    let mut headings = vec![];
    let mut body = vec![];
    for f in page.fragments.iter() {
        let b = view.block(f.block).unwrap();
        if let postext_engine::BlockKind::Heading(n) = b.kind {
            let source = view.source(f.block).unwrap();
            headings.push(json!({
                "level": n,
                "style": b.attrs.get("style"),
                "id": b.attrs.get("id"),
                "hidden": f.hidden,
                "text": b.text.value.as_ref(),
                "position": [f.bounds.x, f.bounds.y, f.bounds.height],
                "source": [source.start.utf16, source.end.utf16]
            }));
        }
        // In the original flow projection a contents entry is a paragraph,
        // and a part opener has its own block type.
        if (f.role == Role::Paragraph && f.generated.is_none()) || f.contents_entry().is_some() {
            for l in f.lines.iter() {
                body.push(json!([l.line.text.as_ref(), l.bounds.x, l.bounds.y]));
            }
        }
    }
    let blank = match page.blank_reason {
        Some(BlankReason::Parity) => Some("parity"),
        Some(BlankReason::Forced) => Some("force"),
        _ => None,
    };
    let content = page
        .section_content()
        .map(|(e, c)| {
            use postext_engine::vdt::SectionContent;
            let (role, text): (&str, &str) = match c {
                SectionContent::Heading(_, text) => ("heading", &text.value),
                SectionContent::Paragraph(text) => ("paragraph", &text.value),
                SectionContent::Figure(alt) => ("figure", alt),
                _ => panic!("new reading role"),
            };
            json!([role, e.config_path(), text, e.decorations.start, e.decorations.end])
        })
        .collect::<Vec<_>>();
    json!({
        "sectionContent": content,
        "label": page.label.as_ref(), "blank": blank, "headings": headings, "body": body,
        "header": running(page,true), "footer": running(page,false)
    })
}

fn project(view: &Snapshot) -> Vec<Value> {
    view.pages().map(|p| projection(view, p)).collect()
}

fn setup(dir: &Path) -> Result<Engine, Box<dyn std::error::Error>> {
    let mut e = Engine::new();
    e.set_font_matching(FontMatching::Css);
    for (family, file, weights) in [
        ("Open Sans", "OpenSans", &[400, 600, 700][..]),
        ("EB Garamond", "EBGaramond", &[400, 700][..]),
        ("Nunito", "nunito", &[400, 700][..]),
        ("Fredoka", "fredoka", &[400, 500, 600, 700][..]),
    ] {
        for &weight in weights {
            for italic in [false, true] {
                if italic && (family == "Fredoka" || weight == 600) {
                    continue;
                }
                let path = if file.starts_with(char::is_lowercase) {
                    let s = if italic { "italic" } else { "normal" };
                    dir.join(file).join(format!("{weight}-{s}.ttf"))
                } else {
                    let s = if italic { "i" } else { "" };
                    Path::new("packages/postext-cli/fonts").join(format!("{file}-{weight}{s}.ttf"))
                };
                e.register_font(FontDescriptor::new(family).style(weight, italic), fs::read(path)?)?;
            }
        }
    }
    Ok(e)
}

#[cfg(feature = "pdf")]
fn publish(view: &Snapshot, dir: &Path, measure: bool) -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CancellationToken, ExportOptions, Format};
    let cancel = CancellationToken::new();
    fs::create_dir(dir)?;
    let mut reports = vec![];
    for (name, format) in [
        ("book.pdf", Format::Pdf),
        ("book.html", Format::Html),
        ("flow.html", Format::HtmlReflowable),
        ("flow.epub", Format::Epub),
        ("fixed.epub", Format::EpubFixed),
        ("book.idml", Format::Idml),
        ("fixed.docx", Format::DocxFacsimile),
    ] {
        let options = ExportOptions { embed_fonts: matches!(format, Format::Pdf), ..Default::default() };
        let mut times = Recorder::default();
        let generate = || view.export_with(format, &options, &cancel, |_| {});
        let first = generate()?;
        fs::write(dir.join(name), &first.bytes)?;
        if measure
            && matches!(format, Format::Pdf | Format::Html | Format::HtmlReflowable | Format::Epub | Format::EpubFixed)
        {
            for n in -5..101 {
                if n == 0 {
                    times = Recorder::default();
                }
                let next = times.time("export", generate)?;
                assert_eq!(next.bytes, first.bytes, "unstable {name}");
            }
        }
        reports.push(json!({
            "name":name, "bytes":first.bytes.len(),
            "diagnostics":first.diagnostics.iter().map(|d|d.code).collect::<Vec<_>>(),
            "ms":times.samples.get("export"),
            "allocations":times.requests.get("export"),
            "requested":times.bytes.get("export")
        }));
    }
    let mut profile = ExportOptions { embed_fonts: true, ..Default::default() };
    profile.pdf.conformance = Some(vec!["pdfa-4".into(), "pdfua-2".into()]);
    let ua2 = view.export_with(Format::Pdf, &profile, &cancel, |_| {})?;
    fs::write(dir.join("ua2.pdf"), ua2.bytes)?;
    for page in 0..view.page_count() {
        let options = ExportOptions { page, ..Default::default() };
        let svg = view.export_with(Format::Svg, &options, &cancel, |_| {})?;
        fs::write(dir.join(format!("page-{}.svg", page + 1)), svg.bytes)?;
        #[cfg(feature = "raster")]
        {
            let png = view.export_with(Format::Png, &options, &cancel, |_| {})?;
            fs::write(dir.join(format!("page-{}.png", page + 1)), png.bytes)?;
        }
    }
    fs::write(dir.join("report.json"), serde_json::to_vec(&reports)?)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = env::args_os().nth(1).ok_or("supply the offline font directory")?;
    let engine = setup(Path::new(&dir))?;
    let measure = env::args().any(|a| a == "--measure");
    for line in io::stdin().lock().lines() {
        let req: Value = serde_json::from_str(&line?)?;
        let name = req["name"].as_str().ok_or("missing name")?;
        let book = if name == "our-world" {
            Document::from_bundle(&fs::read("apps/web/public/docs-examples/our-world-before.postext")?)?
        } else {
            let files: BTreeMap<String, Arc<[u8]>> = BTreeMap::from([
                ("preset.json".into(), Arc::from(serde_json::to_vec(&req["manifest"])?)),
                ("one.md".into(), Arc::from(req["markdown"].as_str().ok_or("missing source")?.as_bytes())),
            ]);
            OpenOptions::default().from_provider(Arc::new(files))?
        };
        let mut rec = Recorder::default();
        let view = engine.compose(&book)?;
        let pages = project(&view);
        #[cfg(feature = "pdf")]
        if name == "our-world"
            && let Some(path) = env::args_os().skip_while(|a| a != "--out").nth(1)
        {
            publish(&view, Path::new(&path), measure)?;
        }
        if measure && req["measure"] == true {
            for i in 0..106 {
                if i == 5 {
                    rec = Recorder::default();
                }
                let next = rec.time("compose", || engine.compose(&book))?;
                assert_eq!(project(&next), pages);
            }
        }
        let mut glyphs = 0;
        let mut images = 0;
        for i in 0..view.page_count() {
            for c in view.display_list(i)?.commands {
                match c {
                    Command::Glyphs(run) => glyphs += run.glyphs.len(),
                    Command::Image(_) => images += 1,
                    _ => {}
                }
            }
        }
        println!(
            "{}",
            json!({"name":name,"pages":pages,"glyphs":glyphs,"images":images,
            "warnings":view.content_in_config().iter().map(postext_engine::config::ContentInConfig::exchange).collect::<Vec<_>>(),
            "diagnostics":view.diagnostics().iter().map(|w|w.code).collect::<Vec<_>>(),
            "ms":rec.samples.get("compose"),"requests":rec.requests.get("compose"),"bytes":rec.bytes.get("compose")})
        );
    }
    Ok(())
}
