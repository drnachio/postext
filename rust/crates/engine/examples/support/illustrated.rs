//! Open original sources and project resources, lay out the unlettered
//! frame, prepare the scene and compose. Retain the old interchange
//! convention for right-page paths only at the projection boundary.
use super::{
    balloons::{point, rect},
    dialogue::Timer,
    illustrated_input, panels, scoring,
    sheet_view::{View, show},
};
use postext_engine::{
    CancellationToken, Document, PathElement, Point, Result, Typesetter,
    comics::{
        Picture, Sheet, Side, Spread,
        lettering::{Catalogue, panel::Letterer, sheet::*},
    },
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
#[cfg_attr(
    target_pointer_width = "64",
    expect(clippy::large_enum_variant, reason = "avoid charging every single-page sample for a benchmark-only box")
)]
enum Boards {
    Single(Sheet),
    Pair(Box<Spread>),
}

pub(super) fn round(n: f64, scale: f64) -> f64 {
    let y = n * scale;
    let low = y.floor();
    let value = if y - low >= 0.5 { low + 1. } else { low };
    if value == 0. { 0. } else { value / scale }
}

fn legacy(path: &[PathElement], by: Point) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let xy = |s: &mut String, p: Point| {
        let x = round(round(p.x, 100.) + by.x, 1000.);
        let y = round(round(p.y, 100.) + by.y, 1000.);
        write!(s, " {x} {y}").unwrap();
    };
    for &op in path {
        if !out.is_empty() {
            out.push(' ')
        }
        match op {
            PathElement::Move(p) => {
                out.push('M');
                xy(&mut out, p)
            }
            PathElement::Line(p) => {
                out.push('L');
                xy(&mut out, p)
            }
            PathElement::Quad(p, q) => {
                out.push('Q');
                xy(&mut out, p);
                xy(&mut out, q)
            }
            PathElement::Cubic(p, q, r) => {
                out.push('C');
                xy(&mut out, p);
                xy(&mut out, q);
                xy(&mut out, r)
            }
            PathElement::Close => out.push('Z'),
        }
    }
    out
}

fn balloon(view: LetteringView<'_>, b: PlacedBalloon<'_>, base: usize) -> Result<Value> {
    let mut v = panels::balloon(b.panel, b.index, b.balloon, base);
    v["elementId"] = view.owner(b.panel.index()).unwrap().balloon_id(b.balloon.order).into();
    if b.offset != Point::new(0., 0.) {
        v["bbox"] = rect(b.bounds());
        if let Some(t) = b.tail_tip() {
            v["tailTip"] = point(t)
        }
        if let Some(s) = &b.balloon.shape {
            v["shape"]["d"] = legacy(&s.path, b.offset).into()
        }
        let shifted = b.balloon.text.clone().translated(b.offset)?;
        let text = v["text"].as_array_mut().unwrap();
        for (t, block) in
            text.iter_mut().zip(std::iter::once(&shifted.block).chain(shifted.readings.iter().map(|r| &r.block)))
        {
            t["bbox"] = rect(block.bounds);
            if block.vertical.is_none() {
                for (line, l) in t["lines"].as_array_mut().unwrap().iter_mut().zip(&block.lines) {
                    line["baselineY"] = l.baseline.into()
                }
            }
        }
    }
    Ok(v)
}

pub(super) fn page(sheet: &Sheet, view: LetteringView<'_>, index: usize, base: usize) -> Result<Value> {
    let mut v = show(sheet, base, index, sheet.side.is_some());
    let o = v.as_object_mut().unwrap();
    o.remove("spread");
    o.remove("leaf");
    if let Some(side) = sheet.side {
        v["comic"]["spread"] = if side == Side::Left { "left" } else { "right" }.into()
    }
    v["comic"]["balloons"] = view.balloons().map(|b| balloon(view, b, base)).collect::<Result<Vec<_>>>()?.into();
    for (p, _, c) in view.conflicts() {
        let mut d = scoring::diagnostic(&c.detail, &c.item, base + p.base());
        let o = d.as_object_mut().unwrap();
        o.remove("itemId");
        o.remove("panelIndex");
        d["kind"] = "comicBalloonOverflow".into();
        d["panel"] = p.index().into();
        d["pageIndex"] = index.into();
        v["warnings"].as_array_mut().unwrap().push(d)
    }
    Ok(v)
}

