//! Dedicated script pages participate in the ordinary pagination stream.
//! Resolve the grid only after the actual physical sides are known.
use super::{Column, Composer, Diagnostic, Error, Fragment, Page, Plan, Result, Role, Transform, pages::Pages};
use crate::{
    BlockId, CancellationToken, Comic,
    comics::{
        FrameLayout, Picture, Sheet, SpreadLayout,
        lettering::{
            Catalogue, LetterPaint,
            sheet::{ArtNotes, SheetPlan, SheetText},
        },
    },
    vdt::Object,
};
use std::sync::Arc;

pub(in crate::layout) enum Target {
    Page(usize),
    Strip(crate::Rect),
}
pub(in crate::layout) fn compose(
    plan: &Plan<'_>,
    worker: &mut Composer,
    id: BlockId,
    fence: usize,
    target: Target,
    cancel: &CancellationToken,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<(Comic, Option<Comic>)> {
    cancel.check()?;
    let chapter = &plan.chapters[id.chapter];
    let script = chapter.comic(id.index).ok_or(Error::InvalidPosition)?;
    let source = chapter.range(id.index).ok_or(Error::InvalidPosition)?;
    let mut lookup = |key: &str| {
        let picture = Picture::lookup(plan.doc, key);
        if picture.is_none() {
            diagnostics
                .push(Diagnostic::warning("missing-resource", format!("missing comic picture {key}")).at(source));
        }
        picture
    };
    let frame = match target {
        Target::Page(index) => FrameLayout::from_page(plan.styles, index)?,
        Target::Strip(rect) => FrameLayout::fixed(
            &plan.styles.settings,
            &plan.styles.locale,
            plan.styles.page.dpi,
            crate::comics::Paper::slot(rect),
        )?,
    };
    if !script.is_spread() {
        let sheet = frame.layout(script, fence, &mut lookup)?;
        let catalogue = Catalogue::from_styles(plan.styles, sheet.dpi)?;
        let page = SheetPlan::new(script, &sheet, &frame, &catalogue);
        let (text, ink) = letter(plan, worker, id, page, cancel, diagnostics)?;
        return Ok((Comic::single(sheet, text, ink, source.start.utf16), None));
    }
    let Target::Page(index) = target else { return Err(Error::InvalidPosition) };
    let opposite = FrameLayout::from_page(plan.styles, index + 1)?;
    let right = plan.styles.page.right_binding;
    let (a, b) = if right { (opposite, frame) } else { (frame, opposite) };
    let layout = SpreadLayout::new(a, &b, plan.styles.page.sheet().width)?;
    let pair = layout.layout(script, fence, &mut lookup)?;
    let catalogue = Catalogue::from_styles(plan.styles, pair.whole.dpi)?;
    let page = SheetPlan::spread(script, &pair, &layout, &catalogue);
    let (text, ink) = letter(plan, worker, id, page, cancel, diagnostics)?;
    let [a, b] = Comic::facing(pair, text, ink, source.start.utf16);
    Ok(if right { (b, Some(a)) } else { (a, Some(b)) })
}

/// The grids of a comic page or of the two of a spread, in reading order, if
/// it begins at this page, and the page where it does.
pub(super) fn grids(plan: &Plan<'_>, id: BlockId, at: usize) -> Result<(Vec<Sheet>, usize)> {
    let (fence, script) = plan.chapters[id.chapter].comic_entry(id.index).ok_or(Error::InvalidPosition)?;
    let lookup = |key: &str| Picture::lookup(plan.doc, key);
    if !script.is_spread() {
        let sheet = FrameLayout::from_page(plan.styles, at)?.layout(script, fence, lookup)?;
        return Ok((vec![sheet], at));
    }
    let at = plan.styles.page.spread_from(at);
    let (frame, opposite) = (FrameLayout::from_page(plan.styles, at)?, FrameLayout::from_page(plan.styles, at + 1)?);
    let right = plan.styles.page.right_binding;
    let (a, b) = if right { (opposite, frame) } else { (frame, opposite) };
    let pair = SpreadLayout::new(a, &b, plan.styles.page.sheet().width)?.layout(script, fence, lookup)?;
    Ok((if right { vec![pair.right, pair.left] } else { vec![pair.left, pair.right] }, at))
}

type Ink = Vec<Box<[LetterPaint]>>;

fn letter(
    plan: &Plan<'_>,
    worker: &mut Composer,
    id: BlockId,
    page: SheetPlan<'_>,
    cancel: &CancellationToken,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<(SheetText, Ink)> {
    let source = plan.chapters[id.chapter].range(id.index).ok_or(Error::InvalidPosition)?;
    let fonts = worker.fonts().clone();
    let (typer, cache, paint) = worker.lettering();
    let mut substituted = Vec::new();
    let text = page.compose_resolving(
        typer,
        cache,
        |key| ArtNotes::lookup(plan.doc, key),
        cancel,
        |item| {
            let s = &mut item.style;
            let italic = s.italic.unwrap_or(false);
            if fonts.select(&s.family, s.weight, italic).is_some() {
                return Ok(());
            }
            if plan.strict {
                return Err(Error::MissingFont(s.family.to_string()));
            }
            let replacement = fonts
                .select(&plan.styles.body.text.family, s.weight, italic)
                .and_then(|id| fonts.get(id))
                .or_else(|| {
                    (fonts.fallback() == crate::FontFallback::Registered)
                        .then(|| fonts.iter().next().map(|(_, f)| f))
                        .flatten()
                })
                .ok_or_else(|| Error::MissingFont(s.family.to_string()))?;
            if !substituted.contains(&s.family) {
                diagnostics.push(
                    Diagnostic::warning("font-substitution", format!("using a registered fallback for {}", s.family))
                        .at(source)
                        .with("family", s.family.as_ref()),
                );
                substituted.push(s.family.clone());
            }
            s.family = replacement.descriptor().family.clone();
            Ok(())
        },
        |_, _, _| {},
    )?;
    let mut ink = Vec::new();
    let mut missing = 0;
    for panel in text.panels() {
        ink.resize_with(panel.index(), Default::default);
        let mut draws = Vec::with_capacity(panel.balloons().len());
        for balloon in panel.balloons() {
            let mut glyphs = paint.paint_with(typer, &balloon.prepared, &balloon.text, Some(cancel), |_, _| {})?;
            glyphs.offset_source(panel.base())?;
            missing += glyphs.missing().count();
            draws.push(glyphs);
        }
        ink.push(draws.into_boxed_slice());
    }
    if missing > 0 {
        if plan.strict {
            return Err(Error::MissingFont(format!("{missing} missing glyphs in comic lettering")));
        }
        diagnostics.push(Diagnostic::warning("missing-glyphs", format!("{missing} glyphs are missing")).at(source));
    }
    cancel.check()?;
    Ok((text, ink))
}

pub(super) fn page(pages: &Pages, styles: &crate::Styles, block: BlockId, comic: Comic, last: bool) -> Page {
    let style = &styles.page;
    let area = style.content_area(pages.ready.len());
    let columns = Arc::from([Column {
        band: 0,
        spanning: false,
        reserved_for_floats: false,
        exclusions: Default::default(),
        index: 0,
        bounds: area,
        flow_bounds: area,
        used: 0.,
        fragments: (0..=comic.panel_text().map_or(0, |t| t.fragments.len())).collect(),
    }]);
    let text = comic.panel_text().map(|t| t.fragments_from(1)).unwrap_or_default();
    let fragment = Fragment {
        hidden: false,
        opening: None,
        parent: None,
        callout: None,
        caption: None,
        caption_background: None,
        resource_note: None,
        generated: None,
        title: None,
        title_lines: [].into(),
        written: None,
        block,
        role: Role::Figure,
        column: 0,
        floating: false,
        bounds: comic.sheet().frame,
        lines: Arc::default(),
        object: Some(Arc::new(Object::Comic(comic))),
        first_line: 0,
        last,
        transform: Transform::IDENTITY,
        language: styles.locale.clone(),
        anchor: None,
    };
    pages.build(style, columns, std::iter::once(fragment).chain(text).collect())
}
