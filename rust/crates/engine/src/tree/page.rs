use super::{Record, Sheet, block, comic, composed, figures, marks, rect, slot};
use crate::tree::value::{Value, json};
use crate::{
    FontId, Snapshot, WritingMode,
    style::PageBreak,
    vdt::{BlankReason, ComposedFrame, Fragment, Page, PageRole, PlateArea, Role},
};
use std::{collections::BTreeMap, sync::Arc};

/// The editor looks up a block's enclosing boxes by their exported child IDs.
/// Link after merging fragments, numbering blocks and making facing copies.
/// A split frame owns only the descendants printed in this part.
pub(super) fn link_boxes(blocks: &mut [Value]) {
    let mut open: Vec<(u64, usize)> = Vec::new();
    for at in 0..blocks.len() {
        let (before, tail) = blocks.split_at_mut(at);
        let block = &mut tail[0];
        let root = block["containerId"].as_u64();
        let frame = block["callout"].is_object();
        if root.is_none() && !frame {
            open.clear();
            continue;
        }
        let path = block["calloutPath"].as_array().map(Vec::as_slice).unwrap_or_default();
        // A box names itself last. A paragraph names only its ancestors.
        let keys = root.into_iter().chain(path.iter().filter_map(Value::as_u64));
        let parents = path.len() + usize::from(!frame);
        let shared = open.iter().zip(keys).take(parents).take_while(|((outer, _), id)| outer == id).count();
        open.truncate(shared);
        for &(_, parent) in &open {
            if let Some(ids) = before[parent]["callout"]["childIds"].as_array_mut() {
                ids.push(block["id"].clone());
            }
        }
        if frame {
            if let Some(key) = path.last().and_then(Value::as_u64).or(root) {
                open.push((key, at));
            }
            // Text panels, exercise fields and full-width embeds have no
            // separate body unless the author supplied a frame design.
            if block["callout"]["innerRect"].is_null() {
                let area = &block["bbox"];
                let body = json!({"x":0,"y":0,"width":&area["width"],"height":&area["height"]});
                block["callout"]["innerRect"] = body;
            }
            let data = &mut block["callout"];
            if data["span"].is_null() {
                data["span"] = "column".into();
            }
            if data["placement"].is_null() {
                data["placement"] = "here".into();
            }
            data["childIds"] = Value::Array(Vec::new());
        }
    }
}

