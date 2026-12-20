use super::{Content, Control, Item, Plan, Working, inset, objects, outline::number, reuse::Input};
use crate::{
    Alignment, Block, BlockId, BlockKind, Composer, Diagnostic, Error, Inline, Line, Measures, Paragraph,
    ParagraphStyle, Result, Stage, Statistics,
    markup::{ListKind, Text},
    runtime::Job,
    style::{PageBreak, dim},
    vdt::{LineRole, Role},
};
use std::collections::BTreeSet;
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
    let source = plan.chapters[id.chapter].range(id.index).ok_or(Error::InvalidPosition)?;
    if p.substituted {
        if plan.strict {
            return Err(Error::MissingFont(style.text.family.to_string()));
        }
        diagnostics.push(
            Diagnostic::warning("font-substitution", format!("using a registered fallback for {}", style.text.family))
                .at(source),
        );
    }
    check_equations(p, |d| diagnostics.push(d.at(source)));
    let missing: usize = p.lines.iter().map(|l| l.missing_glyphs()).sum();
    if missing > 0 {
        if plan.strict {
            return Err(Error::MissingFont(format!("{missing} missing glyphs in {}", style.text.family)));
        }
        diagnostics.push(Diagnostic::warning("missing-glyphs", format!("{missing} glyphs are missing")).at(source));
    }
    if p.emergency {
        diagnostics
            .push(Diagnostic::warning("emergency-break", "an overwide word required emergency wrapping").at(source))
    }
    Ok(())
}

#[derive(Default)]
struct Lists {
    counters: [u32; 9],
    widths: [f64; 9],
    active: Option<(bool, usize)>,
    previous_spacing: f64,
    callout: Option<serde_json::Value>,
}
impl Lists {
    fn marker(
        &mut self,
        worker: &mut Composer,
        plan: &Plan<'_>,
        b: &Block,
        label_override: Option<&str>,
        style: &mut ParagraphStyle,
        ends: bool,
    ) -> Result<Option<Arc<Line>>> {
        let BlockKind::ListItem(kind, level, explicit) = b.kind else {
            self.active = None;
            return Ok(None);
        };
        let ordered = kind == ListKind::Ordered;
        let key = if ordered { "orderedLists" } else { "unorderedLists" };
        let v = self.callout.as_ref().unwrap_or(&plan.styles.settings[key]);
        let depth = usize::from(level.saturating_sub(1)).min(8);
        let base = &plan.styles.settings[key];
        let level = base["levels"].as_array().and_then(|levels| levels.get(depth)).unwrap_or(base);
        let mut overrides = None;
        if let Some(local) = &self.callout {
            let mut cfg = level.clone();
            for (name, attr) in [
                ("bulletFontFamily", "fontFamily"),
                ("bulletFontWeight", "fontWeight"),
                ("bulletFontSize", "fontSize"),
                ("bulletChar", "bulletChar"),
                ("color", "color"),
            ] {
                if !local[name].is_null() && local[name] != base[attr] && (!ordered || name == "color") {
                    cfg[attr] = local[name].clone();
                }
            }
            overrides = Some(cfg);
        }
        let settings = overrides.as_ref().unwrap_or(level);
        let previous = self.active;
        let fresh = self.active.is_none_or(|(was, old)| was != ordered || depth > old);
        if fresh {
            self.counters[depth] = 0;
            self.widths[depth] = 0.0;
        }
        self.active = Some((ordered, depth));
        self.counters[depth] = explicit.unwrap_or_else(|| self.counters[depth].saturating_add(1));
        let label = match kind {
            ListKind::Ordered => format!(
                "{}{}{}",
                settings["prefix"].as_str().unwrap_or(""),
                number(i64::from(self.counters[depth]), settings["numberFormat"].as_str().unwrap_or("decimal")),
                settings["separator"].as_str().unwrap_or(".")
            ),
            ListKind::Task(done) => {
                if done {
                    "☑".into()
                } else {
                    "☐".into()
                }
            }
            ListKind::Bullet => settings["bulletChar"].as_str().unwrap_or("•").to_owned(),
        };
        let page = &plan.styles.page;
        let mut marker = style.overlay(settings, page)?;
        marker.first_indent = 0.0;
        marker.indent = 0.0;
        marker.inset = 0.0;
        marker.end_inset = None;
        marker.align = Alignment::Left;
        marker.hyphenate = false;
        marker.runt.0 = 0.0;
        let p = worker.plain(label_override.unwrap_or(&label), &marker, page.width)?;
        let Some(line) = p.lines.first() else { return Ok(None) };
        let px = |name: &str| dim(&v[name], page.dpi, style.text.size, 0.0);
        self.widths[depth] = self.widths[depth].max(line.natural);
        let offset = self.widths[..=depth].iter().sum::<f64>() + (px("indent") + px("gap")) * (depth + 1) as f64;
        style.first_indent = offset;
        style.indent = if v["hangingIndent"] != false { offset } else { 0.0 };
        // A change of marker resets its counter, but adjacent items still share
        // a single vertical list. The shallower item determines their gap.
        let spacing = px("itemSpacing");
        style.before = match previous {
            None => px("marginTop"),
            Some((_, old)) if depth < old => spacing,
            Some(_) => self.previous_spacing,
        };
        self.previous_spacing = spacing;
        style.after = if ends { px("marginBottom") } else { 0.0 };
        style.snap = ends;
        // The text starts one gap after the widest marker in the track.
        // Retain the individual marker's position, including parent tracks
        // and right alignment of narrower list numbers.
        let mut placed = line.clone();
        let marker_start = offset - px("gap") - line.natural;
        if marker_start.abs() > 1e-8 {
            Arc::make_mut(&mut placed).offset = marker_start;
        }
        Ok(Some(placed))
    }
}

