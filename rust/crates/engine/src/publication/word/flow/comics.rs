//! Comic pages and strips. Word cannot letter a picture, so each panel is
//! its picture and then its script, a paragraph for each line, with the name
//! of who speaks. The words stay in their place in the Markdown.
use super::{Block, BlockId, Piece, Result, Story, Track, Writer, figures::Figure, group::Group};
use crate::{
    SourceRange,
    comics::{Axis, FrameLayout, Kind, Role, Script, SplitList, Utterance, lettering::Catalogue},
};
use std::{fmt::Write, ops::Range};

const SPACE: &str = r#"<w:ind w:firstLine="0"/><w:jc w:val="left"/>"#;

/// The share of a strip that each panel takes, when they stand in one row
/// in a split that says so.
fn shares(split: &SplitList, count: usize) -> Vec<f64> {
    let flat = split.axis == Some(Axis::Columns)
        && split.items.len() == count
        && split.items.iter().all(|i| i.children.is_none());
    if !flat {
        return vec![1. / count as f64; count];
    }
    let mut last = 0.;
    let ends = split.lines().into_iter().map(|[a, b]| (a + b) / 200.).chain([1.]);
    ends.map(|end| end - std::mem::replace(&mut last, end)).collect()
}

fn spoken(item: &Utterance) -> bool {
    item.role != Role::Note && !item.text.value.trim().is_empty()
}

