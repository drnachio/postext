//! Collect ordinary text and heading slots independently of composed frames.
//! All positions are in the logical 1.x exchange frame and source offsets
//! refer to UTF-16 code units within the original Markdown chapter.
use postext_engine::{
    Color, Fragment, Point, Rect, Snapshot, Transform,
    vdt::{BoxPaint, GeneratedKind, HeadingContent, HeadingElement, LineRole, Object, Page, Role},
};
use serde_json::{Value, json};

fn rect(r: Rect) -> Value {
    json!({"x":r.x,"y":r.y,"width":r.width,"height":r.height})
}

fn works(f: &Fragment, gathered: bool) -> bool {
    use GeneratedKind::{BibliographyEntry, BibliographyHeading, CitationNote, Contents, Exercise, Glossary, Index};
    f.generated.as_ref().is_some_and(|g| match g.kind {
        BibliographyEntry(_) | BibliographyHeading | Exercise(_) | Contents(_) | Index(_) | Glossary(_) => true,
        CitationNote(_) => gathered,
        _ => false,
    })
}

/// The frames of the text panels of the comics of a page, on its axes.
fn panel_frames(p: &Page) -> impl Iterator<Item = (&postext_engine::ComposedFrame, Transform)> {
    p.fragments.iter().filter_map(|f| f.comic()).flat_map(|comic| {
        let by = comic.strip().map_or(Point::ZERO, |s| s.offset);
        comic.panel_text().into_iter().flat_map(move |t| t.frames.iter().map(move |f| (f, Transform::translation(by))))
    })
}

/// True for the Markdown of a text panel of a comic.
fn in_panel(page: &Page, f: &Fragment) -> bool {
    f.floating
        && page.fragments.iter().enumerate().any(|(i, comic)| {
            let count = comic.comic().and_then(|c| c.panel_text()).map_or(0, |t| t.fragments.len());
            page.fragments[i + 1..i + 1 + count].iter().any(|own| std::ptr::eq(own, f))
        })
}

/// True within a box that floats, in a band or beside the text.
fn outside(page: &Page, f: &Fragment) -> bool {
    if in_panel(page, f) {
        return true;
    }
    let mut parent = f.parent;
    while let Some(i) = parent {
        let frame = &page.fragments[i];
        if frame.floating && frame.callout.is_some() {
            return true;
        }
        parent = frame.parent;
    }
    false
}

