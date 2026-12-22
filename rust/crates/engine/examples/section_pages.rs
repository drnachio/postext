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
    let mut result = Vec::new();
    for (item, source) in page.decorations.iter().zip(page.decoration_sources.iter()) {
        let id = match source {
            DecorationSource::Header(id) if top => id,
            DecorationSource::Footer(id) if !top => id,
            _ => continue,
        };
        let mut lines = vec![];
        let (kind, bounds, file) = match item {
            Decoration::Text(l) => {
                lines.push(json!([l.line.text.as_ref(), l.origin().x, l.baseline(), l.line.natural]));
                ("text", l.bounds, None)
            }
            Decoration::Fill(b, _) => ("box", *b, None),
            Decoration::Image(img) => ("image", img.bounds, img.file.as_deref()),
            _ => continue,
        };
        result.push(json!({"id":id.as_deref(),"kind":kind,"bounds":rect(bounds),"path":null,"lines":lines,"image":file,"clip":false}));
    }
    result
}

fn project(view: &Snapshot) -> Vec<Value> {
    view.pages().map(|p|{
        let mut headings=vec![];
        let mut body=vec![];
        for f in p.fragments.iter(){
            let b=view.block(f.block).unwrap();
            let source=view.source(f.block).unwrap();
            let x=f.bounds.x;
            let y=f.bounds.y;
            if let Role::Heading(n)=f.role{
                headings.push(json!({"level":n,"style":b.attrs.get("style"),"id":b.attrs.get("id"),"hidden":f.bounds.height==0.,
                    "text":b.text.value.as_ref(),"position":[x,y,f.bounds.height],"source":[source.start.utf16,source.end.utf16]}));
            }
            if f.role==Role::Paragraph && f.generated.is_none(){
                for l in f.lines.iter(){
                    body.push(json!([l.line.text.as_ref(),l.bounds.x,l.bounds.y]));
                }
            }
        }
        let blank=match p.blank_reason{
            Some(BlankReason::Parity)=>Some("parity"),
            Some(BlankReason::Forced)=>Some("force"),
            _=>None,
        };
        json!({"label":p.label.as_ref(),"blank":blank,"headings":headings,"body":body,
            "header":running(p,true),"footer":running(p,false)})
    }).collect()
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
            "warnings":view.diagnostics().iter().filter(|w|w.code=="contentInConfig").map(|w|w.code).collect::<Vec<_>>(),
            "diagnostics":view.diagnostics().iter().map(|w|w.code).collect::<Vec<_>>(),
            "ms":rec.samples.get("compose"),"requests":rec.requests.get("compose"),"bytes":rec.bytes.get("compose")})
        );
    }
    Ok(())
}
