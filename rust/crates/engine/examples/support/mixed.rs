//! Collect ordinary text and heading slots independently of composed frames.
//! All positions are in the logical 1.x exchange frame and source offsets
//! refer to UTF-16 code units within the original Markdown chapter.
use super::balloons::rect;
use postext_engine::{
    Snapshot,
    vdt::{HeadingContent, LineRole, Role},
};
use serde_json::{Value, json};

pub(super) fn project<const INCLUDE_CHILDREN: bool>(snapshot: &Snapshot) -> Value {
    let mut pages = vec![];
    let mut columns = vec![];
    let mut heads = vec![];
    let mut body = vec![];
    let mut slots: Vec<Value> = vec![];
    for p in snapshot.pages() {
        let page = p.index;
        let axes = snapshot.styles().page.page_to_flow(p.trim);
        pages.push(json!([page, p.label.as_ref(), p.composed.is_some()]));
        if p.composed.is_some() {
            continue;
        }
        for c in p.columns.iter() {
            let column = c.index;
            columns.push(json!([page, column, rect(axes.bounds(c.flow_bounds)), c.used]));
            for &index in c.fragments.iter() {
                let f = &p.fragments[index];
                let kind = match f.role {
                    Role::Paragraph => "paragraph",
                    Role::Heading(_) => "heading",
                    Role::ListItem(_) => "listItem",
                    _ => continue,
                };
                if !INCLUDE_CHILDREN && f.parent.is_some() {
                    continue;
                }
                let band = p.heading_band(index);
                if let Some(band) = band {
                    let at = postext_engine::vdt::Location { page, fragment: index };
                    let marks = band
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
                                            l.line.alignment,
                                            if l.line.writing.vertical() {
                                                axes.bounds(l.bounds).y + l.line.baseline
                                            } else {
                                                l.baseline()
                                            },
                                            l.line.natural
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
                            "ink":m.ink.as_deref(),"lines":lines});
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
                    let Role::Heading(level) = f.role else { unreachable!() };
                    let span = snapshot.source(f.block).map(|s| [s.start.utf16, s.end.utf16]);
                    slots.push(json!({"page":page,"column":column,"level":level,"style":band.style.as_deref(),
                        "owner":band.opener,"advanced":band.advanced,"source":span,"frame":rect(axes.bounds(band.bounds)),"marks":marks}));
                }
                let lines = band.map_or(f.lines.as_ref(), |band| band.ordinary.as_ref());
                let rows = lines.iter().filter(|l| l.role == LineRole::Body).map(|l| {
                    let r = l.exchange_bounds(axes);
                    let source = snapshot.exchange_line_source(f, l).map(|s| [s.start.utf16, s.end.utf16]);
                    json!({"text":snapshot.exchange_line_text(f,l),"source":source,"frame":rect(r),
                        "baseline":r.y+l.exchange_baseline(snapshot.fonts()),"hyphen":l.line.hyphenated})
                });
                if let Role::Heading(level) = f.role {
                    let span = snapshot.source(f.block).map(|s| [s.start.utf16, s.end.utf16]);
                    heads.push(json!({"page":page,"column":column,"level":level,"hidden":f.hidden||band.is_some_and(|b|b.opener),
                        "source":span,"frame":rect(axes.bounds(f.bounds)),"lines":rows.collect::<Vec<_>>()}));
                } else if !f.hidden {
                    body.extend(rows.map(|r| json!([page, column, kind, r])));
                }
            }
        }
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
    json!({"pages":pages,"columns":columns,"heads":heads,"body":body,"slots":slots,"warnings":warnings})
}

