//! Use one editable paragraph for consecutive lines of a block. Soft
//! wraps are unmapped breaks. Explicit Markdown breaks retain their range.
use super::{
    super::map::{self, Origin},
    PageWriter, Result, Shape, twips,
};
use crate::{Alignment, Fragment, PlacedLine, Rect, markup::Text, vdt::Role};
use std::fmt::Write;

pub(super) struct Content<'a> {
    pub text: Option<&'a Text>,
    pub offset: usize,
    pub note_prefix: usize,
    pub size: f64,
    pub role: &'a str,
    pub justify_last: bool,
}
impl Content<'_> {
    pub fn original(&self, i: usize) -> Option<usize> {
        if i < self.note_prefix {
            return None;
        }
        self.text?.original(i).map(|p| p + self.offset)
    }
}

fn style(role: &str, level: u8) -> String {
    match role {
        "heading" => format!("Heading{level}"),
        "header" => "RunningHead".into(),
        "footer" => "Folio".into(),
        _ => {
            let mut s = role.to_owned();
            s[..1].make_ascii_uppercase();
            s
        }
    }
}

pub(super) fn paragraph(
    name: &str,
    pitch: i64,
    rtl: bool,
    align: &str,
    indent: [i64; 3],
    before: i64,
    tabs: &str,
) -> Result<String> {
    let mut xml = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Postext{name}"/><w:widowControl w:val="0"/>{tabs}<w:suppressAutoHyphens/><w:kinsoku w:val="0"/><w:overflowPunct w:val="0"/><w:autoSpaceDE w:val="0"/><w:autoSpaceDN w:val="0"/>"#
    );
    if rtl {
        xml.push_str("<w:bidi/>");
    }
    let [left, right, first] = indent;
    let (attr, n) = if first < 0 { ("hanging", -first) } else { ("firstLine", first) };
    write!(
        xml,
        r#"<w:adjustRightInd w:val="0"/><w:snapToGrid w:val="0"/><w:spacing w:before="{before}" w:after="0" w:line="{pitch}" w:lineRule="exact"/><w:ind w:left="{left}" w:right="{right}" w:{attr}="{n}"/><w:jc w:val="{align}"/></w:pPr>"#
    )?;
    Ok(xml)
}

impl PageWriter<'_, '_> {
    // Word and other readers distribute leading on different sides of
    // a line. Remove it only for isolated boxes with known face metrics.
    fn lone_pitch(&self, line: &PlacedLine) -> Option<i64> {
        let (mut ascent, mut descent) = (0_f64, 0_f64);
        for run in line.line.runs.iter().filter(|r| r.chip.is_none() && !r.text.is_empty()) {
            if line.line.writing.vertical() {
                ascent = ascent.max(1.87 * run.size);
            } else {
                let font = self.view.fonts().get(run.font)?;
                let written = self.writer.fonts.select(&font.descriptor().family, run.weight, run.italic);
                let (a, d) = written.extents?;
                ascent = ascent.max(a * run.size);
                descent = descent.max(d * run.size);
            }
        }
        (ascent > 0.).then(|| twips(ascent + descent, self.dpi))
    }

    fn has_advances(&self, placed: &PlacedLine) -> bool {
        placed.line.runs.iter().filter(|r| !r.space && !r.text.is_empty() && r.chip.is_none()).all(|r| {
            self.view.fonts().get(r.font).is_some_and(|face| {
                self.writer.fonts.select(&face.descriptor().family, r.weight, r.italic).source.is_some()
            })
        })
    }

    // A wider substitute can break before a hyphenated word that
    // shares a line with an unowned prefix. That costs a whole row
    // in the fixed box even if every character survived the save.
    fn check_prefix(&mut self, f: &Fragment, first: &PlacedLine, text: &Text) {
        let line = &first.line;
        if !line.inserted_hyphen
            || line.plain.start != 0
            || !text.spans.first().is_some_and(|s| s.replacement.as_ref().is_some_and(|r| r.is_empty() && r.start == 0))
            || !text
                .spans
                .iter()
                .take_while(|s| s.range.start < line.plain.end)
                .any(|s| s.replacement.as_ref().is_none_or(|r| !r.is_empty()))
        {
            return;
        }
        if !self.has_advances(first) {
            let mut d = crate::Diagnostic::warning(
                "unfitted-line-prefix",
                "A generated prefix shares a line with a hyphenated word. Font substitution can hide the next line. Embed the measured faces where permitted and check the printed page.",
            );
            d.page = Some(self.page.index);
            d.source = self.view.source(f.block);
            self.writer.warnings.push(d);
        }
    }