pub fn project<const INCLUDE_CHILDREN: bool>(snapshot: &Snapshot) -> Value {
    let mut pages = vec![];
    let mut columns = vec![];
    let mut heads = vec![];
    let mut body = vec![];
    let mut slots: Vec<Value> = vec![];
    // Text of the boxes that stand outside the flow of the columns.
    let mut beside: Vec<Value> = vec![];
    // Notes gathered after the text of a chapter are part of the flow.
    let gathered = snapshot.styles().settings["footnotes"]["placement"] == "chapterEnd";
    for p in snapshot.pages() {
        let page = p.index;
        let axes = p.flow_axes(&snapshot.styles().page);
        pages.push(json!([page, p.label.as_ref(), p.composed.is_some()]));
        if p.composed.is_some() {
            continue;
        }
        // Boxes are read in the order of the page, not of its columns.
        let mut apart = std::collections::BTreeMap::new();
        for c in p.columns.iter() {
            let column = c.index;
            columns.push(json!([page, column, rect(axes.bounds(c.flow_bounds)), c.used]));
            for &index in c.fragments.iter() {
                let f = &p.fragments[index];
                let kind = match f.role {
                    Role::Paragraph => "paragraph",
                    Role::Heading(_) => "heading",
                    Role::ListItem(_) => "listItem",
                    // The mark of a contents row makes it a list item.
                    _ if f.contents_entry().is_some_and(|e| e.level > 0 && !e.number.is_empty()) => "listItem",
                    // 1.x lists the entries of a bibliography as paragraphs.
                    _ if works(f, gathered) => "paragraph",
                    Role::Note(_) if gathered => "paragraph",
                    _ => continue,
                };
                if !INCLUDE_CHILDREN && f.parent.is_some() {
                    continue;
                }
                let band = p.heading_band(index);
                if let Some(band) = band {
                    let at = postext_engine::vdt::Location { page, fragment: index };
                    let mut marks = band
                        .elements
                        .iter()
                        .enumerate()
                        .map(|(i, m)| {
                            let mut lines = vec![];
                            let kind = match &m.content {
                                HeadingContent::Text { lines: range, .. } => {
                                    for l in &f.lines[range.clone()] {
                                        lines.push(json!([
                                            l.text(),
                                            // 1.x keeps the logical offset and the
                                            // alphabetic baseline of vertical text.
                                            if axes.0[0] < 0. { -l.line.alignment } else { l.line.alignment },
                                            if l.line.writing.vertical() && !p.writing.vertical() {
                                                // Turned on its own: measured from the
                                                // right edge of its box.
                                                m.bounds.right() - l.bounds.right() + l.exchange_baseline(snapshot.fonts())
                                            } else if l.line.writing.vertical() {
                                                axes.bounds(l.bounds).y + l.exchange_baseline(snapshot.fonts())
                                            } else {
                                                l.baseline()
                                            },
                                            if l.line.space_ratio.is_some() { l.line.advance } else { l.line.natural }
                                        ]));
                                    }
                                    "text"
                                }
                                HeadingContent::Rule(_) => "rule",
                                HeadingContent::Box(_) => "box",
                                HeadingContent::Image(_) => "image",
                                _ => unreachable!(),
                            };
                            let mut mark = json!({"kind":kind,"id":m.id.as_ref(),"frame":rect(axes.bounds(m.bounds)),
                            "source":snapshot.heading_element_source(at,i).map(|r|[r.start.utf16,r.end.utf16]),
                            "ink":m.ink.as_deref().or(matches!(kind, "text" | "rule").then_some("#000000")),"lines":lines});
                            if let Some(href) = &m.href {
                                mark["href"] = json!(href.as_ref())
                            }
                            if let HeadingContent::Image(image) = &m.content {
                                mark["file"] = json!(image.file.as_deref());
                                mark["alt"] = json!((!image.alt.is_empty()).then_some(image.alt.as_ref()));
                                mark["crop"] = json!(image.crop.map(rect));
                            }
                            mark
                        })
                        .collect::<Vec<_>>();
                    // An initial is read before its text; 1.x lists it after.
                    for i in 1..marks.len() {
                        if marks[i - 1]["id"].as_str().and_then(|id| id.strip_suffix("-dropcap"))
                            == marks[i]["id"].as_str()
                        {
                            marks.swap(i - 1, i);
                        }
                    }
                    let Role::Heading(level) = f.role else { unreachable!() };
                    let span = snapshot.source(f.block).map(|s| [s.start.utf16, s.end.utf16]);
                    slots.push(json!({"page":page,"column":column,"level":level,"style":band.style.as_deref(),
                        "owner":band.opener,"advanced":band.advanced,"source":span,"frame":rect(axes.bounds(band.bounds)),"marks":marks}));
                }
                let lines = if f.hidden { &f.title_lines } else { band.map_or(&f.lines, |band| &band.ordinary) };
                let rows = lines
                    .iter()
                    .filter(|l| l.role == LineRole::Body || l.role != LineRole::Marker && works(f, gathered))
                    .map(|l| {
                        let mut r = l.exchange_bounds(axes);
                        // The text of a strip stands on the axes of its picture. The scale of
                        // a frame is a field of its own in 1.x.
                        if in_panel(p, f) && f.transform.factor() == 1. {
                            let still = l.exchange_bounds(Transform::IDENTITY);
                            let (to, from) = (axes.bounds(f.transform.bounds(still)), axes.bounds(still));
                            r = r.translate(Point::new(to.x - from.x, to.y - from.y));
                        }
                        let source = snapshot.exchange_line_source(f, l).map(|s| [s.start.utf16, s.end.utf16]);
                        json!({"text":snapshot.exchange_line_text(f,l),"source":source,"frame":rect(r),
                        "baseline":r.y+l.exchange_baseline(snapshot.fonts()),"hyphen":l.line.hyphenated})
                    });
                if outside(p, f) {
                    if !f.hidden {
                        apart.insert(index, rows.map(|r| json!([page, kind, r])).collect::<Vec<_>>());
                    }
                } else if let Role::Heading(level) = f.role {
                    let span = snapshot.source(f.block).map(|s| [s.start.utf16, s.end.utf16]);
                    heads.push(json!({"page":page,"column":column,"level":level,"hidden":f.hidden||band.is_some_and(|b|b.opener),
                        "source":span,"frame":rect(axes.bounds(f.bounds)),"lines":rows.collect::<Vec<_>>()}));
                } else if !f.hidden {
                    body.extend(rows.map(|r| json!([page, column, kind, r])));
                }
            }
        }
        beside.extend(apart.into_values().flatten());
    }
    let warnings = snapshot
        .diagnostics()
        .iter()
        .map(|d| {
            if INCLUDE_CHILDREN {
                json!([d.code, d.source.map(|r| r.start.utf16), d.source.map(|r| r.end.utf16)])
            } else {
                json!(d.code)
            }
        })
        .collect::<Vec<_>>();
    let mut out = json!({"pages":pages,"columns":columns,"heads":heads,"body":body,"slots":slots,"warnings":warnings});
    if !beside.is_empty() {
        out["beside"] = beside.into();
    }
    out
}

