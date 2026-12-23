use super::{
    Content, Control, Item, Plan, Working, inset, objects,
    opening::{self, Passage},
    reuse::Input,
};
use crate::{
    Block, BlockId, BlockKind, Composer, Diagnostic, Error, Inline, Measures, Paragraph, ParagraphStyle, Result, Stage,
    Statistics,
    markup::Text,
    runtime::Job,
    style::PageBreak,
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
            .at(source),
        );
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

pub(super) mod lists;
use lists::Lists;

// The nearest callout supplies the resource's available width and its
// body typography, including for a figure inserted after a reference.
fn resource_measure(scopes: &[(inset::Scope, Lists)], width: f64) -> objects::Measure<'_> {
    match scopes.last() {
        Some((scope, _)) => objects::Measure::Inset(scope.measure(), &scope.body),
        None => objects::Measure::Column(width),
    }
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
    let mut generated = generated;
    let p = if generated.is_none() && b.footnote.is_some() {
        work.paragraph(target, Input { text, length: b.length.utf16, style: style.clone(), width }, worker, stats)?
    } else {
        let p = worker.text(&text, b.length.utf16, &style, &Measures::uniform(&width))?;
        // Keep the text addressed by the placed runs. A generated note
        // shares its source address with the citing paragraph, so it
        // cannot use that paragraph's cached reading. Leave the outline
        // unnumbered for the next pagination pass.
        if let Some(record) = generated.as_mut() {
            Arc::make_mut(record).text = text;
        }
        p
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
    let total = plan.outline.body_len(plan.chapters);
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
    let mut part_scope: Option<(crate::Styles, Arc<crate::PageStyle>)> = None;
    let mut pages = super::flow::Pages::new(plan);
    let page = &plan.styles.page;
    let frames = page.frames(0, plan.styles.body.rtl);
    let measure = frames.iter().map(|r| page.writing.measure(*r)).fold(f64::INFINITY, f64::min);
    let mut seen = BTreeSet::new();
    let mut seen_notes = BTreeSet::new();
    let mut routes = super::flow::fixed::Routes::default();
    let mut count = 0;
    let boxes = inset::first_style(plan).is_some();
    for (chapter, c) in plan.chapters.iter().enumerate() {
        if chapter > 0 && !c.is_empty() {
            list.push(Item::control(
                BlockId { chapter, index: 0 },
                Control::Break { target: PageBreak::Page, force: false, manual: false },
                plan.styles,
            ));
        }
        let mut fixed = super::flow::fixed::prepare(plan, chapter, diagnostics.len())?;
        let mut active = None::<super::flow::fixed::Prepared>;
        let mut hidden_through = None;
        let mut part_end = None;
        let mut names: Vec<Passage<'_>> = vec![];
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
        for (index, step) in plan.outline.body(c) {
            count += 1;
            if count % 32 == 1 {
                job.send(Stage::Measure, count - 1, Some(total))?
            } else {
                job.cancel.check()?
            }
            let id = BlockId { chapter, index };
            if hidden_through.is_some_and(|end| index <= end) {
                continue;
            }
            let scoped;
            let (story, width) = if part_end.is_some() && active.is_none() {
                let (styles, sheet) = part_scope.as_ref().unwrap();
                scoped = Plan { styles, ..*plan };
                (&scoped, sheet.writing.measure(sheet.content_area(0)))
            } else {
                (plan, measure)
            };
            let b = match step {
                super::BodyBlock::Authored(b) => b,
                super::BodyBlock::Picture(key) => {
                    if let Some(resource) = plan.doc.resource(key)
                        && seen.insert(key.clone())
                    {
                        let frame = active.as_ref().and_then(|p| p.format(index));
                        let width = frame.map_or(width, |f| f.measure);
                        let slot = resource_measure(&scopes, width);
                        list.extend(objects::cited(story, worker, id, key, resource, slot, frame)?);
                        lists.active = None;
                    }
                    continue;
                }
            };
            if matches!(&b.kind,BlockKind::Begin(s) if &**s=="part")
                && let Some(&end) = plan.outline.parts.get(&id)
            {
                if super::parts::hidden(plan.styles, b) {
                    hidden_through = Some(end);
                    continue;
                }
                // A fixed frame or box owns its own geometry. Only a
                // paired outer fence in the main flow opens a sheet.
                if active.is_none() && scopes.is_empty() {
                    if part_scope.is_none() {
                        let styles = plan.styles.part_body()?;
                        let sheet = Arc::new(styles.page.clone());
                        part_scope = Some((styles, sheet));
                    }
                    let (_, sheet) = part_scope.as_ref().unwrap();
                    list.push(Item::control(id, Control::Part(sheet.clone()), plan.styles));
                    part_end = Some(end);
                    lists.active = None;
                    names.push(Passage::new(None));
                    continue;
                }
            }
            if part_end == Some(index) {
                list.push(Item::control(id, Control::EndPart, plan.styles));
                lists.active = None;
                part_end = None;
                names.pop();
                continue;
            }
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
                if notes.is_empty() && routes.streaming() && plan.outline.parts.range(..=id).next_back().is_none() {
                    pages.offer(plan, worker, &list, job)?;
                }
                lists.active = None;
                continue;
            }
            // A missing or cyclic template leaves both delimiters in
            // ordinary flow. Keep the recovered text on sheets of its
            // own. The container still takes part in the name stack.
            if active.is_none()
                && scopes.is_empty()
                && matches!(&b.kind, BlockKind::Begin(n) | BlockKind::End(n) if &**n == "composedPage")
            {
                list.push(Item::control(id, Control::PageFence, plan.styles));
                lists.active = None;
            }
            let frame = active.as_ref().and_then(|p| p.format(index));
            let plan = story;
            let measure = frame.map_or(width, |f| f.measure);
            if matches!(b.kind, BlockKind::Heading(1)) && plan.styles.settings["footnotes"]["placement"] == "chapterEnd"
            {
                flush(&mut list, &mut notes);
            }
            let column_measure = measure;
            let measure = scopes.last().map_or(measure, |(s, _)| s.measure());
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
            let enclosing = scopes.last().map_or(body, |(s, _)| &s.body);
            let mut style = plan.styles.of_in(b, enclosing);
            let mut kind = LineRole::Body;
            let mut semantic = role(b);
            let mut generated = None;
            match &b.kind {
                BlockKind::Begin(name)
                    if name.as_ref() == "columns"
                        && active.is_none()
                        && (!scopes.is_empty() || plan.styles.settings["layout"]["flowColumns"] != false) =>
                {
                    if scopes.len() >= 64 {
                        return Err(Error::Limit("callout nesting"));
                    }
                    let scope = inset::Scope::columns(
                        plan,
                        b,
                        id,
                        measure,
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
                        lists = outer;
                    }
                    continue;
                }
                BlockKind::Begin(name) if boxes && inset::boxed(name) => {
                    if scopes.len() >= 64 {
                        return Err(Error::Limit("callout nesting"));
                    }
                    let width = if scopes.is_empty() {
                        measure
                    } else {
                        measure.min(page.writing.measure(page.content_area(0)))
                    };
                    let scope = inset::Scope::open(plan, worker, b, id, width, list.len(), diagnostics)?;
                    scope.append_statement(None, plan, worker, &mut list, diagnostics)?;
                    scopes.push((scope, std::mem::take(&mut lists)));
                    names.push(Passage::new(None));
                    continue;
                }
                BlockKind::End(name) if boxes && inset::boxed(name) => {
                    names.pop();
                    if let Some((scope, outer)) = scopes.pop() {
                        scope.append_statement(Some(id), plan, worker, &mut list, diagnostics)?;
                        scope.close(&mut list, Some(index));
                        lists = outer;
                    }
                    continue;
                }
                BlockKind::Begin(_) => {
                    names.push(Passage::new(Some(b)));
                    continue;
                }
                BlockKind::End(_) => {
                    names.pop();
                    continue;
                }
                #[cfg(feature = "csl")]
                BlockKind::Directive(name) if matches!(name.as_ref(), "references" | "bibliography") => continue,
                BlockKind::Directive(name) => {
                    if name.as_ref() == "strip" && c.comic(index).is_some() {
                        let full = frame.is_none() && scopes.is_empty();
                        list.push(objects::strip::build(plan, worker, id, measure, full, job.cancel, diagnostics)?);
                        continue;
                    }
                    if name.as_ref() == "page"
                        && let Some((fence, script)) = c.comic_entry(index)
                    {
                        list.push(Item::control(id, Control::Comic { fence, spread: script.is_spread() }, plan.styles));
                        continue;
                    }
                    if let Some(item) = control(plan, id, b, name, enclosing.text.leading) {
                        list.push(item);
                        continue;
                    }
                    if &**name == "toc" {
                        lists.active = None;
                        let mut contents = super::contents::Layout { plan, worker, diagnostics, stats, job };
                        contents.append(&mut list, id, b, measure, body)?;
                        continue;
                    }
                    let value = plan.outline.generated(name, plan.labels);
                    if value.is_empty() {
                        if name.as_ref() != "index" {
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
                        if seen.insert(key.clone()) || frame.is_some() || objects::inline(plan, key, v) {
                            list.extend(objects::build(
                                plan,
                                worker,
                                id,
                                key,
                                v,
                                resource_measure(&scopes, measure),
                                frame,
                            )?);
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
            let group = Passage::group(&mut names, b);
            if matches!(b.kind, BlockKind::Paragraph)
                && let Some(local) = names.iter().rev().filter_map(|s| s.name).find_map(|s| plan.styles.named.get(s))
            {
                style = local.clone();
                // Reapply attributes inherited from the passage after
                // selecting its named face, language and text geometry.
                if let Some(lang) = &b.language
                    && lang != &style.text.language
                {
                    let s = Arc::make_mut(&mut style);
                    s.text.language = lang.clone();
                    s.dictionary = lang.clone();
                    s.rtl = crate::style::rtl(lang);
                }
                if let Some(dir) = &b.direction {
                    Arc::make_mut(&mut style).rtl = dir.as_ref() == "rtl";
                }
                // Inside a named passage the outer margins belong only
                // to the boundaries. Adjacent children use spaceBetween.
                if index > 0
                    && c.block(index - 1).is_some_and(|prev| matches!(prev.kind, BlockKind::Paragraph))
                    && style.before != 0.
                {
                    Arc::make_mut(&mut style).before = 0.;
                }
                let after = match c.block(index + 1).map(|next| &next.kind) {
                    Some(BlockKind::Paragraph) => local.between,
                    Some(BlockKind::End(name))
                        if name.as_ref() == "paragraphs" && local.collapse_containers && local.after >= 0. =>
                    {
                        local.after.max(enclosing.after)
                    }
                    _ => local.after,
                };
                if after != style.after {
                    Arc::make_mut(&mut style).after = after;
                }
            }
            if style.hidden {
                if matches!(b.kind, BlockKind::Heading(_)) {
                    list.push(Item {
                        id,
                        role: semantic,
                        anchor: b.attrs.get("id").map(|s| s.as_str().into()),
                        style,
                        content: Content::HeadingAnchor,
                    });
                }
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
                        label: exercise.and_then(|s| s.marker.as_deref()),
                        previous: None,
                        local: scopes
                            .last()
                            .map(|(scope, _)| &scope.lists)
                            .or_else(|| frame.and_then(|f| f.lists(plan.styles))),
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
                let scope = inset::Scope::open(plan, worker, b, id, measure, list.len(), diagnostics)?;
                style = scope.body.clone();
                Some(scope)
            } else {
                None
            };
            let width = listing.as_ref().map_or_else(
                || {
                    if style.span {
                        page.writing.measure(page.content_area(0))
                    } else if frame.is_none()
                        && scopes.is_empty()
                        && part_end.is_none()
                        && page.side.is_some()
                        && page.side_text
                        && super::flow::turns::eligible(&semantic)
                    {
                        page.writing.measure(frames[0])
                    } else {
                        measure
                    }
                },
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
            let opening = opening::resolve(
                plan.styles,
                c,
                index,
                group,
                active.as_ref().and_then(|p| p.opening_heading(index)),
                !scopes.is_empty(),
                &style,
            );
            let paragraph = work.measure(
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
            let marker = marker.map(|m| m.place(&paragraph));
            check(plan, id, &paragraph, &style, diagnostics)?;
            let content = if matches!(b.kind, BlockKind::Heading(_))
                && frame.is_none()
                && scopes.is_empty()
                && part_end.is_none()
                && let Some(head) = super::headings::Head::resolve(&plan.styles.settings, b, &style)
            {
                let prepared =
                    head.prepare(plan, id, width, paragraph, work.heading_positions.get(&id).copied(), worker)?;
                if prepared.start_page && style.break_before == PageBreak::Auto {
                    Arc::make_mut(&mut style).break_before = PageBreak::Page;
                }
                Content::Designed(Arc::new(prepared))
            } else {
                Content::Text { paragraph, kind, marker, generated: None }
            };
            list.push(Item {
                id,
                role: semantic,
                style,
                anchor: b.attrs.get("id").map(|s| s.as_str().into()),
                content,
            });
            if let Some(scope) = listing {
                scope.close(&mut list, Some(index));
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
                            let slot = resource_measure(&scopes, measure);
                            list.extend(objects::cited(plan, worker, id, key, resource, slot, frame)?);
                        }
                    }
                    Inline::Footnote(_) | Inline::Citation(_) => {
                        // On a composed page the note band spans the content
                        // area independently of the citing frame's measure.
                        let width = if plan.styles.settings["footnotes"]["placement"] != "chapterEnd" && frame.is_some()
                        {
                            active.as_ref().map_or(measure, |page| page.note_width())
                        } else if scopes.iter().any(|(s, _)| s.is_group()) {
                            column_measure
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
            scope.close(&mut list, None);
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