// The same projection as callout-pages.mjs. Use only the placed
// portion, so any repeated header or displaced tab remains visible.
pub(super) fn callouts(snapshot: &Snapshot) -> Value {
    let mut pages = Vec::new();
    let mut boxes = Vec::new();
    for p in snapshot.pages() {
        pages.push(p.label.as_ref());
        for f in p.fragments.iter() {
            let Some(frame) = &f.callout else { continue };
            let mut title = Vec::new();
            if !frame.header.is_empty() {
                // The exchange owns an entire declared field, even when
                // the displayed title wraps or carries a generated counter.
                let source = snapshot.callout_source(f, LineRole::CalloutTitle).map(|s| [s.start.utf16, s.end.utf16]);
                let lines: Vec<_> = frame
                    .header
                    .iter()
                    .map(|l| json!([snapshot.exchange_line_text(f, l), l.origin().x, l.baseline(), l.line.natural]))
                    .collect();
                title.push(json!({"source":source,"lines":lines}));
            }
            let mut labels = vec![];
            let mut rules = vec![];
            if let Some(tab) = &frame.label {
                let l = &tab.line;
                // 1.x exports no tab address. The direct Rust accessor
                // retains it and is tested independently.
                labels.push(json!({"lines":[[l.line.text.as_ref(), l.origin().x, l.baseline(),l.line.natural]],
                    "source":null,"frame":rect(tab.bounds)}));
                if let Some((r, _)) = tab.rule {
                    rules.push(rect(r));
                }
            }
            rules.extend(frame.column_rules().map(|(r, _)| rect(*r)));
            boxes.push(json!({"page":p.index,"frame":rect(f.bounds),"title":title,"labels":labels,"rules":rules}));
        }
    }
    json!({"pages":pages,"boxes":boxes})
}

fn ordinary(snapshot: &Snapshot, f: &postext_engine::Fragment) -> bool {
    !f.hidden && matches!(snapshot.interchange_kind(f), "paragraph" | "listItem" | "blockquote" | "heading")
}

// Preserve each placed child and its exchange address. The statement
// probe distinguishes an inserted paragraph from an inset heading.
pub(super) fn statements(snapshot: &Snapshot) -> Value {
    let mut result = callouts(snapshot);
    let mut rows = Vec::new();
    for page in snapshot.pages() {
        let axes = snapshot.styles().page.page_to_flow(page.trim);
        for f in page.fragments.iter() {
            let kind = snapshot.interchange_kind(f);
            if !ordinary(snapshot, f) {
                continue;
            }
            let lines = f
                .lines
                .iter()
                .filter(|l| matches!(l.role, LineRole::Body | LineRole::Generated))
                .map(|l| {
                    let r = l.exchange_bounds(axes);
                    let source = snapshot.exchange_line_source(f, l).map(|s| [s.start.utf16, s.end.utf16]);
                    json!({"text":snapshot.exchange_line_text(f,l),"frame":rect(r),
                           "baseline":r.y+l.exchange_baseline(snapshot.fonts()),"source":source})
                })
                .collect::<Vec<_>>();
            let marker = f.lines.iter().find(|l| l.role == LineRole::Marker).map(|l| l.text());
            rows.push(json!({"page":page.index,"column":f.column,"index":snapshot.interchange_index(f),
                       "kind":kind,"generated":f.generated.is_some(),"marker":marker,"lines":lines}));
        }
    }
    result["rows"] = json!(rows);
    result["warnings"] = json!(snapshot.diagnostics().iter().map(|d| d.code).collect::<Vec<_>>());
    result
}

