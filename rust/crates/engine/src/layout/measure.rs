use super::{
    Content, Control, Item, Plan, Working,
    flow::fixed::remake::{Again, Opening},
    inset, objects,
    opening::{self, Passage},
    passages::{Container, Margins, Seat},
    printed,
    reuse::{Input, Poem},
};
use crate::exercises::print::Part;
use crate::paragraph::verse::Stanza;
use crate::{
    Block, BlockId, BlockKind, Composer, Diagnostic, Error, Inline, Measures, Paragraph, ParagraphStyle, Result, Stage,
    Statistics,
    markup::Text,
    runtime::Job,
    style::PageBreak,
    vdt::{Generated, GeneratedKind, LineRole, Role},
};
use postext_measure::cjk::classes::is_cjk_code_point;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

fn role(b: &Block) -> Role {
    match &b.kind {
        BlockKind::Heading(n) => Role::Heading(*n),
        BlockKind::Quote => Role::Quote,
        BlockKind::Code(_) => Role::Code,
        BlockKind::Math(_) => Role::Formula,
        BlockKind::Score(_) => Role::Score,
        BlockKind::Diagram(_) => Role::Diagram,
        BlockKind::ListItem(_, n, _) => Role::ListItem(*n),
        _ => Role::Paragraph,
    }
}

/// Whether a paragraph opens at the edge of its measure, see [stands_flush].
/// A float or a box that left the text does not count. The story of a frame
/// opens a box, whatever stands before it in the source.
fn opens_flush(
    plan: &Plan<'_>,
    page: Option<&super::flow::fixed::Prepared>,
    (chapter, index, b): (usize, usize, &Block),
    list: &[Item],
    group: bool,
) -> bool {
    let after_heading = plan.styles.settings["bodyText"]["indentAfterHeading"] == false;
    if flush_in_box(plan.doc, after_heading) && page.is_some_and(|p| p.opens_story(&plan.chapters[chapter], index)) {
        return true;
    }
    let gone = |at: usize| {
        // The box comes after all the text before it.
        list.iter()
            .rev()
            .take_while(|i| !matches!(i.content, Content::Text { .. }))
            .find(|i| matches!(&i.content, Content::Inset(f) if f.end == at))
            .filter(|i| i.id.chapter == chapter && (i.aside() || i.floats().is_some()))
            .map(|i| i.id.index)
    };
    stands_flush((plan.doc, plan.styles), &plan.chapters[chapter], (index, b), group, gone)
}

/// Whether the first paragraph of a box has no indent. It does what the one
/// after a heading does, unless the settings say it.
fn flush_in_box(doc: &crate::Document, after_heading: bool) -> bool {
    doc.config()["bodyText"]["indentFirstInBox"].as_bool().map_or(after_heading, |indented| !indented)
}

/// Whether a paragraph has no indent for what stands before it: a heading or
/// an explicit space, the head of its box, or the formula that cut it.
/// Fences do not count as blocks, and neither does a figure.
///
/// `group` says that the text stands in a group of columns that no box
/// holds: such a group is a box of its own. `gone` gives the start of a box
/// that left the text, from its end.
pub(crate) fn stands_flush(
    (doc, styles): (&crate::Document, &crate::Styles),
    c: &crate::markup::ParsedChapter,
    (index, b): (usize, &Block),
    group: bool,
    gone: impl Fn(usize) -> Option<usize>,
) -> bool {
    let settings = &styles.settings;
    let previous = index.checked_sub(1).and_then(|i| c.block(i));
    if b.continues
        || previous.is_some_and(|p| matches!(p.kind, BlockKind::Math(_)))
            && settings["math"]["indentAfterDisplay"] == false
    {
        return true;
    }
    // Most paragraphs stand after another one.
    if previous.is_some_and(|p| matches!(p.kind, BlockKind::Paragraph)) {
        return false;
    }
    let after_heading = settings["bodyText"]["indentAfterHeading"] == false;
    let in_box = flush_in_box(doc, after_heading);
    if !after_heading && !in_box {
        return false;
    }
    let (mut space, mut boxed, mut closed) = (false, false, 0_usize);
    let mut heading = false;
    let mut at = index;
    while let Some(p) = at.checked_sub(1).and_then(|i| c.block(i)) {
        at -= 1;
        match &p.kind {
            BlockKind::End(name) => match inset::boxed(name).then(|| gone(at)).flatten() {
                Some(start) => at = start,
                None => closed += 1,
            },
            BlockKind::Directive(name) => space |= name.as_ref() == "space",
            BlockKind::Begin(_) if closed > 0 => closed -= 1,
            BlockKind::Begin(name) => boxed |= name.as_ref() == "callout" || group && name.as_ref() == "columns",
            BlockKind::Resource(key) if doc.block_resource(p).is_some_and(|v| !objects::inline(doc, key, &v)) => {}
            kind => {
                heading = matches!(kind, BlockKind::Heading(_));
                break;
            }
        }
    }
    (space || heading) && after_heading || boxed && in_box
}

/// A heading's own `indent`, `firstLineIndent` and `jidori`. A bare number
/// counts characters of the body and 0 clears what the level sets.
fn place_attributes(style: &mut Arc<ParagraphStyle>, b: &Block, body: f64) {
    let read = |name: &str| b.attrs.get(name).and_then(|raw| super::passages::extent(raw, style.dpi, body));
    let (indent, first) = (read("indent"), read("firstLineIndent"));
    let fill = b.attrs.get("jidori").map(|raw| raw.trim().parse::<f64>().ok().filter(|n| *n > 1. && n.is_finite()));
    if indent.is_none() && first.is_none() && fill.is_none() {
        return;
    }
    let s = Arc::make_mut(style);
    if let Some(px) = indent {
        (s.inset, s.end_inset) = (px, Some(0.));
    }
    if let Some(px) = first {
        s.first_indent = px;
    }
    if let Some(fill) = fill {
        s.fill = fill;
    }
}

/// The indents of a heading in a box or in a frame count in characters of
/// its text.
fn count_in(style: &mut Arc<ParagraphStyle>, b: &Block, styles: &crate::Styles, body: f64) {
    let BlockKind::Heading(n) = b.kind else { return };
    let ratio = body / styles.body.text.size;
    if (ratio - 1.).abs() < 1e-9 || style.inset <= 0. && style.first_indent <= 0. {
        return;
    }
    let base = &styles.settings["headings"];
    let level = base["levels"].as_array().and_then(|l| l.iter().find(|v| v["level"] == n)).unwrap_or(base);
    let named = crate::math::numbering::heading_style(b, &styles.settings).map(|(_, v)| v);
    let relative = |key: &str| {
        let own = named.map(|v| &v[key]).filter(|v| !v.is_null()).unwrap_or(&level[key]);
        own["unit"] == "em"
    };
    let s = Arc::make_mut(style);
    if relative("indent") {
        s.inset *= ratio;
    }
    if relative("firstLineIndent") {
        s.first_indent *= ratio;
    }
}

/// The whole body lines a heading takes and how far down them its first
/// line goes. The middle of its characters meets the middle of the body
/// characters that the same lines would hold.
fn line_band(
    worker: &mut Composer,
    body: &ParagraphStyle,
    p: &Paragraph,
    style: &ParagraphStyle,
    span: u32,
) -> Result<(f64, f64)> {
    let pitch = body.text.leading;
    let leading = style.text.leading;
    let count = p.lines.len() as f64;
    let lines = f64::from(span).max(((count * leading - 0.01) / pitch).ceil()).max(1.);
    let axis = |style: &ParagraphStyle| -> Result<f64> {
        let depth = style.text.leading;
        if style.writing.vertical() {
            return Ok(depth / 2.);
        }
        // The centre of the family asked for, and not that of the face that
        // lends it an ideograph.
        let fonts = worker.fonts();
        let central = fonts
            .select(&style.text.family, style.text.weight, style.text.italic)
            .map_or(crate::FontFace::DEFAULT_CENTRAL_BASELINE, |font| fonts.family_center(font));
        Ok(depth * 0.8 - central * style.text.size)
    };
    let centre = axis(body)? + (lines - 1.) * pitch / 2.;
    let own = axis(style)? + (count - 1.) * leading / 2.;
    let depth = lines * pitch;
    Ok((depth, (centre - own).max(0.).min((depth - count * leading).max(0.))))
}

// Local edits can only publish without the diagnostic pass if it would
// report no new equation warnings. Keep this decision in one place.
pub(super) fn check_equations(p: &Paragraph, mut report: impl FnMut(Diagnostic)) {
    for r in p.lines.iter().flat_map(|l| l.runs.iter()) {
        let Some(eq) = &r.equation else { continue };
        if let Some(message) = &eq.error {
            report(Diagnostic::warning("math-error", message.to_string()));
        }
        for name in eq.formula.unknown_macros() {
            report(Diagnostic::warning("math-unknown-macro", format!("unrecognized TeX command {name}")));
        }
        if eq.formula.display() && eq.layout.width > r.advance + 1e-6 {
            report(Diagnostic::warning("math-overflow", "display equation exceeds the measure"));
        }
    }
}

