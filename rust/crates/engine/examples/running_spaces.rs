//! Compare a running line, the glyphs sent to a backend and a real publication.
#[cfg(feature = "pdf")]
#[path = "support/timings.rs"]
mod timings;
#[cfg(feature = "pdf")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::paint::{Command, Owner};
    use postext_engine::vdt::{Decoration, DecorationSource};
    use postext_engine::{
        CancellationToken, Engine, ExportOptions, FontDescriptor, FontMatching, Format, OpenOptions, Point, Transform,
    };
    use serde_json::{Value, json};
    use std::{
        collections::BTreeMap,
        env, fs,
        io::{self, BufRead},
        path::PathBuf,
        sync::Arc,
    };
    use timings::Recorder;

    let fonts = PathBuf::from(env::args_os().nth(1).ok_or("missing font directory")?);
    let out = PathBuf::from(env::args_os().nth(2).ok_or("missing output directory")?);
    fs::create_dir(&out)?;
    let measure = env::args().any(|a| a == "--measure");
    let mut engine = Engine::new();
    engine.set_font_matching(FontMatching::Css);
    for w in [400, 700] {
        let bytes = fs::read(fonts.join(format!("{w}-normal.ttf")))?;
        engine.register_font(FontDescriptor::new("Noto Sans KR").style(w, false), bytes)?;
    }
    for line in io::stdin().lock().lines() {
        let req: Value = serde_json::from_str(&line?)?;
        let name = req["name"].as_str().ok_or("missing name")?;
        assert!(!name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
        let files: BTreeMap<String, Arc<[u8]>> = BTreeMap::from([
            ("preset.json".into(), Arc::from(serde_json::to_vec(&req["manifest"])?)),
            ("01.md".into(), Arc::from(req["markdown"].as_str().ok_or("missing source")?.as_bytes())),
        ]);
        let open = OpenOptions { locale: req["requested"].as_str().map(String::from), ..OpenOptions::default() };
        let book = open.from_provider(Arc::new(files))?;
        let mut options = ExportOptions::default();
        options.pdf.accessible = req["accessible"].as_bool();
        let view = engine.compose(&book)?;
        assert_eq!(view.page_count(), 1);
        let page = view.page(0).unwrap();
        let placed = page
            .decorations
            .iter()
            .zip(page.decoration_sources.iter())
            .find_map(|(d, s)| match (d, s) {
                (Decoration::Text(p), DecorationSource::Header(_)) => Some(p),
                _ => None,
            })
            .ok_or("missing header")?;
        let scale = 72. / view.styles().page.dpi;
        let mut matrix = Transform::IDENTITY;
        let mut stack = vec![];
        let mut header = false;
        let mut glyphs = vec![];
        let mut text = String::new();
        for cmd in view.display_list(0)?.commands {
            match cmd {
                Command::Push(g) => {
                    stack.push((matrix, header));
                    matrix = g.transform.then(matrix);
                    if let Owner::Line(_, p) = g.owner {
                        header = std::ptr::eq(p, placed);
                    }
                }
                Command::Pop => {
                    (matrix, header) = stack.pop().unwrap();
                }
                Command::Glyphs(run) if header => {
                    assert_eq!(run.face.descriptor().weight, 700);
                    text.push_str(run.text);
                    for g in run.glyphs {
                        let p = run.placement(g).then(matrix).apply(Point::new(0., 0.));
                        glyphs.push(json!([g.id, p.x * scale, p.y * scale, g.advance * scale]));
                    }
                }
                _ => {}
            }
        }
        assert_eq!(text, placed.line.text.as_ref());
        assert_eq!(placed.line.glyphs.len(), glyphs.len());
        let mut rec = Recorder::default();
        let timed = measure && req["measure"] == true;
        let export = || view.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {});
        let bytes = export()?.bytes;
        if options.pdf.accessible.is_some() {
            assert!(export()?.bytes == bytes, "PDF changed on second export");
        }
        fs::write(out.join(format!("{name}.pdf")), &bytes)?;
        if timed {
            for i in 0..106 {
                if i == 5 {
                    rec = Recorder::default();
                }
                let new = rec.time("pdf", export)?;
                assert!(new.bytes == bytes, "repeated PDF changed");
            }
        }
        println!(
            "{}",
            json!({"name":name,"text":text,"glyphs":glyphs,"edition":book.locale(),
            "x":placed.origin().x*scale,"y":placed.baseline()*scale,"width":placed.line.advance*scale,
            "warnings":view.diagnostics().iter().map(|d|d.code).collect::<Vec<_>>(),
            "bytes":bytes.len(),"ms":rec.samples.get("pdf"),
            "requests":rec.requests.get("pdf"),"allocBytes":rec.bytes.get("pdf")})
        );
    }
    Ok(())
}

#[cfg(not(feature = "pdf"))]
fn main() {
    eprintln!("Build this example with --features pdf");
}
