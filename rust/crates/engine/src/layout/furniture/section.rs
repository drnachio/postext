//! Resolve standalone lesson pages once, before the VDT is delivered.
//! The classification must be independent of preflight options and formats.
use super::{Decoration, DecorationSource, Design, Master, Page, Plan, RunningElement, RunningOwner};
use crate::vdt::{Role, SectionContent};

pub(super) fn page_element(master: &Master<'_>, ordinal: usize) -> bool {
    matches!(master.owner, RunningOwner::Heading(_)) && master.elements[ordinal]["placement"]["anchor"]["to"] == "page"
}

fn title_matches(text: &str, title: &str) -> bool {
    fn words(s: &str) -> impl Iterator<Item = impl Iterator<Item = char> + '_> {
        s.split_whitespace().map(|word| word.chars().flat_map(char::to_uppercase))
    }
    let mut expected = words(title);
    words(text).all(|word| expected.next().is_some_and(|other| other.eq(word))) && expected.next().is_none()
}

fn editorial(template: &str) -> bool {
    if !template.contains('{') {
        return template.chars().any(char::is_alphabetic);
    }
    !["{pageNumber}", "{pageCount}", "{totalPages}", "{bookTotalPages}"].iter().any(|field| template.contains(field))
        && crate::config::design_text_literal(template).chars().any(char::is_alphabetic)
}

pub(super) fn opener<'a>(plan: &Plan<'a>, page: &Page) -> Option<(usize, u8, &'a str)> {
    let section = page.section.as_ref()?;
    let [fragment] = &*page.fragments else { return None };
    let Role::Heading(level) = fragment.role else { return None };
    if fragment.block != section.block || !fragment.hidden || fragment.parent.is_some() {
        return None;
    }
    let block = plan.chapters[section.block.chapter].block(section.block.index)?;
    let title = plan.outline.title(section.block, block).value.trim();
    (!title.is_empty()).then_some((section.index, level, title))
}

pub(super) fn identify(plan: &Design<'_>, elements: &mut [RunningElement], paint: &[(Decoration, DecorationSource)]) {
    if !elements.iter().any(|e| e.content.is_some()) {
        return;
    }
    if let Some((index, level, title)) = plan.opener {
        let style = &plan.styles.settings["headingStyles"][index];
        let mut headings = 0;
        let mut others = 0;
        for entry in elements.iter_mut() {
            if entry.owner != RunningOwner::Heading(index) {
                entry.content = None;
                continue;
            }
            let slot = if matches!(entry.source, DecorationSource::Header(_)) { "header" } else { "footer" };
            let settings = &style[slot]["elements"][entry.ordinal];
            if settings["placement"]["anchor"]["to"] != "page" {
                entry.content = None;
                continue;
            }
            if let Some(SectionContent::Paragraph(text)) = entry.content.as_deref() {
                let template = settings["content"].as_str().unwrap_or_default();
                if title_matches(&text.value, title) {
                    headings += 1;
                    entry.content = Some(SectionContent::Heading(level, text.clone()).into());
                } else if editorial(template) {
                    others += 1;
                } else {
                    entry.content = None;
                }
            } else if let Some((Decoration::Image(img), _)) = paint.get(entry.decorations.start)
                && !img.decorative
            {
                others += 1;
                entry.content = Some(SectionContent::Figure(img.alternative(plan.doc).into()).into());
            }
        }
        if headings == 1 && others > 0 {
            return;
        }
    }
    for element in elements {
        element.content = None;
    }
}

/// The lines to write on in the empty frames of a composed page, painted
/// with the decoration of its template.
pub(super) fn lines(
    page: &Page,
    back: &crate::vdt::Backdrop,
    running: &mut Vec<RunningElement>,
    paint: &mut Vec<(Decoration, DecorationSource)>,
) {
    let half = page.composed.as_ref().and_then(|c| c.half);
    let by = crate::Point::new(-back.offsets[half.unwrap_or(0)], 0.);
    let first = crate::style::array(&back.template.settings()["decoration"]["elements"]).len();
    let source = DecorationSource::Template { id: None, over: false };
    let mut rows = vec![];
    let mut inks = vec![];
    for (i, (bounds, color, path)) in back.rules.iter().enumerate() {
        let bounds = bounds.translate(by);
        if half.is_some() && (bounds.x >= page.bleed.right() || bounds.right() <= page.bleed.x) {
            continue;
        }
        rows.push(RunningElement {
            source: source.clone(),
            owner: RunningOwner::Template(path.clone()),
            ordinal: first + i,
            kind: crate::vdt::RunningKind::Rule,
            bounds,
            clip: false,
            cut: None,
            initial: None,
            markers: None,
            panel: None,
            content: None,
            href: None,
            effect: None,
            decorations: inks.len()..inks.len() + 1,
        });
        inks.push((Decoration::Fill(bounds, *color), source.clone()));
    }
    // They go after the decoration and before the running heads.
    let at =
        running.iter().position(|e| !matches!(e.source, DecorationSource::Template { .. })).unwrap_or(running.len());
    let ink = running.get(at).map_or(paint.len(), |e| e.decorations.start);
    for e in &mut running[at..] {
        e.decorations = e.decorations.start + inks.len()..e.decorations.end + inks.len();
    }
    for e in &mut rows {
        e.decorations = e.decorations.start + ink..e.decorations.end + ink;
    }
    paint.splice(ink..ink, inks);
    running.splice(at..at, rows);
}