pub(super) fn check(
    plan: &Plan<'_>,
    id: BlockId,
    p: &Paragraph,
    style: &ParagraphStyle,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<()> {
    check_known(plan, id, p, style, false, diagnostics)
}

/// `clean` when an earlier reading of the same lines found every glyph and
/// no formula.
fn check_known(
    plan: &Plan<'_>,
    id: BlockId,
    p: &Paragraph,
    style: &ParagraphStyle,
    clean: bool,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<()> {
    let source = plan.chapters[id.chapter].range(id.index).ok_or(Error::InvalidPosition)?;
    if p.substituted {
        if plan.strict {
            return Err(Error::MissingFont(style.text.family.to_string()));
        }
        diagnostics.push(
            Diagnostic::warning("font-substitution", format!("using a registered fallback for {}", style.text.family))
                .at(source)
                .with("family", style.text.family.as_ref()),
        );
    }
    if let Some(family) = p.initial().and_then(|i| i.unavailable_family.as_deref())
        && (!p.substituted || !family.eq_ignore_ascii_case(&style.text.family))
    {
        if plan.strict {
            return Err(Error::MissingFont(family.to_string()));
        }
        diagnostics.push(
            Diagnostic::warning(
                "font-substitution",
                format!("using a registered fallback for the initial in {family}"),
            )
            .at(source)
            .with("family", family),
        );
    }
    if clean {
        return Ok(());
    }
    check_equations(p, |d| diagnostics.push(d.at(source)));
    let missing = p.missing_glyphs();
    if missing > 0 {
        if plan.strict {
            return Err(Error::MissingFont(format!("{missing} missing glyphs in {}", style.text.family)));
        }
        diagnostics.push(Diagnostic::warning("missing-glyphs", format!("{missing} glyphs are missing")).at(source));
    }
    // The placed lines own division and overflow findings. An emergency
    // path can also finish at a free joint without any word to report.
    Ok(())
}

mod crew;
pub(super) mod explained;
pub(super) mod lists;
mod sheets;
use lists::Lists;
use sheets::Sheets;
pub(super) use sheets::{Door, Entry, Spill, spill};

/// Whether the open scope is a group of columns that no box holds.
fn alone(scopes: &[(inset::Scope, Lists)]) -> bool {
    matches!(scopes, [(scope, _)] if scope.is_group())
}

// The nearest callout supplies the resource's available width and its
// body typography, including for a figure inserted after a reference.
fn resource_measure(scopes: &[(inset::Scope, Lists)], width: f64) -> objects::Measure<'_> {
    match scopes.last() {
        Some((scope, _)) => {
            let boxed = scopes.iter().any(|(scope, _)| !scope.is_group());
            let margins = boxed.then(|| scopes.iter().map(|(scope, _)| scope.margins()).sum());
            objects::Measure::Inset(scope.measure(), &scope.body, margins)
        }
        None => objects::Measure::Column(width),
    }
}

/// Whether anything is printed among these.
fn followed(list: &[Item]) -> bool {
    list.iter().any(|i| !matches!(i.content, Content::Control(_)))
}

fn control(plan: &Plan<'_>, id: BlockId, b: &Block, name: &str, leading: f64) -> Option<Item> {
    let attr = |key: &str| b.attrs.get(key).map(String::as_str);
    let command = match name {
        "pagebreak" => {
            let (target, force) = PageBreak::for_parity(attr("parity"));
            Control::Break { target, force, manual: true }
        }
        "columnbreak" => Control::Break { target: PageBreak::Column, force: false, manual: true },
        "numbering" => Control::Number(super::Numbering::read(attr("startAt"), attr("format"), &plan.styles.locale)),
        "space" => Control::Skip(crate::markup::space::lines(attr("lines")) * leading),
        _ => return None,
    };
    Some(Item::control(id, command, plan.styles))
}

/// The notes that stand after the text of a chapter, each with the figures
/// that it names first. `fresh` tells which ones nothing before asked for.
fn end_notes(
    plan: &Plan<'_>,
    worker: &mut Composer,
    ends: &mut Vec<(Arc<str>, BlockId)>,
    room: &sheets::Room,
    (work, stats, mut crew): (&mut Working<'_>, &mut Statistics, Option<&mut crew::Crew>),
    (list, told, diagnostics): (&mut Vec<Item>, &mut HashSet<String>, &mut Vec<Diagnostic>),
    mut fresh: impl FnMut(&Arc<str>) -> bool,
) -> Result<()> {
    let first = list.len();
    for (key, id) in ends.drain(..) {
        let kept = Some((&mut *work, &mut *stats));
        // Text rebreaks at each turn starting at the first column. An
        // address beside a symbol is measured as a unit at each width.
        let widths = (room.main, room.measure);
        let Some(item) = note(plan, worker, &key, id, widths, kept, crew.as_deref_mut())? else { continue };
        let id = item.id;
        list.push(item);
        let chapter = &plan.chapters[id.chapter];
        let Some(b) = chapter.block(id.index).filter(|b| b.footnote.is_some()) else { continue };
        for span in b.text.spans.iter() {
            if let Inline::Reference(key) = &span.role
                && let Some((key, resource)) = plan.outline.cited_float(plan.doc, key)
                && fresh(key)
            {
                let slot = objects::Measure::Column(room.measure);
                list.extend(objects::cited(plan, worker, id, key, resource, slot, None)?);
                objects::tell(worker, told, chapter.range(id.index), diagnostics);
            }
        }
    }
    let set = &mut list[first..];
    let end = set.iter().rposition(|i| matches!(i.role, Role::Note(_))).map_or(0, |i| i + 1);
    for (i, n) in set.iter_mut().enumerate().filter(|(_, i)| matches!(i.role, Role::Note(_))) {
        let style = Arc::make_mut(&mut n.style);
        style.snap = i + 1 == end;
        if i > 0 {
            style.before = 0.;
        }
        if style.snap {
            style.after = 0.;
        }
    }
    Ok(())
}

/// A note at a width. `kept` holds the notes of the build before, at the
/// width that the block of the text gives them. With a crew, a new one waits
/// for its lines until the walk ends.
pub(super) fn note(
    plan: &Plan<'_>,
    worker: &mut Composer,
    key: &Arc<str>,
    id: BlockId,
    (width, object_width): (f64, f64),
    kept: Option<(&mut Working<'_>, &mut Statistics)>,
    crew: Option<&mut crew::Crew>,
) -> Result<Option<Item>> {
    let name = (id.chapter, key.clone());
    let Some(n) = plan.outline.note_numbers.get(&name) else { return Ok(None) };
    let known = plan.outline.notes.get(&name).copied();
    let target = known.unwrap_or(id);
    let b = plan.chapters[target.chapter].block(target.index).unwrap();
    let settings = &plan.styles.settings["footnotes"];
    let mut style = plan.styles.note.clone();
    let inline = settings["noteNumberPosition"].as_str().map_or_else(
        || {
            matches!(settings["markerPosition"].as_str(), Some("inline" | "side"))
                || (style.writing.vertical() && settings["markerPosition"] == "right")
        },
        |pos| pos == "inline",
    );
    let gap = if settings["numberGap"] == "em" {
        if b.text.value.chars().chain(n.chars()).any(|c| is_cjk_code_point(u32::from(c), false)) {
            '\u{3000}'
        } else {
            '\u{2003}'
        }
    } else {
        '\u{2002}'
    };
    #[cfg(feature = "csl")]
    let generated = plan.outline.citation_pages.as_ref().and_then(|c| c.notes.get(&(id.chapter, key.clone()))).cloned();
    #[cfg(not(feature = "csl"))]
    let generated: Option<Arc<crate::vdt::Generated>> = None;
    let generated = generated.or_else(|| plan.outline.links.note(id.chapter, key));
    let missing = || plan.outline.links.missing(key, plan.outline.note_numbers.range(..&name).count(), b);
    let generated = generated.or_else(|| known.is_none().then(missing));
    let resolved = generated
        .as_ref()
        .map_or_else(|| plan.outline.text(target, b, plan.labels, plan.exercises, &mut vec![]), |g| g.text.clone());
    let mut text = resolved.note(n, gap, !inline);
    let explain = style.callout_numbers.explain;
    explained::cite(&mut text, &plan.chapters[target.chapter], target.index, explain, &plan.styles.locale);
    if let Some(dir) = b.attrs.get("dir") {
        Arc::make_mut(&mut style).rtl = dir == "rtl";
    }
    // Generated notes can share the citing paragraph's BlockId. Only
    // authored definitions own an independent measurement cache slot.
    let mut generated = generated;
    let mut waits = false;
    let p = if generated.is_none()
        && b.footnote.is_some()
        && let Some((work, stats)) = kept
    {
        let input = Input { text, length: b.length.utf16, style: style.clone(), width };
        match (crew, work.known(target, &input, stats, None, None)) {
            (_, Some(known)) => known,
            (Some(crew), None) => {
                waits = true;
                crew.paragraph(target, input, None);
                crew.wait(target, None, false)
            }
            (None, None) => work.paragraph(target, input, worker, stats)?,
        }
    } else {
        let beside = plan.outline.links.code(id.chapter, key, object_width, &style.text, plan.styles);
        let width = beside.as_ref().map_or(width, |b| object_width - b.room);
        let mut p = worker.text(&text, b.length.utf16, &style, &Measures::uniform(&width))?;
        if let Some(beside) = &beside {
            beside.hang(&mut p, style.text.leading);
        }
        // Keep the text addressed by the placed runs. A generated note
        // shares its source address with the citing paragraph, so it
        // cannot use that paragraph's cached reading. Leave the outline
        // unnumbered for the next pagination pass.
        if let Some(record) = generated.as_mut() {
            let record = Arc::make_mut(record);
            record.text = text;
            record.code = beside.map(|b| b.code);
        }
        p
    };
    if p.lines.is_empty() && !waits {
        return Ok(None);
    }
    Ok(Some(Item {
        skip: 0.,
        id: target,
        role: Role::Note(key.clone()),
        anchor: Some(key.clone()),
        style,
        content: Content::Text {
            paragraph: p,
            kind: if generated.is_some() { LineRole::Generated } else { LineRole::Body },
            marker: None,
            generated,
        },
    }))
}

fn frame_body<'a>(
    plan: &Plan<'a>,
    page: Option<&'a super::flow::fixed::Prepared>,
    index: usize,
) -> &'a Arc<ParagraphStyle> {
    page.and_then(|p| p.format(index)).map_or(&plan.styles.body, |f| &f.body)
}

/// The settings that the innermost box, or the frame, has for its words.
fn frame_words<'a>(
    plan: &Plan<'a>,
    scopes: &'a [(inset::Scope, Lists)],
    frame: Option<&super::flow::fixed::Format>,
) -> Option<&'a serde_json::Value> {
    let own = || frame.and_then(|f| f.columns(plan.styles).1);
    scopes.last().map(|(s, _)| s.text.as_ref()).or_else(own)
}