impl Writer<'_> {
    /// Writes a comic. Returns the block after it, which can hold the
    /// Markdown of its panels.
    pub(super) fn comic(&mut self, s: &mut Story<'_>, track: &mut Track, id: BlockId, b: &Block) -> Result<usize> {
        let chapter = &s.source.chapters[id.chapter];
        let script = chapter.comic(id.index).unwrap();
        let fence = chapter.range(id.index).unwrap();
        let mut end = id.index + 1;
        while chapter.range(end).is_some_and(|r| r.start.utf16 < fence.end.utf16) {
            end += 1;
        }
        let strip = script.kind == Kind::Strip;
        let span = script.properties.get("span") == Some("page");
        let heads = [self.styles.settings["comics"]["runningHeads"] == true; 2];
        self.band(s, id, if strip { Piece::Flow(span) } else { Piece::Page(heads) })?;
        s.last_list = None;
        self.control(if strip { "ptx:strip" } else { "ptx:comicPage" }, Some(b))?;
        s.groups.push(Group::plain(usize::MAX, s.boxes.len(), self.body.len()));
        self.places(track, id)?;
        let start = self.body.len();
        let authored = script.panels.iter().any(|panel| {
            panel.items.iter().any(spoken)
                || panel.text.as_ref().is_some_and(|t| !t.is_empty())
                || panel.properties.get("art").is_some_and(|key| s.source.document.resource(key).is_some())
        });
        if strip && !authored {
            self.empty_page(s, super::empty::Page::Strip)?;
            self.strip_caption(s, id, script, fence)?;
        } else if strip {
            self.strip(s, track, id, script, fence, end)?;
        } else {
            let width = self.measure(s);
            for k in 0..script.panels.len() {
                self.panel(s, track, (id, script, fence), k, (width, false), end)?;
            }
            if self.body.len() == start {
                self.empty_page(s, super::empty::Page::Comic)?;
            }
        }
        self.close_group(s)?;
        s.last_list = None;
        Ok(end)
    }

    fn panel(
        &mut self,
        s: &mut Story<'_>,
        track: &mut Track,
        (id, script, fence): (BlockId, &Script, SourceRange),
        index: usize,
        (width, narrow): (i64, bool),
        end: usize,
    ) -> Result<()> {
        let panel = &script.panels[index];
        let lines: Vec<_> = panel.items.iter().filter(|i| spoken(i)).collect();
        let doc = s.source.document;
        let art = panel.properties.get("art").filter(|k| !k.is_empty()).and_then(|k| doc.resource(k));
        if let Some(resource) = art.filter(|r| super::can_place(r)) {
            self.review.resource(doc, resource)?;
            let sheet = self.sheet(s);
            let mut image = Figure::image(doc, resource, &sheet, self.plain);
            if let Some(alt) = panel.properties.get("alt").filter(|a| !a.is_empty()) {
                image.alt = alt.into();
            }
            // A tall panel leaves room for its lines on the same page.
            let page = &self.styles.page;
            let room = width as f64 * page.dpi / 1440.;
            let tall = page.content_area(0).height / 3.;
            let b = image.bounds;
            let fit = if narrow { room } else { room.min(tall * b.width / b.height) };
            let runs = self.picture_run(doc, resource, &image, Some(fit.max(1.)))?;
            if !runs.is_empty() {
                let next = if lines.is_empty() && panel.text.is_none() && !narrow { "" } else { "<w:keepNext/>" };
                write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="PostextFigure"/>{next}</w:pPr>{runs}</w:p>"#)?;
            }
        }
        if let Some(text) = panel.text.as_ref().filter(|t| !t.is_empty()) {
            let chapter = &s.source.chapters[id.chapter];
            let at = |i: usize| chapter.range(i).map_or(usize::MAX, |r| r.start.utf16 - fence.start.utf16);
            let from = (id.index + 1..end).find(|&i| at(i) >= text.start).unwrap_or(end);
            let to = (from..end).find(|&i| at(i) >= text.end).unwrap_or(end);
            self.walk(s, track, id.chapter, from..to)?;
        }
        let last = lines.len();
        for (k, item) in lines.into_iter().enumerate() {
            self.script_line(s, id, fence, item, (narrow || k + 1 < last, narrow))?;
        }
        Ok(())
    }

    fn within(&self, s: &Story<'_>, fence: SourceRange, part: &Range<usize>) -> Result<SourceRange> {
        let source = &s.source.document.chapter(fence.chapter).unwrap().source;
        let at = |n: usize| source.at_utf16(fence.start.utf16 + n);
        Ok(SourceRange { chapter: fence.chapter, start: at(part.start)?, end: at(part.end)? })
    }

    fn script_line(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        fence: SourceRange,
        item: &Utterance,
        (keep, narrow): (bool, bool),
    ) -> Result<()> {
        let (style, role) = self.script_style(item.role, narrow)?;
        let next = if keep { "<w:keepNext/>" } else { "" };
        let after = if keep { "" } else { r#"<w:spacing w:after="200"/>"# };
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{next}{after}</w:pPr>"#)?;
        if let Some(key) = item.speaker() {
            let cast = self.styles.settings["comics"]["cast"].as_array();
            let known = cast.and_then(|all| all.iter().find(|c| c["id"] == *key)?["name"].as_str());
            // A key is an identifier, "maya", and a name has its capital.
            let name = known.map(str::trim).filter(|n| !n.is_empty()).map_or_else(
                || {
                    let mut chars = key.chars();
                    let first = chars.next().into_iter().flat_map(char::to_uppercase);
                    first.chain(chars).collect()
                },
                str::to_owned,
            );
            if name == key {
                let at = self.within(s, fence, &item.label)?;
                self.mapped_words(s, at, &name, "comic:speaker")?;
            } else {
                let runs = self.generated_field(s, &name, "comic:speaker")?;
                self.body.push_str(&runs);
            }
            let colon = self.generated_field(s, ": ", "comic:colon")?;
            self.body.push_str(&colon);
        }
        let at = self.within(s, fence, &item.content)?;
        let (runs, log) = self.runs(s, id, at, &item.text, false)?;
        self.review.wrap(&mut self.body, &runs, log, s.origin(at, role, false))?;
        self.body.push_str("</w:p>");
        Ok(())
    }

    /// The style of a line of the script. Lettering is ragged, and a sound
    /// is set in its own face as on the page.
    fn script_style(&mut self, role: Role, narrow: bool) -> Result<(&'static str, &'static str)> {
        let small = r#"<w:spacing w:before="0" w:after="60"/>"#;
        let flat = format!("{small}{SPACE}");
        let (id, name, role, p, r) = match role {
            Role::Caption => {
                ("PostextComiccaption", "Postext Comic caption", "comic:caption", flat, "<w:i/><w:iCs/>".into())
            }
            Role::Sound if self.plain => {
                ("PostextComicsound", "Postext Comic sound", "comic:sfx", flat, "<w:b/><w:bCs/>".into())
            }
            Role::Sound => {
                let page = &self.styles.page;
                let letters = Catalogue::from_styles(&self.styles, page.dpi)?;
                let mut text = self.styles.body.text.clone();
                let mut caps = true;
                if let Some(style) = letters.style("sfx") {
                    text.family = style.family.to_string().into();
                    text.size = style.size.min(24. / 72. * page.dpi);
                    text.weight = style.weight;
                    text.italic = style.italic.unwrap_or(false);
                    text.color = crate::Color::from_hex(&style.color).unwrap_or(crate::Color::BLACK);
                    caps = style.uppercase;
                }
                text.tracking = 0.;
                let p = format!(r#"<w:keepLines/>{small}<w:ind w:firstLine="0"/><w:jc w:val="center"/>"#);
                ("PostextComicsound", "Postext Comic sound", "comic:sfx", p, self.formatted_face(&text, caps, false)?)
            }
            _ if narrow => {
                ("PostextComicspeechinapanel", "Postext Comic speech in a panel", "comic:speech", flat, String::new())
            }
            _ => {
                let p = format!(r#"{small}<w:ind w:left="360" w:hanging="360"/><w:jc w:val="left"/>"#);
                ("PostextComicspeech", "Postext Comic speech", "comic:speech", p, String::new())
            }
        };
        self.listed(id, name, p, r)?;
        Ok((id, role))
    }

    /// A strip is a table of one row, with its caption in a row under it
    /// so that both stay on one page.
    fn strip(
        &mut self,
        s: &mut Story<'_>,
        track: &mut Track,
        id: BlockId,
        script: &Script,
        fence: SourceRange,
        end: usize,
    ) -> Result<()> {
        const GUTTER: i64 = 113;
        const NARROW: i64 = 1400;
        let count = script.panels.len().max(1);
        let width = self.measure(s);
        let mut widths: Vec<i64> =
            shares(&script.split.tree, count).iter().map(|share| ((width as f64 * share) as i64).max(240)).collect();
        // In a narrow column the panels go down it in several rows.
        if count > 1 && widths.iter().any(|&w| w < NARROW) {
            let row = ((width / NARROW).max(1) as usize).min(count);
            widths = vec![width / row as i64; row];
        }
        let look = FrameLayout::from_page(&self.styles, 0)?.panel;
        let dpi = self.styles.page.dpi;
        let line = if self.plain {
            (4, "000000".to_owned())
        } else {
            (((look.width * 576. / dpi).round() as i64).clamp(4, 96), colour(&look.ink).unwrap_or("000000".into()))
        };
        let paper = colour(&look.background).filter(|c| !self.plain && c != "FFFFFF");
        let total: i64 = widths.iter().sum();
        write!(
            self.body,
            r#"<w:tbl><w:tblPr>{}<w:tblW w:w="{total}" w:type="dxa"/><w:jc w:val="center"/><w:tblCellSpacing w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblLook w:val="0000" w:firstRow="0" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="1" w:noVBand="1"/></w:tblPr><w:tblGrid>"#,
            super::tables::order(self.styles.body.rtl),
            GUTTER / 2
        )?;
        for w in &widths {
            write!(self.body, r#"<w:gridCol w:w="{w}"/>"#)?;
        }
        self.body.push_str("</w:tblGrid>");
        for k in 0..count.next_multiple_of(widths.len()) {
            let w = widths[k % widths.len()];
            if k % widths.len() == 0 {
                self.body.push_str(if k > 0 { "</w:tr>" } else { "" });
                self.body.push_str("<w:tr><w:trPr><w:cantSplit/></w:trPr>");
            }
            write!(self.body, r#"<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/><w:tcBorders>"#)?;
            for side in ["top", "left", "bottom", "right"] {
                write!(self.body, r#"<w:{side} w:val="single" w:sz="{}" w:space="0" w:color="{}"/>"#, line.0, line.1)?;
            }
            self.body.push_str("</w:tcBorders>");
            if let Some(paper) = &paper {
                write!(self.body, r#"<w:shd w:val="clear" w:color="auto" w:fill="{paper}"/>"#)?;
            }
            self.body.push_str(r#"<w:vAlign w:val="center"/></w:tcPr>"#);
            let inner = (w - 2 * GUTTER).max(240);
            s.groups.push(Group::cell(s.boxes.len(), self.body.len(), inner));
            if k < script.panels.len() {
                self.panel(s, track, (id, script, fence), k, (inner, true), end)?;
            }
            s.groups.pop();
            if self.body.ends_with("</w:tcPr>") || super::group::ends_with_table(&self.body) {
                self.body.push_str("<w:p><w:pPr><w:keepNext/></w:pPr></w:p>");
            }
            self.body.push_str("</w:tc>");
        }
        self.body.push_str("</w:tr>");
        let row = self.body.len();
        write!(
            self.body,
            r#"<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w="{total}" w:type="dxa"/><w:gridSpan w:val="{}"/></w:tcPr>"#,
            widths.len()
        )?;
        let cell = self.body.len();
        self.strip_caption(s, id, script, fence)?;
        if self.body.len() == cell {
            self.body.truncate(row);
        } else {
            self.body.push_str("</w:tc></w:tr>");
        }
        self.body.push_str("</w:tbl>");
        Ok(())
    }

    fn strip_caption(&mut self, s: &mut Story<'_>, id: BlockId, script: &Script, fence: SourceRange) -> Result<()> {
        let raw = script.properties.values.get("caption").map_or("", String::as_str);
        let label = s.source.outline.strip_labels.get(&id);
        if raw.trim().is_empty() && label.is_none_or(|l| l.caption.is_empty()) {
            return Ok(());
        }
        let kind = script.strip().and_then(|s| s.kind).unwrap_or_default().trim();
        let styles = self.styles.clone();
        let settings = styles.caption_style(s.source.document.type_for_resource(kind))?;
        let style = self.caption_id(kind, &settings)?;
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>"#)?;
        if let Some(label) = label {
            self.numbered_label(s, label, kind, settings.as_ref())?;
        }
        if let Some(at) = script.properties.sources.get("caption").filter(|r| !r.is_empty()) {
            let at = self.within(s, fence, at)?;
            let source = &s.source.document.chapter(fence.chapter).unwrap().source;
            if *source.slice(at.bytes())? == *raw {
                self.mapped_words(s, at, raw, "attr:strip:caption")?;
            } else {
                let runs = self.generated_field(s, raw, "attr:strip:caption")?;
                self.body.push_str(&runs);
            }
        }
        self.body.push_str("</w:p>");
        Ok(())
    }
}

fn colour(css: &str) -> Option<String> {
    let c = crate::Color::from_hex(css)?;
    (c.a > 0).then(|| format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b))
}
