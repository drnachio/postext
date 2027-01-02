//! An initial has two addresses. The first is the glyph's ink location,
//! including its link rectangle. The second is the logical code unit
//! after any punctuation left on the first body line. Both readings use
//! the original shaped glyphs, even in a PDF without a structure tree.
use super::super::{
    Output,
    file::{Num, Ref, string},
    fonts,
};
use super::{Link, Page};
use crate::{Error, LetterInk, Letters, PlacedLine, Point, Rect, Result, Transform, source::byte_of, vdt::LineRole};
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Part {
    // Belongs to the original first word, including its hanging mark.
    owner: Option<usize>,
    // These glyphs cover the point from which the initial was removed.
    restore: bool,
}

#[derive(Default)]
enum Reading<'a> {
    #[default]
    Original,
    Detached,
    Leader(&'a crate::Line),
    Sole(&'a str),
    Restored(&'a str),
    /// Invisible, unbent positions for viewers that infer paragraphs by angle.
    Path(Transform),
}

// Position-based readers group the upright words of a vertical title
// together and can put its sideways words after them. Give just the
// title one reading. The silent leader and the folio keep their own.
// A nested ActualText would make some readers lose the outer text.
fn title_reading(line: &crate::Line) -> Option<&str> {
    let (mut upright, mut turned) = (false, false);
    for run in &*line.runs {
        if run.is_leader() {
            return (upright && turned).then(|| &line.text[..run.text.start]);
        }
        if run.level > 0 {
            return None;
        }
        if !run.space {
            upright |= run.rotation == 0 && !run.combined;
            turned |= run.rotation != 0;
        }
    }
    None
}

// Only the first run after a detached initial usually needs a split.
// Keep clusters atomic even if a glyph is a ligature or combining mark.
fn slice<'a>(r: Letters<'a>, line: &'a PlacedLine, at: usize, n: usize) -> Result<Letters<'a>> {
    if at == 0 && n == r.glyphs.len() {
        return Ok(r);
    }
    let glyphs = &r.glyphs[at..at + n];
    let (a, b) = glyphs.iter().fold((u32::MAX, 0), |(a, b), g| (a.min(g.cluster), b.max(g.cluster_end)));
    let (start, end) = (
        byte_of(line.text(), a as usize).ok_or(Error::InvalidPosition)?,
        byte_of(line.text(), b as usize).ok_or(Error::InvalidPosition)?,
    );
    let text = &line.text()[start..end];
    Ok(Letters { glyphs, text, ..r })
}

impl<'a> Output<'a> {
    pub(super) fn letters(&mut self, p: &mut Page<'a>, r: Letters<'a>) -> Result<()> {
        if let Some((ink, at)) = p.state.lettering {
            let command = ink.commands().get(at).ok_or(Error::InvalidPosition)?;
            p.state.lettering = Some((ink, at + 1));
            if r.glyphs.is_empty() {
                return Ok(());
            }
            p.units.clear();
            p.units.extend(command.line_text().encode_utf16());
            return self.marked(p, p.state.tag, r, Reading::Original);
        }
        if p.state.widget || r.glyphs.is_empty() {
            return Ok(());
        }
        let line = p.state.line.ok_or_else(|| Error::Export("glyphs outside a line".into()))?;
        if p.state.annotation {
            // Search and copy should recover only the base. Keep the
            // pronunciation in the RT structure and the glyph CMap.
            return self.marked(p, p.state.tag, r, Reading::Detached);
        }
        if r.run.is_leader() {
            return self.marked(p, None, r, Reading::Leader(&line.line));
        }
        let r = if r.text == "\t" && !line.line.tabs().is_empty() { Letters { text: " ", ..r } } else { r };
        // The hyphen that the paragraph gives is painted, not read.
        if line.line.given_hyphen && r.run.text.end == line.text().len() && r.text.len() == r.run.text.len() {
            let cut = p.units.len().saturating_sub(1);
            match r.glyphs {
                [_] if r.text.len() == 1 => return self.marked(p, p.state.tag, r, Reading::Detached),
                [_, .., g] if g.cluster as usize == cut => {
                    let n = r.glyphs.len() - 1;
                    self.letters(p, slice(r, line, 0, n)?)?;
                    return self.marked(p, p.state.tag, slice(r, line, n, 1)?, Reading::Detached);
                }
                [g, .., _] if g.cluster as usize == cut => {
                    self.letters(p, slice(r, line, 1, r.glyphs.len() - 1)?)?;
                    return self.marked(p, p.state.tag, slice(r, line, 0, 1)?, Reading::Detached);
                }
                _ => (),
            }
        }
        let mut node = p.state.tag;
        let reading = line.line.reading_index(r.run);
        if !p.state.nested
            && let (Some(i), Some(k)) = (p.state.item, r.run.hyperlink_span().or(r.run.span))
            && let Some(target) = self.link(i, p.state.words(line.role), k as usize)
        {
            let span = self.link_start(i, p.state.words(line.role), k as usize);
            node = self.tags.inline(node, span, "Link");
            let start = r.run.start;
            let rect = if r.run.is_on_path() {
                r.run.ink.map_or(line.bounds, |ink| ink.translate(r.origin))
            } else if line.line.writing.vertical() {
                Rect::new(r.origin.x, r.origin.y + start, line.line.height, r.run.advance)
            } else {
                Rect::new(r.origin.x + start, r.origin.y, r.run.advance, line.line.height)
            };
            let rect = reading.and_then(|n| line.reading_bounds(n)).map_or(rect, |ink| rect.union(ink));
            let rect = line.line.code_index(r.run).and_then(|n| line.code_bounds(n)).map_or(rect, |b| rect.union(b));
            let rect = p.state.map.bounds(rect);
            p.area(Link { node, span, item: i, rect, target, text: r.text.to_string(), row: p.row });
        }
        // A link with words in two languages is one element, with a Span in it.
        if !p.state.nested {
            node = self.tongue(p, node, r.run);
        }

        if !p.state.nested
            && node.is_some()
            && let Some(n) = reading
        {
            let pair = &mut p.ruby[n];
            if pair.0.is_none() {
                *pair = self.tags.ruby(node, &line.line.readings()[n]);
            }
            node = pair.0;
        }
        if !p.state.nested
            && line.role.is_text()
            && let Some(i) = p.state.item
            && let Some(cap) = self.book.items[i].read.initial()
        {
            return self.opening(p, node, r, i, line, cap);
        }
        // The hyphen repeated from the line before is painted, not read.
        if line.line.repeated_hyphen && r.run.text.start == 0 && r.run.text.len() == 1 {
            return self.marked(p, node, r, Reading::Detached);
        }
        // No glyph stands for the space before the page of a contents row,
        // which would join the title.
        let at = r.run.text.start;
        if r.run.level == 0
            && at > 0
            && line.text().as_bytes()[at - 1] == b' '
            && p.state.item.is_some_and(|i| super::contents_target(&self.book, i).is_some())
            && !line.line.runs.iter().any(|a| a.text.contains(&(at - 1)))
        {
            return self.marked(p, node, r, Reading::Restored(&format!(" {}", r.text)));
        }
        self.marked(p, node, r, Reading::Original)
    }
    fn opening(
        &mut self,
        p: &mut Page<'a>,
        parent: Option<usize>,
        r: Letters<'a>,
        i: usize,
        line: &'a PlacedLine,
        cap: &'a crate::Initial,
    ) -> Result<()> {
        let read = self.book.items[i].read;
        let standalone = cap.word_rest == 0 && !read.initial_separator().is_empty();
        if matches!(line.role, LineRole::Initial | LineRole::Hanging) {
            let owner = self.tags.word_owner(i, r.glyphs[0].source_start).or(parent);
            // A whole word followed by a consumed separator is read
            // here. Moving it onto the next word would repeat it for
            // readers that honour both the Span and the next ToUnicode.
            if standalone && line.role == LineRole::Initial && r.run.text.start == 0 {
                let value = format!("{}{}", cap.word, read.initial_separator());
                return self.marked(p, owner, r, Reading::Sole(&value));
            }
            return self.marked(p, owner, r, Reading::Detached);
        }
        let first = read.first.lines.iter().find(|l| l.role == LineRole::Body).is_some_and(|l| std::ptr::eq(l, line));
        if standalone || (!first && line.line.plain.start >= cap.word_rest + cap.exchange_plain.len()) {
            return self.marked(p, parent, r, Reading::Original);
        }
        let offset = cap.exchange_plain.start;
        let at_unit = if offset != 0 && cap.word_rest == offset { offset - 1 } else { offset };
        let kind = |tags: &super::super::tags::Tags, g: &crate::Glyph| Part {
            owner: tags.word_owner(i, g.source_start),
            restore: first && (g.cluster as usize..g.cluster_end as usize).contains(&at_unit),
        };
        let mut at = 0;
        while at < r.glyphs.len() {
            let part = kind(&self.tags, &r.glyphs[at]);
            let n = r.glyphs[at..].iter().take_while(|g| kind(&self.tags, g) == part).count();
            let fragment = slice(r, line, at, n)?;
            let node = part.owner.or(parent);
            if part.restore {
                // In a script without a word separator the next
                // cluster can carry the initial for flat extraction.
                // Its own tagged reading must still omit the initial.
                let node = if part.owner.is_none() { self.tags.actual(parent, fragment.text, "") } else { node };
                let separator = read.initial_separator();
                let b = |s: &str, u| byte_of(s, u).ok_or(Error::InvalidPosition);
                let a = b(&cap.word, offset)?;
                let z = b(&cap.word, cap.exchange_plain.end)?;
                let j = b(fragment.text, offset - fragment.glyphs[0].cluster as usize)?;
                let reading = format!("{}{}{}{}", &fragment.text[..j], &cap.word[a..z], separator, &fragment.text[j..]);
                self.marked(p, node, fragment, Reading::Restored(&reading))?;
            } else {
                self.marked(p, node, fragment, Reading::Original)?;
            }
            at += n;
        }
        Ok(())
    }
    fn marked(&mut self, p: &mut Page<'a>, node: Option<usize>, r: Letters<'a>, reading: Reading<'_>) -> Result<()> {
        if p.open_tag != Some(node) {
            p.close_text(self.target.tagged);
            self.tags.begin(&mut p.data, node, p.index, p.id)?;
            p.open_tag = Some(node);
        }
        // A separate rotated Tm per letter makes some readers break a name
        // into one line per letter even inside ActualText. Paint the same
        // outlines as SVG, then place the embedded, selectable text once
        // across the line box. Restricted fonts keep their text matrices.
        if r.run.is_on_path()
            && r.face.embedding().outlines
            && let Some(line) = p.state.line
        {
            let ink = self.visible_ink(r);
            if ink != LetterInk::Hidden {
                p.data.push_str("q\n");
                let operator = match ink {
                    LetterInk::Outline { color, width, hollow } => {
                        if hollow {
                            self.inks.set(&mut p.data, color, true, false)?;
                        } else {
                            self.inks.set(&mut p.data, r.color, false, false)?;
                            self.inks.change(&mut p.data, color, true)?;
                        }
                        writeln!(p.data, "{} w", Num(r.outline_width(width)))?;
                        if hollow { "S" } else { "B" }
                    }
                    _ => {
                        self.inks.set(&mut p.data, r.color, false, false)?;
                        "f"
                    }
                };
                self.outlines(p, r, operator)?;
                p.data.push_str("Q\n");
            }
            let bounds = line.bounds;
            let w = bounds.width / line.line.advance.max(1.);
            let h = (bounds.height / line.line.height.max(1.)).min(1.);
            let at = Point::new(bounds.x, bounds.y + (bounds.height - line.line.height * h) * 0.5);
            let axes = Transform::scale(w, h).then(Transform::translation(at));
            let hidden = Letters { ink: LetterInk::Hidden, ..r };
            self.paint_reading(&mut p.data, &p.units, hidden, Reading::Path(axes), (false, false))?;
            return Ok(());
        }
        let units = if p.state.annotation { &p.label } else { &p.units };
        let vertical = p.state.vertical && r.run.rotation == 0 && !r.run.combined;
        // The words of a line with both directions are read glyph by glyph.
        let line = p.state.line.filter(|_| !p.state.annotation);
        let mixed = r.run.level > 0 || line.is_some_and(|l| l.line.runs.iter().any(|run| run.level > 0));
        if p.state.vertical
            && r.run.text.start == 0
            && !mixed
            && !p.state.nested
            && !p.state.widget
            && let Some(title) = line.and_then(|l| title_reading(&l.line))
            && p.state.item.is_some_and(|i| super::contents_target(&self.book, i).is_some())
        {
            p.title = Some((p.data.len(), title));
        }
        self.paint_reading(&mut p.data, units, r, reading, (vertical, mixed))?;
        if let Some((at, title)) = p.title
            && r.run.text.end == title.len()
        {
            p.title = None;
            if !p.data[at..].contains("/ActualText") {
                p.data.insert_str(at, &format!("/Span << /ActualText {} >> BDC\n", string(title)));
                p.data.push_str("EMC\n");
            }
        }
        Ok(())
    }
}

impl<'a> Output<'a> {
    /// Share the positioned text path between page content and the
    /// replaceable appearance of an editable form widget.
    pub(in crate::publication::pdf) fn paint_glyphs(
        &mut self,
        data: &mut String,
        units: &[u16],
        r: Letters<'_>,
    ) -> Result<Ref> {
        let mixed = r.run.level > 0;
        self.paint_reading(data, units, r, Reading::Original, (false, mixed))
    }
    /// Letters drawn once more, which nobody reads.
    pub(super) fn paint_detached(
        &mut self,
        data: &mut String,
        units: &[u16],
        r: Letters<'_>,
        vertical: bool,
    ) -> Result<()> {
        self.paint_reading(data, units, r, Reading::Detached, (vertical, false)).map(|_| ())
    }
    fn visible_ink(&mut self, r: Letters<'_>) -> LetterInk {
        let mut ink = r.ink;
        if ink != LetterInk::Hidden
            && !matches!(ink, LetterInk::Outline { hollow: true, .. })
            && self.inks.hides(r.color)
        {
            ink = match ink {
                LetterInk::Outline { color, width, .. } => LetterInk::Outline { color, width, hollow: true },
                _ => LetterInk::Hidden,
            };
        }
        if let LetterInk::Outline { color, hollow, .. } = ink
            && self.inks.hides(color)
        {
            ink = if hollow { LetterInk::Hidden } else { LetterInk::Filled };
        }
        ink
    }
    fn paint_reading(
        &mut self,
        data: &mut String,
        units: &[u16],
        r: Letters<'_>,
        reading: Reading<'_>,
        (vertical, mixed): (bool, bool),
    ) -> Result<Ref> {
        // Letters in an ink that leaves no mark can still be read.
        let ink = self.visible_ink(r);
        let face = self.book.view.fonts().get(r.run.font).ok_or_else(|| Error::InvalidFont("PDF run face".into()))?;
        let font = self.fonts.select(&mut self.file, r.run.font, face)?;
        let text = |g: &crate::Glyph| {
            units
                .get(g.cluster as usize..g.cluster_end as usize)
                .ok_or_else(|| Error::Export("invalid glyph cluster in PDF".into()))
        };
        let turned = mixed && !vertical && r.run.rotation < 2 && r.run.scale.x > 0.;
        let turned = turned && !r.run.is_on_path() && matches!(&reading, Reading::Original);
        let mut replacement = !matches!(&reading, Reading::Original)
            || r.run.rtl()
            || r.glyphs.windows(2).any(|g| g[0].cluster == g[1].cluster);
        let start = data.len();
        data.push_str("q\n");
        let mode = match ink {
            LetterInk::Filled => "",
            LetterInk::Outline { hollow: true, .. } => "1 Tr\n",
            LetterInk::Outline { .. } => "2 Tr\n",
            LetterInk::Hidden => "3 Tr\n",
        };
        if let LetterInk::Outline { color, width, hollow } = ink {
            if hollow {
                self.inks.set(data, color, true, false)?;
            } else {
                self.inks.set(data, r.color, false, false)?;
                self.inks.change(data, color, true)?;
            }
            writeln!(data, "{} w", Num(width * self.scale))?;
        } else if ink == LetterInk::Filled {
            self.inks.set(data, r.color, false, false)?;
        }
        data.push_str(mode);
        let mut slot = None;
        if let Reading::Restored(logical) = &reading {
            // Some readers match the suffix against the glyph's normal
            // Unicode and discard the restored prefix in ActualText.
            // Expose the same reading in the glyph's own ToUnicode.
            let value = logical.encode_utf16().collect::<Vec<_>>();
            if value.len() <= 256 && r.glyphs.len() == 1 {
                let first = &r.glyphs[0];
                slot = Some(font.reading(&mut self.file, first.id, text(first)?, &value));
            }
        }
        let vertical = vertical && slot.is_none();
        if vertical {
            font.vertical.get_or_insert_with(|| self.file.reserve());
            writeln!(data, "BT /V{} {} Tf", r.run.font.index(), Num(r.run.size * self.scale))?;
        } else if let Some(slot) = slot {
            writeln!(data, "BT /I{}_{slot} {} Tf", r.run.font.index(), Num(r.run.size * self.scale))?;
        } else {
            writeln!(data, "BT /F{} {} Tf", r.run.font.index(), Num(r.run.size * self.scale))?;
        }
        if turned {
            fonts::show(data, font, &r, units, self.scale)?;
            data.push_str("ET\nQ\n");
            return Ok(font.id);
        }
        let own = fonts::shared(font, &r, units)?;
        // A reading supplied by a CMap needs no second copy. Restoring
        // text by ActualText alone must happen after Tf, otherwise
        // consumers can infer a line break from the previous font size.
        let text_start = data.len();
        let em = f64::from(r.face.metrics().units_per_em);
        // Keep the VDT positions authoritative. Relative PDF offsets can
        // encode horizontal spacing, including kerning and justification.
        // Leave raised marks and rotations on independent text matrices.
        let mut glyphs = r.glyphs;
        let mut shown = 0;
        while let Some(first) = glyphs.first() {
            let matrix = if let Reading::Path(axes) = reading
                && let Some(back) = r.run.cluster_transform(first).and_then(Transform::inverse)
            {
                r.run.placement(first, r.face.metrics().units_per_em).then(back).then(axes)
            } else {
                r.placement(first)
            };
            let [a, b, c, d, mut x, mut y] = matrix.0;
            if vertical {
                // In Identity-V the PDF pen is above the alphabetic
                // origin by 880 units and to its right by the W2
                // offset. Preserve the shaped origin exactly.
                let dx = font.vertical_x(first.id) * em / 1000.;
                let dy = 0.88 * em;
                x += a * dx + c * dy;
                y += b * dx + d * dy;
            }
            let [a, b, c, d] = [a, b, c, d].map(|v| Num(v * em / r.run.size));
            write!(data, "{a} {b} {c} {d} {} {} Tm ", Num(x * self.scale), Num(y * self.scale))?;
            let n = if !vertical && r.run.rotation == 0 && a.0 > 0. && !r.run.is_on_path() {
                glyphs.iter().take_while(|g| g.origin.y == first.origin.y).count()
            } else {
                1
            };
            let (row, rest) = glyphs.split_at(n);
            glyphs = rest;
            data.push_str(if n > 1 { "[<" } else { "<" });
            for (i, glyph) in row.iter().enumerate() {
                let logical = match &own {
                    Some(own) => &own[shown],
                    None => text(glyph)?,
                };
                shown += 1;
                replacement |= !font.matches_mapping(glyph.id, logical);
                let cid = font.cid(glyph.id, logical);
                if let Reading::Leader(line) = &reading
                    && let Some(pattern) = line.leader_units(r.run.font, glyph.id)
                {
                    font.leader(cid, pattern);
                }
                write!(data, "{cid:04X}")?;
                if let Some(next) = row.get(i + 1) {
                    let actual = (next.origin.x - glyph.origin.x) * 1000. / (a.0 * r.run.size);
                    let adjustment = font.width(glyph.id) - actual;
                    if adjustment.abs() > 0.000000005 {
                        write!(data, "> {} <", Num(adjustment))?;
                    }
                }
            }
            data.push_str(if n > 1 { ">] TJ\n" } else { "> Tj\n" });
        }
        // The same GID may represent several source sequences (for
        // example a compatibility ligature and the letters it encodes).
        // Supply actual text only where the font's ToUnicode is ambiguous.
        // The entire path has ActualText in logical order, including spaces.
        // Nested replacements for bidi runs or marks would mask it.
        replacement &= !r.run.is_on_path();
        let inner = matches!(reading, Reading::Restored(_) | Reading::Sole(_));
        if replacement && slot.is_none() {
            let logical = match reading {
                Reading::Detached => "<FEFF>".to_owned(),
                Reading::Restored(text) | Reading::Sole(text) => string(text),
                Reading::Original | Reading::Leader(_) | Reading::Path(_) => string(r.text),
            };
            data.insert_str(
                if inner { text_start } else { start },
                &format!("/Span << /ActualText {logical} >> BDC\n"),
            );
            if inner {
                data.push_str("EMC\n");
            }
        }
        data.push_str("ET\nQ\n");
        if replacement && !inner {
            data.push_str("EMC\n")
        }
        Ok(font.id)
    }
}