/// Set the text and the objects of the book in the measures of its pages.
pub(super) fn all(
    plan: &Plan<'_>,
    worker: &mut Composer,
    diagnostics: &mut Vec<Diagnostic>,
    stats: &mut Statistics,
    work: &mut Working<'_>,
    job: &mut Job<'_>,
) -> Result<Vec<super::Run>> {
    let crew = if plan.only.is_none() { crew::Crew::new(worker, work.workers, job.cancel) } else { None };
    if crew.is_some() {
        let ends = (diagnostics.len(), work.media.len(), work.callout_overflows.len());
        let before = (*stats, work.measured.clone());
        let walked = walk(plan, worker, diagnostics, stats, work, job, (crew, Entry::Book));
        if let Ok(Some(runs)) = walked {
            return Ok(runs);
        }
        job.cancel.check()?;
        // One worker tells the findings and the errors in their order.
        diagnostics.truncate(ends.0);
        work.media.truncate(ends.1);
        work.callout_overflows.truncate(ends.2);
        work.sheets.clear();
        // It also counts the work, as if it had set the paragraphs itself.
        *stats = before.0;
        work.ready = std::mem::replace(&mut work.measured, before.1);
    }
    let runs = walk(plan, worker, diagnostics, stats, work, job, (None, Entry::Book));
    work.ready.clear();
    Ok(runs?.unwrap_or_default())
}

/// Set again what a composed page holds, at the measures that it has now. The
/// findings are the ones of the first time.
pub(super) fn again(
    plan: &Plan<'_>,
    worker: &mut Composer,
    stats: &mut Statistics,
    work: &mut Working<'_>,
    job: &mut Job<'_>,
    page: &Again<'_>,
) -> Result<Vec<Item>> {
    let runs = walk(plan, worker, &mut vec![], stats, work, job, (None, Entry::Page(page)))?;
    Ok(runs.into_iter().flatten().flat_map(|run| run.items).collect())
}