/// Whole chapters of the real books: the text inside boxes and column
/// groups too, with the notices reduced to the codes that 1.x lists.
pub fn chapters(snapshot: &Snapshot) -> Value {
    let mut result = project::<true>(snapshot);
    result["warnings"] = json!(snapshot.diagnostics().iter().map(|d| d.code).collect::<Vec<_>>());
    result["drawn"] = json!(drawn(snapshot));
    let design: Vec<_> = snapshot.pages().flat_map(designed).collect();
    if !design.is_empty() {
        result["design"] = json!(design);
    }
    let surfaces: Vec<_> = snapshot.pages().flat_map(|p| painted(p, p.flow_axes(&snapshot.styles().page))).collect();
    if !surfaces.is_empty() {
        result["surfaces"] = json!(surfaces);
    }
    let labels: Vec<_> = snapshot.pages().flat_map(lettered).collect();
    if !labels.is_empty() {
        result["labels"] = json!(labels);
    }
    result
}

/// The words on the pictures, on the sheet: the lines of each label, what it
/// stands on, the outline of its letters and its leader.
fn lettered(p: &Page) -> Vec<Value> {
    let mut rows = vec![];
    for f in p.fragments.iter().filter(|f| !f.hidden) {
        let Some(Object::Image(image)) = f.object.as_deref() else { continue };
        let Some(labels) = &image.labels else { continue };
        let origin = image.bounds.origin();
        let mut put = |index: usize, x: f64, row: Vec<Value>| {
            let start = vec![json!(p.index), json!(&*image.id), json!(index)];
            let key = format!("{} {index} {}", image.id, x.round());
            rows.push((key, Value::Array(start.into_iter().chain(row).collect())));
        };
        for label in labels.undrawn.iter() {
            put(label.index, 0., vec![Value::Null]);
        }
        for label in labels.items.iter() {
            let to = label.placement(origin).then(f.transform);
            let area = |r: Rect| {
                let r = to.bounds(r);
                [r.x, r.y, r.width, r.height]
            };
            let lines: Vec<_> = label
                .lines
                .iter()
                .map(|l| {
                    let [x, y, w, h] = area(l.bounds);
                    json!([l.text(), x, y, w, h])
                })
                .collect();
            let first = lines[0][1].as_f64().unwrap();
            // A half of a spread has the labels of the other half off its sheet.
            if label.lines.iter().all(|l| {
                let [x, _, w, _] = area(l.bounds);
                x >= p.bounds.width || x + w <= 0.
            }) {
                continue;
            }
            let plate = label.plate.as_ref().map(|(r, paint)| {
                let line = paint.line();
                let [x, y, w, h] = area(*r);
                let ink = line.and_then(|l| hex(l.0));
                json!([hex(paint.fill), ink, line.map_or(0., |l| l.1), paint.radius, x, y, w, h])
            });
            let halo = label.halo.map(|(ink, width)| json!([hex(ink), width]));
            let map = Transform::translation(origin).then(f.transform);
            let leader: Vec<_> = label.leader.iter().map(|s| vector(s, map)).collect();
            put(
                label.index,
                first,
                vec![json!(label.scale), json!(label.overflow), json!(lines), json!(plate), json!(halo), json!(leader)],
            );
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.into_iter().map(|r| r.1).collect()
}

fn graded(paint: &BoxPaint) -> bool {
    paint.shapes.iter().any(|s| matches!(s.fill, Some(postext_engine::Ink::Gradient(_))))
}

/// The surface of every box, as the 1.x projection lists them.
fn painted(p: &Page, axes: Transform) -> Vec<Value> {
    let mut rows: Vec<(String, Vec<Value>)> = vec![];
    let mut put = |owner: &str, look: String, r: [f64; 4], more: Vec<f64>| {
        let places = [r[1], r[0], r[3], r[2]].map(|v| ((v * 4. + 0.5).floor() + 1e6).to_string());
        let mut row = vec![json!(p.index), json!(owner), json!(look)];
        row.extend(r.into_iter().chain(more).map(|v| json!(v)));
        rows.push((format!("{owner} {} {look}", places.join(" ")), row));
    };
    let mut draw = |owner: &str, r: Rect, paint: &BoxPaint, stripe: bool, axes: Transform| {
        let inks = |line: Option<(Color, f64)>| {
            [hex(paint.fill), line.and_then(|(c, _)| hex(c))].map(Option::unwrap_or_default).join(" ")
        };
        let [a, b, ..] = axes.0;
        let grown = a.hypot(b);
        if stripe && !paint.shapes.is_empty() {
            let r = axes.bounds(r);
            return put(owner, format!("{} cut", inks(None)), [r.x, r.y, r.width, r.height], vec![]);
        }
        // A rounded rectangle can have shapes for what a line cannot paint.
        let drawn = !paint.uniform() || graded(paint);
        for s in paint.shapes.iter().filter(|_| drawn) {
            let row = vector(s, axes);
            let numbers: Vec<_> = row.as_array().unwrap().iter().filter_map(Value::as_f64).collect();
            let more = numbers[4..].iter().copied().chain([extent(&s.path) * grown * grown]).collect();
            put(owner, row[0].as_str().unwrap().into(), [numbers[0], numbers[1], numbers[2], numbers[3]], more);
        }
        let line = paint.line();
        if (paint.shapes.is_empty() || !drawn) && r.width > 0. && r.height > 0. && inks(line) != " " {
            let r = axes.bounds(r);
            put(
                owner,
                inks(line),
                [r.x, r.y, r.width, r.height],
                [line.map_or(0., |(_, w)| w), paint.radius].map(|v| v * grown).into(),
            );
        }
    };
    for e in p.running.iter() {
        if let Some(panel) = &e.panel {
            draw("sheet", e.bounds, panel, false, Transform::IDENTITY);
        }
    }
    let mut elements = |owner: &str, list: &[HeadingElement]| {
        // A drawn icon is a picture there.
        for e in list.iter().filter(|e| !matches!(&*e.id, "icon" | "marker" | "label-icon")) {
            match &e.content {
                HeadingContent::Box(panel) => draw(owner, e.bounds, panel, false, axes),
                HeadingContent::Text { panel: Some(panel), .. } => draw(owner, e.bounds, panel, false, axes),
                _ => (),
            }
        }
    };
    for (i, f) in p.fragments.iter().enumerate() {
        // 1.x lists the titles of the columns alone.
        if let Some(band) = p.heading_band(i).filter(|_| p.composed.is_none()) {
            elements("heading", &band.elements);
        }
        if let Some(art) = f.callout.as_ref().and_then(|c| c.art.as_deref()) {
            elements("box", &art.elements);
        }
    }
    for c in p.fragments.iter().filter_map(|f| f.callout.as_deref()) {
        draw("box", c.backing, &c.paint, false, axes);
        if let Some((r, paint)) = &c.stripe {
            draw("box", *r, paint, true, axes);
        }
        if let Some(tab) = &c.label
            && let Some(paint) = &tab.paint
        {
            draw("box", tab.bounds, paint, false, axes);
        }
    }
    let sheets = p.composed.iter().flat_map(|sheet| sheet.frames.iter()).map(|f| (f, Transform::IDENTITY));
    for (f, by) in sheets.chain(panel_frames(p)) {
        // 1.x keeps the sizes that a fitted frame has before its scale.
        let axes = by.then(axes);
        let axes = axes.then(Transform::scale_about(axes.bounds(f.rect).origin(), 1. / f.scale));
        // The lists of 1.x have no lines, here or beside the tab of a box.
        for (i, s) in f.panel.iter().flat_map(|p| p.surfaces.iter()).filter(|s| !s.rule).enumerate() {
            let stripe = i > 0 && s.paint.radius == 0. && !graded(&s.paint);
            draw("box", s.bounds, &s.paint, stripe, axes);
        }
    }
    for c in p.fragments.iter().filter_map(|f| f.callout.as_deref()) {
        for (r, color) in c.highlights.iter() {
            let r = axes.bounds(*r);
            put("box", format!("{} ", hex(*color).unwrap_or_default()), [r.x, r.y, r.width, r.height], vec![0., 0.]);
        }
    }
    let frames = p.composed.iter().flat_map(|sheet| sheet.frames.iter());
    let tabs = p.fragments.iter().filter_map(|f| Some(&f.callout.as_deref()?.label.as_ref()?.line));
    for l in tabs.chain(frames.filter_map(|f| f.panel.as_ref()?.label.as_ref())) {
        let b = axes.bounds(l.advance_bounds());
        let baseline = axes.bounds(l.bounds).y + l.line.alphabetic_baseline();
        put("tab", l.text().to_string(), [b.x, baseline, b.width, 0.], vec![]);
    }
    for art in p.fragments.iter().filter_map(|f| f.callout.as_deref()?.art.as_deref()) {
        for e in art.elements.iter() {
            let r = axes.bounds(e.bounds);
            let r = [r.x, r.y, r.width, r.height];
            let drawn = matches!(&*e.id, "icon" | "marker" | "label-icon");
            match &e.content {
                // 1.x stretches an upright picture that is not square in
                // vertical text.
                HeadingContent::Image(_) if axes.0[0] == 0. && (r[2] - r[3]).abs() >= 0.01 => (),
                HeadingContent::Image(img) => {
                    let tint = img.tint.and_then(hex).unwrap_or_default();
                    put("icon", format!("{} {tint}", img.file.as_deref().unwrap_or_default()), r, vec![]);
                }
                HeadingContent::Box(paint) if drawn => {
                    let line = paint.line();
                    let (color, line) = line.unwrap_or((paint.fill, r[3] / 2.));
                    put("icon", format!("shape {}", hex(color).unwrap_or_default()), r, vec![line]);
                }
                HeadingContent::Text { lines, .. } if &*e.id == "label-icon" => {
                    for l in &art.lines[lines.clone()] {
                        let b = axes.bounds(l.advance_bounds());
                        let run = &l.line.runs[0];
                        let ink = hex(run.color).unwrap_or_default();
                        let look = format!("{} {ink} {} {}", l.line.text, run.weight, run.size.round());
                        put(
                            "icon",
                            look,
                            [b.x, axes.bounds(l.bounds).y + l.line.alphabetic_baseline(), b.width, 0.],
                            vec![],
                        );
                    }
                }
                _ => (),
            }
        }
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.into_iter().map(|(_, row)| Value::Array(row)).collect()
}

/// The area inside a path, with eight straight pieces for a curve.
fn extent(path: &[postext_engine::PathElement]) -> f64 {
    use postext_engine::PathElement::*;
    let (mut area, mut from, mut first) = (0., Point::ZERO, Point::ZERO);
    let mut to = |from: &mut Point, q: Point| {
        area += (from.x * q.y - q.x * from.y) / 2.;
        *from = q;
    };
    for e in path {
        match *e {
            Move(p) => (from, first) = (p, p),
            Line(p) => to(&mut from, p),
            Cubic(p, q, end) => {
                let a = from;
                for i in 1..=8 {
                    let t = f64::from(i) / 8.;
                    let u = 1. - t;
                    let at = |a: f64, p: f64, q: f64, b: f64| {
                        u * u * u * a + 3. * u * u * t * p + 3. * u * t * t * q + t * t * t * b
                    };
                    to(&mut from, Point::new(at(a.x, p.x, q.x, end.x), at(a.y, p.y, q.y, end.y)));
                }
            }
            _ => to(&mut from, first),
        }
    }
    area.abs()
}

fn stock(p: &postext_engine::Paper) -> String {
    let name = |v: &Option<std::sync::Arc<str>>| v.as_deref().unwrap_or_default().to_owned();
    let number = |v: Option<f64>| v.map(|n| n.to_string()).unwrap_or_default();
    let shade = p.shade.map(|c| format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)).unwrap_or_default();
    let through = p.show_through.map(|b| b.to_string()).unwrap_or_default();
    let parts = [name(&p.stock), name(&p.finish), name(&p.texture), number(p.texture_strength), number(p.grammage)];
    [parts.join("|"), number(p.bulk), shade, through].join("|")
}

fn hex(c: postext_engine::Color) -> Option<String> {
    let postext_engine::Color { r, g, b, a } = c;
    match a {
        0 => None,
        255 => Some(format!("#{r:02x}{g:02x}{b:02x}")),
        _ => Some(format!("#{r:02x}{g:02x}{b:02x}{a:02x}")),
    }
}

/// What the running heads, the feet and the page template draw, in the order
/// in which it is painted.
fn designed(p: &Page) -> Vec<Value> {
    use postext_engine::vdt::{Decoration, DecorationSource, RunningKind};
    let mut rows = vec![];
    for (i, e) in p.running.iter().enumerate() {
        // The box of a text belongs to its text.
        let next = p.running.get(i + 1).filter(|n| n.source == e.source && n.kind == RunningKind::Text);
        if e.kind == RunningKind::Box && next.is_some_and(|n| n.ordinal == e.ordinal && n.owner == e.owner) {
            continue;
        }
        let (slot, id) = match &e.source {
            DecorationSource::Header(id) => ("header", id),
            DecorationSource::Footer(id) => ("footer", id),
            DecorationSource::Template { id, over: false } => ("template", id),
            DecorationSource::Template { id, over: true } => ("template over", id),
            _ => continue,
        };
        let mut lines = vec![];
        let mut ink = e.panel.as_ref().and_then(|p| hex(p.fill));
        for d in &p.decorations[e.decorations.clone()] {
            match d {
                Decoration::Text(l) => {
                    ink = hex(l.line.base_color);
                    lines.push(line(l));
                }
                Decoration::Fill(_, color) if e.panel.is_none() => ink = hex(*color),
                Decoration::Image(image) => ink = image.file.as_deref().map(str::to_owned),
                Decoration::Drawing(shapes) => {
                    let single = shapes.first().filter(|_| shapes.len() == 1);
                    ink = single.and_then(|s| {
                        let fill = s.fill.as_ref().map(postext_engine::Ink::color);
                        hex(postext_engine::Color { a: 255, ..s.pen.as_ref().map(|p| p.color).or(fill)? })
                    });
                    lines.extend(shapes.iter().map(|s| vector(s, Transform::IDENTITY)));
                }
                _ => (),
            }
        }
        let kind = match e.kind {
            RunningKind::Text => "text",
            RunningKind::Image => "image",
            RunningKind::Box => "box",
            RunningKind::Drawing => "path",
            _ => "rule",
        };
        let mut row = vec![json!(p.index), json!(slot), json!(kind), json!(id.as_deref()), json!(rect(e.bounds))];
        row.extend([json!(ink), json!(lines)]);
        row.extend(e.effect.as_deref().map(mixed));
        for d in &p.decorations[e.decorations.clone()] {
            if let Decoration::Image(image) = d
                && let Some(slices) = &image.slices
            {
                let at = image.bounds.origin();
                let piece = |i: &postext_engine::vdt::Image| json!([rect(i.bounds.translate(at)), i.crop.map(rect)]);
                row.push(slices.pieces.iter().map(piece).collect());
            }
        }
        rows.push(Value::Array(row));
    }
    rows.sort_by_key(|row| row[1].as_str().is_some_and(|s| s.starts_with("template")));
    // What the dies do to the leaf.
    let mut leaf = |kind: &str, id: Option<&str>, path: &[postext_engine::PathElement], more: Value| {
        let [x, y, width, height] = hull(path);
        rows.push(json!([p.index, "leaf", kind, id, rect(Rect::new(x, y, width, height)), null, more]));
    };
    if let Some(cut) = &p.die_cut {
        cut.holes.iter().for_each(|h| leaf("hole", Some(&h.die), &h.path, json!([h.clearance])));
        if let Some(outline) = &cut.outline {
            leaf("outline", None, outline, json!([]));
        }
    }
    for plate in p.plates.iter() {
        let kind = if plate.relief == postext_engine::vdt::Relief::Emboss { "emboss" } else { "deboss" };
        leaf(kind, Some(&plate.source), &plate.path, json!([]));
    }
    rows
}

/// The inks of a path: its fill, the ends of its gradient and its line.
fn vector(s: &postext_engine::Shape, axes: Transform) -> Value {
    use postext_engine::{GradientLine, Ink};
    let clear = |v: Option<u8>| f64::from(v.unwrap_or(255)) / 255.;
    let solid = |c: postext_engine::Color| hex(postext_engine::Color { a: 255, ..c }).unwrap();
    let (inks, ends, fill) = match &s.fill {
        None => (String::new(), vec![], None),
        Some(Ink::Gradient(g)) => {
            let stops: Vec<_> = g.stops.iter().map(|t| format!("{} {:.3}", solid(t.color), t.offset)).collect();
            let at = |p: Point| axes.apply(p);
            let ends = match g.line {
                GradientLine::Linear(a, b) => {
                    let (a, b) = (at(a), at(b));
                    vec![a.x, a.y, b.x, b.y]
                }
                GradientLine::Radial { center: c, focal: f, radius } => {
                    let (c, f) = (at(c), at(f));
                    vec![c.x, c.y, f.x, f.y, radius]
                }
                _ => vec![],
            };
            (stops.join(","), ends, g.alpha())
        }
        Some(ink) => (solid(ink.color()), vec![], Some(ink.color().a)),
    };
    let look = format!("{:.2} {:.2} {:.2}", clear(fill), clear(s.pen.as_ref().map(|p| p.color.a)), s.opacity);
    let mut row = vec![json!(format!("{inks} {} {} {look}", rule(s.winding), s.blend.css().unwrap()))];
    let [x, y, w, h] = hull(&s.path);
    let area = axes.bounds(Rect::new(x, y, w, h));
    row.extend([area.x, area.y, area.width, area.height].into_iter().chain(ends).map(|v| json!(v)));
    if let Some(pen) = s.pen.as_ref().filter(|p| p.width > 0.) {
        let cap = if pen.dash.is_empty() { "line".into() } else { format!("{:?}", pen.cap).to_lowercase() };
        row.extend([json!(solid(pen.color)), json!(pen.width), json!(cap)]);
    }
    Value::Array(row)
}

fn rule(winding: postext_engine::Winding) -> &'static str {
    if winding == postext_engine::Winding::EvenOdd { "evenodd" } else { "nonzero" }
}

fn hull(path: &[postext_engine::PathElement]) -> [f64; 4] {
    use postext_engine::{PathElement::*, Rect};
    let points = path.iter().flat_map(|e| match e {
        Move(p) | Line(p) => vec![*p],
        Quad(a, p) => vec![*a, *p],
        Cubic(a, b, p) => vec![*a, *b, *p],
        _ => vec![],
    });
    let r = points.map(|p| Rect::new(p.x, p.y, 0., 0.)).reduce(Rect::union).unwrap_or_default();
    [r.x, r.y, r.width, r.height]
}

/// How an element is mixed with the page.
fn mixed(e: &postext_engine::Effect) -> Value {
    use postext_engine::GradientLine;
    let mask =
        e.mask.as_ref().map_or("", |g| if matches!(g.line, GradientLine::Linear(..)) { "linear" } else { "radial" });
    let mut row = vec![json!(format!("{:.2} {} {} {mask}", e.opacity, e.blend.css().unwrap(), e.turn))];
    row.extend(e.clip.iter().flat_map(|(path, _)| hull(path)).map(|v| json!(v)));
    Value::Array(row)
}

fn line(l: &postext_engine::PlacedLine) -> Value {
    let width = if l.line.space_ratio.is_some() { l.line.advance } else { l.line.natural };
    if l.line.writing.vertical() {
        let baseline = l.bounds.right() - l.line.alphabetic_baseline();
        return json!([l.text(), baseline, l.origin().y, width]);
    }
    json!([l.text(), l.origin().x, l.baseline(), width])
}

/// Where everything that is not running text stands, by page and position:
/// pictures and tables with their captions, boxes and their drawings, comic
/// panels and balloons, formulas, scores, code and the notes at the foot.
fn drawn(snapshot: &Snapshot) -> Vec<Value> {
    let gathered = snapshot.styles().settings["footnotes"]["placement"] == "chapterEnd";
    let style = &snapshot.styles().settings["links"]["style"]["underline"];
    let links = matches!(style.as_str(), Some("solid" | "dotted" | "dashed"));
    let mut rows = vec![];
    for p in snapshot.pages() {
        if let Some(cut) = &p.die_cut {
            for h in cut.holes.iter() {
                rows.push((p.index, "hole", h.bounds, format!("{} {:.2}", h.die, h.clearance)));
            }
            if let Some(r) = cut.outline_bounds() {
                rows.push((p.index, "leaf", r, String::new()));
            }
        }
        if let Some(paper) = &p.paper {
            rows.push((p.index, "paper", p.bounds, stock(paper)));
        }
        if p.composed.is_some() {
            continue;
        }
        let axes = p.flow_axes(&snapshot.styles().page);
        let mut put = |kind, r, text: String| rows.push((p.index, kind, r, text));
        for (f, by) in panel_frames(p) {
            let r = axes.bounds(by.bounds(f.rect));
            let room = |v: f64| v / f.scale;
            put("box", Rect::new(r.x, r.y, room(r.width), room(r.height)), String::new());
        }
        for f in p.fragments.iter().filter(|f| !f.hidden) {
            for l in f.lines.iter() {
                let line = &l.line;
                let bands = line.highlights().iter().map(|m| ("band", m));
                for (kind, mark) in bands.chain(line.marks().iter().map(|m| ("mark", m))) {
                    put(kind, axes.bounds(f.transform.bounds(mark.bounds.translate(l.origin()))), String::new());
                }
                if links {
                    for u in line.link_underlines() {
                        let r = Rect::new(u.start, u.y - u.thickness / 2., u.length, u.thickness);
                        put("link", axes.bounds(f.transform.bounds(r.translate(l.origin()))), String::new());
                    }
                }
            }
            if let Some(comic) = f.comic() {
                for panel in &comic.sheet().panels {
                    put("panel", panel.bounds, String::new());
                }
                for (b, _) in comic.balloons() {
                    put("balloon", b.balloon.bounds.translate(b.offset), String::new());
                }
                continue;
            }
            let turned = |r| axes.bounds(f.transform.bounds(r));
            let lines = match f.role {
                _ if f.callout.is_some() => {
                    put("box", axes.bounds(f.bounds), String::new());
                    for l in f.callout.iter().flat_map(|c| c.onward.iter()) {
                        let r = Rect { y: l.baseline(), height: 0., ..l.advance_bounds() };
                        put("onward", axes.bounds(f.transform.bounds(r)), l.text().into());
                    }
                    continue;
                }
                Role::Formula => {
                    put("formula", axes.bounds(f.bounds), String::new());
                    continue;
                }
                Role::Figure | Role::Table | Role::Diagram | Role::Score => {
                    let (kind, r) = match f.object.as_deref() {
                        Some(Object::Table(table)) if table.answer.is_some() => ("box", f.bounds),
                        Some(Object::Table(table)) => ("table", table.bounds),
                        Some(Object::Image(image)) => ("picture", image.bounds),
                        // 1.x draws the figure of an exercise as a box.
                        Some(Object::Vector { .. }) if f.role == Role::Figure => ("box", f.bounds),
                        Some(Object::Vector { bounds, .. }) if f.role == Role::Score => ("score", *bounds),
                        Some(Object::Vector { bounds, .. }) => ("picture", *bounds),
                        _ => ("score", f.bounds),
                    };
                    put(kind, turned(r), String::new());
                    if let (Some(Object::Table(table)), "table") = (f.object.as_deref(), kind) {
                        if let Some(frame) = &table.frame {
                            let radii = frame.radii.map(|v| v.to_string()).join(" ");
                            put("round", turned(r), radii);
                        }
                        for cell in table.cells.iter() {
                            let text: Vec<_> = f.lines[cell.lines.clone()]
                                .iter()
                                .map(|l| snapshot.exchange_line_text(f, l).to_string())
                                .collect();
                            put("cell", turned(cell.bounds), text.join("\n"));
                        }
                    }
                    "caption"
                }
                Role::Code => "code",
                Role::Quote => "blockquote",
                Role::Note(_) if !gathered => "note",
                _ => continue,
            };
            for l in f.lines.iter() {
                if lines != "caption" && l.role != LineRole::Marker
                    || matches!(l.role, LineRole::Caption | LineRole::ResourceNote)
                {
                    let r = if lines == "caption" {
                        let mut r = l.bounds.translate(Point::new(l.line.alignment, 0.));
                        // 1.x gives a justified line of a legend its measure.
                        if l.line.space_ratio.is_some() {
                            r.width = l.line.advance;
                        }
                        turned(r)
                    } else {
                        l.exchange_bounds(axes)
                    };
                    put(lines, r, snapshot.exchange_line_text(f, l).to_string());
                }
            }
        }
    }
    let order = |r: &Rect| (r.y.round() as i64, r.x.round() as i64);
    rows.sort_by(|a, b| (a.0, a.1, order(&a.2)).cmp(&(b.0, b.1, order(&b.2))));
    rows.into_iter().map(|(page, kind, r, text)| json!([page, kind, rect(r), text])).collect()
}