pub(super) fn write(book: &Snapshot, page: &Page, names: &block::Names) -> Value {
    let style = &book.styles().page;
    let looks = names.looks(book, page);
    let sheet = Sheet { book, page, axes: page.flow_axes(style), frame: None, looks: &looks };
    let axes = sheet.axes;
    let mut out = Record::default();
    out.set("index", page.index).set("width", page.bounds.width).set("height", page.bounds.height);
    out.some("id", page.stable_id()).flag("explicitPageLabel", page.has_explicit_label());
    out.set("contentArea", rect(axes.bounds(page.content)));
    let composed = page.composed.as_deref().map(|c| composed::write(sheet, c, names));
    let (mut floats, columns) = match composed {
        Some((record, blocks)) => {
            out.set("composed", record);
            (blocks, vec![])
        }
        None => block::flow(sheet, names),
    };
    link_boxes(&mut floats);
    let bands = page.columns.iter().any(|c| c.band > 0 || c.spanning);
    let opener = page.heading_bands.iter().any(|b| b.opener);
    let columns: Vec<_> = page
        .columns
        .iter()
        .zip(columns)
        .map(|(c, mut blocks)| {
            link_boxes(&mut blocks);
            let bounds = axes.bounds(c.flow_bounds);
            let mut out = Record::default();
            out.set("index", c.index).set("bbox", rect(bounds)).set("blocks", blocks);
            out.set("availableHeight", bounds.height - c.used).set("baselineOffset", 0);
            if opener && !c.spanning {
                out.some("headFloatFoot", crate::layout::gutters::head(page, c, axes).float_foot);
            }
            if !c.exclusions.is_empty() {
                let exclusions = c
                    .exclusions
                    .iter()
                    .map(|ex| {
                        let owner = &page.fragments[ex.fragment];
                        let placed = sheet.place(owner.transform.bounds(owner.bounds));
                        let x = if ex.end { bounds.right() - ex.width } else { bounds.x };
                        let mut area = Record::default();
                        area.set("ownerId", block::Names::fragment(sheet, ex.fragment))
                            .set("side", if ex.end { "right" } else { "left" })
                            .set("gap", ex.gap)
                            .set("x", x)
                            .set("y", placed.y)
                            .set("width", ex.width)
                            .set("height", placed.height);
                        if let Some(shape) = &ex.contour {
                            let spans = shape.spans.iter().map(|r| json!({
                            "y": placed.y+r.y,"height":r.height,"left":bounds.x+r.x,"right":bounds.x+r.right()
                        })).collect::<Vec<_>>();
                            let mut contour = Record::default();
                            contour.set("spans", spans).set("margin", shape.margin).some("quantum", shape.quantum);
                            area.set("contour", contour);
                        }
                        Value::from(area)
                    })
                    .collect::<Vec<_>>();
                out.set("exclusions", exclusions);
            }
            if c.reserved_for_floats || c.spanning {
                out.set("kind", if c.spanning { "span" } else { "side" });
            }
            // The side column of the first band has no number.
            if bands && (c.band > 0 || !c.reserved_for_floats || c.spanning) {
                out.set("band", c.band);
            }
            Value::from(out)
        })
        .collect();
    let columns = if page.composed.is_some() {
        let area = axes.bounds(page.content);
        vec![json!({"index":0,"bbox":rect(area),"blocks":[],"availableHeight":area.height,"baselineOffset":0})]
    } else {
        columns
    };
    out.set("columns", columns).set("marginNotes", block::margin_notes(sheet, names));
    out.set("pageNumberValue", page.number).set("pageLabel", page.label.as_ref());
    out.set("pageNumberFormat", page.number_format.as_ref());
    out.set("role", role(book, page));
    if let Some(plate) = book.plate(page.index).filter(|p| p.area != PlateArea::Content) {
        out.set("edgePlate", plate.area.as_str());
    }
    let rule = |section| crate::layout::gutters::column_rule(book.styles(), section);
    let own = page.opening_section.as_deref().filter(|_| page.part_opener().is_none()).map(|s| rule(Some(s)));
    let book_rule = rule(None);
    if let Some((on, width, color)) = own.filter(|own| own.0 != book_rule.0 || own.0 && *own != book_rule) {
        // A section can have another line between its columns.
        out.set("columnRule", json!({"enabled":on,"color":super::hex(color),"lineWidthPx":width}));
    }
    // The paper takes the colours of the part and of the section.
    let ground = page.background;
    if ground.a > 0 && ground != book.styles().page.background {
        out.set("background", super::hex(ground));
    }
    out.flag("blankForForce", page.blank_reason == Some(BlankReason::Forced));
    out.flag("blankForParity", page.blank_reason == Some(BlankReason::Parity));
    // 1.x lists the text of a spread on both its pages, even if one has none.
    let next = page.comic().map(|_| page.fragments[0].block).map(|b| crate::BlockId { index: b.index + 1, ..b });
    if !floats.is_empty() || next.is_some_and(|id| names.story(id).is_some()) {
        out.set("floats", floats);
    }
    if page.writing != WritingMode::Horizontal {
        let left = page.writing == WritingMode::VerticalRl;
        let mut flow = json!({"writingMode":if left {"vertical-rl"} else {"vertical-lr"},
            "rotation":{"direction":"cw","originX":page.bounds.width,"originY":0,"width":page.bounds.height,"height":page.bounds.width}});
        for (key, value) in vertical(book, page, None) {
            flow[key] = value;
        }
        out.set("flow", flow);
    } else if axes.0[0] < 0. {
        out.set("flow", json!({"writingMode":"horizontal-tb","direction":"rtl","mirror":{"originX":axes.0[4]}}));
    }
    if let Some((f, board)) = page.fragments.first().zip(page.comic()) {
        out.some("comic", comic::write(sheet, f, board));
    }
    let opener = page.heading_bands.iter().find(|b| b.opener).filter(|_| page.composed.is_none());
    // The opener of a chapter takes the place of that of its part.
    let band = opener.map(|b| slot::heading(sheet, b.fragment, &page.fragments[b.fragment], b));
    out.some("openerBand", band.or_else(|| slot::part(sheet)));
    out.some("paper", page.paper.as_deref().map(paper));
    out.some("partInfo", page.part_opener().map(|p| part(book, page.index, p)));
    out.some("lineNumbers", marks::line_numbers(sheet)).some("dieCut", marks::die(page));
    if !page.line_number_marks.is_empty() {
        out.set("lineNumberMarks", marks::line_number_marks(sheet));
    }
    out.some("plates", marks::plates(page));
    out.some("header", slot::margin(sheet, true)).some("footer", slot::margin(sheet, false));
    let notes: Vec<_> = page
        .note_areas
        .iter()
        .enumerate()
        // The exchange tree has one entry per column. Include every group,
        // even when a new chapter starts between two groups of notes.
        .filter(|(n, a)| page.note_areas[..*n].iter().all(|b| b.column != a.column))
        .map(|(n, area)| {
            let same = page.note_areas[n..].iter().filter(|a| a.column == area.column);
            let bounds = same.clone().skip(1).fold(area.bounds, |r, a| r.union(a.bounds));
            let ids = same.flat_map(|a| &page.fragments[a.fragments.clone()]).filter_map(|f| f.anchor.as_deref());
            let mut out = Record::default();
            out.set("columnIndex", if page.composed.is_some() { 0 } else { area.column })
                .set("bbox", rect(axes.bounds(bounds)));
            out.set("noteIds", ids.collect::<Vec<_>>());
            out.some(
                "rule",
                area.rule.map(|(r, c)| {
                    let r = axes.bounds(r);
                    json!({"x":r.x,"y":r.center().y,"width":r.width,"lineWidthPx":r.height,"color":super::hex(c)})
                }),
            );
            Value::from(out)
        })
        .collect();
    if !notes.is_empty() {
        out.set("footnoteAreas", notes);
    }
    out.into()
}