fn control(plan: &Plan<'_>, id: BlockId, b: &Block, name: &str) -> Option<Item> {
    let attr = |key: &str| b.attrs.get(key).map(String::as_str);
    let command = match name {
        "pagebreak" => Control::Break(match attr("parity") {
            Some("odd" | "recto" | "always-odd") => PageBreak::Odd,
            Some("even" | "verso" | "always-even") => PageBreak::Even,
            _ => PageBreak::Page,
        }),
        "columnbreak" => Control::Break(PageBreak::Column),
        "numbering" => Control::Number {
            start: attr("start").or_else(|| attr("startAt")).and_then(|s| s.parse().ok()).unwrap_or(1),
            format: attr("format").unwrap_or("decimal").to_owned(),
        },
        "space" => Control::Skip(
            attr("lines")
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|n| n.is_finite())
                .unwrap_or(1.0)
                .clamp(0.0, 10000.0)
                * plan.styles.body.text.leading,
        ),
        _ => return None,
    };
    Some(Item::control(id, command, plan.styles))
}

fn note(
    plan: &Plan<'_>,
    worker: &mut Composer,
    key: &Arc<str>,
    id: BlockId,
    width: f64,
    work: &mut Working<'_>,
    stats: &mut Statistics,
) -> Result<Option<Item>> {
    let Some(&target) = plan.outline.notes.get(&(id.chapter, key.clone())) else { return Ok(None) };
    let b = plan.chapters[target.chapter].block(target.index).unwrap();
    let n = &plan.outline.note_numbers[&(id.chapter, key.clone())];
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
        if b.text.value.chars().chain(n.chars()).any(|c| matches!(c,'\u{3040}'..='\u{9fff}'|'\u{ac00}'..='\u{d7a3}')) {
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
    let resolved = generated
        .as_ref()
        .map_or_else(|| plan.outline.text(target, b, plan.labels, plan.exercises, &mut vec![]), |g| g.text.clone());
    let text = resolved.note(n, gap, !inline);
    if let Some(dir) = b.attrs.get("dir") {
        Arc::make_mut(&mut style).rtl = dir == "rtl";
    }
    // Generated notes can share the citing paragraph's BlockId. Only
    // authored definitions own an independent measurement cache slot.
    let p = if generated.is_none() && b.footnote.is_some() {
        work.paragraph(target, Input { text, length: b.length.utf16, style: style.clone(), width }, worker, stats)?
    } else {
        worker.text(&text, b.length.utf16, &style, &Measures::uniform(&width))?
    };
    if p.lines.is_empty() {
        return Ok(None);
    }
    Ok(Some(Item {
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

pub(super) fn all(
    plan: &Plan<'_>,
    worker: &mut Composer,
    diagnostics: &mut Vec<Diagnostic>,
    stats: &mut Statistics,
    work: &mut Working<'_>,
    job: &mut Job<'_>,
) -> Result<Vec<Item>> {
    let total: usize = plan.chapters.iter().map(|c| c.len()).sum();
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
    let mut pages = super::flow::Pages::new(plan);
    let page = &plan.styles.page;
    let frames = page.frames(0, plan.styles.body.rtl);
    let measure = frames.iter().map(|r| page.writing.measure(*r)).fold(f64::INFINITY, f64::min);
    let mut seen = BTreeSet::new();
    let mut seen_notes = BTreeSet::new();
    let mut routes = super::flow::fixed::Routes::default();
    let mut count = 0;
    for (chapter, c) in plan.chapters.iter().enumerate() {
        if chapter > 0 && !c.is_empty() {
            list.push(Item::control(BlockId { chapter, index: 0 }, Control::Break(PageBreak::Page), plan.styles));
        }
        let mut fixed = super::flow::fixed::prepare(plan, chapter, diagnostics.len())?;
        let mut active = None::<super::flow::fixed::Prepared>;
        let mut names: Vec<Option<&str>> = vec![];
        let mut lists = Lists::default();
        let mut scopes: Vec<(inset::Scope, Lists)> = Vec::new();
        let mut notes = vec![];
        let flush = |items: &mut Vec<Item>, notes: &mut Vec<Item>| {
            if plan.styles.settings["footnotes"]["placement"] == "chapterEnd" {
                let end = notes.len();
                for (i, n) in notes.iter_mut().enumerate() {
                    let style = Arc::make_mut(&mut n.style);
                    style.snap = i + 1 == end;
                    if i > 0 {
                        style.before = 0.;
                    }
                    if style.snap {
                        style.after = 0.;
                    }
                }
            }
            items.append(notes);
        };
        for (index, b) in c.blocks().enumerate() {
            count += 1;
            if count % 32 == 1 {
                job.send(Stage::Measure, count - 1, Some(total))?
            } else {
                job.cancel.check()?
            }
            let id = BlockId { chapter, index };
            if let Some(mut page) = fixed.at(index, b)? {
                if scopes.is_empty() {
                    page.start = list.len();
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
                let trials = super::flow::fixed::Trials::new(plan, &mut routes, work, worker, stats);
                active.take().unwrap().finish(plan, &mut list, diagnostics, job, trials)?;
                if notes.is_empty() && routes.streaming() {
                    pages.offer(plan, worker, &list, job)?;
                }
                lists.active = None;
                continue;
            }
            let frame = active.as_ref().and_then(|p| p.format(index));
            let measure = frame.map_or(measure, |f| f.measure);
            if matches!(b.kind, BlockKind::Heading(1)) && plan.styles.settings["footnotes"]["placement"] == "chapterEnd"
            {
                flush(&mut list, &mut notes);
            }
            let measure = scopes.last().map_or(measure, |(s, _)| s.frame.inner);
            #[cfg(feature = "csl")]
            super::cited::append_list(plan, id, true, &mut list, worker, measure, job.cancel)?;
            let exercise = plan.exercises.blocks.get(&id);
            if let Some(index) = exercise.and_then(|s| s.grid) {
                let ex = plan.exercises.at(id).ok_or(Error::InvalidPosition)?;
                let grid = &ex.grids[index];
                if !grid.unplaced.is_empty() {
                    diagnostics.push(
                        Diagnostic::warning(
                            "unplaced-words",
                            format!("{} words did not fit the exercise grid", grid.unplaced.len()),
                        )
                        .at(c.range(id.index).unwrap()),
                    );
                }
                list.push(super::activities::grid(plan, worker, id, ex, grid, measure, job.cancel)?);
                lists.active = None;
            }
            if exercise.is_some_and(|s| s.hidden) {
                continue;
            }
            if b.footnote.is_some() {
                continue;
            }
            let body = frame.map_or(&plan.styles.body, |f| &f.body);
            let mut style = plan.styles.of_in(b, scopes.last().map_or(body, |(s, _)| &s.body));
            let mut kind = LineRole::Body;
            let mut semantic = role(b);
            let mut generated = None;
            match &b.kind {
                BlockKind::Begin(name) if inset::boxed(name) => {
                    if scopes.len() >= 64 {
                        return Err(Error::Limit("callout nesting"));
                    }
                    let width = if scopes.is_empty() {
                        measure
                    } else {
                        measure.min(page.writing.measure(page.content_area(0)))
                    };
                    let scope = inset::Scope::open(plan, worker, b, id, width, list.len(), diagnostics)?;
                    let inner = Lists { callout: Some(scope.lists.clone()), ..Lists::default() };
                    scopes.push((scope, std::mem::replace(&mut lists, inner)));
                    names.push(None);
                    continue;
                }
                BlockKind::End(name) if inset::boxed(name) => {
                    names.pop();
                    if let Some((scope, outer)) = scopes.pop() {
                        scope.close(&mut list);
                        lists = outer;
                    }
                    continue;
                }
                BlockKind::Begin(_) => {
                    names.push(b.attrs.get("style").map(String::as_str));
                    continue;
                }
                BlockKind::End(_) => {
                    names.pop();
                    continue;
                }
                #[cfg(feature = "csl")]
                BlockKind::Directive(name) if matches!(name.as_ref(), "references" | "bibliography") => continue,
                BlockKind::Directive(name) => {
                    if let Some(item) = control(plan, id, b, name) {
                        list.push(item);
                        continue;
                    }
                    let value = plan.outline.generated(name, plan.labels);
                    if value.is_empty() {
                        if !matches!(name.as_ref(), "toc" | "index") {
                            diagnostics.push(
                                Diagnostic::warning("unsupported-directive", format!("no native placement for {name}"))
                                    .at(c.range(index).unwrap()),
                            )
                        }
                        continue;
                    }
                    generated = Some(value);
                    kind = LineRole::Generated;
                    semantic = Role::Navigation;
                }
                BlockKind::Resource(key) => {
                    let spec = plan.doc.block_resource(b);
                    if let Some(v) = spec.as_deref() {
                        // A named floating resource is scheduled once.
                        // Repeated inline placements are independent.
                        if seen.insert(key.clone()) || objects::inline(plan, key, v) {
                            list.extend(objects::build(plan, worker, id, key, v, measure)?);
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
            if let Some(local) = names.iter().rev().flatten().find_map(|s| plan.styles.named.get(*s)) {
                style = local.clone();
                if matches!(b.kind, BlockKind::Paragraph) {
                    // Inside a named passage the outer margins belong only
                    // to the boundaries. Adjacent children use spaceBetween.
                    if index > 0
                        && c.block(index - 1).is_some_and(|prev| matches!(prev.kind, BlockKind::Paragraph))
                        && style.before != 0.
                    {
                        Arc::make_mut(&mut style).before = 0.;
                    }
                    if c.block(index + 1).is_some_and(|next| matches!(next.kind, BlockKind::Paragraph))
                        && style.after != style.between
                    {
                        Arc::make_mut(&mut style).after = local.between;
                    }
                }
            }
            if style.hidden {
                continue;
            }
            if matches!(b.kind, BlockKind::Math(_)) {
                style = Arc::new(style.equation(&plan.styles.settings["math"]));
            } else if b.continues
                || (index > 0
                    && plan.styles.settings["math"]["indentAfterDisplay"] == false
                    && c.block(index - 1).is_some_and(|p| matches!(p.kind, BlockKind::Math(_))))
            {
                Arc::make_mut(&mut style).first_indent = 0.;
            } else if let BlockKind::Heading(_) = b.kind {
            } else if index > 0
                && c.block(index - 1).is_some_and(|prev| matches!(prev.kind, BlockKind::Heading(_)))
                && plan.styles.settings["bodyText"]["indentAfterHeading"] == false
            {
                Arc::make_mut(&mut style).first_indent = 0.0;
            }
            if plan.styles.settings["math"]["keepWithLeadIn"] == true
                && c.block(index + 1).is_some_and(|p| matches!(p.kind, BlockKind::Math(_)))
            {
                Arc::make_mut(&mut style).keep_next = true;
            }
            let ends = c.block(index + 1).is_none_or(|n| !matches!(n.kind, BlockKind::ListItem(..)));
            let marker = if matches!(b.kind, BlockKind::ListItem(..)) {
                lists.marker(
                    worker,
                    plan,
                    b,
                    exercise.and_then(|s| s.marker.as_deref()),
                    Arc::make_mut(&mut style),
                    ends,
                )?
            } else {
                lists.active = None;
                None
            };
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
            if (frame.is_some() || !scopes.is_empty()) && style.span {
                Arc::make_mut(&mut style).span = false;
            }
            let listing = if matches!(b.kind, BlockKind::Code(_)) {
                let scope = inset::Scope::open(plan, worker, b, id, measure, list.len(), diagnostics)?;
                style = scope.body.clone();
                Some(scope)
            } else {
                None
            };
            let width = listing.as_ref().map_or_else(
                || if style.span { page.writing.measure(page.content_area(0)) } else { measure },
                |s| s.frame.inner,
            );
            let text = if let Some(value) = generated {
                if matches!(b.kind, BlockKind::Math(_)) {
                    Text::display_math(&value, b.length.utf16, style.math.enabled)
                } else {
                    Text::plain(&value, 0)
                }
            } else {
                plan.outline.text(id, b, plan.labels, plan.exercises, diagnostics)
            };
            if matches!(b.kind, BlockKind::Score(_) | BlockKind::Diagram(_))
                || b.text.spans.iter().any(|s| !cfg!(feature = "csl") && matches!(s.role, Inline::Citation(_)))
            {
                diagnostics.push(
                    Diagnostic::warning("specialized-source", "specialized content is present as source text")
                        .at(c.range(index).unwrap()),
                );
            }
            let length = if kind == LineRole::Body { b.length.utf16 } else { text.units() };
            let paragraph = work.measure(
                id,
                Input { text, length, style: style.clone(), width },
                worker,
                stats,
                listing.as_ref().map(|_| crate::paragraph::listing::Options {
                    block: b,
                    styles: plan.styles,
                    cancel: job.cancel,
                }),
            )?;
            if listing.is_some()
                && paragraph.lines.iter().any(|l| l.listing.as_ref().is_some_and(|v| v.clipped.is_some()))
            {
                diagnostics.push(
                    Diagnostic::warning("listing-clipped", "source listing clipped by the configured overflow policy")
                        .at(c.range(index).ok_or(Error::InvalidPosition)?),
                );
            }
            if paragraph.lines.is_empty() {
                continue;
            }
            check(plan, id, &paragraph, &style, diagnostics)?;
            list.push(Item {
                id,
                role: semantic,
                style,
                anchor: b.attrs.get("id").map(|s| s.as_str().into()),
                content: Content::Text { paragraph, kind, marker, generated: None },
            });
            if let Some(scope) = listing {
                scope.close(&mut list);
            }
            if let Some(slot) = exercise.and_then(|s| s.answer) {
                let ex = plan.exercises.at(id).ok_or(Error::InvalidPosition)?;
                list.push(super::activities::area(plan, worker, id, ex, &ex.slots[slot], measure, job.cancel)?);
            }
            for (i, span) in b.text.spans.iter().enumerate() {
                match &span.role {
                    Inline::Reference(key) => {
                        if let Some((key, resource)) = plan.outline.cited_float(plan.doc, key)
                            && seen.insert(key.clone())
                        {
                            list.extend(objects::build(plan, worker, id, key, resource.metadata(), measure)?);
                        }
                    }
                    Inline::Footnote(_) | Inline::Citation(_) => {
                        // On a composed page the note band spans the content
                        // area independently of the citing frame's measure.
                        let width = if plan.styles.settings["footnotes"]["placement"] != "chapterEnd" && frame.is_some()
                        {
                            active.as_ref().map_or(measure, |page| page.note_width())
                        } else {
                            measure
                        };
                        if let Some(key) = plan.outline.note_key(id, i, &span.role)
                            && seen_notes.insert((chapter, key.clone()))
                            && let Some(item) = note(plan, worker, key, id, width, work, stats)?
                        {
                            notes.push(item)
                        }
                    }
                    _ => (),
                }
            }
        }
        fixed.finish(diagnostics);
        while let Some((scope, _)) = scopes.pop() {
            scope.close(&mut list);
        }
        #[cfg(feature = "csl")]
        if let Some(index) = c.len().checked_sub(1) {
            super::cited::append_list(plan, BlockId { chapter, index }, false, &mut list, worker, measure, job.cancel)?;
        }
        flush(&mut list, &mut notes);
    }
    routes.finish(&mut list)?;
    work.pages = Some(pages);
    job.send(Stage::Measure, count, Some(count))?;
    Ok(list)
}
