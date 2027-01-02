//! Expose the note area and its visible separator from the same geometry.
use crate::{
    Color, Column, Fragment, Point, Styles,
    style::dim,
    vdt::{NoteArea, Role},
};
use std::sync::Arc;

fn last_in_flow(column: &Column, fragments: &[Fragment]) -> Option<usize> {
    column.fragments.iter().rev().copied().find(|&i| !fragments[i].floating)
}

/// Notes at the end of a chapter go down to the foot of the page, where the
/// text above them was cut level with the column beside it too.
pub(super) fn uncap(
    styles: &Styles,
    columns: &mut Arc<[Column]>,
    fragments: &[Fragment],
    foot: impl Fn(usize, f64) -> f64,
) {
    if !fragments.iter().any(|f| !f.floating && matches!(f.role, Role::Note(_)))
        || styles.settings["footnotes"]["chapterEndAlign"] == "text"
    {
        return;
    }
    let mode = styles.page.writing;
    let last = columns.last().map(|c| c.band);
    let band = Arc::make_mut(columns).iter_mut().filter(|c| Some(c.band) == last && !c.spanning);
    for (lane, c) in band.enumerate() {
        if last_in_flow(c, fragments).is_some_and(|i| matches!(fragments[i].role, Role::Note(_))) {
            let start = depth_to(mode, c.bounds, c.flow_bounds);
            let room = foot(lane, mode.depth(c.bounds));
            // Text can use the side of a bottom wrap. A full-measure
            // endnote can use only the unobstructed depth above it.
            let blocked = c.exclusions.iter().any(|e| {
                let f = &fragments[e.fragment];
                f.floating && depth_to(mode, c.bounds, f.bounds) >= room - 0.01
            });
            let end = if blocked { room.max(start) } else { room.max(start + mode.depth(c.flow_bounds)) };
            c.flow_bounds = mode.physical(c.bounds, 0., start, mode.measure(c.bounds), end - start);
        }
    }
}

/// How far below the head of a column one of its parts starts.
fn depth_to(mode: crate::WritingMode, frame: crate::Rect, part: crate::Rect) -> f64 {
    match mode {
        crate::WritingMode::VerticalRl => frame.right() - part.right(),
        crate::WritingMode::VerticalLr => part.x - frame.x,
        _ => part.y - frame.y,
    }
}

struct Separator {
    above: f64,
    below: f64,
    thickness: f64,
    fraction: f64,
}

fn separator(styles: &Styles) -> Separator {
    let cfg = &styles.settings["footnotes"];
    let sep = &cfg["separator"];
    let dpi = styles.page.dpi;
    let size = styles.body.text.size;
    let above = dim(&cfg["spaceAbove"], dpi, size, 0.).max(0.);
    let below = dim(&cfg["spaceBelowRule"], dpi, size, 0.).max(0.);
    let thickness = if sep["enabled"] != false { dim(&sep["lineWidth"], dpi, size, 0.).max(0.) } else { 0. };
    let fraction = sep["width"].as_f64().unwrap_or(0.3).clamp(0., 1.);
    Separator { above, below, thickness, fraction }
}

/// Each column of endnotes carries its own rule. Its space must
/// survive even when a new column drops ordinary top margins.
pub(super) fn head(styles: &Styles) -> f64 {
    let s = separator(styles);
    if s.thickness > 0. && s.fraction > 0. { s.above.max(s.thickness) + s.below } else { 0. }
}