pub(super) fn project(
    row: &Value,
    letterer: &mut Letterer,
    worker: &mut Typesetter,
    rec: &mut impl Timer,
) -> Result<Value> {
    let ordinal = row["ordinal"].as_u64().unwrap() as usize;
    let original_source = row["text"].as_str().unwrap();
    let chapter = Document::markdown(original_source).parse(0)?;
    let (index, script) = chapter.comics().nth(ordinal).unwrap();
    let updated = if let Some(change) = row.get("change") {
        let source = postext_engine::Source::new(original_source);
        let at = change["at"].as_u64().unwrap() as usize;
        let insert = change["insert"].as_str().unwrap();
        let splice = || {
            let byte = source.at_utf16(at)?.utf8;
            let mut s = String::with_capacity(original_source.len() + insert.len());
            s.push_str(&original_source[..byte]);
            s.push_str(insert);
            s.push_str(&original_source[byte..]);
            Document::markdown(s).parse(0)
        };
        let next = splice()?;
        let check = rec.sample("source", || {
            let parsed = splice()?;
            Ok(std::hint::black_box(parsed.comics().nth(ordinal).unwrap().1).panels.len())
        })?;
        let (block, item) = next.comics().nth(ordinal).unwrap();
        assert_eq!(block, index);
        assert_eq!(item.panels.len(), check);
        assert_eq!(next.range(block).unwrap().start, chapter.range(index).unwrap().start);
        assert_ne!(item, script);
        Some(next)
    } else {
        None
    };
    let mut view = View::new(&row["v"], &row["settings"])?;
    let page_index = view.index;
    let base = view.offset + chapter.range(index).unwrap().start.utf16;
    let mut pictures = BTreeMap::new();
    let mut notes = BTreeMap::new();
    for r in row["resources"].as_array().unwrap() {
        let picture = Picture::read(r).unwrap();
        let name = picture.id.to_string();
        notes.insert(name.clone(), ArtNotes::read(r)?);
        pictures.insert(name, picture);
    }
    let spread = script.is_spread().then(|| view.spread()).transpose()?;
    let dpi = if script.strip().is_some() { view.strip.dpi } else { view.page.dpi };
    let catalog = Catalogue::resolve(&view.settings, view.settings["locale"].as_str().unwrap(), dpi)?;
    let token = CancellationToken::new();
    let mut run = |script: &postext_engine::comics::Script,
                   fresh: bool,
                   mut record: Option<&mut Vec<Value>>|
     -> Result<(Boards, SheetText)> {
        if fresh {
            letterer.clear()
        }
        let boards = if let Some(sp) = &spread {
            Boards::Pair(Box::new(sp.layout(script, ordinal, |id| pictures.get(id).cloned())?))
        } else {
            Boards::Single(view.place(script, ordinal, &pictures)?)
        };
        let plan = match &boards {
            Boards::Single(sheet) => {
                SheetPlan::new(script, sheet, if script.strip().is_some() { &view.strip } else { &view.page }, &catalog)
            }
            Boards::Pair(pair) => SheetPlan::spread(script, pair, spread.as_ref().unwrap(), &catalog),
        };
        let text = plan.compose_with(
            worker,
            letterer,
            |id| Ok(notes.get(id).cloned().unwrap_or_default()),
            &token,
            |area, items, policy| {
                if let Some(log) = record.as_mut() {
                    log.push(illustrated_input::project(plan.sheet, script, base, area, items, policy))
                }
            },
        )?;
        Ok((boards, text))
    };
    let project = |(boards, text): &(Boards, SheetText), requests: Vec<Value>| -> Result<Value> {
        let pages = match boards {
            Boards::Single(sheet) => vec![page(sheet, text.view(sheet), page_index, base)?],
            Boards::Pair(pair) => vec![
                page(&pair.left, text.side(pair, Side::Left), page_index, base)?,
                page(&pair.right, text.side(pair, Side::Right), page_index + 1, base)?,
            ],
        };
        Ok(json!({"requests":requests,"pages":pages}))
    };
    let mut requests = vec![];
    let result = run(script, true, Some(&mut requests))?;
    if let Some(chapter) = updated {
        let next = chapter.comics().nth(ordinal).unwrap().1;
        let mut edited = vec![];
        let reference = run(next, true, Some(&mut edited))?;
        let change =
            rec.transition("edit", |measure| if measure { run(next, false, None) } else { run(script, true, None) })?;
        assert_eq!(change, reference);
        let undo = rec.transition("undo", |measure| run(if measure { script } else { next }, false, None))?;
        assert_eq!(undo, result);
        let mut out = project(&change, edited)?;
        out["original"] = project(&undo, requests)?;
        rec.sample("encode", || Ok(serde_json::to_vec(&out["pages"]).unwrap()))?;
        return Ok(out);
    }
    let fresh = rec.sample("fresh", || run(script, true, None))?;
    let cached = rec.sample("cached", || run(script, false, None))?;
    assert_eq!(result, fresh);
    assert_eq!(result, cached);
    project(&cached, requests)
}

