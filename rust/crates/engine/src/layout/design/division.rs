//! A single field can contain both ends of a contents part row.
//! Keep the fitted leader out of its spoken and editable text.
use super::{Label, Row};
use crate::{
    Composer, Line, ParagraphStyle, Result, Styles,
    style::dim,
    vdt::{CutText, PartLeader, TextCut},
};
use serde_json::Value;
use std::sync::Arc;

pub(in crate::layout) struct Division<'a> {
    pub style: &'a ParagraphStyle,
    pub styles: &'a Styles,
    pub width: f64,
    pub overflow: &'a str,
    pub toc: &'a Value,
}

impl Division<'_> {
    fn end(&self, worker: &mut Composer, text: &str, room: f64) -> Result<(Arc<Line>, Option<TextCut>)> {
        let mode = if self.overflow == "wrap" { "ellipsis-end" } else { self.overflow };
        let mut label = Label::default();
        label.literal(text);
        let (mut rows, cut) = super::lines(label, worker, self.style, room.max(0.), mode)?;
        Ok((rows.pop().expect("single-line label").line, cut.map(|c| c.mode)))
    }

    fn ink(&self, worker: &mut Composer, room: f64) -> Result<Option<Arc<Line>>> {
        let base = &self.toc["leader"];
        let own = &self.toc["parts"]["leader"];
        if room <= 0. || base["enabled"] == false {
            return Ok(None);
        }
        let pattern = base["char"].as_str().unwrap_or(".");
        let mut style = self.style.clone();
        let size = self.style.text.size;
        for v in [base, own] {
            style = style.overlay(v, &self.styles.page)?;
            if !v["fontSize"].is_null() {
                style.text.size = crate::style::pixels(&v["fontSize"], self.styles.page.dpi, size)?;
            }
        }
        style.text.leading = self.style.text.leading;
        style.text.bold_color = style.text.color;
        style.text.italic_color = style.text.color;
        worker.fit_leader(pattern, &style, room, false)
    }

    pub fn shape(
        &self,
        worker: &mut Composer,
        label: &Label,
        split: usize,
    ) -> Result<(Row, Option<Arc<CutText>>, PartLeader)> {
        let (a, b) = label.text.split_at(split);
        let head = a.trim_end();
        let tail = b.trim_start();
        let lone = head.is_empty() && tail.is_empty();
        let size = self.style.text.size;
        let gap = dim(&self.toc["leader"]["gap"], self.styles.page.dpi, size, 0.5 * size).max(0.);
        let before = if head.is_empty() && !lone { 0. } else { gap };
        let after = if tail.is_empty() && !lone { 0. } else { gap };
        let (folio, last) = self.end(worker, tail, self.width)?;
        let reserved = folio.advance + after;
        let available = self.width - reserved - before;
        let (mut title, first) = self.end(worker, head, available)?;
        let dots = self.ink(worker, available - title.advance)?;
        let fill =
            PartLeader { at: title.text.len(), text: dots.as_ref().map_or_else(|| Arc::from(""), |l| l.text.clone()) };
        let line = Arc::make_mut(&mut title);
        super::super::contents::join(line, &folio, dots.as_deref(), reserved, self.width);
        line.source = 0..0;
        for g in Arc::make_mut(&mut line.glyphs) {
            g.source_start = 0;
            g.source_end = 0;
        }
        Ok((
            Row { line: title, editable: false, lead: 0. },
            first.or(last).map(|mode| Arc::new(CutText { text: label.text.as_str().into(), mode })),
            fill,
        ))
    }
}
