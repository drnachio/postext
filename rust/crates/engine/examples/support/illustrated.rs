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
#[expect(clippy::large_enum_variant, reason = "avoid charging every single-page sample for a benchmark-only box")]
enum Boards {
    Single(Sheet),
    Pair(Box<Spread>),
}

fn round(n: f64, scale: f64) -> f64 {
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

fn page(sheet: &Sheet, view: LetteringView<'_>, index: usize, base: usize) -> Result<Value> {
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
    let doc = Document::markdown(row["text"].as_str().unwrap());
    let chapter = doc.parse(0)?;
    let (index, script) = chapter.comics().nth(ordinal).unwrap();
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
    let mut run = |fresh: bool, mut record: Option<&mut Vec<Value>>| -> Result<(Boards, SheetText)> {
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
    let mut requests = vec![];
    let result = run(true, Some(&mut requests))?;
    let fresh = rec.sample("fresh", || run(true, None))?;
    let cached = rec.sample("cached", || run(false, None))?;
    assert_eq!(result, fresh);
    assert_eq!(result, cached);
    let (boards, text) = cached;
    let pages = match &boards {
        Boards::Single(sheet) => vec![page(sheet, text.view(sheet), page_index, base)?],
        Boards::Pair(pair) => vec![
            page(&pair.left, text.side(pair, Side::Left), page_index, base)?,
            page(&pair.right, text.side(pair, Side::Right), page_index + 1, base)?,
        ],
    };
    Ok(json!({"requests":requests,"pages":pages}))
}