// Resolve each run through the actual font library. Reading-order
// scalars isolate face changes from reordering and run coalescing.
pub(super) fn emphasis(snapshot: &Snapshot) -> Value {
    let mut result = statements(snapshot);
    let mut lines = Vec::new();
    for page in snapshot.pages() {
        let axes = snapshot.styles().page.page_to_flow(page.trim);
        for f in page.fragments.iter() {
            if f.hidden || !matches!(snapshot.interchange_kind(f), "paragraph" | "listItem" | "blockquote" | "heading")
            {
                continue;
            }
            for line in f.lines.iter().filter(|l| matches!(l.role, LineRole::Body | LineRole::Generated)) {
                let mut runs = line.line.runs.iter().collect::<Vec<_>>();
                runs.sort_by_key(|r| r.text.start);
                let mut faces = Vec::new();
                let mut selected = Vec::new();
                for run in runs {
                    let d = snapshot.fonts().get(run.font).unwrap().descriptor();
                    let c = run.color;
                    let rgb = format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b);
                    for ch in line.text()[run.text.clone()].chars().filter(|c| !c.is_whitespace()) {
                        faces.push(json!([ch, d.family.as_ref(), run.weight, run.italic, run.size, rgb]));
                        selected.push(json!([d.weight, d.italic]));
                    }
                }
                let flow = line.exchange_bounds(axes);
                let rules = line
                    .line
                    .overlines()
                    .map(|r| {
                        let c = r.color;
                        // The reference stores a logical offset from the line box.
                        let bounds = axes.bounds(r.bounds(&line.line).translate(line.origin()));
                        json!([
                            bounds.x - flow.x,
                            r.offset,
                            r.length,
                            r.thickness,
                            format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
                        ])
                    })
                    .collect::<Vec<_>>();
                let mut detail = json!({"faces":faces,"selected":selected,"rules":rules});
                if axes.0[0] < 0. {
                    detail["widths"] = json!([line.line.natural, line.bounds.width, flow.width]);
                }
                lines.push(detail);
            }
        }
    }
    result["lines"] = Value::Array(lines);
    result
}

pub(super) fn closing(snapshot: &Snapshot) -> Value {
    let mut result = statements(snapshot);
    let mut tips = Vec::new();
    for page in snapshot.pages() {
        let axes = snapshot.styles().page.page_to_flow(page.trim);
        for f in page.fragments.iter() {
            if f.hidden || !matches!(snapshot.interchange_kind(f), "paragraph" | "listItem" | "blockquote" | "heading")
            {
                continue;
            }
            for l in f.lines.iter().filter(|l| matches!(l.role, LineRole::Body | LineRole::Generated)) {
                let text = l.text();
                let token = text.split_whitespace().next_back().unwrap_or("");
                if !matches!(token, "x" | "end" | "here" | "س" | "\u{fffc}" | "□" | "∎") {
                    tips.push(Value::Null);
                    continue;
                }
                let start = text.strip_suffix(token).unwrap().encode_utf16().count() as u32;
                let glyphs = l.line.glyphs.iter().filter(|g| g.cluster >= start);
                let mut pen = f64::INFINITY;
                let mut width = 0.;
                for glyph in glyphs {
                    pen = pen.min(glyph.pen);
                    width += glyph.advance;
                }
                let tip = l.line.runs.iter().find(|r| r.text.end == text.len()).unwrap();
                assert!(pen.is_finite());
                let x = axes.bounds(postext_engine::Rect::new(l.origin().x + pen, l.origin().y, width, 0.)).x;
                tips.push(json!([token, x, width, tip.italic]));
            }
        }
    }
    result["tips"] = Value::Array(tips);
    result
}