/// Systems a host drew for the scores of a chapter.
fn engravings(rows: &Value) -> Vec<postext_engine::Engraving> {
    let text = |v: &Value| v.as_str().unwrap_or_default().into();
    let size = |v: &Value| v.as_f64().unwrap_or_default();
    let systems = |v: &Value| -> Vec<_> {
        let draw = |s: &Value| postext_engine::EngravedSystem {
            width: size(&s["width"]),
            height: size(&s["height"]),
            svg: text(&s["svg"]),
        };
        v.as_array().into_iter().flatten().map(draw).collect()
    };
    let one = |r: &Value| postext_engine::Engraving {
        format: text(&r["format"]),
        source: text(&r["source"]),
        width: size(&r["width"]),
        staff_size: size(&r["staffSize"]),
        systems: systems(&r["systems"]),
        ..Default::default()
    };
    rows.as_array().into_iter().flatten().map(one).collect()
}

// Exercise the public book path, with no precomputed geometry, host
// callbacks, parsed fences or expected page numbers in its inputs.
/// Overlaps on composed pages, as `migration/composed/overlaps.mjs` writes
/// those of 1.x.
fn overlaps(view: &postext_engine::Snapshot) -> Value {
    use postext_engine::quality::{FrameEdge, Overlap, OverlapChange as Change};
    let change = |c: &Change| match c {
        Change::Layer { path, value } => json!(["layer", path, value]),
        Change::Push { path } => json!(["exclude", path, "push"]),
        Change::Move { frame, dx, dy } => json!(["move", &**frame, dx, dy]),
        Change::MaxHeight { path, value } => json!(["maxHeight", path, value]),
        Change::ContinueNextPage { path } => json!(["continueNextPage", path, "next-page"]),
        Change::MinHeight { path, value, frame } => json!(["minHeight", path, value, &**frame]),
    };
    let row = |n: postext_engine::quality::OverlapNotice| {
        let detail = match &n.overlap {
            Overlap::Covered { by, area, text, picture, .. } => json!([&**by, area, text, picture.as_deref()]),
            Overlap::Outside { past, excess, sides } => {
                let (past, target) = match past {
                    FrameEdge::Trim => ("trim", None),
                    FrameEdge::Bleed => ("bleed", None),
                    FrameEdge::Frame(name) => ("frame", Some(&**name)),
                    FrameEdge::Group(name) => ("group", Some(&**name)),
                };
                json!([past, target, excess, sides])
            }
            Overlap::Decoration { element, element_path, words, text, area } => {
                json!([&**element, element_path, area, words, text])
            }
            Overlap::Elements { element, other, area, direction, distance, .. } => {
                json!([&**element, &**other, area, direction, distance])
            }
        };
        json!([n.code(), n.page, n.frame.as_deref(), detail, n.changes.iter().map(change).collect::<Vec<_>>()])
    };
    view.overlap_notices().into_iter().map(row).collect()
}

