//! Measure just the selected line arrangement for each distinct cut
//! pattern. Several widths or aspect ratios may return the same lines.
use super::{
    super::{
        Body, BodyBuilder, Breaker, LetterMeasure, LetterOptions, LetterText, LetterWorker, LineSearch, SetText, Style,
        placement::PanelArea,
    },
    JoinMode, LetterItem, PanelPolicy,
};
use crate::{
    CancellationToken, Error, Rect, Result, Typesetter,
    comics::{Role, Writing, parse::space},
    language::tag,
};
use postext_measure::cjk::classes::is_cjk_code_point;
use std::sync::Arc;

pub(super) struct Shape {
    pub text: SetText,
    pub body: Body,
}

pub(super) struct Piece<'a> {
    pub input: usize,
    pub item: &'a LetterItem,
    pub style: Style,
    pub prepared: LetterText,
    pub vertical: bool,
    pub shapes: Vec<Shape>,
    pub main: usize,
    pub join: JoinMode,
    locale: Arc<str>,
}

impl Piece<'_> {
    pub fn along(&self) -> f64 {
        let r = self.shapes[0].body.bounds();
        if self.vertical { r.height } else { r.width }
    }
    fn aspect(&self) -> f64 {
        match self.style.aspect {
            // No proportion asks for the longest lines, as in 1.x.
            Some(a) if a <= 0. => 1e6,
            Some(a) => a,
            None if self.vertical => 1.3,
            None => 1.8,
        }
    }
}

impl PanelPolicy {
    fn options<'a>(&'a self, style: &'a Style, locale: &'a str, vertical: bool) -> LetterOptions<'a> {
        let mut options = LetterOptions::new(style, locale, vertical);
        options.mirrored = self.mirrored;
        options.language = self.language.as_deref();
        options.composition = self.composition.as_ref();
        if let Some(c) = self.composition {
            options.breaks.enclosed_as_cjk = c.enclosed_as_cjk;
        }
        options.upright_digits = self.upright_digits;
        if let Some(level) = self.line_break {
            options.breaks.level = level
        }
        if let Some(region) = self.region {
            options.region = region
        }
        options
    }
}

#[derive(Default)]
pub(super) struct Fitter {
    worker: LetterWorker,
    breaker: Breaker,
    bodies: BodyBuilder,
}

struct Trials<'a, 'b, 'c> {
    search: LineSearch<'a, LetterMeasure<'a>>,
    builder: &'b mut BodyBuilder,
    shapes: &'b mut Vec<Shape>,
    item: &'c LetterItem,
    style: &'a Style,
    cancel: &'c CancellationToken,
}

impl Trials<'_, '_, '_> {
    fn fit(&mut self, aspect: f64, max: Option<f64>) -> Result<usize> {
        self.search.rank_with(aspect, max, self.cancel)?;
        let (measure, choices) = self.search.parts();
        let best = choices.first().ok_or_else(|| Error::Layout("no lettering line arrangement".into()))?;
        if let Some(i) = self
            .shapes
            .iter()
            .position(|shape| shape.text.choice.lines.iter().map(|l| &l.units).eq(best.lines.iter().map(|l| &l.units)))
        {
            return Ok(i);
        }
        let text = measure.set(best, Some(self.cancel))?;
        let body = self.builder.build(&text.ink, self.style.size, self.style.outline, &self.item.id)?;
        let index = self.shapes.len();
        self.shapes.push(Shape { text, body });
        Ok(index)
    }
}

impl Fitter {
    pub fn piece<'a>(
        &mut self,
        worker: &mut Typesetter,
        panel: &PanelArea,
        (input, item): (usize, &'a LetterItem),
        policy: &PanelPolicy,
        room: Rect,
        cancel: &CancellationToken,
    ) -> Result<Option<Piece<'a>>> {
        cancel.check()?;
        let panel_vertical = panel.writing == Writing::Vertical;
        let style = item.resolved(panel_vertical);
        let cjk = item.text.text().chars().any(|c| is_cjk_code_point(c as u32, false));
        let vertical = style.writing.map_or(panel_vertical && cjk, |w| w == Writing::Vertical);
        let mut locale = panel.locale.clone();
        if vertical && cjk && !matches!(tag::parts(&tag::normalized(&locale)).language, "ja" | "ko" | "zh") {
            locale = if item.text.text().chars().any(|c| ('\u{3040}'..='\u{30ff}').contains(&c)) { "ja" } else { "zh" }
                .into();
        }
        let options = policy.options(&style, &locale, vertical);
        // LetterText normalizes U+2028 while building its UTF-8/16 runs.
        let prepared = self.worker.prepare(worker, &item.text, options)?;
        if prepared.text().chars().all(space) {
            return Ok(None);
        }
        let mut piece = Piece {
            input,
            item,
            style,
            prepared,
            vertical,
            shapes: Vec::new(),
            main: 0,
            join: JoinMode::Separate,
            locale,
        };
        let target = piece.aspect();
        let options = policy.options(&piece.style, &piece.locale, vertical);
        let points = self.breaker.breaks(&piece.prepared, options.breaks);
        let search = self.worker.measure(worker, &piece.prepared, options)?.search(&points)?;
        let mut t =
            Trials { search, builder: &mut self.bodies, shapes: &mut piece.shapes, item, style: &piece.style, cancel };
        t.fit(target, None)?;
        if item.role != Role::Sound {
            t.fit(target * 1.9, None)?;
            t.fit(target / 1.9, None)?;
        }
        let b = t.shapes[0].body.bounds();
        let (along, across, span, cross) = if vertical {
            (b.height, b.width, room.height, room.width)
        } else {
            (b.width, b.height, room.width, room.height)
        };
        if along > 0.45 * span {
            for f in [0.82, 0.7, 0.6, 0.45, 0.33] {
                let max = f * span - 2. * piece.style.outline.padding;
                if max > piece.style.size {
                    t.fit(target, Some(max))?;
                }
            }
        }
        if item.role != Role::Sound && across > 0.45 * cross {
            for k in [3., 5.] {
                t.fit(target * k, None)?;
            }
        }
        piece.main = piece.shapes.len();
        Ok(Some(piece))
    }

    pub fn spare(
        &mut self,
        worker: &mut Typesetter,
        piece: &mut Piece<'_>,
        policy: &PanelPolicy,
        lengths: &[f64],
        cancel: &CancellationToken,
    ) -> Result<Vec<usize>> {
        let target = piece.aspect();
        let options = policy.options(&piece.style, &piece.locale, piece.vertical);
        let points = self.breaker.breaks(&piece.prepared, options.breaks);
        let search = self.worker.measure(worker, &piece.prepared, options)?.search(&points)?;
        let mut t = Trials {
            search,
            builder: &mut self.bodies,
            shapes: &mut piece.shapes,
            item: piece.item,
            style: &piece.style,
            cancel,
        };
        lengths.iter().map(|&len| if len > piece.style.size { t.fit(target, Some(len)) } else { Ok(0) }).collect()
    }
}