/// None when a paragraph that the crew set has something to report.
fn walk(
    plan: &Plan<'_>,
    worker: &mut Composer,
    diagnostics: &mut Vec<Diagnostic>,
    stats: &mut Statistics,
    work: &mut Working<'_>,
    job: &mut Job<'_>,
    (mut crew, entry): (Option<crew::Crew>, Entry<'_, '_>),
) -> Result<Option<Vec<super::Run>>> {
    let again = if let Entry::Page(page) = entry { Some(page) } else { None };
    let spill = if let Entry::Spill(spill) = entry { Some(spill) } else { None };
    let fresh_start = again.is_none() && spill.is_none();
    let total = match (plan.only, again) {
        _ if spill.is_some() => 0,
        (_, Some(_)) => 0,
        (Some(only), _) => plan.chapters[only.chapter].len(),
        _ => plan.outline.body_len(plan.chapters),
    };
    // A template can collapse thousands of source blocks into a few
    // sheet controls. Bound the initial reservation in that case.
    let capacity = if plan
        .chapters
        .first()
        .and_then(|c| c.block(0))
        .is_some_and(|b| matches!(&b.kind,BlockKind::Begin(s) if &**s=="composedPage"))
    {
        total.min(1024)
    } else {
        total
    };
    let mut list = Vec::with_capacity(capacity);
    let mut part_scope: Option<Arc<(crate::Styles, Arc<crate::PageStyle>)>> = None;
    let mut pages = super::flow::Pages::new(plan);
    let door = spill.map(|s| s.door);
    let mut section = door.map_or_else(|| plan.only.and_then(|o| o.section.clone()), |d| d.section.clone());
    // The part that the book before left open colours the text until another.
    let mut palette = match door {
        Some(d) => d.palette.clone(),
        None => plan.styles.start.part.as_ref().map(|p| p.palette.clone()).filter(|p| !p.is_empty()),
    };
    let opening = door.map_or(0, |d| d.id.chapter);
    let first = plan.scopes.chapter(opening);
    // The sheets of another section keep the text of this one.
    let scope = |chapter: usize, section: Option<&crate::HeadingSection>, palette: Option<&super::scopes::Palette>| {
        let local = plan.scopes.local(plan.doc, chapter, section, palette)?;
        Ok::<_, Error>(match spill {
            Some(s) => local.on(s.sheet),
            None => local,
        })
    };
    let mut local = scope(opening, section.as_deref(), palette.as_ref())?;
    let mut sheets =
        Sheets::new(spill.map_or(first, |s| s.sheet), (plan.main_measure, plan.part_measure), spill.is_some());
    let mut owner = first;
    let seen = door.map(|d| d.seen.clone()).or_else(|| plan.only.map(|o| o.seen.clone()));
    let mut seen = seen.unwrap_or_default();
    let mut told = Default::default();
    let mut poem_style;
    let mut seen_notes = door.map(|d| d.called.clone()).unwrap_or_default();
    let mut routes = super::flow::fixed::Routes::default();
    let mut count = 0;
    let boxes = inset::first_style(plan).is_some();
    if let Some(only) = plan.only.filter(|_| fresh_start) {
        only.lead(plan, worker, &mut list)?;
    }
    let first = again.map(Again::chapter).or(door.map(|d| d.id.chapter)).or(plan.only.map(|o| o.chapter)).unwrap_or(0);
    // Source fences for incoming stories are measured once, ahead of the
    // receiving chapter. They are never paginated a second time.
    let imports = plan.doc.context().map_or(0, |b| b.arrivals.len());
    if imports != 0 && plan.chapters.len() != imports + 1 {
        return Err(Error::Manifest("book.json: expected one source fence for each jump".into()));
    }
    let active_chapters = plan.chapters.len() - imports;
    for chapter in (active_chapters..plan.chapters.len()).chain(first..active_chapters) {
        let c = &plan.chapters[chapter];
        let importing = chapter >= active_chapters;
        let mut imported = false;
        work.enter(chapter, c.len());
        let own = plan.scopes.chapter(chapter);
        let styled = Plan { styles: own, main: own, ..*plan };
        let plan = &styled;
        if !Arc::ptr_eq(own, owner) {
            owner = own;
            section = None;
            part_scope = None;
            local = scope(chapter, None, palette.as_ref())?;
        }
        if chapter > 0 && fresh_start && !importing {
            list.push(Item::control(
                BlockId { chapter, index: 0 },
                Control::Break { target: PageBreak::Page, force: false, manual: false },
                plan.styles,
            ));
        }
        let from = list.len();
        let mut fixed = super::flow::fixed::prepare(plan, chapter, diagnostics.len())?;
        let mut active = again.map(Again::sheet);
        let mut page_at = BlockId { chapter, index: 0 };
        let mut sheet_notes = vec![];
        if let Some(page) = again {
            local = page.opening.local.clone();
        }
        let mut hidden_through = None;
        let mut part_end = None;
        // The text of the part goes after its page.
        let mut later = false;
        let mut names: Vec<Passage<'_>> = vec![];
        let mut margins = Margins::default();
        let mut lists = Lists::default();
        let mut scopes: Vec<(inset::Scope, Lists)> = Vec::new();
        // How many boxes and groups are open around each group that does not
        // divide its columns again.
        let mut flat: Vec<usize> = vec![];
        let mut notes = vec![];
        // The figures that the text of a box or of a frame names first. They
        // stand outside.
        let mut leaving = vec![];
        // Those of a composed page follow the first text after it.
        let mut due = None;
        // Those of the chapter end wait for the sheets that they stand on.
        let mut ends = door.map(|d| d.ends.clone()).unwrap_or_default();
        let gathered = plan.styles.settings["footnotes"]["placement"] == "chapterEnd";
        let start = again.map(Again::start).or(door.map(|d| d.id.index)).unwrap_or(0);
        let ordinal = again.map(|page| page.opening.ordinal).or(door.map(|d| d.ordinal));
        let mut source = printed::Source::resume(c, plan.outline.body_from(c, start), ordinal);
        let mut last = None;
        // A page that is set again keeps the pictures that it placed.
        let fresh = |seen: &mut BTreeMap<_, _>, key: &Arc<str>| {
            again.is_none_or(|page| page.places(key)) && first_use(seen, key, chapter)
        };
        loop {
            if count % 32 == 0 {
                job.send(Stage::Measure, count.min(total), Some(total))?
            } else {
                job.cancel.check()?
            }
            count += 1;
            if spill.is_some_and(|s| scopes.is_empty() && active.is_none() && sheets.reaches(s, &list)) {
                list.append(&mut notes);
                return Ok(Some(sheets.runs(list)));
            }
            // The text of a comic has no closing fence of its own.
            if let Some(page) = active.take_if(|p| last.is_some_and(|i| p.ends_comic(i))) {
                let trials = super::flow::fixed::Trials::new(plan, &mut routes, work, worker, stats);
                page.finish_comic(plan, &mut list, diagnostics, job, trials)?;
                due = Some(list.len());
                lists.active = None;
            }
            if active.is_none() && scopes.is_empty() && due.is_some_and(|n| followed(&list[n..])) {
                list.append(&mut leaving);
                due = None;
            }
            let scoped;
            // What a box holds has the text of the book, as the box itself.
            let framed = scopes.iter().any(|(s, _)| !s.is_group());
            let place = active.as_ref().and_then(|p| p.colours()).unwrap_or(&local);
            let design = place.design.clone();
            let text = if framed { design.clone() } else { place.text.clone() };
            let part = part_scope.clone().filter(|_| part_end.is_some() && !later && active.is_none());
            let (story, width) = if let Some(inner) = &part {
                let (styles, sheet) = &**inner;
                scoped = Plan { styles, main: styles, ..*plan };
                let own = || sheet.writing.measure(sheet.content_area(0));
                // The other measures are for what its page cannot hold.
                (&scoped, if plan.main_measure { sheets.room.rest } else { own() })
            } else {
                scoped = Plan { styles: &text, main: &design, ..*plan };
                (&scoped, sheets.room.measure)
            };
            let Some(step) = source.next(plan, story, worker, diagnostics)? else {
                // The text of a comic can be the last of its chapter.
                if again.is_some() {
                    return Ok(Some(sheets.runs(list)));
                }
                break;
            };
            if scopes.is_empty() {
                margins.settle(&mut list);
            }
            let held;
            let index = match &step {
                printed::Step::Body(index, _) => *index,
                printed::Step::Part(part) => part.index(),
            };
            let id = BlockId { chapter, index };
            last = Some(index);
            // A frame can run its text the other way. What leaves the frame,
            // its notes and the figures it cites, goes the way of the page.
            let outer = story;
            let mode = active.as_ref().and_then(|p| p.format(index)).map(|f| f.body.writing);
            let turned = mode.filter(|m| *m != story.styles.page.writing);
            let turned = turned.map(|m| (story.styles.turned(m), story.main.turned(m)));
            let turned = turned.as_ref().map(|(styles, main)| Plan { styles, main, ..*story });
            let story = turned.as_ref().unwrap_or(story);
            // Another section starts here, or something that takes whole pages.
            if spill.is_some_and(|s| s.stops(plan, id)) {
                list.append(&mut notes);
                if matches!(c.block(index).map(|b| &b.kind), Some(BlockKind::Heading(1))) && scopes.is_empty() {
                    let into = (&mut list, &mut told, &mut *diagnostics);
                    let first = |key: &Arc<str>| fresh(&mut seen, key);
                    end_notes(plan, worker, &mut ends, &sheets.room, (work, stats, None), into, first)?;
                }
                return Ok(Some(sheets.runs(list)));
            }
            if hidden_through.is_some_and(|end| index <= end) {
                continue;
            }
            // Boxes and paragraphs of an exercise have no block of their
            // own in the chapter.
            let mut synthetic = false;
            let mut inside = false;
            let mut print = None;
            let b = match step {
                printed::Step::Part(Part::Open(_, fence) | Part::Close(_, fence)) => {
                    synthetic = true;
                    held = fence;
                    &*held
                }
                printed::Step::Part(Part::Authored(index)) => {
                    inside = true;
                    c.block(index).ok_or(Error::InvalidPosition)?
                }
                printed::Step::Part(Part::Text(p)) => {
                    let body = frame_body(plan, active.as_ref(), index);
                    let scope = scopes.last().map(|(s, _)| s);
                    let frame = active.as_ref().and_then(|p| p.format(index));
                    let style = source.styled(&p, frame_words(plan, &scopes, frame), story.styles)?;
                    let style = printed::spaced(&p, style, scope.map_or(body, |s| &s.body));
                    print = Some((style, p.generated));
                    lists.parted = true;
                    lists.made = true;
                    let mut block = p.block(c.block(index).ok_or(Error::InvalidPosition)?);
                    super::symbols::attach(&mut block.text, plan.doc);
                    held = Box::new(block);
                    &*held
                }
                printed::Step::Part(part) => {
                    let ex = plan.exercises.at(id).ok_or(Error::InvalidPosition)?;
                    let frame = active.as_ref().and_then(|p| p.format(index));
                    let measure = scopes.last().map_or(frame.map_or(width, |f| f.measure), |(s, _)| s.measure());
                    let dress = crate::exercises::dressed(&story.main.settings, &ex.style);
                    let mut draw =
                        super::activities::Drawing { plan: story, worker, block: id, ex, dress, width: measure };
                    list.push(match part {
                        Part::Area(_, slot, shown) => draw.area(slot, shown, job.cancel)?,
                        _ => {
                            lists.made = true;
                            draw.grid(&ex.grids[0], job.cancel)?
                        }
                    });
                    lists.active = None;
                    lists.parted = true;
                    continue;
                }
                printed::Step::Body(_, super::BodyBlock::Authored(b)) => b,
                printed::Step::Body(_, super::BodyBlock::Picture(key)) => {
                    if let Some(resource) = plan.doc.resource(key)
                        && fresh(&mut seen, key)
                    {
                        let frame = active.as_ref().and_then(|p| p.format(index));
                        let width = frame.map_or(width, |f| f.measure);
                        let slot = resource_measure(&scopes, width);
                        list.extend(objects::cited(story, worker, id, key, resource, slot, frame)?);
                        objects::tell(worker, &mut told, c.range(index), diagnostics);
                        lists.active = None;
                    }
                    continue;
                }
            };
            let authored = !synthetic && print.is_none();
            let original = if authored { c.block(index) } else { None };
            if matches!(&b.kind,BlockKind::Begin(s) if &**s=="part")
                && let Some(&end) = plan.outline.parts.get(&id)
            {
                let coloured = palette.clone();
                let colours = super::parts::palette(b.attrs.get("palette").map_or("", String::as_str));
                let colours = Some(colours).filter(|p| !p.is_empty());
                if palette != colours {
                    palette = colours;
                    part_scope = None;
                    local = scope(chapter, section.as_deref(), palette.as_ref())?;
                }
                if super::parts::hidden(plan.styles, b) {
                    hidden_through = Some(end);
                    continue;
                }
                // A fixed frame or box owns its own geometry. Only a
                // paired outer fence in the main flow opens a sheet.
                if active.is_none() && scopes.is_empty() {
                    // A divider stands above every heading level.
                    let before = section.take();
                    local = scope(chapter, None, palette.as_ref())?;
                    let door = sheets.waits(&local.sheet).then(|| Door {
                        id,
                        section: before,
                        palette: coloured,
                        seen: seen.clone(),
                        called: seen_notes.clone(),
                        ends: ends.clone(),
                        ordinal: source.ordinal(),
                    });
                    sheets.enter(&local.sheet, true, &mut list, &mut notes);
                    sheets.leave(door);
                    if part_scope.is_none() {
                        let styles = local.design.part_body()?;
                        let sheet = Arc::new(styles.page.clone());
                        part_scope = Some(Arc::new((styles, sheet)));
                    }
                    let (_, sheet) = part_scope.as_deref().unwrap();
                    list.append(&mut leaving);
                    later = super::parts::owes(plan.styles, &list);
                    list.push(Item::control(id, Control::Part(sheet.clone()), plan.styles));
                    part_end = Some(end);
                    lists.active = None;
                    names.push(Passage::new(None));
                    continue;
                }
            }
            if part_end == Some(index) {
                let at = super::parts::end(plan.styles, &list);
                list.insert(at, Item::control(id, Control::EndPart, plan.styles));
                lists.active = None;
                part_end = None;
                names.pop();
                continue;
            }
            if let Some(b) = original
                && let Some(mut page) = fixed.at(index, b, (palette.as_ref(), section.as_deref()))?
            {
                if scopes.is_empty() {
                    list.append(&mut leaving);
                    page.start = list.len();
                    page_at = id;
                    sheet_notes.clear();
                    page.opening = Some(Opening { local: local.clone(), ordinal: source.ordinal() });
                    active = Some(page);
                    lists.active = None;
                    continue;
                }
                diagnostics.push(
                    Diagnostic::warning("page-in-callout", "nested page content stays inside the box")
                        .at(c.range(index).unwrap()),
                );
            }
            if active.as_ref().is_some_and(|p| p.closes(index)) {
                if again.is_some() {
                    return Ok(Some(sheets.runs(list)));
                }
                let page = active.take().unwrap();
                let colours = page.colours().map(|local| local.design.clone());
                let styles = colours.as_deref().unwrap_or(plan.styles);
                let sheet = &Plan { styles, main: styles, ..*plan };
                let trials = super::flow::fixed::Trials::new(sheet, &mut routes, work, worker, stats);
                let inside = sheets.inside(page_at, &list);
                page.finish(sheet, &mut list, diagnostics, job, trials)?;
                if importing {
                    let entry = &plan.doc.context().ok_or(Error::InvalidPosition)?.arrivals[chapter - 1];
                    routes.import_notes(entry, &mut notes);
                    imported = true;
                    break;
                }
                routes.carry_notes(page_at, &mut sheet_notes, &mut notes);
                sheets.after(inside, &sheet_notes, (&mut list, &mut notes));
                due = Some(list.len());
                if !plan.main_measure
                    && notes.is_empty()
                    && ends.is_empty()
                    && routes.streaming()
                    && plan.outline.parts.range(..=id).next_back().is_none()
                {
                    pages.offer(plan, worker, &list, job)?;
                }
                lists.active = None;
                continue;
            }
            // A missing or cyclic template leaves both delimiters in
            // ordinary flow. Keep the recovered text on sheets of its
            // own. The container still takes part in the name stack. A run
            // on its own paper, or cut by a die, also stands on whole pages.
            if active.is_none()
                && scopes.is_empty()
                && (matches!(&b.kind, BlockKind::Begin(n) | BlockKind::End(n) if &**n == "composedPage")
                    || super::leaves::Fences::is_fence(&b.kind))
            {
                list.push(Item::control(id, Control::PageFence, plan.styles));
                lists.active = None;
            }
            let frame = active.as_ref().and_then(|p| p.format(index));
            let root = plan;
            let opened;
            let mut entered = None;
            let before = section.clone();
            if let BlockKind::Heading(level) = b.kind
                && authored
            {
                plan.outline.transition(&mut section, id, level);
                if before != section {
                    local = scope(chapter, section.as_deref(), palette.as_ref())?;
                    opened = (local.text.clone(), local.design.clone());
                    entered = Some(Plan { styles: &opened.0, main: &opened.1, ..*root });
                }
            }
            if scopes.is_empty() && again.is_some_and(|page| page.skips(index, &b.kind)) {
                continue;
            }
            if matches!(b.kind, BlockKind::Heading(1)) && !ends.is_empty() {
                let kept = (&mut *work, &mut *stats, crew.as_mut());
                let into = (&mut list, &mut told, &mut *diagnostics);
                let first = |key: &Arc<str>| fresh(&mut seen, key);
                end_notes(story, worker, &mut ends, &sheets.room, kept, into, first)?;
            }
            let mut width = width;
            let flows = part_end.is_none() || later;
            if frame.is_none() && scopes.is_empty() && flows {
                let turns = matches!(b.kind, BlockKind::Heading(_))
                    && matches!(
                        local.text.of_in(b, &local.text.body).break_before,
                        PageBreak::Page | PageBreak::Odd | PageBreak::Even
                    );
                if sheets.waits(&local.sheet) {
                    let door = Door {
                        id,
                        section: before,
                        palette: palette.clone(),
                        seen: seen.clone(),
                        called: seen_notes.clone(),
                        ends: ends.clone(),
                        ordinal: source.ordinal(),
                    };
                    sheets.enter(&local.sheet, turns, &mut list, &mut notes);
                    if sheets.waits(&local.sheet) {
                        sheets.turn(&local.sheet, &mut list, &mut notes, door);
                    } else {
                        sheets.leave(Some(door));
                    }
                }
                width = sheets.room.measure;
            }
            let plan = entered.as_ref().filter(|_| flows && frame.is_none()).unwrap_or(story);
            // Only shaping gets an open measure. A long label must neither
            // wrap before fitting nor change the size of its frame.
            let measure = frame.map_or(width, |f| {
                if f.path.is_some() && !f.body.writing.vertical() {
                    crate::paragraph::baseline::OPEN
                } else {
                    f.measure
                }
            });
            let column_measure = if frame.is_some() { width } else { measure };
            let measure = scopes.last().map_or(measure, |(s, _)| s.measure());
            #[cfg(feature = "csl")]
            if authored {
                super::cited::append_list((plan, &local.design), id, true, &mut list, worker, measure, job.cancel)?;
            }
            if b.footnote.is_some() {
                continue;
            }
            let body = frame_body(plan, active.as_ref(), index);
            let enclosing = scopes.last().map_or(body, |(s, _)| &s.body);
            let ordinal = print.as_ref().and_then(|(_, ordinal)| *ordinal);
            let printed = print.is_some();
            let mut style = print.map_or_else(|| plan.styles.of_in(b, enclosing), |(style, _)| style);
            let kind = if ordinal.is_some() { LineRole::Generated } else { LineRole::Body };
            let semantic = role(b);
            let mut generated = None;
            match &b.kind {
                // Columns do not have columns of their own, unless a box is
                // between them.
                BlockKind::Begin(name)
                    if name.as_ref() == "columns"
                        && scopes.last().map_or(frame.is_some_and(|f| f.count > 1), |(s, _)| s.is_group()) =>
                {
                    flat.push(scopes.len());
                    continue;
                }
                BlockKind::End(name) if name.as_ref() == "columns" && flat.last() == Some(&scopes.len()) => {
                    flat.pop();
                    continue;
                }
                BlockKind::Begin(name)
                    if name.as_ref() == "columns"
                        // A frame holds its groups as a box does.
                        && (!scopes.is_empty()
                            || frame.is_some()
                            || active.is_none() && plan.styles.settings["layout"]["flowColumns"] != false) =>
                {
                    if scopes.len() >= 64 {
                        return Err(Error::Limit("callout nesting"));
                    }
                    let scope = inset::Scope::columns(
                        plan,
                        b,
                        id,
                        (measure, frame),
                        list.len(),
                        scopes.last().map(|(s, _)| s),
                        scopes.len() > 1,
                    );
                    scopes.push((scope, std::mem::take(&mut lists)));
                    names.push(Passage::new(None));
                    continue;
                }
                BlockKind::End(name)
                    if name.as_ref() == "columns" && scopes.last().is_some_and(|(s, _)| s.is_group()) =>
                {
                    names.pop();
                    if let Some((scope, outer)) = scopes.pop() {
                        scope.close(&mut list, Some(index));
                        lists = lists.leave(outer);
                    }
                    if scopes.is_empty() && active.is_none() {
                        list.append(&mut leaving);
                    }
                    continue;
                }
                BlockKind::Begin(name) if (boxes || synthetic) && inset::boxed(name) => {
                    if scopes.len() >= 64 {
                        return Err(Error::Limit("callout nesting"));
                    }
                    // A frame can be wider than the text of its page.
                    let inner = !scopes.is_empty() && frame.is_none();
                    let width = if inner { measure.min(sheets.room.wide) } else { measure };
                    let scope = inset::Scope::open(
                        plan,
                        worker,
                        b,
                        id,
                        (width, scopes.is_empty() && frame.is_none(), frame.is_some()),
                        list.len(),
                        diagnostics,
                    )?;
                    scope.append_statement(None, plan, worker, &mut list, diagnostics)?;
                    if let Some(end) = scope.frame.printed {
                        scope.close(&mut list, Some(end));
                        hidden_through = Some(end);
                        continue;
                    }
                    names.push(Passage::frame(&names, plan.styles, &scope.body, Some(&scope.text))?);
                    scopes.push((scope, std::mem::take(&mut lists)));
                    continue;
                }
                BlockKind::End(name) if (boxes || synthetic) && inset::boxed(name) => {
                    names.pop();
                    if let Some((scope, outer)) = scopes.pop() {
                        scope.append_statement(Some(id), plan, worker, &mut list, diagnostics)?;
                        scope.close(&mut list, Some(index));
                        lists = lists.leave(outer);
                    }
                    if scopes.is_empty() && active.is_none() {
                        list.append(&mut leaving);
                    }
                    continue;
                }
                BlockKind::Begin(_) => {
                    let mut passage = Passage::new(original);
                    let outer = Passage::innermost(&names).map(|(c, _)| c);
                    passage.container =
                        Container::open(plan.styles, b, enclosing, outer, frame_words(plan, &scopes, frame))?;
                    if let Some(c) = &passage.container
                        && frame.is_none()
                        && scopes.is_empty()
                        && c.before != 0.
                    {
                        margins.push(list.len(), c.before);
                    }
                    names.push(passage);
                    continue;
                }
                BlockKind::End(_) => {
                    // A paragraph took the closing margin with its style.
                    if let Some(c) = names.pop().and_then(|p| p.container)
                        && frame.is_none()
                        && scopes.is_empty()
                        && c.after != 0.
                        && !index
                            .checked_sub(1)
                            .and_then(|i| plan.chapters[chapter].block(i))
                            .is_some_and(|prev| matches!(prev.kind, BlockKind::Paragraph))
                    {
                        margins.push(list.len(), c.after);
                    }
                    continue;
                }
                #[cfg(feature = "csl")]
                BlockKind::Directive(name) if matches!(name.as_ref(), "references" | "bibliography") => continue,
                BlockKind::Directive(name) => {
                    if name.as_ref() == "strip" && c.comic(index).is_some() {
                        let full = frame.is_none() && scopes.is_empty();
                        let item = objects::strip::build(plan, worker, id, measure, full, job.cancel, diagnostics)?;
                        if full
                            && names.is_empty()
                            && let Content::Display(d) = &item.content
                            && let Some(crate::vdt::Object::Comic(board)) = d.object.as_deref()
                            && let Some(strip) = board.strip()
                        {
                            let place = plan.scopes.place(chapter, (palette.as_ref(), section.as_deref()));
                            active = super::flow::fixed::Prepared::comic(plan, id, Some(&strip.local), place)?;
                        }
                        list.push(item);
                        if let Some(p) = &mut active
                            && full
                        {
                            p.start = list.len();
                            p.opening = Some(Opening { local: local.clone(), ordinal: source.ordinal() });
                            lists.active = None;
                        }
                        continue;
                    }
                    if name.as_ref() == "page"
                        && let Some((fence, script)) = c.comic_entry(index)
                    {
                        list.push(Item::control(
                            id,
                            Control::Comic { fence, spread: script.is_spread(), text: None },
                            plan.styles,
                        ));
                        if frame.is_none() && scopes.is_empty() && names.is_empty() {
                            let place = plan.scopes.place(chapter, (palette.as_ref(), section.as_deref()));
                            active = super::flow::fixed::Prepared::comic(plan, id, None, place)?;
                            if let Some(p) = &mut active {
                                p.start = list.len();
                                p.opening = Some(Opening { local: local.clone(), ordinal: source.ordinal() });
                                lists.active = None;
                            }
                        }
                        continue;
                    }
                    // Between boxes, a line is one of the grid of the pages.
                    let line = if scopes.is_empty() && active.is_none() { &local.sheet.body } else { enclosing };
                    if let Some(item) = control(plan, id, b, name, line.text.leading) {
                        // One that only counts lines leaves the folios and
                        // the text around it as they are.
                        let idle = matches!(&item.content, Content::Control(Control::Number(n))
                            if n.start.is_none() && n.format.is_none());
                        let breaks = matches!(&item.content, Content::Control(Control::Break { target, .. })
                            if *target != PageBreak::Column);
                        if breaks && active.is_none() && scopes.is_empty() {
                            list.append(&mut leaving);
                        }
                        if !idle {
                            list.push(item);
                        }
                        continue;
                    }
                    if &**name == "toc" {
                        lists.active = None;
                        let flowing = frame.is_none() && scopes.is_empty();
                        let mut contents = super::contents::Layout { plan, worker, diagnostics, stats, job, flowing };
                        contents.append(&mut list, id, b, measure, body)?;
                        continue;
                    }
                    if &**name == "index" {
                        let which = b.attrs.get("index").map_or("", |s| s.trim());
                        if let Some(rows) = plan.outline.indexes.get(which) {
                            lists.active = None;
                            stats.measured +=
                                rows.append(&mut list, plan, worker, (id, b.length.utf16), measure, body)?;
                        }
                        continue;
                    }
                    if &**name == "glossary" {
                        if let Some(rows) = &plan.outline.glossary {
                            lists.active = None;
                            let room = super::glossary::Room {
                                width: measure,
                                body: enclosing,
                                frame: frame_words(plan, &scopes, frame),
                                flowing: frame.is_none() && scopes.is_empty(),
                                flush: opens_flush(plan, active.as_ref(), (chapter, index, b), &list, alone(&scopes)),
                            };
                            stats.measured +=
                                rows.append(&mut list, &mut margins, plan, worker, (id, b.length.utf16), room)?;
                        }
                        continue;
                    }
                    // The entries of a glossary print in its lists.
                    if &**name == "terms" {
                        continue;
                    }
                    diagnostics.push(
                        Diagnostic::warning("unsupported-directive", format!("no native placement for {name}"))
                            .at(c.range(index).unwrap()),
                    );
                    continue;
                }
                BlockKind::Score(_) => {
                    let measure = scopes.last().map_or(measure, |(s, _)| s.frame.inner);
                    list.extend(objects::score::systems(plan, b, id, measure, enclosing, diagnostics));
                    continue;
                }
                BlockKind::Resource(key) => {
                    let spec = plan.doc.block_resource(b);
                    if let Some(v) = spec.as_deref() {
                        let inline = objects::inline(plan.doc, key, v);
                        if !inline && plan.styles.start.known.contains_key(key) {
                            // It floats, and the book before this one shows it.
                            continue;
                        }
                        // A named floating resource is scheduled once.
                        // Repeated inline placements are independent.
                        if fresh(&mut seen, key) || frame.is_some() || inline {
                            // A block directive can name a float just like a
                            // citation. Measure it at the outer column and
                            // release it when the box closes. A fixed frame
                            // keeps its own explicit placements.
                            let (items, slot) = if !inline && frame.is_none() && !scopes.is_empty() {
                                (&mut leaving, objects::Measure::Column(column_measure))
                            } else {
                                (&mut list, resource_measure(&scopes, measure))
                            };
                            items.extend(objects::build(plan, worker, id, key, v, slot, frame)?);
                            objects::tell(worker, &mut told, c.range(index), diagnostics);
                        }
                    } else {
                        diagnostics.push(
                            if let Some(file) = b.model.as_ref().and_then(|v| v["file"].as_str()) {
                                Diagnostic::warning("gfm-image-unresolved", format!("no picture matches {file}"))
                            } else {
                                Diagnostic::warning("missing-resource", format!("no resource named {key}"))
                            }
                            .at(c.range(index).unwrap()),
                        )
                    }
                    continue;
                }
                BlockKind::Math(tex) => {
                    let tagged = plan.outline.numbering.tagged(id).unwrap_or(tex);
                    generated = Some(plan.outline.numbering.resolve(tagged));
                }
                _ => (),
            }
            let group = original.and_then(|b| Passage::group(&mut names, b));
            if !printed
                && matches!(b.kind, BlockKind::Paragraph)
                && !(b.verse && b.attrs.get("style").is_some_and(|k| plan.styles.named.contains_key(k.trim())))
                && let Some((container, closes)) = Passage::innermost(&names)
            {
                style = container.style.clone();
                // Reapply attributes inherited from the passage after
                // selecting its named face, language and text geometry.
                if let Some(lang) = &b.language
                    && lang != &style.text.language
                {
                    plan.styles.speak(Arc::make_mut(&mut style), lang);
                }
                if let Some(dir) = &b.direction {
                    Arc::make_mut(&mut style).rtl = dir.as_ref() == "rtl";
                }
                let previous = index.checked_sub(1).and_then(|i| c.block(i)).map(|p| &p.kind);
                let seat = Seat {
                    opens: matches!(previous, Some(BlockKind::Begin(name)) if name.as_ref() == "paragraphs"),
                    closes: closes && matches!(c.block(index + 1).map(|p| &p.kind), Some(BlockKind::End(_))),
                    own: closes,
                    flowing: frame.is_none() && scopes.is_empty(),
                };
                container.space(Arc::make_mut(&mut style), seat, enclosing.after);
            }
            if let Some(end) = explained::Explained::unprinted(c, index, &style) {
                hidden_through = Some(end);
                continue;
            }
            if style.hidden {
                if matches!(b.kind, BlockKind::Heading(_)) {
                    let title = plan.outline.styled(id, b, plan.labels, &style, worker, &mut vec![])?;
                    // One across the page keeps the measure of the column that opens it.
                    let across = style.span && frame.is_none() && scopes.is_empty();
                    let room = if across { sheets.room.main } else { measure };
                    let anchor = super::Anchor::new(title, b.length.utf16, &style, room, worker)?;
                    list.push(Item {
                        skip: 0.,
                        id,
                        role: semantic,
                        anchor: b.attrs.get("id").map(|s| s.as_str().into()),
                        style,
                        content: Content::HeadingAnchor(Arc::new(anchor)),
                    });
                }
                continue;
            }
            if matches!(b.kind, BlockKind::Math(_)) {
                style = Arc::new(style.equation(&plan.styles.settings["math"]));
            } else if matches!(b.kind, BlockKind::Paragraph)
                && style.first_indent != 0.
                && style.indent == 0.
                && opens_flush(plan, active.as_ref(), (chapter, index, b), &list, alone(&scopes))
            {
                Arc::make_mut(&mut style).first_indent = 0.;
            } else if matches!(b.kind, BlockKind::Heading(_)) {
                let body = if frame.is_none() && scopes.is_empty() { &plan.styles.body } else { enclosing };
                count_in(&mut style, b, plan.styles, body.text.size);
                place_attributes(&mut style, b, body.text.size);
            }
            // The frames of a composed page are fitted by trials. No rule moves
            // the breaks of their text.
            if frame.is_some() && (style.stacks.is_some() || style.spaces != Default::default()) {
                let s = Arc::make_mut(&mut style);
                (s.stacks, s.spaces) = (None, Default::default());
            }
            // In the text, `flow::lead` takes only the last line with it.
            if (frame.is_some() || !scopes.is_empty())
                && plan.styles.settings["math"]["keepWithLeadIn"] == true
                && c.block(index + 1).is_some_and(|p| matches!(p.kind, BlockKind::Math(_)))
            {
                Arc::make_mut(&mut style).keep_next = true;
            }

            if let Some(frame) = frame {
                if let Some(rtl) = frame.direction
                    && b.direction.is_none()
                    && style.rtl != rtl
                {
                    Arc::make_mut(&mut style).rtl = rtl;
                }
                if style.writing != frame.body.writing {
                    Arc::make_mut(&mut style).writing = frame.body.writing;
                }
            }
            let marker = if matches!(b.kind, BlockKind::ListItem(..)) {
                lists.marker(
                    worker,
                    plan,
                    id,
                    lists::Options {
                        label: None,
                        previous: None,
                        local: scopes
                            .last()
                            .map(|(scope, _)| &scope.lists)
                            .or_else(|| frame.and_then(|f| f.lists(plan.styles))),
                        area: source.ends_list(),
                        held: !scopes.is_empty() || frame.is_some(),
                    },
                    Arc::make_mut(&mut style),
                    job,
                )?
            } else {
                lists.active = None;
                None
            };
            if (frame.is_some() || !scopes.is_empty()) && style.span {
                Arc::make_mut(&mut style).span = false;
            }
            let listing = if matches!(b.kind, BlockKind::Code(_)) {
                let scope = inset::Scope::open(
                    plan,
                    worker,
                    b,
                    id,
                    (measure, false, frame.is_some()),
                    list.len(),
                    diagnostics,
                )?;
                style = scope.body.clone();
                Some(scope)
            } else {
                None
            };
            let verse = super::verse::Verse::resolve(plan.styles, b, &style);
            if let Some(verse) = &verse {
                verse.dress(Arc::make_mut(&mut style));
            }
            let width = listing.as_ref().map_or_else(
                || {
                    if style.span {
                        sheets.room.wide
                    } else if frame.is_none()
                        && scopes.is_empty()
                        && flows
                        && sheets.room.side_text
                        && verse.is_none()
                        && super::flow::turns::eligible(&semantic)
                    {
                        sheets.room.main
                    } else {
                        measure
                    }
                },
                |s| s.frame.inner,
            );
            if verse.is_some() && !style.writing.vertical() && scopes.is_empty() && frame.is_none() {
                Arc::make_mut(&mut style).poem = Some(width);
            }
            if matches!(b.kind, BlockKind::Paragraph)
                && verse.is_none()
                && let Some((scope, _)) = scopes.last()
            {
                scope.subcolumn(&mut style);
            }
            let mut text = if let Some(value) = generated {
                if matches!(b.kind, BlockKind::Math(_)) {
                    Text::display_math(&value, b.length.utf16, style.math.enabled)
                } else {
                    Text::plain(&value, 0)
                }
            } else if printed {
                b.text.clone()
            } else if inside && let Some(text) = source.passage(root, plan, id, &mut style, worker, diagnostics)? {
                text
            } else {
                plan.outline.styled(id, b, plan.labels, &style, worker, diagnostics)?
            };
            explained::cite(&mut text, c, index, style.callout_numbers.explain, &plan.styles.locale);
            if matches!(b.kind, BlockKind::Diagram(_))
                || b.text.spans.iter().any(|s| !cfg!(feature = "csl") && matches!(s.role, Inline::Citation(_)))
            {
                diagnostics.push(
                    Diagnostic::warning("specialized-source", "specialized content is present as source text")
                        .at(c.range(index).unwrap()),
                );
            }
            // A word bank in an editing view maps to the entire exercise.
            let length = if kind == LineRole::Body || text.editing { b.length.utf16 } else { text.units() };
            let generated = ordinal.map(|(ordinal, owner)| {
                Arc::new(Generated {
                    ordinal,
                    kind: GeneratedKind::Exercise(owner),
                    design: None,
                    text: text.clone(),
                    code: None,
                    before: false,
                    source: 0..0,
                })
            });
            let opening = if printed {
                None
            } else {
                opening::resolve(
                    plan.styles,
                    c,
                    index,
                    group,
                    active.as_ref().and_then(|p| p.opening_heading(index)),
                    !scopes.is_empty(),
                    &style,
                )
            };
            // Nothing before the end of the walk looks at the lines of a
            // paragraph of the main text.
            let mut hands = crew.as_mut().filter(|crew| {
                scopes.is_empty()
                    && frame.is_none()
                    && active.is_none()
                    && generated.is_none()
                    && matches!(b.kind, BlockKind::Paragraph | BlockKind::ListItem(..) | BlockKind::Quote)
                    && (verse.is_none() || work.unknown(id) || crew.has(id))
            });
            let mut marker = marker;
            let paragraph = if generated.is_some() {
                worker.text(&text, length, &style, &Measures::uniform(&width))?
            } else if let Some(verse) = verse {
                let first = BlockId { index: index - verse.index, ..id };
                if verse.index == 0 {
                    poem_style = style.clone();
                    let count = 1
                        + (index + 1..c.len())
                            .take_while(|&i| {
                                c.block(i)
                                    .is_some_and(|n| n.verse && n.model.as_ref().is_some_and(|m| m["stanza"] != 0))
                            })
                            .count();
                    let stanza = |i: usize| {
                        let n = c.block(i)?;
                        let id = BlockId { index: i, ..id };
                        let text = if i == index {
                            text.clone()
                        } else {
                            plan.outline.printed(id, n, plan.labels, &mut vec![])
                        };
                        Some(Stanza { text, length: n.length.utf16, rows: super::verse::rows(n) })
                    };
                    let stanzas = (index..index + count).filter_map(stanza).collect();
                    let poem = Poem { stanzas, settings: verse.settings, again: Default::default() };
                    match &mut hands {
                        Some(crew) => crew.poem(first, poem, poem_style.clone(), width),
                        None => work.poem(first, poem, (&poem_style, width), worker, stats)?,
                    }
                }
                if let Some(crew) = hands.as_mut().filter(|crew| crew.has(id)) {
                    crew.wait(id, marker.take(), verse.whole)
                } else {
                    let record = work.measured[id.chapter][id.index].as_ref().ok_or(Error::InvalidPosition)?;
                    let mut paragraph = record.paragraph.clone();
                    if verse.whole {
                        join(&mut paragraph);
                    }
                    paragraph
                }
            } else if let Some(crew) = hands {
                let input = Input { text, length, style: style.clone(), width };
                match work.known(id, &input, stats, opening.as_ref(), None) {
                    Some(known) => known,
                    None => {
                        crew.paragraph(id, input, opening);
                        crew.wait(id, marker.take(), false)
                    }
                }
            } else {
                work.measure(
                    id,
                    Input { text, length, style: style.clone(), width },
                    worker,
                    stats,
                    opening,
                    listing.as_ref().map(|_| crate::paragraph::listing::Options {
                        block: b,
                        styles: plan.styles,
                        cancel: job.cancel,
                    }),
                )?
            };
            if listing.is_some()
                && paragraph.lines.iter().any(|l| l.listing.as_ref().is_some_and(|v| v.clipped.is_some()))
            {
                diagnostics.push(
                    Diagnostic::warning("listing-clipped", "source listing clipped by the configured overflow policy")
                        .at(c.range(index).ok_or(Error::InvalidPosition)?),
                );
            }
            let waits = crew.as_ref().is_some_and(|crew| crew.has(id));
            if paragraph.lines.is_empty() && !waits {
                continue;
            }
            // Only a heading of the text itself takes whole lines of the grid.
            if let Some(lines) = style.line_span
                && matches!(b.kind, BlockKind::Heading(_))
                && scopes.is_empty()
                && frame.is_none()
                && super::headings::Head::resolve(&plan.styles.settings, b, &style).is_none()
            {
                let band = line_band(worker, &plan.styles.body, &paragraph, &style, lines)?;
                let s = Arc::make_mut(&mut style);
                (s.before, s.after, s.band) = (0., 0., Some(band));
            }
            let marker = marker.map(|m| m.place(&paragraph));
            let clean = work.measured[id.chapter][id.index]
                .as_ref()
                .is_some_and(|m| m.clean && Arc::ptr_eq(&m.paragraph.lines, &paragraph.lines));
            if !waits {
                check_known(plan, id, &paragraph, &style, clean, diagnostics)?;
            }
            // A box or a frame gives the design the measure of the heading,
            // whatever its span.
            let boxed = !scopes.is_empty() || frame.is_some();
            let content = if matches!(b.kind, BlockKind::Heading(_))
                && (boxed || part_end.is_none())
                && let Some(head) = super::headings::Head::resolve(&plan.styles.settings, b, &style)
            {
                let prepared = head.prepare(
                    plan,
                    id,
                    super::headings::Room { width, boxed },
                    paragraph,
                    work.heading_positions.get(&id).copied(),
                    worker,
                )?;
                if prepared.start_page && style.break_before == PageBreak::Auto {
                    Arc::make_mut(&mut style).break_before = PageBreak::Page;
                }
                Content::Designed(Arc::new(prepared))
            } else {
                Content::Text { paragraph, kind, marker, generated }
            };
            let settles = due.is_some() && active.is_none() && scopes.is_empty();
            let sheet = matches!(style.break_before, PageBreak::Page | PageBreak::Odd | PageBreak::Even);
            if settles && sheet {
                list.append(&mut leaving);
            }
            // The box of a listing without a line stands empty.
            if listing.is_none() || b.text.original(0) != Some(0) {
                list.push(Item {
                    skip: 0.,
                    id,
                    role: semantic,
                    style,
                    anchor: b.attrs.get("id").map(|s| s.as_str().into()),
                    content,
                });
            }
            if settles {
                list.append(&mut leaving);
                due = None;
            }
            if let Some(scope) = listing {
                scope.close(&mut list, Some(index));
            }
            // Words a number replaces cite nothing.
            for (i, span) in plan.outline.title(id, b).spans.iter().enumerate() {
                match &span.role {
                    Inline::Reference(key) => {
                        if let Some((key, resource)) = plan.outline.cited_float(plan.doc, key)
                            && fresh(&mut seen, key)
                        {
                            // A box, a group and a frame hold only what is
                            // put in them.
                            let leaves = frame.is_some() || !scopes.is_empty();
                            let slot = if leaves {
                                objects::Measure::Column(column_measure)
                            } else {
                                resource_measure(&scopes, measure)
                            };
                            let from = if frame.is_some() { outer } else { plan };
                            let object = objects::cited(from, worker, id, key, resource, slot, None)?;
                            if leaves {
                                leaving.extend(object)
                            } else {
                                list.extend(object)
                            }
                            objects::tell(worker, &mut told, c.range(index), diagnostics);
                        }
                    }
                    _ if plan.outline.links.call(id, i).is_some() || span.role.calls_note() => {
                        // A printed line may join several blocks, so its
                        // spans are not the ones the citations count.
                        let source = &c.block(index).ok_or(Error::InvalidPosition)?.text.spans;
                        let i = if printed { source.iter().position(|s| s.role == span.role).unwrap_or(i) } else { i };
                        // On a composed page the note band spans the content
                        // area independently of the citing frame's measure.
                        let width = if frame.is_some() {
                            active.as_ref().map_or(measure, |page| page.note_width())
                        } else {
                            // A note called in a box leaves it.
                            column_measure
                        };
                        let link = plan.outline.links.call(id, i);
                        let calm = frame.is_none() && active.is_none();
                        let from = if frame.is_some() { outer } else { plan };
                        for key in plan.outline.note_key(id, i, &span.role).into_iter().chain(link) {
                            let hands = crew.as_mut().filter(|_| calm);
                            if !seen_notes.insert((chapter, key.clone())) {
                                continue;
                            }
                            if gathered {
                                ends.push((key.clone(), id));
                            } else if let Some(item) =
                                note(from, worker, key, id, (width, width), Some((&mut *work, &mut *stats)), hands)?
                            {
                                sheet_notes.extend(frame.map(|_| item.id));
                                notes.push(item)
                            }
                        }
                    }
                    _ => (),
                }
            }
        }
        margins.settle(&mut list);
        fixed.finish(diagnostics);
        while let Some((scope, _)) = scopes.pop() {
            scope.close(&mut list, None);
        }
        list.append(&mut leaving);
        #[cfg(feature = "csl")]
        if let Some(index) = c.len().checked_sub(1) {
            super::cited::append_list(
                (plan, &local.design),
                BlockId { chapter, index },
                false,
                &mut list,
                worker,
                sheets.room.measure,
                job.cancel,
            )?;
        }
        if importing {
            if !imported {
                return Err(Error::Manifest("book.json: missing source fence for story".into()));
            }
            list.truncate(from);
            continue;
        }
        list.append(&mut notes);
        if !ends.is_empty() {
            let set = Plan { styles: &local.text, main: &local.design, ..*plan };
            let kept = (&mut *work, &mut *stats, crew.as_mut());
            let into = (&mut list, &mut told, &mut *diagnostics);
            let first = |key: &Arc<str>| fresh(&mut seen, key);
            end_notes(&set, worker, &mut ends, &sheets.room, kept, into, first)?;
        }
        if fresh_start && list.len() >= from {
            leaf(plan, chapter, from, &mut list);
        }
        if spill.is_some() || plan.only.is_some_and(|o| o.ends(chapter, &mut list)) {
            sheets.within(list.len());
            break;
        }
    }
    if !plan.main_measure {
        work.seen = seen;
    }
    routes.finish(&mut list)?;
    if let Some(crew) = crew
        && !crew.settle(&mut list, worker, work, stats)?
    {
        return Ok(None);
    }
    work.pages = Some(pages);
    job.send(Stage::Measure, count, Some(count))?;
    Ok(Some(sheets.runs(list)))
}

/// A chapter that prints nothing still has a page. The breaks and the page
/// numbers it asks for have no text to act on.
fn leaf(plan: &Plan<'_>, chapter: usize, from: usize, list: &mut Vec<Item>) {
    let idle =
        |i: &Item| matches!(i.content, Content::Control(Control::Break { .. } | Control::Skip(_) | Control::Number(_)));
    if list[from..].iter().all(idle) {
        list.truncate(from);
        list.push(Item::control(BlockId { chapter, index: 0 }, Control::Leaf, plan.styles));
    }
}

/// The lines of a verse that one line was too short for are read as one.
fn join(paragraph: &mut Paragraph) {
    for line in Arc::make_mut(&mut paragraph.lines).iter_mut().skip(1) {
        Arc::make_mut(line).joined = true;
    }
}

/// Whether nothing before asked for the resource.
fn first_use(seen: &mut BTreeMap<Arc<str>, usize>, key: &Arc<str>, chapter: usize) -> bool {
    let first = !seen.contains_key(key);
    if first {
        seen.insert(key.clone(), chapter);
    }
    first
}