// Resolve the marker on this layout, never at positions imported from
// the other backend. Only source offsets are supplied by the fixture.
pub(super) fn statement_caret(
    row: &Value,
    engine: &postext_engine::Engine,
    doc: &postext_engine::Document,
    rec: &mut impl super::dialogue::Timer,
) -> postext_engine::Result<Value> {
    use postext_engine::{Affinity, Point, Position, Selection, Target};
    let position = |name: &str| {
        let n = row[name].as_u64().unwrap() as usize;
        Position::new(0, doc.chapter(0).unwrap().source.at_utf16(n).unwrap().utf8)
    };
    let (a, b) = (position("start"), position("end"));
    rec.sample("compose", || Ok(engine.compose(doc)?.page_count()))?;
    let snapshot = engine.compose(doc)?;
    let page = snapshot.pages().next().unwrap();
    let axes = snapshot.styles().page.page_to_flow(page.trim);
    let (f, last) = page.lines().find(|(_, l)| l.role == LineRole::Body && l.text().ends_with('x')).unwrap();
    let lines = f.lines.iter().filter(|l| l.role == LineRole::Body).collect::<Vec<_>>();
    let print = lines
        .iter()
        .map(|l| {
            let r = l.exchange_bounds(axes);
            json!([l.text(), rect(r), r.y + l.exchange_baseline(snapshot.fonts())])
        })
        .collect::<Vec<_>>();
    let g = last.line.glyphs.last().unwrap();
    let points = [0.1, 0.4, 0.6, 0.9].map(|r| {
        f.transform.apply(Point::new(last.origin().x + g.pen + r * g.advance, last.advance_bounds().center().y))
    });
    let hit = rec.sample("hit", || Ok(snapshot.caret_at(0, points[0])))?;
    let offsets = points.map(|p| snapshot.caret_at(0, p).map(|c| c.offset.utf16));
    let targets = points.map(|p| {
        snapshot.hit_test(0, p).and_then(|h| match h.target {
            Target::Text(c) => Some(c.offset.utf16),
            _ => None,
        })
    });
    assert_eq!(hit.map(|c| c.offset.utf16), offsets[0]);
    let caret = rec.sample("caret", || Ok(snapshot.caret(b, Affinity::Upstream)))?;
    let selection = Selection::new(a, b);
    let boxes = rec.sample("selection", || snapshot.highlights(&[selection]))?;
    let range = |l: &postext_engine::vdt::PlacedLine| snapshot.exchange_line_source(f, l).unwrap();
    let before = if last.text() == "x" && lines.len() > 1 { lines[lines.len() - 2] } else { last };
    let boundary = [range(before).end.utf16, range(last).start.utf16, range(last).end.utf16];
    let rects = boxes.iter().map(|h| rect(h.bounds)).collect::<Vec<_>>();
    Ok(json!({"print":print,"boundary":boundary,"offsets":offsets,"targets":targets,
        "caret":caret.map(|c|[c.start.x,c.start.y]),"rects":rects}))
}

// Preserve resource bounds and their expanded index alongside the
// surrounding rows and the frame used by each continuation.
pub(super) fn insets(snapshot: &Snapshot) -> Value {
    let mut result = statements(snapshot);
    let mut objects = vec![];
    for page in snapshot.pages() {
        let axes = snapshot.styles().page.page_to_flow(page.trim);
        for f in page.fragments.iter() {
            if !f.hidden && snapshot.interchange_kind(f) == "resource" {
                objects.push(json!([page.index, f.column, snapshot.interchange_index(f), rect(axes.bounds(f.bounds))]));
            }
        }
    }
    result["objects"] = Value::Array(objects);
    result
}

