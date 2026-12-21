//! Fit in the paragraph face. Decoration is painted between the tab and
//! the next field, outside every selectable source and hyperlink range.
use super::{Line, TabLeaderKind};
use crate::{Composer, ParagraphStyle, Point, Result};
use std::sync::Arc;

impl Composer {
    pub(in crate::paragraph) fn leaders(&mut self, rows: &mut [Arc<Line>], style: &ParagraphStyle) -> Result<()> {
        for row in rows {
            if !row.tabs().iter().any(|t| t.leader.is_some()) {
                continue;
            }
            let row = Arc::make_mut(row);
            let Some(stops) = row.tab_stops.as_mut() else { continue };
            let stops = Arc::make_mut(stops);
            let mut glyphs = Vec::with_capacity(row.glyphs.len());
            let mut runs = Vec::with_capacity(row.runs.len());
            for r in row.runs.iter() {
                let mut run = r.clone();
                let base = glyphs.len();
                glyphs.extend_from_slice(&row.glyphs[r.glyphs.clone()]);
                run.glyphs = base..glyphs.len();
                runs.push(run);
                if &row.text[r.text.clone()] != "\t" {
                    continue;
                }
                let Some(&tab) = glyphs.get(base) else { continue };
                let offset = row.plain.start + tab.cluster as usize;
                let i = stops.partition_point(|v| v.offset < offset);
                let Some(first) = stops.get(i).filter(|s| s.offset == offset) else { continue };
                let start = first.start;
                for stop in stops[i..].iter_mut().take_while(|v| v.offset == offset) {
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
                    let inset = leader.start - start;
                    let x = r.start + if r.rtl() { r.advance - inset - leader.width } else { inset };
                    leader.x = x;
                    let Some(value) = fitted else { continue };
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
                        run.text = r.text.start..r.text.start;
                        run.leader = true;
                        run.underline = false;
                        run.strike = false;
                        runs.push(run);
                    }
                }
            }
            row.glyphs = glyphs.into();
            row.runs = runs.into();
        }
        Ok(())
    }
}