    fn lines(
        &mut self,
        lines: &[PlacedLine],
        ctx: &Content<'_>,
        tabs: &super::tabs::Tabs,
        split: Option<(usize, String)>,
    ) -> Result<(String, map::Fragment)> {
        let mut xml = String::new();
        let mut log = map::Fragment::default();
        for (i, l) in lines.iter().enumerate() {
            if i != 0 {
                let prev = &lines[i - 1].line;
                if prev.plain.end > 0 && lines[i - 1].title_separator(l) {
                    log.unit(ctx.original(prev.plain.end));
                    log.text.push(' ');
                    xml.push_str(r#"<w:r><w:t xml:space="preserve"> </w:t></w:r>"#);
                } else if prev.plain.end > 0
                    && prev.plain.end < l.line.plain.start
                    && let (Some(a), Some(b)) = (ctx.original(prev.plain.end - 1), ctx.original(l.line.plain.start))
                    && a + 1 < b
                    && ctx.role != "code"
                    && let Some(text) = ctx.text
                    && text.value.encode_utf16().nth(prev.plain.end) == Some(0x2028)
                {
                    log.position(log.units, "break", a + 1..b);
                }
                log.unit(None);
                log.text.push('\n');
                if let Some((at, ref next)) = split
                    && at == i
                {
                    xml.push_str("</w:p>");
                    xml.push_str(next);
                } else {
                    xml.push_str("<w:r><w:br/></w:r>");
                }
            }
            self.line(&mut xml, &mut log, l, ctx, tabs.line(i))?;
        }
        Ok((xml, log))
    }

    pub(super) fn bookmark(
        &mut self,
        log: map::Fragment,
        block: String,
        chapter: usize,
        role: &str,
        target: Option<serde_json::Value>,
    ) -> Result<(String, String)> {
        let range = match log.extent() {
            Some(range) => range,
            // A standalone label has no Markdown units. Keep the
            // bookmark so a reviewer can get a read-only diagnostic.
            None if role == "body" && target.as_ref().is_some_and(|t| t["kind"] == "generated") => 0..0,
            None => return Ok(Default::default()),
        };
        let part = self.parts.entry(block.clone()).or_default();
        let origin = Origin { chapter, block, part: *part, role, range, note: false };
        *part += 1;
        self.writer.review.delimit(log, origin, target)
    }

    pub(super) fn text_box(
        &mut self,
        f: Option<&Fragment>,
        lines: &[PlacedLine],
        role: &str,
        bounds: Rect,
        next: Option<f64>,
    ) -> Result<()> {
        self.content_box(f, lines, role, bounds, next, None)
    }

    pub(super) fn content_box(
        &mut self,
        f: Option<&Fragment>,
        lines: &[PlacedLine],
        role: &str,
        bounds: Rect,
        next: Option<f64>,
        slot: Option<super::heading::Slot<'_>>,
    ) -> Result<()> {
        let Some(first) = lines.first() else { return Ok(()) };
        let dpi = self.dpi;
        let level = match f.map(|f| &f.role) {
            Some(Role::Heading(l)) => (*l).clamp(1, 6),
            _ => 1,
        };
        let name = style(role, level);
        let style = f.filter(|_| slot.is_none() && role != "callout").and_then(|f| self.view.paragraph_style(f.block));
        let vertical = first.line.writing.vertical();
        let pitch = match lines {
            [one] => self.lone_pitch(one).or_else(|| {
                // In the absence of written font metrics use the design
                // display list's fallback pitch, independent of the slot grid.
                let _ = slot.as_ref()?;
                one.line.runs.first().map(|r| twips(r.size * 1.2, dpi))
            }),
            [a, b, ..] if !vertical => {
                Some(twips(b.baseline() - a.baseline(), dpi)).filter(|n| (20..=31680).contains(n))
            }
            _ => None,
        }
        .unwrap_or_else(|| twips(first.line.height, dpi))
        .clamp(20, 31680);
        let mut slack = dpi / 36.;
        if slot.is_some() {
            for r in lines.iter().flat_map(|l| l.line.runs.iter()).filter(|r| r.italic && !r.space) {
                slack = slack.max(0.25 * r.size);
            }
        }
        let inline = |l: &PlacedLine| {
            let at = if vertical { l.bounds.y } else { l.bounds.x };
            if slot.is_some() || role == "label" { at + l.line.alignment } else { at }
        };
        use super::groups::Edges;
        let edges = Edges::of(first, role, slot.is_some());
        let start = match edges {
            Edges::RtlBody => lines.iter().map(Edges::left).fold(f64::INFINITY, f64::min),
            Edges::RtlMarker if first.bounds.width > 0. && self.has_advances(first) => first.bounds.x,
            Edges::RtlMarker => first.bounds.right() - bounds.width,
            Edges::Frame => lines.iter().map(inline).fold(f64::INFINITY, f64::min),
        };
        let limit = if vertical { bounds.bottom() } else { bounds.right() };
        let end = if edges == Edges::RtlBody {
            lines.iter().map(Edges::right).fold(start, f64::max)
        } else if edges == Edges::RtlMarker {
            first.bounds.right()
        } else if matches!(role, "marker" | "label") || slot.is_some() {
            limit
        } else {
            lines.iter().map(|l| inline(l) + l.line.alignment + l.line.advance).fold(limit, f64::max)
        };
        let top = first.baseline() - 0.8 * pitch as f64 * dpi / 1440.;
        let depth = (pitch * lines.len() as i64 + 60.min(pitch / 2 - 1)) as f64 * dpi / 1440.;
        let text_style = style.map_or(&self.view.styles().body.text, |p| &p.text);
        let base = slot.as_ref().and_then(|_| first.line.runs.first().map(|r| r.size)).unwrap_or(text_style.size);
        let mut rect = if vertical {
            // The VDT records the vertical axis of the glyphs. Word
            // positions the box from the alphabetic baseline in the
            // writing direction and turns the result onto the sheet.
            let fonts = self.view.fonts();
            let axis = fonts
                .select(&text_style.family, text_style.weight, text_style.italic)
                .and_then(|id| fonts.get(id))
                .map_or(crate::FontFace::DEFAULT_CENTRAL_BASELINE, crate::FontFace::central_baseline);
            let left = first.bounds.right() - (first.line.height / 2. + axis * base) + 0.8 * pitch as f64 * dpi / 1440.
                - depth;
            Rect::new(left, start - slack, depth, end - start + 2. * slack)
        } else {
            Rect::new(start - slack, top, end - start + 2. * slack, depth)
        };
        if !vertical
            && matches!(role, "heading" | "opener")
            && let Some(y) = next
        {
            rect.height = rect.height.max((y - top).min(depth * 2.));
        }
        if let Some(slot) = &slot {
            slot.extend_right(lines, &mut rect);
        }
        let title = f.filter(|_| role == "callout").and_then(|f| {
            let frame = f.callout.as_ref()?;
            frame.origin(first.role).filter(|o| o.direct)?;
            self.view.callout_source(f, first.role).map(|range| (&*frame.title, range))
        });
        let mapped = f.filter(|f| {
            (role != "callout" || title.is_some())
                && !matches!(role, "marker" | "label" | "cell" | "caption" | "note")
                && f.role != Role::Formula
                && f.generated.is_none()
        });
        let caption = f.filter(|_| matches!(role, "caption" | "note"));
        let statement = f
            .and_then(|f| f.generated.as_ref())
            .filter(|g| role == "body" && matches!(g.kind, crate::vdt::GeneratedKind::Statement));
        let text = statement
            .map(|g| &g.text)
            .or_else(|| title.map(|(text, _)| text))
            .or_else(|| caption.and_then(|f| f.resource_text(first.role)))
            .or_else(|| {
                mapped.filter(|_| slot.is_none()).and_then(|f| {
                    self.view.resolved_text(f.block).or_else(|| self.view.block(f.block).map(|b| &b.text))
                })
            });
        let own = caption.and_then(|f| self.view.figure_line(f, first.role));
        let authored = own.and_then(|(id, word)| map::figure_range(self.view.document(), self.view.source(id), word));
        let offset = title
            .map(|(_, range)| range)
            .or(authored)
            .or_else(|| mapped.and_then(|f| self.view.source(f.block)))
            .map_or(0, |r| r.start.utf16);
        let note_prefix = if role == "footnote" {
            text.and_then(|t| t.spans.get(1))
                .filter(|s| matches!(&s.role,crate::Inline::Mark(name) if &**name=="fixed-gap"))
                .map_or(0, |s| s.range.end)
        } else {
            0
        };
        if lines.len() > 1
            && matches!(role, "body" | "quote" | "list")
            && let (Some(f), Some(text)) = (mapped, text)
        {
            self.check_prefix(f, first, text);
        }
        let align = if role == "callout" {
            // Callout titles are composed at the logical start. On
            // an RTL line this is the physical right side of the box.
            Alignment::Start
        } else if edges == Edges::RtlMarker {
            Alignment::Right
        } else if role == "marker" || role == "footer" || role == "header" {
            Alignment::Left
        } else {
            style.map_or(Alignment::Left, |p| p.align)
        };
        let plan = super::groups::Measure { edges, name: &name, pitch, align, start, rect, slack };
        let super::groups::Groups { head: mut xml, tabs, split, justify_last: force_end } =
            self.groups(lines, text, plan, inline)?;
        let ctx = Content { text, offset, note_prefix, size: base, role, justify_last: force_end };
        let (mut runs, mut log) = self.lines(lines, &ctx, &tabs, split)?;
        // A justified paragraph continued on the next page or column must
        // stay justified to the end of this text box. Word regards the last
        // line as ragged otherwise. The break is generated, not editable.
        if force_end
            || mapped.is_some_and(|f| !f.last)
                && style.is_some_and(|s| s.align == Alignment::Justify)
                && lines.last().is_some_and(|l| !l.line.last)
        {
            runs.push_str("<w:r><w:br/></w:r>");
            log.unit(None);
            log.text.push('\n');
        }
        let (open, close) = if let Some(f) = mapped {
            let chapter = f.block.chapter + self.chapter_base;
            let block = if let Some(slot) = &slot {
                slot.project(self.view, self.page.index, lines, &mut log)?;
                format!("c{chapter}:b{}:design{}", self.view.interchange_index(f), slot.index)
            } else if let Role::Note(key) = &f.role {
                format!("c{chapter}:fn{key}")
            } else {
                format!("c{chapter}:b{}", self.view.interchange_index(f))
            };
            let map_role = match slot.as_ref().map(|s| &s.element.content) {
                Some(crate::vdt::HeadingContent::Text {
                    origin: crate::vdt::HeadingText::Attribute { key, .. },
                    ..
                }) => format!("attr:heading:{key}"),
                _ if role == "heading" => format!("heading{level}"),
                _ => role.to_owned(),
            };
            self.bookmark(log, block, chapter, &map_role, None)?
        } else if let Some(f) = f
            && statement.is_some()
        {
            let chapter = f.block.chapter + self.chapter_base;
            let block = format!("c{chapter}:b{}", self.view.interchange_index(f));
            self.bookmark(log, block, chapter, role, Some(serde_json::json!({"kind":"generated"})))?
        } else if let Some(f) = caption
            && log.extent().is_some()
            && let Some(key) = self.review_resource(f)?
        {
            let chapter = f.block.chapter + self.chapter_base;
            if own.is_some() {
                let target = authored.is_none().then(|| serde_json::json!({"kind":"generated"}));
                let block = format!("c{chapter}:b{}:{role}", self.view.interchange_index(f));
                self.bookmark(log, block, chapter, role, target)?
            } else {
                let target = serde_json::json!({"kind":"resource","resourceId":key.as_ref(),"field":role});
                self.bookmark(log, format!("r{key}:{role}"), chapter, role, Some(target))?
            }
        } else {
            Default::default()
        };

        write!(xml, "{open}{runs}{close}</w:p>")?;
        let (rect, turn) = super::sheet_rect(rect, f.map(|f| f.transform).unwrap_or_default());
        self.shape(rect, turn, Shape::Text { role, xml: &xml, vertical })?;
        self.equations(lines, f.map(|f| f.transform).unwrap_or_default())
    }
}
