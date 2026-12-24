//! Collect ordinary text and heading slots independently of composed frames.
//! All positions are in the logical 1.x exchange frame and source offsets
//! refer to UTF-16 code units within the original Markdown chapter.
use postext_engine::{
    Fragment, Rect, Snapshot,
    vdt::{GeneratedKind, HeadingContent, LineRole, Page, Role},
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

/// True within a box that floats, in a band or beside the text.
fn outside(page: &Page, f: &Fragment) -> bool {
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
                                            if l.line.writing.vertical() && !snapshot.styles().page.writing.vertical() {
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
                let lines = band.map_or(f.lines.as_ref(), |band| band.ordinary.as_ref());
                let rows = lines
                    .iter()
                    .filter(|l| l.role == LineRole::Body || l.role != LineRole::Marker && works(f, gathered))
                    .map(|l| {
                        let r = l.exchange_bounds(axes);
                        let source = snapshot.exchange_line_source(f, l).map(|s| [s.start.utf16, s.end.utf16]);
                        json!({"text":snapshot.exchange_line_text(f,l),"source":source,"frame":rect(r),
                        "baseline":r.y+l.exchange_baseline(snapshot.fonts()),"hyphen":l.line.hyphenated})
                    });
                if outside(p, f) {
                    if !f.hidden {
                        beside.extend(rows.map(|r| json!([page, kind, r])));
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
    result
}
