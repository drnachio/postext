//! Candidate widths use full punctuation cells, no hanging punctuation
//! or adjacent compression, and no added Latin spacing. The same
//! paragraph kernel produces segment geometry for the selected lines.
use super::{LetterMeasure, Orientation};
use crate::{Result, paragraph::cjk};
use postext_measure::{
    CjkCompositionCfg, CjkDashMetrics, CjkHanging, CjkParaStartBracket, CjkParams, CjkPunctWidth, CjkRegion, CjkSpanIn,
    cjk::units::{ORIENT_NONE, ORIENT_SIDEWAYS, ORIENT_TCY, ORIENT_UPRIGHT},
};
use std::ops::Range;

impl LetterMeasure<'_> {
    pub(super) fn compose_cells(&mut self, range: Range<usize>, measuring: bool) -> Result<Option<f64>> {
        let b = &mut *self.buffer;
        let text = &b.text[range.clone()];
        let opts = self.options;
        let style = opts.style;
        let mut present = 0u8;
        b.cells.clear();
        let first = b.spans.partition_point(|s| s.range.end <= range.start);
        for span in b.spans[first..].iter().take_while(|s| s.range.start < range.end) {
            let start = range.start.max(span.range.start);
            let stop = range.end.min(span.range.end);
            let f = span.format;
            let orient = match f.orient {
                Some(Orientation::Combined(_)) => ORIENT_TCY,
                Some(Orientation::Sideways) => ORIENT_SIDEWAYS,
                Some(Orientation::Upright) => ORIENT_UPRIGHT,
                None => ORIENT_NONE,
            };
            let slot = f.slot as u8;
            present |= 1 << slot;
            b.cells.push(CjkSpanIn {
                start: (start - range.start) as u32,
                len: (stop - start) as u32,
                font_slot: slot,
                bold: slot & 1 != 0,
                italic: slot & 2 != 0,
                caption_label: false,
                inserted: false,
                orient,
                style_key: b.cells.len() as u32,
            });
        }
        let mut metrics: [CjkDashMetrics; 8] =
            std::array::from_fn(|i| CjkDashMetrics { em: self.faces.fonts[i].px, ..Default::default() });
        if text.iter().any(|u| matches!(u, 0x2014 | 0x2015)) {
            let center = self.worker.fonts.lettering_center(self.faces.ids[0]);
            for (i, m) in metrics.iter_mut().enumerate() {
                if present & (1 << i) != 0 {
                    *m = cjk::dash_metrics(self.worker, &self.faces.fonts[i], center);
                }
            }
        }
        let mut composition = opts.composition.copied().unwrap_or(CjkCompositionCfg {
            vertical: opts.vertical,
            region: CjkRegion::Mainland,
            punctuation_width: CjkPunctWidth::Fullwidth,
            compress_adjacent: false,
            trim_line_start: false,
            hanging: CjkHanging::None,
            latin_spacing_is_px: false,
            latin_spacing_val: 0.,
            space_after_question: false,
            para_start_bracket: CjkParaStartBracket::None,
            keep_all: false,
            title_min_chars: 2,
            enclosed_as_cjk: opts.breaks.enclosed_as_cjk,
            latin_spacing_edge_western: false,
            grid_full_lines: false,
        });
        composition.vertical = opts.vertical;
        if measuring {
            // The search promises enough room for every full cell. Only
            // the actual design line can trade that room for compression.
            composition.punctuation_width = CjkPunctWidth::Fullwidth;
            composition.compress_adjacent = false;
            composition.trim_line_start = false;
            composition.hanging = CjkHanging::None;
            composition.latin_spacing_is_px = false;
            composition.latin_spacing_val = 0.;
        }
        let em = style.size;
        let params = CjkParams {
            fonts: &self.faces.fonts,
            dash_metrics: &metrics,
            measures: &[1e7],
            indents: &[0.],
            raw_indent_0: 0.,
            composition,
            level: opts.breaks.level,
            vert_region: opts.region,
            upright_digits: opts.upright_digits,
            route: cjk::mark_routing(opts.language.unwrap_or_default(), text),
            justify: false,
            letter_spacing_px: self.tracking,
            em,
            tracking_cap: em * 0.5,
            normal_space: (self.faces.space + self.tracking).max(0.5),
            runt_penalty: 0.,
            looseness: 0,
            label_length: 0,
        };
        let count = b.cjk.compose(&mut self.worker.registry, &mut self.worker.words, text, &b.cells, &params);
        Ok((count == 1).then(|| b.cjk.out.lines_f64[1]))
    }
}