// The content stream is separate from composition diagnostics. Keep
// both the allocation and the physical border of a running table.
pub(super) fn quality(snapshot: &Snapshot) -> Value {
    use postext_engine::{quality::ContentChange, vdt::Object};
    let mut result = insets(snapshot);
    let mut content = vec![];
    for notice in snapshot.column_notices() {
        use postext_engine::quality::ColumnConcern;
        let mut item = json!({"kind":notice.concern.code(), "sourceStart":notice.source.start.utf16,
            "sourceEnd":notice.source.end.utf16});
        if let Some(page) = notice.page {
            item["pageIndex"] = page.into();
        }
        match notice.concern {
            ColumnConcern::UnknownFlow { value } => item["value"] = value.as_ref().into(),
            ColumnConcern::TooNarrow { columns, width_px } => {
                item["columns"] = columns.into();
                item["widthPx"] = width_px.into();
            }
            _ => panic!("missing column notice projection"),
        }
        content.push(item);
    }
    for notice in snapshot.content_notices() {
        let mut item = json!({"resourceId":notice.resource.as_ref(), "sourceStart":notice.source.start.utf16,
            "sourceEnd":notice.source.end.utf16,"pageIndex":notice.page});
        match notice.change {
            ContentChange::PipeTable | ContentChange::Image => {
                item["kind"] = "gfmConverted".into();
                item["construct"] = if notice.change == ContentChange::PipeTable { "table" } else { "image" }.into();
            }
            ContentChange::EmptyCaption { label } => {
                item["kind"] = "emptyCaption".into();
                item["label"] = label.into();
            }
        }
        content.push(item);
    }
    let mut tables = vec![];
    for p in snapshot.pages() {
        let axes = snapshot.styles().page.page_to_flow(p.trim);
        for f in p.fragments.iter().filter(|f| !f.hidden) {
            if let Some(Object::Table(t)) = f.object.as_deref() {
                tables.push(json!([
                    p.index,
                    f.column,
                    snapshot.interchange_index(f),
                    rect(axes.bounds(f.transform.bounds(t.bounds)))
                ]));
            }
        }
    }
    let mut placement = Vec::new();
    for (i, d) in snapshot.diagnostics().iter().enumerate() {
        assert_eq!(snapshot.diagnostic(i).as_ref(), Some(d));
        let mut item = json!({"kind":d.code,"pageIndex":d.page,
            "sourceStart":d.source.map(|s|s.start.utf16),"sourceEnd":d.source.map(|s|s.end.utf16)});
        if d.code == "raggedLine" {
            let at = snapshot.diagnostic_line(i).unwrap();
            let line = snapshot.line(at).unwrap();
            item["ratio"] = line.line.ragged_space_ratio.unwrap().into();
            item["text"] = line.text().into();
            content.push(item);
        } else {
            if let Some(extra) = snapshot.diagnostic_callout(i) {
                item["columnIndex"] = extra.column.into();
                item["overflowPx"] = extra.overflow_px.into();
            }
            placement.push(item);
        }
    }
    assert_eq!(snapshot.diagnostic_count(), snapshot.diagnostics().len());
    result["placement"] = Value::Array(placement);
    result["content"] = Value::Array(content);
    result["tables"] = Value::Array(tables);
    result
}

// A trailing cut changes both the available frame and the spent depth.
// Keep the two contracts independent of the visible text positions.
pub(super) fn closing_insets(snapshot: &Snapshot) -> Value {
    let mut result = note_positions(snapshot);
    let mut columns = Vec::new();
    for page in snapshot.pages() {
        let axes = snapshot.styles().page.page_to_flow(page.trim);
        for c in page.columns.iter() {
            columns.push(json!([page.index, c.index, rect(axes.bounds(c.flow_bounds)), c.used]));
        }
    }
    result["columns"] = Value::Array(columns);
    result
}