pub(super) fn finish(styles: &Styles, columns: &[Column], fragments: &mut [Fragment], from: usize) -> Vec<NoteArea> {
    let mut areas = Vec::new();
    if !fragments[from..].iter().any(|f| matches!(f.role, Role::Note(_))) {
        return areas;
    }
    let cfg = &styles.settings["footnotes"];
    let sep = &cfg["separator"];
    let mode = styles.page.writing;
    let Separator { above, below, thickness, fraction } = separator(styles);
    let color = Color::read(&sep["color"], styles.note.text.color);
    let mut i = from;
    while i < fragments.len() {
        let start = i;
        let f = &fragments[i];
        let column = f.column;
        if !matches!(f.role, Role::Note(_)) {
            i += 1;
            continue;
        }
        let endnote = !f.floating;
        while i < fragments.len() && fragments[i].column == column && matches!(fragments[i].role, Role::Note(_)) {
            i += 1;
        }
        let frame = columns[column].bounds;
        // A level-one heading can start another chapter in this very
        // column. Its predecessor's notes must stay before that heading.
        let drop_to_foot = endnote
            && cfg["chapterEndAlign"] != "text"
            && last_in_flow(&columns[column], fragments).is_some_and(|j| (start..i).contains(&j));
        let group = &mut fragments[start..i];
        let advance = mode.measure(frame);
        let y = |f: &Fragment| depth_to(mode, frame, f.bounds);
        let last = group.last().unwrap();
        let bottom = y(last) + mode.depth(last.bounds);
        let mut delta = 0.;
        if drop_to_foot {
            let ink = y(last) + last.lines.iter().map(|l| mode.depth(l.bounds)).sum::<f64>();
            let flow = columns[column].flow_bounds;
            delta = (depth_to(mode, frame, flow) + mode.depth(flow) - ink).max(0.);
            let offset = match mode {
                crate::WritingMode::VerticalRl => Point::new(-delta, 0.),
                crate::WritingMode::VerticalLr => Point::new(delta, 0.),
                _ => Point::new(0., delta),
            };
            for f in group.iter_mut() {
                f.bounds = f.bounds.translate(offset);
                for line in Arc::make_mut(&mut f.lines) {
                    line.bounds = line.bounds.translate(offset);
                }
            }
        }
        let line_top = y(&group[0]) - below - thickness;
        let top = line_top - if endnote { 0. } else { above };
        // It starts where the lines of the notes start.
        let mirrored = styles.page.mirrored_flow && !mode.vertical();
        let from = if mirrored { advance * (1. - fraction) } else { 0. };
        // Notes that a figure keeps apart from those at the foot of the same
        // column follow them without a separator of their own.
        let foot = areas.iter_mut().find(|a: &&mut NoteArea| !endnote && a.column == column);
        let later = foot.is_some();
        let top = if later { y(&fragments[start]) } else { top };
        if let Some(area) = foot {
            let first = depth_to(mode, frame, area.bounds);
            if (first + mode.depth(area.bounds) - top).abs() < 0.5 {
                area.bounds = mode.physical(frame, 0., first, advance, bottom - first);
            }
        }
        let rule = (!later && thickness > 0. && fraction > 0.)
            .then(|| (mode.physical(frame, from, line_top, advance * fraction, thickness), color));
        if !endnote || rule.is_some() {
            areas.push(NoteArea {
                column,
                fragments: start..i,
                bounds: mode.physical(frame, 0., top, advance, bottom + delta - top),
                rule,
            });
        }
    }
    areas
}

/// A template's page-wide note column starts below the last occupied
/// position of its frames. A fixed frame can be mostly empty, and an
/// overflowing one can paint well beyond its declared rectangle.
pub(super) fn occupied(mode: crate::WritingMode, bounds: crate::Rect, fragments: &[Fragment]) -> f64 {
    fragments
        .iter()
        .filter(|f| !f.hidden)
        .filter_map(|f| f.paint_bounds().intersection(bounds))
        .map(|r| depth_to(mode, bounds, r) + mode.depth(r))
        .fold(0., f64::max)
}

// Composed frames have their own columns and absolute placements. Give
// their shared footnotes a separate page-width column. Keep every frame
// range and column index unchanged and append the new fragments in order.
pub(super) fn on_sheet(
    plan: &super::Geometry<'_>,
    page: &mut crate::Page,
    items: &[super::Item],
    slices: &[super::Slice],
    space: &super::floats::Space,
) -> crate::Result<()> {
    let mode = plan.styles.page.writing;
    let bounds = page.content;
    let (_, depth) = space.area(page.index as u32, 0, mode.depth(bounds));
    // A comic has the one column of its page.
    let column = if page.composed.is_some() { page.columns.len() } else { 0 };
    let mut fragments = page.fragments.to_vec();
    let start = fragments.len();
    for slice in slices {
        let item = &items[slice.item];
        if slice.column != 0 || !slice.floating || !matches!(item.role, Role::Note(_)) {
            return Err(crate::Error::Layout("float overlaps a reserved template sheet".into()));
        }
        let mut f = super::fragment(plan, item, slice, bounds);
        f.column = column;
        fragments.push(f);
    }
    let mut columns = page.columns.to_vec();
    page.content = mode.physical(bounds, 0., 0., mode.measure(bounds), depth);
    let notes = start..fragments.len();
    if let Some(comic) = columns.first_mut().filter(|_| page.composed.is_none()) {
        comic.flow_bounds = page.content;
        comic.fragments = comic.fragments.iter().copied().chain(notes).collect();
        close(plan, page, columns, fragments, start);
        return Ok(());
    }
    columns.push(Column {
        band: columns.last().map_or(0, |c| c.band + 1),
        spanning: true,
        reserved_for_floats: false,
        exclusions: Default::default(),
        index: column,
        bounds,
        flow_bounds: page.content,
        used: 0.,
        fragments: notes.collect(),
    });
    close(plan, page, columns, fragments, start);
    Ok(())
}

fn close(
    plan: &super::Geometry<'_>,
    page: &mut crate::Page,
    columns: Vec<Column>,
    mut fragments: Vec<crate::Fragment>,
    start: usize,
) {
    let areas = finish(plan.styles, &columns, &mut fragments, start);
    page.fragments = fragments.into();
    page.columns = columns.into();
    page.note_areas = areas.into();
}