pub(super) fn book(row: &Value, faces: &Typesetter, rec: &mut impl Timer, drawing: bool) -> Result<Value> {
    use postext_engine::{
        CONFIG_VERSION, Chapter, Engine, OpenOptions, Snapshot,
        vdt::{BlankReason, DecorationSource},
    };
    let text = row["markdown"].as_str().unwrap();
    let locale = row["config"]["locale"].as_str().unwrap_or("en");
    // More chapters of the same book, for the edits of one among others.
    let more = row["chapters"].as_array().map_or(&[][..], Vec::as_slice).iter().filter_map(Value::as_str);
    let texts: Vec<_> = std::iter::once(text).chain(more).collect();
    let files: Vec<_> =
        (0..texts.len()).map(|i| if i == 0 { "sample.md".to_owned() } else { format!("sample-{i}.md") }).collect();
    let list: Vec<_> = files.iter().map(|f| json!({"file":f,"title":"Sample"})).collect();
    let manifest = json!({"id":"comic","name":"Comic","version":2,"locale":locale,
        "configVersion":CONFIG_VERSION,"chapters":list,
        "config":row["config"],"resources":row["resources"]});
    let chapters = files.iter().zip(texts).map(|(f, t)| Chapter::new(f.as_str(), "Sample", t)).collect();
    let doc = OpenOptions::default()
        .from_parts(manifest, chapters, Default::default())?
        .with_engravings(engravings(&row["engravings"]));
    let engine = Engine::with_fonts(faces.fonts().clone());
    if row["scoreRequests"] == true {
        let snapshot = engine.compose(&doc)?;
        let requests = snapshot.score_requests().into_iter().map(|r| {
            json!({"format":r.format.as_ref(),"source":r.source.as_ref(),"width":r.width,"staffSize":r.staff_size,
                "musicFont":r.music_font.as_ref(),"textFont":r.text_font.as_ref(),"spacing":r.spacing,"barNumbers":r.bar_numbers.as_ref()})
        });
        return Ok(json!(requests.collect::<Vec<_>>()));
    }
    if let Some(count) = row["inspectEdits"].as_u64() {
        return super::letters::probe(&engine, doc, count as usize);
    }
    if let Some(count) = row["timeTitles"].as_u64() {
        return super::letters::titles(&engine, doc, count as usize);
    }
    if row["inspectOverlaps"] == true {
        return Ok(overlaps(&engine.compose(&doc)?));
    }
    if row["inspectStatementCaret"] == true {
        return super::mixed::statement_caret(row, &engine, &doc, rec);
    }
    if let Some(edit) = row.get("inspectGrowth") {
        let project = if edit["order"] == true {
            super::float_growth::ordered
        } else if edit["cited"] == true {
            super::float_growth::cited
        } else if edit["ordinary"] == true {
            super::float_growth::project::<true>
        } else {
            super::float_growth::project::<false>
        };
        return super::float_growth::measure(&engine, doc, edit, rec, project);
    }
    if let Some(edit) = row.get("inspectMixed") {
        if row["inspectShares"] == true {
            return match super::float_growth::measure(&engine, doc, edit, rec, super::mixed::side_shares) {
                Err(postext_engine::Error::Configuration(message))
                    if message == "page margins, columns and gutter leave no usable frame" =>
                {
                    Ok(json!({"error":message}))
                }
                result => result,
            };
        }
        if row["inspectModes"] == true {
            return super::float_growth::measure(&engine, doc, edit, rec, super::mixed::note_modes);
        }
        if row["inspectTailbands"] == true {
            return super::float_growth::measure(&engine, doc, edit, rec, super::mixed::closing_insets);
        }
        if row["inspectNotes"] == true {
            return super::float_growth::measure(&engine, doc, edit, rec, super::mixed::note_positions);
        }
        if edit["inspectContent"] == true {
            return super::float_growth::measure(&engine, doc, edit, rec, super::mixed::quality);
        }
        if row["inspectInsets"] == true {
            return super::float_growth::measure(&engine, doc, edit, rec, super::mixed::insets);
        }
        if row["inspectClosing"] == true {
            return super::float_growth::measure(&engine, doc, edit, rec, super::mixed::closing);
        }
        if row["inspectEmphasis"] == true {
            return super::float_growth::measure(&engine, doc, edit, rec, super::mixed::emphasis);
        }
        if row["inspectStatements"] == true {
            return super::float_growth::measure(&engine, doc, edit, rec, super::mixed::statements);
        }
        if row["inspectCallouts"] == true {
            return super::float_growth::measure(&engine, doc, edit, rec, super::mixed::callouts);
        }
        if row["inspectChapters"] == true {
            return super::float_growth::measure(&engine, doc, edit, rec, super::mixed::chapters);
        }
        let project =
            if row["includeChildren"] == true { super::mixed::project::<true> } else { super::mixed::project::<false> };
        return super::float_growth::measure(&engine, doc, edit, rec, project);
    }
    let mut session = engine.session(doc)?;
    if drawing {
        return super::comic_drawing::project(session.compose()?, rec);
    }
    let strips = text.lines().any(|line| line.starts_with(":::strip"));
    let project = |snapshot: &Snapshot| -> Result<Value> {
        if strips {
            return super::comic_strip::project(snapshot, row["inspectColumns"] == true);
        }
        let mut pages = Vec::new();
        for p in snapshot.pages() {
            let header = p.running.iter().any(|e| matches!(e.source, DecorationSource::Header(_)));
            let footer = p.running.iter().any(|e| matches!(e.source, DecorationSource::Footer(_)));
            let mut out = json!({"index":p.index,"label":p.label.as_ref(),"number":p.number,
                "width":p.bounds.width,"height":p.bounds.height,"content":rect(p.content),
                "parity":p.blank_reason==Some(BlankReason::Parity),"header":header,"footer":footer,"columns":p.columns.len()});
            if let Some(c) = p.comic() {
                let base = snapshot.page_source(p.index).unwrap().start.utf16;
                if c.spread().is_some() {
                    let opposite = snapshot.page(p.facing_page().unwrap()).unwrap().comic().unwrap();
                    assert!(std::ptr::eq(c.spread().unwrap(), opposite.spread().unwrap()));
                }
                out["comic"] = page(c.sheet(), c.lettering(), p.index, base)?["comic"].take();
            }
            pages.push(out);
        }
        let binding = if snapshot.styles().page.right_binding { "right" } else { "left" };
        Ok(json!({"binding":binding,"pages":pages}))
    };
    let before = project(&session.compose()?)?;
    rec.sample("compose", || Ok(std::hint::black_box(session.compose()?).page_count()))?;
    let result = project(&session.compose()?)?;
    assert_eq!(before, result);
    Ok(result)
}