// Preserve the original column probe. For the independent note probe
// classify each projected paragraph just once by its native role, then
// inspect note floats and their occupied areas as well as the body.
pub(super) fn note_positions(snapshot: &Snapshot) -> Value {
    use postext_engine::Inline;
    let mut result = quality(snapshot);
    // 1.x exposes configuration warnings separately from layout
    // findings. Check the code here and the typed payload in note_modes.
    if let Some(issue) = snapshot.styles().footnote_placement_issue() {
        let codes = result["warnings"].as_array_mut().unwrap();
        assert_eq!(codes.iter().filter(|c| *c == issue.kind).count(), 1);
        codes.retain(|c| c != issue.kind);
        let placement = result["placement"].as_array_mut().unwrap();
        placement.retain(|v| v["kind"] != issue.kind || !v["pageIndex"].is_null());
    }
    let mut projected = std::mem::take(result["rows"].as_array_mut().unwrap()).into_iter();
    let mut body = Vec::new();
    let mut notes = Vec::new();
    let mut areas = Vec::new();
    let mut citers = std::collections::BTreeMap::new();
    let mut boxes = result["boxes"].as_array_mut().unwrap().iter_mut();
    for page in snapshot.pages() {
        let axes = snapshot.styles().page.page_to_flow(page.trim);
        for f in page.fragments.iter() {
            if let Some(frame) = &f.callout {
                // In this set the frames are plain, with no tab, rule or
                // title. Like the body rows they use logical exchange axes.
                assert!(frame.header.is_empty() && frame.label.is_none() && frame.column_rules().next().is_none());
                boxes.next().unwrap()["frame"] = rect(axes.bounds(f.bounds));
            }
            if !ordinary(snapshot, f) {
                continue;
            }
            let mut row = projected.next().unwrap();
            let index = snapshot.interchange_index(f);
            assert_eq!(row["index"], index);
            if let Role::Note(id) = &f.role {
                let lines = row["lines"].take();
                notes.push(json!({"page":page.index, "column":f.column, "id":id.as_ref(),
                    "index":index, "frame":rect(axes.bounds(f.bounds)), "lines":lines}));
            } else {
                if let Some(b) = snapshot.block(f.block) {
                    for s in b.text.spans.iter() {
                        if let Inline::Footnote(key) = &s.role {
                            citers.entry(key.as_ref()).or_insert(index);
                        }
                    }
                }
                body.push(row);
            }
        }
        for area in page.note_areas.iter() {
            let ids = page.fragments[area.fragments.clone()]
                .iter()
                .map(|f| {
                    let Role::Note(id) = &f.role else { panic!("non-note in note area") };
                    id.as_ref()
                })
                .collect::<Vec<_>>();
            areas.push(json!([page.index, area.column, rect(axes.bounds(area.bounds)), ids]));
        }
    }
    assert!(projected.next().is_none() && boxes.next().is_none());
    result["rows"] = Value::Array(body);
    result["citers"] = json!(citers);
    result["notes"] = Value::Array(notes);
    result["areas"] = Value::Array(areas);
    result
}

pub(super) fn note_modes(snapshot: &Snapshot) -> Value {
    let mut result = note_positions(snapshot);
    let notes = &snapshot.styles().settings["footnotes"];
    result["resolved"] = json!([notes["placement"], notes["numbering"]]);
    result["configWarnings"] = Value::Array(
        snapshot
            .styles()
            .footnote_placement_issue()
            .into_iter()
            .map(|x| json!({"kind":x.kind,"path":x.path,"value":x.value,"used":x.used}))
            .collect(),
    );
    result
}

// Configuration-only boundaries. The previous native reader rejected
// shares that the clients clamp. Record that error separately.
pub(super) fn side_shares(snapshot: &Snapshot) -> Value {
    let mut frames = vec![];
    let mut columns = vec![];
    for page in snapshot.pages() {
        let axes = snapshot.styles().page.page_to_flow(page.trim);
        for c in page.columns.iter() {
            frames.push(json!([page.index, c.index, rect(axes.bounds(c.flow_bounds)), c.used]));
            columns.push(json!([
                c.index,
                if c.spanning {
                    "span"
                } else if c.reserved_for_floats {
                    "side"
                } else {
                    "text"
                }
            ]));
        }
    }
    let messages: Vec<_> = snapshot
        .diagnostics()
        .iter()
        .filter(|d| d.code == "sideColumnPercentClamped")
        .map(|d| (d.code, &d.message))
        .collect();
    let issues: Vec<_> = snapshot
        .styles()
        .side_column_issues()
        .iter()
        .map(|x| json!({"kind":x.kind,"path":x.path,"value":x.value,"used":x.used}))
        .collect();
    let indexed: Vec<_> = (0..snapshot.diagnostic_count()).filter_map(|i| snapshot.diagnostic_side_column(i)).collect();
    assert_eq!(indexed.len(), issues.len());
    for (a, b) in indexed.iter().zip(snapshot.styles().side_column_issues()) {
        assert!(std::ptr::eq(*a, b));
    }
    json!({"frames":frames,"columns":columns,"issues":issues,"messages":messages})
}