fn paper(p: &crate::vdt::Paper) -> Record {
    let mut out = Record::default();
    out.some("type", p.stock.as_deref()).some("finish", p.finish.as_deref()).some("texture", p.texture.as_deref());
    out.some("textureStrength", p.texture_strength).some("grammage", p.grammage).some("bulk", p.bulk);
    out.some("shade", p.shade.map(|c| json!({"hex":super::hex(c),"model":"hex"}))).some("showThrough", p.show_through);
    out
}

fn part(book: &Snapshot, index: usize, part: &crate::vdt::Part) -> Record {
    let mut out = Record::default();
    out.set("number", part.number.as_ref()).set("title", part.title.as_ref());
    out.some("palette", super::marks::palette(&part.palette));
    if let Some(span) = book.part_title_source(index) {
        out.set("titleSourceStart", span.start.utf16).set("titleSourceEnd", span.end.utf16);
    }
    out
}

/// The lines of a vertical page that follow its flow. A figure stands upright.
/// Those of one frame when it is given.
fn flowing<'a>(page: &'a Page, only: Option<&'a ComposedFrame>) -> impl Iterator<Item = &'a crate::vdt::PlacedLine> {
    let own = move |f: &&ComposedFrame| only.is_none_or(|o| std::ptr::eq(o, *f));
    let frames = page.composed.iter().flat_map(|c| c.frames.iter()).filter(own);
    let boxes = frames.flat_map(|frame| {
        let words = frame.panel.iter().flat_map(|p| p.title.iter().chain(p.label.iter()));
        words.chain(frame.marks.iter())
    });
    let texts = held(page, only).map(|(_, f)| f).filter(|f| f.object.is_none() && !f.hidden).flat_map(|f| {
        let art = f.callout.iter().filter_map(|c| c.art.as_deref()).flat_map(|a| a.lines.iter());
        // A part in the contents has a design.
        let part = f.contents_design().into_iter().flat_map(|d| d.lines.iter());
        f.positioned_lines().chain(art).chain(part)
    });
    texts.chain(boxes)
}

