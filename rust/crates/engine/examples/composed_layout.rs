//! Page placement and edit probe. JSON appears only at the process boundary.
#[path = "support/contents.rs"]
mod contents;
#[path = "support/heights.rs"]
mod heights;
#[path = "support/line_clicks.rs"]
mod line_clicks;
#[path = "support/linked.rs"]
mod linked;
#[path = "support/list_projection.rs"]
mod lists;
#[path = "support/named.rs"]
mod named;
#[path = "support/note_projection.rs"]
mod notes;
#[path = "support/objects.rs"]
mod objects;
#[path = "support/opening.rs"]
mod opening;
#[path = "support/readings.rs"]
mod readings;
mod support;
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{
    CONFIG_VERSION, CancellationToken, Chapter, Document, Edit, Engine, OpenOptions, Rect, Result, Snapshot,
};
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn open(req: &Value, markdown: &str) -> Result<Document> {
    let manifest = json!({"id":"composed","name":"Composed","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"sample.md","title":"Sample"}],"config":req["config"],"resources":req["resources"]});
    OpenOptions::default().from_parts(manifest, vec![Chapter::new("sample.md", "Sample", markdown)], Default::default())
}
fn rect(r: Rect) -> Value {
    json!({"x":r.x,"y":r.y,"width":r.width,"height":r.height})
}
fn view(doc: &Snapshot) -> Value {
    let aligned = std::env::args().any(|a| a == "--aligned");
    let panels = std::env::args().any(|a| a == "--ribbons");
    let mut pages = doc
        .pages()
        .map(|p| {
            let text = p
                .lines()
                .map(|(f, l)| {
                    let range = doc.line_source(f, l).map(|r| r.utf16()).unwrap_or_default();
                    json!([doc.exchange_line_text(f,l), range.start, range.end, rect(l.bounds)])
                })
                .collect::<Vec<_>>();
            let mut out=json!({"index":p.index,"pageLabel":p.label.as_ref(),"width":p.bounds.width,"height":p.bounds.height,
            "contentArea":rect(doc.styles().page.page_to_flow(p.trim).bounds(p.content)),"lines":text,"frames":[]});
            let Some(sheet)=&p.composed else {return out};
            let span=doc.page_source(p.index).unwrap();
            if let Some(other)=p.facing_page(){
                out["facing"]=other.into();
                out["clip"]=rect(doc.styles().page.page_to_flow(p.trim).bounds(p.bleed));
            }
            out["template"]=sheet.template.as_ref().into();
            out["role"]="composed".into();
            out["fenceIndex"]=sheet.index.into();
            out["configPath"]=sheet.config_path.as_ref().into();
            out["attrs"]=json!(sheet.attrs.as_ref());
            out["sourceStart"]=span.start.utf16.into();
            out["sourceEnd"]=span.end.utf16.into();
            let mut sources=json!({});
            for key in sheet.attrs.keys(){
                if let Some(r)=doc.page_attribute(p.index,key){
                    sources[key]=json!({"sourceStart":r.start.utf16,"sourceEnd":r.end.utf16});
                }
            }
            out["attrSources"]=sources;
            if sheet.modules().next().is_some(){
                out["modules"]=Value::Array(sheet.modules().map(|m|{
                    let mut record=json!({"name":m.name.as_ref(),"template":m.template.as_ref(),"configPath":m.config_path.as_ref()});
                    if let Some(bounds)=m.flow_rect {record["rect"]=rect(bounds)}
                    if !m.attrs.is_empty(){
                        record["attrs"]=json!(m.attrs.as_ref());
                        let mut sources=json!({});
                        for key in m.attrs.keys(){
                            if let Some(r)=doc.module_attribute(p.index,&m.name,key){
                                sources[key]=json!({"sourceStart":r.start.utf16,"sourceEnd":r.end.utf16});
                            }
                        }
                        record["attrSources"]=sources;
                    }
                    record
                }).collect());
            }

            let ids=|indices:&[usize]|json!(indices.iter().map(|&i|sheet.frames[i].id.as_ref()).collect::<Vec<_>>());
            out["paint"]=ids(&sheet.paint_order);
            out["read"]=ids(&sheet.reading_order);
            out["frames"]=Value::Array(sheet.frames.iter().enumerate().map(|(index,frame)|{
                let (outer,rotate)=frame.exchange_on(&doc.styles().page,p.trim);
                let axes=frame.exchange_content_on(&doc.styles().page,p.trim);
                let mut lines=vec![];
                let mut fields=vec![];
                for i in frame.fragments.clone(){
                    let f=&p.fragments[i];
                    // Preserve native lines at page level. Inner resource
                    // geometry has its own independent --objects trace.
                    if let Some(b)=f.exchange_resource_line(axes,p.fragment_flow_box(i).expect("fragment flow parent")){
                        lines.push(json!(["",null,null,rect(b),b.y,false]));
                        continue;
                    }
                    for l in f.lines.iter().filter(|l|!matches!(l.role,postext_engine::vdt::LineRole::Marker|postext_engine::vdt::LineRole::Initial|postext_engine::vdt::LineRole::Hanging)){
                        let range=doc.line_source(f,l).map(|r|r.utf16()).unwrap_or_default();
                        if aligned {
                            for tab in l.line.tabs() {
                                let mut field=json!({"row":lines.len(),"at":tab.at,"align":tab.align.as_str(),"x":tab.start,"end":tab.end});
                                if let Some(leader)=&tab.leader {
                                    let (kind,pattern)=match &leader.kind{
                                        postext_engine::TabLeaderKind::Rule=>("rule",""),
                                        postext_engine::TabLeaderKind::Text(s)=>("text",s.as_ref()),
                                    };
                                    field["leader"]=json!([kind,pattern,leader.start,leader.width]);
                                }
                                fields.push(field);
                            }
                        }
                        let b=l.exchange_bounds(axes);
                        lines.push(json!([doc.exchange_line_text(f,l),range.start,range.end,rect(b),b.y+l.exchange_baseline(doc.fonts()),l.line.hyphenated]));
                    }
                }
                let span=doc.exchange_frame_source(p.index,&frame.name);
                let mut value=json!({"name":frame.name.as_ref(),"id":frame.id.as_ref(),"rect":rect(outer.bounds(frame.rect)),"configPath":frame.config_path.as_ref(),
                    "rotate":rotate,"layer":frame.layer,"scale":frame.scale,"overflowPx":frame.overflow,"styleId":frame.style.as_deref(),
                    "continuedFrom":frame.continued_from.as_deref(),"continuesTo":frame.continues_to.as_deref(),
                    "sourceStart":span.map(|s|s.start.utf16),"sourceEnd":span.map(|s|s.end.utf16),"lines":lines});
                if aligned { value["fields"]=Value::Array(fields); }
                if panels && let Some(panel)=&frame.panel {
                    let one=|l:&postext_engine::PlacedLine| {
                        let b=axes.bounds(l.advance_bounds());
                        json!([l.text(),b.x,b.width,b.y+l.exchange_baseline(doc.fonts())])
                    };
                    let tab=panel.label.as_ref().and_then(|_|panel.surfaces.last()).map(|s|rect(axes.bounds(frame.exchange_surface(s.bounds))));
                    value["furniture"]=json!({"tab":tab,"label":panel.label.iter().map(one).collect::<Vec<_>>(),
                        "title":panel.title.iter().enumerate().map(|(i,l)|{let mut a=one(l);a[0]=json!(panel.exchange_title_text(i));a}).collect::<Vec<_>>()});
                }
                if !frame.marks.is_empty(){
                    // Exchange blocks retain their reservation even when the
                    // printed label rewraps. Baselines belong to the final lines.
                    let mut marks=Vec::new();
                    for mark in sheet.continuation_marks(index){
                        let area=axes.bounds(mark.bounds);
                        let step=area.height / mark.lines.len() as f64;
                        for (i,line) in frame.marks[mark.lines.clone()].iter().enumerate(){
                            let b=axes.bounds(line.advance_bounds());
                            marks.push(json!([line.text(),b.x,area.y+i as f64*step,b.width,b.y+line.exchange_baseline(doc.fonts())]));
                        }
                    }
                    value["marks"]=Value::Array(marks);
                }
                if frame.facing.is_some(){
                    let (owner,original,translation)=doc.frame_owner(p.index,&frame.name).unwrap();
                    let mut replica=vec![];
                    for f in &owner.fragments[original.fragments.clone()]{
                        for l in f.lines.iter().filter(|l|!matches!(l.role,postext_engine::vdt::LineRole::Marker|postext_engine::vdt::LineRole::Initial|postext_engine::vdt::LineRole::Hanging)){
                            let range=doc.line_source(f,l).unwrap();
                            let b=l.exchange_bounds(translation.then(axes));
                            replica.push(json!([doc.exchange_line_text(f,l),range.start.utf16,range.end.utf16,rect(b),b.y+l.exchange_baseline(doc.fonts())]));
                        }
                    }
                    value["replica"]=replica.into();
                }
                value
            }).collect());
            out
        })
        .collect::<Vec<_>>();
    if std::env::args().any(|a| a == "--contents") {
        contents::attach(doc, &mut pages);
    }
    if std::env::args().any(|a| a == "--markers") {
        lists::attach(doc, &mut pages);
    }
    let diagnostics = doc.diagnostics().iter().map(|d| d.code).collect::<Vec<_>>();
    let mut result = json!({"pages":pages,"diagnostics":diagnostics,"converged":doc.statistics().converged});
    if aligned {
        result["tabNotes"] = Value::Array(
            doc.diagnostics()
                .iter()
                .filter(|d| d.code == "tabInVerticalText")
                .filter_map(|d| d.source.map(|s| json!([s.start.utf16, s.end.utf16])))
                .collect(),
        );
    }
    if std::env::args().any(|a| a == "--initials") {
        opening::attach(doc, &mut result);
    }
    for (wire, code) in [("frameOverflow", "frame-overflow"), ("frameContinuationLimit", "frameContinuationLimit")] {
        if result["diagnostics"].as_array().unwrap().iter().any(|d| d == code) {
            result[wire] = Value::Array(
                doc.diagnostics()
                    .iter()
                    .filter(|d| d.code == code)
                    .map(|d| json!([d.page, d.source.map(|s| s.start.utf16), d.source.map(|s| s.end.utf16)]))
                    .collect(),
            );
        }
    }
    result
}
fn bench(engine: &Engine, req: &Value, rounds: usize) -> Result<Value> {
    let sample = req["markdown"].as_str().unwrap();
    let copies = (1..=20).map(|i| sample.replacen("Retos del planeta", &format!("Tema {i}"), 1)).collect::<Vec<_>>();
    let before = copies.join("\n");
    let start = copies[..9].iter().map(|c| c.len() + 1).sum::<usize>() + copies[9].find("El dinero nos deja").unwrap();
    let word = "El dinero";
    let longer = "El dinero, que tanto cuesta ganar con el trabajo de cada día,";
    let mut time = timings::Recorder::default();
    let mut first = vec![];
    let mut session = engine.session(open(req, &before)?)?;
    let mut current = session.compose()?;
    let mut work = vec![];
    let mut last = Value::Null;
    let mut query = None;
    for i in 0..rounds + 5 {
        if i == 5 {
            time = timings::Recorder::default()
        }
        let doc = time.time("open", || open(req, &before))?;
        let mut first_ms = None;
        let view = time.time("build", || {
            let clock = std::time::Instant::now();
            engine.compose_with(&doc, &CancellationToken::new(), |event| {
                if event.page.is_some() && first_ms.is_none() {
                    first_ms = Some(clock.elapsed().as_secs_f64() * 1000.0)
                }
            })
        })?;
        let (old, new) = if i % 2 == 0 { (word, longer) } else { (longer, word) };
        let edit = Edit::new(&current, 0, start..start + old.len(), new);
        let update = time.time("edit", || session.edit(edit))?;
        current = update.snapshot;
        let index = view.page_count().saturating_sub(1).min(9);
        let point = view.page(index).unwrap().content.center();
        query = Some((index, support::px(point.x), support::px(point.y)));
        time.time("hit", || view.hit_test(index, point));
        if i >= 5 {
            let stats = current.statistics();
            first.push(first_ms.unwrap());
            work.push([
                stats.parsed_blocks,
                stats.measured,
                stats.reused_paragraphs,
                stats.composed_pages,
                stats.reused_pages,
                update.damage.len(),
            ]);
        }
        if i == rounds + 4 {
            let final_view = engine.compose(current.document())?;
            assert!(current.pages().eq(final_view.pages()), "edit must equal a fresh composition");
            last = json!({"pages":view.page_count(),"bytes":before.len(),"changed":before.len()+longer.len()-word.len(),
                "lines":view.pages().map(|p|p.lines().count()).sum::<usize>(),"converged":view.statistics().converged});
        }
    }
    Ok(
        json!({"last":last,"query":query,"work":work,"first":first,"timings":time.samples,"allocations":time.requests,"bytes":time.bytes}),
    )
}
// This path measures edits independently of the cold build sample.
// Keep only one previous snapshot. Check both kinds of change against
// separate complete publications outside the timed sections.
fn textbook(req: &Value, pages: usize) -> (String, usize, usize) {
    let sample = req["markdown"].as_str().unwrap();
    let mut text = String::new();
    let mut offset = 0;
    let index = pages / 2 - 1;
    for i in 0..pages {
        let part = sample.replacen("Retos del planeta", &format!("Tema {}", i + 1), 1);
        if i > 0 {
            text.push('\n');
        }
        if i == index {
            offset = text.len() + part.find("El dinero nos deja").unwrap();
        }
        text.push_str(&part);
    }
    (text, index, offset)
}

// Time the complete pass and the actual delivery of individual pages.
// Keep a single composed page alive across the commit as a consistency check.
fn progression(engine: &Engine, req: &Value, pages: usize, rounds: usize) -> Result<Value> {
    use postext_engine::Stage;
    use std::time::Instant;
    let (text, _, _) = textbook(req, pages);
    let mut time = timings::Recorder::default();
    let mut samples = Vec::new();
    for i in 0..rounds + 5 {
        if i == 5 {
            time = timings::Recorder::default();
        }
        let doc = time.time("open", || open(req, &text))?;
        let mut session = time.time("session", || engine.session(doc))?;
        let mut parse = None;
        let mut measure = None;
        let mut paginate = None;
        let mut shown = None;
        let mut delivered = 0;
        let mut unknown_total = 0;
        let mut marks = [0.; 4];
        let current = time.time("compose", || {
            let start = Instant::now();
            let elapsed = || (start.elapsed().as_secs_f64() * 1e9).round() / 1e6;
            session.compose_with(&CancellationToken::new(), |event| {
                match event.stage {
                    Stage::Parse if event.total == Some(event.completed) => parse = Some(elapsed()),
                    Stage::Measure if measure.is_none() => measure = Some(elapsed()),
                    Stage::Paginate if paginate.is_none() => paginate = Some(elapsed()),
                    _ => (),
                }
                if let Some(page) = event.page {
                    assert_eq!(page.index, delivered);
                    assert_eq!(event.pass, 1);
                    delivered += 1;
                    if let Some(n) = event.total {
                        assert_eq!(n, pages)
                    } else {
                        unknown_total += 1;
                    }
                    for (n, at) in [1, 10.min(pages), pages / 2, pages].into_iter().enumerate() {
                        if delivered == at {
                            marks[n] = elapsed()
                        }
                    }
                    if shown.is_none() {
                        shown = Some(page.clone())
                    }
                }
            })
        })?;
        assert_eq!(current.page_count(), pages);
        assert!(current.statistics().converged);
        assert_eq!(delivered, pages);
        assert_eq!(shown.as_ref(), current.page(0));
        assert!(current.pages().all(|p| p.composed.as_ref().is_some_and(|s| s.frames.len() == 8)));
        if i >= 5 {
            samples.push(json!({"parse":parse.unwrap(),"measure":measure.unwrap(),"paginate":paginate.unwrap(),
                "first":marks[0],"tenth":marks[1],"middle":marks[2],"last":marks[3],"unbounded":unknown_total}));
        }
    }
    Ok(json!({"pages":pages,"sourceBytes":text.len(),"events":samples,"timings":time.samples,
         "allocations":time.requests,"bytes":time.bytes}))
}

fn series(engine: &Engine, req: &Value, pages: usize, rounds: usize) -> Result<Value> {
    use std::time::Instant;
    let (text, index, offset) = textbook(req, pages);
    let word = "El dinero";
    let mut rec = timings::Recorder::default();
    let doc = rec.time("open", || open(req, &text))?;
    let mut session = rec.time("session", || engine.session(doc))?;
    let mut provisional = None;
    let mut current = rec.time("compose", || {
        let start = Instant::now();
        session.compose_with(&CancellationToken::new(), |event| {
            if event.page.is_some() && provisional.is_none() {
                provisional = Some(start.elapsed().as_secs_f64() * 1000.)
            }
        })
    })?;
    assert_eq!(current.page_count(), pages);
    assert!(current.statistics().converged);
    assert!(current.pages().all(|p| p.composed.as_ref().is_some_and(|s| s.frames.len() == 8)));
    if std::env::args().any(|a| a == "--resident") {
        println!("@resident");
        std::io::Write::flush(&mut io::stdout()).unwrap();
        let mut reply = String::new();
        io::stdin().read_line(&mut reply).unwrap();
        assert_eq!(reply.trim(), "ok");
    }
    let layout = json!({"milliseconds":rec.samples,"allocations":rec.requests,"bytes":rec.bytes,"first":provisional});
    let findings = current.diagnostic_count();
    let mut cases = Vec::new();
    for (name, changed) in [
        ("local", "La moneda"),
        ("growth", "El dinero, que tanto cuesta ganar con el trabajo de cada día,"),
        (
            "reflow",
            "El dinero, que tanto cuesta ganar con el trabajo de cada día y que nos permite compartir los gastos de la casa,",
        ),
    ] {
        let mut time = timings::Recorder::default();
        let mut work = vec![];
        for i in 0..rounds + 5 {
            if i == 5 {
                time = timings::Recorder::default()
            }
            let (before, after) = if i % 2 == 0 { (word, changed) } else { (changed, word) };
            let count = |view: &Snapshot| {
                view.page(index).unwrap().frame_content("dinero").unwrap().iter().map(|f| f.lines.len()).sum::<usize>()
            };
            let previous = count(&current);
            let edit = Edit::new(&current, 0, offset..offset + before.len(), after);
            let update = time.time("edit", || session.edit(edit))?;
            assert_eq!(update.damage.len(), 1);
            assert_eq!(update.damage[0].page, index);
            current = update.snapshot;
            assert_eq!(current.diagnostic_count(), findings);
            let one = time.time("one", || current.diagnostic(findings / 2));
            let all = time.time("all", || current.diagnostics());
            assert_eq!(one.as_ref(), all.get(findings / 2));
            assert_eq!(count(&current) != previous, name == "reflow", "unexpected line count in {name}");
            let stats = current.statistics();
            if i >= 5 {
                work.push(json!([
                    format!("{:?}", update.reflow),
                    stats.parsed_blocks,
                    stats.measured,
                    stats.reused_paragraphs,
                    stats.composed_pages,
                    stats.reused_pages
                ]));
            }
            if i == 0 || i == rounds + 4 {
                let fresh = engine.compose(current.document())?;
                assert_eq!(fresh.page_count(), pages);
                assert!(current.pages().eq(fresh.pages()), "stale page after {name}");
                assert_eq!(current.diagnostics(), fresh.diagnostics());
                for at in [0, index, pages - 1] {
                    for frame in ["dinero", "gasto", "ahorro"] {
                        assert_eq!(current.frame_source(at, frame), fresh.frame_source(at, frame));
                    }
                }
            }
        }
        cases.push(json!({"case":name,"timings":time.samples["edit"],"allocations":time.requests["edit"],
                         "bytes":time.bytes["edit"],"work":work,
                         "one":time.samples["one"],"all":time.samples["all"],"allBytes":time.bytes["all"],
                         "allAllocations":time.requests["all"]}));
    }
    Ok(json!({"pages":pages,"page":index,"sourceBytes":text.len(),"initial":layout,"edits":cases,"findings":findings}))
}
fn projection_case(engine: &Engine, req: &Value, rounds: usize, jumps: bool, named_faces: bool) -> Result<Value> {
    use support::px;
    let input = open(req, req["markdown"].as_str().unwrap())?;
    let doc = engine.compose(&input)?;
    let mut time = timings::Recorder::default();
    let key = req["key"].as_str().unwrap();
    let measured = if jumps {
        matches!(key, "short" | "later" | "split" | "double" | "idml-book-flow-0")
    } else {
        matches!(key, "simple" | "running" | "idml-links-notes-0" | "idml-reference-0")
    };
    if measured {
        for i in 0..rounds + 5 {
            if i == 5 {
                time = timings::Recorder::default()
            }
            let next = time.time("compose", || engine.compose(&input))?;
            assert_eq!(doc.page_count(), next.page_count());
            if i == 0 || i == rounds + 4 {
                assert!(doc.pages().eq(next.pages()));
            }
        }
    }
    if jumps {
        let mut row =
            json!({"key":key,"layout":view(&doc),"times":time.samples,"bytes":time.bytes,"allocations":time.requests});
        if named_faces {
            row["coverage"] = named::coverage(&doc);
            if std::env::args().any(|a| a == "--readings") {
                row["readings"] = readings::observe(&doc);
            }
        }
        return Ok(row);
    }
    let mut out = notes::project(&doc);
    out.as_object_mut().unwrap().remove("columns");
    for name in ["lines", "blocks"] {
        out[name].as_array_mut().unwrap().retain(|v| v[2] != "");
    }
    out["pages"] = Value::Array(
        doc.pages()
            .map(|p| {
                let c = p.content;
                json!([p.index, p.composed.is_some(), px(c.x), px(c.y), px(c.width), px(c.height)])
            })
            .collect(),
    );
    Ok(json!({"key":key,"notes":out,"times":time.samples,"bytes":time.bytes,"allocations":time.requests}))
}

fn main() -> Result<()> {
    let named_faces = std::env::args().any(|a| a == "--named");
    let mut fonts = if named_faces { named::register(io::stdin().lock())? } else { support::fonts()? };
    // Separate diagnostic run for the very same inputs, binding every
    // requested family to a real, explicitly chosen set of font files.
    if let Some(path) = std::env::args().skip_while(|a| a != "--aliases").nth(1) {
        assert!(!named_faces, "named registrations cannot be aliased");
        let names: Vec<String> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let base = fonts.clone();
        for name in names {
            for (_, face) in base.iter().filter(|(_, f)| f.descriptor().family.as_ref() == "EB Garamond") {
                let mut descriptor = face.descriptor().clone();
                descriptor.family = name.as_str().into();
                fonts.register(descriptor, face.bytes().clone())?;
            }
        }
    }
    let mut engine = Engine::with_fonts(fonts);
    let ruby_edits = std::env::args().any(|a| a == "--reading-edits");
    if ruby_edits {
        let face: &[u8] =
            include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
        engine.register_font("Noto Serif JP", face)?;
    }
    if std::env::args().any(|a| a == "--declared-fonts") {
        engine.set_font_fallback(postext_engine::FontFallback::Declared);
    }
    if std::env::args().any(|a| a == "--until-page-limit") {
        engine.set_continuation_policy(postext_engine::ContinuationPolicy::UntilPageLimit);
    }
    let clicks = std::env::args().any(|a| a == "--line-clicks");
    let objects = std::env::args().any(|a| a == "--objects");
    let notes = std::env::args().any(|a| a == "--notes");
    let jumps = std::env::args().any(|a| a == "--jumps");
    let measure = std::env::args().any(|a| a == "--time");
    let divisions = std::env::args().any(|a| a == "--division-edits");
    let openings = std::env::args().any(|a| a == "--opening-edits");
    let heights = std::env::args().any(|a| a == "--height-edits");
    let prices = std::env::args().any(|a| a == "--price-edits");
    let count = if std::env::args().any(|a| a == "--smoke") { 2 } else { 101 };
    if let Some(number) = std::env::args().skip_while(|a| a != "--series").nth(1) {
        // Keep the long-chain workload independent of the publication ceiling.
        engine.set_continuation_policy(postext_engine::ContinuationPolicy::UntilPageLimit);
        let size = number.parse::<usize>().unwrap();
        assert!((2..=5000).contains(&size));
        let mut text = String::new();
        io::stdin().read_line(&mut text).unwrap();
        let req = serde_json::from_str(&text).unwrap();
        let rounds = if count == 2 { 3 } else { count };
        let scenario = if std::env::args().any(|a| a == "--progress") {
            progression
        } else if std::env::args().any(|a| a == "--linked") {
            linked::bench
        } else {
            series
        };
        println!("{}", scenario(&engine, &req, size, rounds)?);
        return Ok(());
    }
    for line in io::stdin().lock().lines() {
        let req: Value = serde_json::from_str(&line.unwrap()).unwrap();
        if heights {
            if matches!(
                req["key"].as_str(),
                Some("ltr-auto-167" | "ltr-below-fit" | "rtl-beside-fit" | "ltr-bottom-167")
            ) {
                println!("{}", heights::edits(&engine, &req, count)?);
            }
            continue;
        }
        if openings || prices || ruby_edits || divisions {
            if (divisions && req["key"] == "division")
                || (ruby_edits && req["key"] == "ruby")
                || (prices && req["key"] == "decimal-comma")
                || (openings
                    && matches!(req["key"].as_str(), Some("default" | "lead" | "linked-change" | "flow-default")))
            {
                println!("{}", opening::edits(&engine, &req, count)?);
            }
            continue;
        }
        if notes || jumps {
            println!("{}", projection_case(&engine, &req, count, jumps, named_faces)?);
            continue;
        }
        if measure {
            if req["key"] == "school-es" {
                println!("{}", bench(&engine, &req, count)?)
            }
            continue;
        }
        let result = open(&req, req["markdown"].as_str().unwrap()).and_then(|d| engine.compose(&d));
        if clicks {
            println!("{}", line_clicks::project(&result?, &req, count));
            continue;
        }
        if objects {
            let doc = result?;
            println!("{}", json!({"key":req["key"],"items":objects::project(&doc)}));
            continue;
        }
        let v = match result {
            Ok(doc) if named_faces => {
                let mut row = json!({"key":req["key"],"layout":view(&doc),"coverage":named::coverage(&doc)});
                if std::env::args().any(|a| a == "--readings") {
                    row["readings"] = readings::observe(&doc);
                }
                println!("{row}");
                continue;
            }
            Ok(doc) => view(&doc),
            Err(e) => json!({"error":e.to_string()}),
        };
        println!("{}", json!({"key":req["key"],"layout":v}));
    }
    Ok(())
}
