//! Fit in the paragraph face. Decoration is painted between the tab and
//! the next field, outside every selectable source and hyperlink range.
use super::{Line, TabLeaderKind};
use crate::{Composer, ParagraphStyle, Point, Result};
use std::sync::Arc;

impl Composer {
    pub(in crate::paragraph) fn leaders(&mut self, rows: &mut [Arc<Line>], style: &ParagraphStyle) -> Result<()> {
        for row in rows {
            if row.tabs().is_empty() {
                continue;
            }
            let row = Arc::make_mut(row);
            let Some(fields) = row.fields.as_mut() else { continue };
            let fields = Arc::make_mut(fields);
            let stops = &mut fields.stops;
            // A plain field or a rule can use the original shaped line.
            // Only a text leader needs to insert additional glyphs.
            let mut decorated = stops
                .iter()
                .any(|t| matches!(t.leader.as_ref().map(|l| &l.kind), Some(TabLeaderKind::Text(_))))
                .then(|| (Vec::with_capacity(row.glyphs.len()), Vec::with_capacity(row.runs.len())));
            for r in row.runs.iter() {
                if let Some((glyphs, runs)) = &mut decorated {
                    let mut run = r.clone();
                    let base = glyphs.len();
                    glyphs.extend_from_slice(&row.glyphs[r.glyphs.clone()]);
                    run.glyphs = base..glyphs.len();
                    runs.push(run);
                }
                if &row.text[r.text.clone()] != "\t" {
                    continue;
                }
                let Some(&tab) = row.glyphs[r.glyphs.clone()].first() else { continue };
                let offset = row.plain.start + tab.cluster as usize;
                let i = stops.partition_point(|v| v.offset < offset);
                let Some(first) = stops.get(i).filter(|s| s.offset == offset) else { continue };
                let start = first.start;
                let left = |pen: f64, width: f64| {
                    let inset = pen - start;
                    r.start + if r.rtl() { r.advance - inset - width } else { inset }
                };
                for stop in stops[i..].iter_mut().take_while(|v| v.offset == offset) {
                    stop.x = left(stop.start, stop.end - stop.start);
                    stop.source = tab.source_start..tab.source_end;
                    let Some(leader) = &mut stop.leader else { continue };
                    let fitted = match &leader.kind {
                        TabLeaderKind::Rule => None,
                        TabLeaderKind::Text(pattern) => {
                            let Some(value) = self.fit_leader(pattern, style, leader.width, true)? else {
                                stop.leader = None;
                                continue;
                            };
                            leader.start += leader.width - value.advance;
                            leader.width = value.advance;
                            leader.kind = TabLeaderKind::Text(value.text.clone());
                            Some(value)
                        }
                    };
                    let x = left(leader.start, leader.width);
                    leader.x = x;
                    let (Some(value), Some((glyphs, runs))) = (fitted, &mut decorated) else { continue };
                    fields.ink.include(&value);
                    let delta = Point::new(x, row.baseline - value.baseline);
                    let base = glyphs.len();
                    let (cluster, source) = (tab.cluster, tab.source_start);
                    for mut g in value.glyphs.iter().copied() {
                        g.origin = g.origin + delta;
                        g.pen += x;
                        g.cluster = cluster;
                        g.cluster_end = cluster;
                        g.source_start = source;
                        g.source_end = source;
                        glyphs.push(g);
                    }
                    for v in value.runs.iter() {
                        let mut run = v.clone();
                        run.start += x;
                        run.glyphs = base + v.glyphs.start..base + v.glyphs.end;
                        run.ink = v.ink.map(|b| b.translate(delta));
                        run.span = None;
                        run.link_span = None;
                        run.linked = false;
                        run.text = r.text.start..r.text.start;
                        run.leader = true;
                        run.underline = false;
                        run.strike = false;
                        run.decor = None;
                        runs.push(run);
                    }
                }
            }
            if let Some((glyphs, runs)) = decorated {
                row.glyphs = glyphs.into();
                row.runs = runs.into();
            }
        }
        Ok(())
    }
}
