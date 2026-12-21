//! Compare language-sensitive VDT glyphs, composition and PDF across file projects.
#[cfg(feature = "pdf")]
#[path = "support/timings.rs"]
mod timings;
#[cfg(feature = "pdf")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::paint::{Command, Owner};
    use postext_engine::{
        CancellationToken, Engine, ExportOptions, FontDescriptor, FontMatching, Format, OpenOptions, Point,
        ShapeOptions, Transform, Typesetter,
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
    let mut worker = Typesetter::default();
    let mut handles = BTreeMap::new();
    for w in [400, 700] {
        let bytes = fs::read(fonts.join(format!("{w}-normal.ttf")))?;
        let bytes: Arc<[u8]> = bytes.into();
        let face = worker.register_font(FontDescriptor::new("Noto Sans KR").style(w, false), bytes.clone())?;
        handles.insert(u64::from(w), face);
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
        options.pdf.accessible = Some(true);
        let view = engine.compose(&book)?;
        assert_eq!(view.page_count(), 1);
        let page = view.page(0).unwrap();
        assert_eq!(page.fragments.len(), 1);
        let f = &page.fragments[0];
        let style = view.styles().of(view.block(f.block).ok_or("missing block")?);
        assert_eq!(f.lines.len(), 1);
        let placed = &f.lines[0];
        let scale = 72. / view.styles().page.dpi;
        let mut matrix = Transform::IDENTITY;
        let mut stack = vec![];
        let mut paint = vec![];
        let mut text = String::new();
        let weight = req["weight"].as_u64().ok_or("missing weight")?;
        for cmd in view.display_list(0)?.commands {
            match cmd {
                Command::Push(g) => {
                    stack.push(matrix);
                    matrix = g.transform.then(matrix);
                    if let Owner::Line(_, p) = g.owner {
                        assert!(std::ptr::eq(p, placed));
                    }
                }
                Command::Pop => matrix = stack.pop().unwrap(),
                Command::Glyphs(run) => {
                    assert_eq!(u64::from(run.face.descriptor().weight), weight);
                    text.push_str(run.text);
                    for g in run.glyphs {
                        let p = run.placement(g).then(matrix).apply(Point::new(0., 0.));
                        paint.push(json!([g.id, p.x * scale, p.y * scale, g.advance * scale]));
                    }
                }
                _ => {}
            }
        }
        assert_eq!(text, req["content"]);
        assert_eq!(placed.line.glyphs.len(), paint.len());
        for (g, drawn) in placed.line.glyphs.iter().zip(&paint) {
            assert_eq!(g.id, drawn[0]);
        }
        let probe_options = ShapeOptions { language: style.text.shaping_language().into(), ..ShapeOptions::default() };
        let mut probe = |input| -> postext_engine::Result<Vec<_>> {
            Ok(worker
                .shape(handles[&weight], input, &probe_options)?
                .iter()
                .map(|g| [i32::from(g.id), g.x_advance])
                .collect())
        };
        let run = probe(text.split(' ').next().unwrap())?;
        let period = probe(".")?;
        let bytes = view.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {})?.bytes;
        fs::write(out.join(format!("{name}.pdf")), &bytes)?;
        let mut rec = Recorder::default();
        if measure && req["measure"] == true {
            for i in 0..106 {
                if i == 5 {
                    rec = Recorder::default();
                }
                let next = rec.time("compose", || engine.compose(&book))?;
                assert_eq!(next.page(0).unwrap().fragments[0].lines, f.lines);
            }
        }
        println!(
            "{}",
            json!({"name":name,"edition":book.locale(),"language":view.styles().body.text.shaping_language(),
            "passage":style.text.shaping_language(),"semantic":f.language,"locale":view.styles().locale,
            "keep":style.cjk["wordBreak"]=="keep-all","probe":run,"period":period,
            "width":placed.line.advance*scale,"paint":paint,
            "warnings":view.diagnostics().iter().map(|d|d.code).collect::<Vec<_>>(),
            "ms":rec.samples.get("compose"),"requests":rec.requests.get("compose"),"allocBytes":rec.bytes.get("compose")})
        );
    }
    Ok(())
}

#[cfg(not(feature = "pdf"))]
fn main() {
    eprintln!("Build this example with --features pdf");
}