/// The fragments of a page or of one of its frames.
fn held<'a>(page: &'a Page, only: Option<&ComposedFrame>) -> impl Iterator<Item = (usize, &'a Fragment)> + use<'a> {
    let range = only.map_or(0..page.fragments.len(), |f| f.fragments.clone());
    page.fragments.iter().enumerate().take(range.end).skip(range.start)
}

/// What the readers of 1.x need to paint the vertical lines of a page, or
/// of one frame: the axis of each family and the length of its dashes.
pub(super) fn vertical(book: &Snapshot, page: &Page, only: Option<&ComposedFrame>) -> Vec<(&'static str, Value)> {
    let axes = central_axes(book, page, only);
    let dashes = dash_advances(book, page, only);
    let axes = (!axes.is_empty()).then(|| ("centralBaselines", axes.into()));
    axes.into_iter().chain((!dashes.is_empty()).then(|| ("dashAdvances", json!(dashes)))).collect()
}

/// The axis that each family of a vertical page is centred on, in ems.
fn central_axes(book: &Snapshot, page: &Page, only: Option<&ComposedFrame>) -> BTreeMap<std::sync::Arc<str>, f64> {
    let fonts = book.fonts();
    // The mark that stands for a formula in its line is not drawn.
    let drawn = flowing(page, only).flat_map(|l| l.line.runs.iter()).filter(|r| r.equation.is_none());
    let used = drawn.map(|r| (r.font, r.figures));
    // The face of a text counts too when all its words have others.
    let shown = |&(at, f): &(usize, &Fragment)| {
        f.object.is_none() && !f.hidden && !page.heading_band(at).is_some_and(|b| b.opener)
    };
    let named = held(page, only).filter(shown).filter_map(|(_, f)| {
        let text = &super::block::style(book, f).text;
        Some((fonts.select(&text.family, text.weight, text.italic)?, figures::mask(&text.features)))
    });
    // The box of a frame has the type of the body.
    let body = only.filter(|f| !f.fragments.is_empty()).and_then(|_| {
        let text = &book.styles().body.text;
        Some((fonts.select(&text.family, text.weight, text.italic)?, figures::mask(&text.features)))
    });
    // Measured once for each face: a page has thousands of runs of a few.
    let faces: std::collections::BTreeSet<_> = used.chain(named).chain(body).collect();
    let of = |(id, set)| {
        let family = &fonts.get(id)?.descriptor().family;
        Some((figures::tagged(family, set).into(), fonts.family_center(id)))
    };
    faces.into_iter().filter_map(of).collect()
}

/// The advance of each dash that fills its cell in a vertical line, in ems.
fn dash_advances(
    book: &Snapshot,
    page: &Page,
    only: Option<&ComposedFrame>,
) -> BTreeMap<String, BTreeMap<String, f64>> {
    // The lightest face of a family tells the length, as in 1.x.
    let mut out: BTreeMap<_, BTreeMap<_, ((bool, u16), f64)>> = BTreeMap::new();
    let named = |id| book.fonts().get(id).map(|f| f.descriptor().family.clone());
    // A word in bold or italics is also measured in the face of its block.
    let blocks = held(page, only).filter(|(_, f)| f.object.is_none() && !f.hidden).flat_map(|(_, f)| {
        let text = &super::block::style(book, f).text;
        let own: Arc<[FontId]> = book.fonts().select_cut(&text.family, text.weight, text.italic, None).into();
        f.positioned_lines().map(move |l| (l, Some((own.clone(), (text.italic, text.weight)))))
    });
    for (line, own) in flowing(page, only).map(|l| (l, None)).chain(blocks) {
        for run in line.line.runs.iter() {
            let dashes = line.line.text[run.text.clone()].chars();
            let dashes = dashes.filter(|c| matches!(c, '\u{2013}'..='\u{2015}' | '\u{2e3a}' | '\u{2e3b}' | '\u{ff0d}'));
            for c in dashes {
                let has = |id: &&FontId| book.fonts().get(**id).is_some_and(|face| face.covers(c));
                let own = own.as_ref().and_then(|(cut, look)| Some((*cut.iter().find(has)?, *look)));
                let own = own.filter(|(id, _)| named(*id) == named(run.font));
                let (id, look) = own.unwrap_or((run.font, (run.italic, run.weight)));
                let Some(font) = book.fonts().get(id) else { continue };
                let family =
                    out.entry(figures::tagged(&font.descriptor().family, run.figures).into_owned()).or_default();
                if family.get(&c.to_string()).is_none_or(|known| look < known.0)
                    && let Ok(face) = font.open()
                    && let Some(units) = face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g))
                {
                    let em = f64::from(units) / f64::from(face.units_per_em());
                    family.insert(c.to_string(), (look, (em * 1e4).round() / 1e4));
                }
            }
        }
    }
    let lengths = |own: BTreeMap<_, (_, f64)>| own.into_iter().map(|(c, (_, em))| (c, em)).collect();
    out.into_iter().map(|(family, own)| (family, lengths(own))).collect()
}

fn role(book: &Snapshot, page: &Page) -> &'static str {
    if page.role == PageRole::Blank {
        "blank"
    } else if page.part_opener().is_some() {
        "part"
    } else if page.comic().is_some() {
        "comic"
    } else if page.composed.is_some() {
        "composed"
    } else if book.plate(page.index).is_some_and(|p| p.area != PlateArea::Content) {
        "plate"
    } else if page.fragments.is_empty() {
        "blank"
    } else if opens_chapter(book, page) {
        "opener"
    } else {
        "body"
    }
}

/// True when the first block of the text is a title that stands across the
/// page or opens one.
fn opens_chapter(book: &Snapshot, page: &Page) -> bool {
    let sheet = Sheet { book, page, axes: Default::default(), frame: None, looks: &[] };
    let text = |f: &&Fragment| !f.floating && !sheet.page.boxed_apart(f) && !matches!(f.role, Role::Note(_));
    let first = page.fragments.iter().filter(text).min_by_key(|f| f.column);
    first.is_some_and(|f| {
        matches!(f.role, Role::Heading(_))
            && Some(super::block::style(book, f))
                .is_some_and(|s| s.span || s.opens_band.is_some() || s.break_before != PageBreak::Auto)
    })
}
