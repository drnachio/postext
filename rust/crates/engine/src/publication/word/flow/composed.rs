//! Pages drawn from templates. Word has no frames that text fills, so what
//! fills them is set as running text on a page of its own: the frames in the
//! order of the Markdown, each in its box when the template draws one, with
//! the words and the pictures that the template puts round the title.
use super::group::Group;
use super::{Block, BlockId, BlockKind, Diagnostic, Piece, Result, Story, Track, Writer, callout::Field, twips};
use crate::{
    Color, Styles,
    composed::Template,
    layout::around::{Around, Badge, Matter, Site},
};
use serde_json::Value;
use std::{collections::BTreeMap, fmt::Write, ops::Range, sync::Arc};

/// The colours of a page and the styles in them.
#[derive(Clone)]
pub(in crate::publication::word) struct Tone {
    /// The changes to the palette, as text.
    pub key: Arc<str>,
    pub styles: Arc<Styles>,
}

/// The template of the page or the module that the text is in.
pub(super) struct Sheet {
    template: Arc<Template>,
    /// The number that the template prints for a title without one.
    pub number: Option<(BlockId, String)>,
}

fn fence(name: &str) -> bool {
    matches!(name, "composedPage" | "module" | "frame")
}
fn slot(b: &Block) -> Option<&str> {
    b.attrs.get("slot").map(|s| s.trim()).filter(|s| !s.is_empty())
}
/// The frame that a picture is set over, as a photo in the corner of a box.
fn host<'a>(template: &'a Template, name: &str) -> Option<&'a str> {
    let frame = template.frame(name)?;
    let to = frame["placement"]["anchor"]["to"].as_str()?.strip_prefix('#')?;
    frame["layer"].as_f64().is_none_or(|n| n > 0.).then_some(to)
}
/// Whether a style draws anything round its text.
fn draws(style: &Value) -> bool {
    let white = |v: &Value| Color::read(v, Color::WHITE) == Color::WHITE;
    style["backgroundEnabled"] == true && !white(&style["background"])
        || style["border"]["enabled"] == true
        || style["stripe"]["enabled"] == true
        || style["label"].is_object()
}

impl Story<'_> {
    pub(super) fn badge(&self, id: BlockId) -> Option<String> {
        let found = self.sheets.iter().rev().find_map(|s| s.number.as_ref().filter(|(at, _)| *at == id))?;
        Some(format!("{} ", found.1))
    }
}

impl Writer<'_> {
    /// The styles in the colours of the page being written.
    pub(super) fn tone(&self) -> &Arc<Styles> {
        self.tone.as_ref().map_or(&self.styles, |t| &t.styles)
    }

    /// Changes some colours of the palette, and returns the ones before.
    pub(super) fn recolour(&mut self, s: &Story<'_>, own: &[&str]) -> Result<Option<Tone>> {
        let before = self.tone.clone();
        let mut palette = BTreeMap::new();
        let known = before.as_ref().map(|t| t.key.to_string()).unwrap_or_default();
        for text in std::iter::once(known.as_str()).chain(own.iter().copied()) {
            palette.extend(crate::layout::part_palette(text));
        }
        if palette.is_empty() || self.plain {
            return Ok(before);
        }
        let mut key = String::new();
        for (name, colour) in &palette {
            write!(key, "{name}={colour} ")?;
        }
        if before.as_ref().is_some_and(|t| *t.key == *key) {
            return Ok(before);
        }
        let known = self.tones.iter().find(|t| *t.key == *key).cloned();
        let tone = match known {
            Some(tone) => tone,
            None => {
                let doc = s.source.document;
                let styles = Styles::coloured(doc.config(), doc.default_text_language(), &palette)?;
                let tone = Tone { key: key.into(), styles: Arc::new(styles) };
                self.tones.push(tone.clone());
                tone
            }
        };
        self.tone = Some(tone);
        Ok(before)
    }

    /// Writes a fence of a composed page and what is in it. Returns the
    /// block after it, or nothing for any other fence.
    pub(super) fn sheet_scope(
        &mut self,
        s: &mut Story<'_>,
        track: &mut Track,
        id: BlockId,
        b: &Block,
        end: usize,
    ) -> Result<Option<usize>> {
        let BlockKind::Begin(name) = &b.kind else { return Ok(None) };
        if !fence(name) {
            return Ok(None);
        }
        s.last_list = None;
        match name.as_ref() {
            "frame" => self.frame(s, track, id, b, end)?,
            _ => self.composed(s, track, id, b, end)?,
        }
        s.last_list = None;
        Ok(Some(end + 1))
    }

    fn template(&self, key: &str) -> Option<Arc<Template>> {
        self.tone().templates().shared(key, crate::composed::Side::Base).cloned()
    }

    /// A page or a module.
    fn composed(&mut self, s: &mut Story<'_>, track: &mut Track, id: BlockId, b: &Block, end: usize) -> Result<()> {
        let page = matches!(&b.kind, BlockKind::Begin(n) if n.as_ref() == "composedPage");
        let attr = |k: &str| b.attrs.get(k).map_or("", |v| v.trim());
        let key = attr("template").to_owned();
        let first = self.template(&key);
        let shown = |part: &str| first.as_ref().is_none_or(|t| t.settings()[part] != false);
        let heads = [shown("header"), shown("footer")];
        self.band(s, id, if page { Piece::Page(heads) } else { Piece::Flow(false) })?;
        let colours = first.as_ref().and_then(|t| t.settings()["palette"].as_str()).unwrap_or_default();
        let before = self.recolour(s, &[colours, attr("palette")])?;
        let template = self.template(&key);
        let name = if page { "composedPage" } else { "module" };
        let colon = if key.is_empty() { "" } else { ":" };
        self.control(&format!("ptx:{name}{colon}{key}"), Some(b))?;
        let start = self.body.len();
        s.groups.push(Group::plain(usize::MAX, s.boxes.len(), start));
        self.places(track, id)?;
        let start = self.body.len();
        let children = children(s, track, id, end);
        let chapter = &s.source.chapters[id.chapter];
        let block = |i: usize| chapter.block(i).unwrap();
        // The heading of the page itself takes the head of its template.
        let title = children.iter().map(|r| r.start).find(|&i| matches!(block(i).kind, BlockKind::Heading(_)));
        let around = match &template {
            Some(template) => {
                let tone = self.tone().clone();
                let title = title.map(|i| (BlockId { index: i, ..id }, block(i)));
                let site = self.site(s, &tone, template, id, b);
                site.around(title, self.plain)?
            }
            None => Around::default(),
        };
        let led = title.is_some()
            && template.as_ref().zip(title).is_some_and(|(t, i)| {
                let BlockKind::Heading(level) = block(i).kind else { return false };
                t.frames().iter().any(|f| f["takes"] == *format!("h{level}"))
            });
        if let Some(tint) = around.tint.filter(|_| page && !self.plain) {
            self.ground(tint)?;
        }
        let first = title.or_else(|| (id.index + 1..end).find(|&i| matches!(block(i).kind, BlockKind::Heading(_))));
        let number = first.and_then(|index| {
            let at = BlockId { index, ..id };
            let own = s.source.outline.prefixes.get(&at).is_some_and(|p| !p.is_empty());
            let shown = around.number.clone().or_else(|| self.counted(s, template.as_deref()?, at))?;
            (!own).then_some((at, shown))
        });
        let filled: Vec<String> = children.iter().filter_map(|r| slot(block(r.start)).map(str::to_owned)).collect();
        let mut moved: BTreeMap<usize, Vec<Range<usize>>> = BTreeMap::new();
        if let Some(t) = &template {
            for r in &children {
                let b = block(r.start);
                if matches!(b.kind, BlockKind::Resource(_))
                    && let Some(to) = slot(b).and_then(|name| host(t, name))
                    && let Some(frame) = children.iter().find(|r| {
                        let b = block(r.start);
                        matches!(&b.kind, BlockKind::Begin(n) if n.as_ref() == "frame") && slot(b) == Some(to)
                    })
                {
                    moved.entry(frame.start).or_default().push(r.clone());
                }
            }
        }
        let inside: Vec<usize> = moved.values().flatten().map(|r| r.start).collect();
        s.over.append(&mut moved);
        let sheets = s.sheets.len();
        if let Some(template) = template.clone() {
            s.sheets.push(Sheet { template, number });
        }
        if !led {
            self.head(s, id, b, &key, &around.above)?;
        }
        for r in children {
            if inside.contains(&r.start) {
                continue;
            }
            if led && title == Some(r.start) {
                self.title(s, track, (id, b), &key, &around, r)?;
            } else {
                self.walk(s, track, id.chapter, r)?;
            }
        }
        if let Some(t) = template.filter(|_| !self.plain) {
            let tone = self.tone().clone();
            for frame in t.frames() {
                let name = frame["name"].as_str().unwrap_or_default();
                if !filled.iter().any(|f| f == name)
                    && let Some(rules) = self.site(s, &tone, &t, id, b).rules(frame)
                {
                    self.writing_lines(rules)?;
                }
            }
        }
        s.sheets.truncate(sheets);
        self.tone = before;
        if page && self.body.len() == start {
            let at = s.source.chapters[id.chapter].range(id.index).unwrap();
            self.warnings.push(Diagnostic::warning("docxEmptyPage", format!("no text for Word on page {key}")).at(at));
        }
        self.close_group(s)
    }

    fn site<'a>(
        &self,
        s: &'a Story<'_>,
        styles: &'a Styles,
        template: &'a Template,
        at: BlockId,
        b: &'a Block,
    ) -> Site<'a> {
        let meta = &s.source.chapters[0].front.metadata;
        Site { styles, outline: &s.source.outline, doc: s.source.document, template, attrs: &b.attrs, at, meta }
    }

    /// The number that a template prints for a title in one of its frames.
    fn counted(&self, s: &Story<'_>, template: &Template, id: BlockId) -> Option<String> {
        let list = template.settings()["decoration"]["elements"].as_array()?;
        list.iter().any(|e| e["content"].as_str().is_some_and(|c| c.contains("{headingNumber"))).then_some(())?;
        s.source.outline.heading_number(id, &self.styles)
    }

    /// The names that lead to a scope, before what it holds.
    pub(super) fn places(&mut self, track: &Track, id: BlockId) -> Result<()> {
        for name in track.anchors.get(&id).into_iter().flatten() {
            self.body.push_str(r#"<w:p><w:pPr><w:pStyle w:val="PostextFigure"/></w:pPr>"#);
            self.review.anchor(name, &mut self.body)?;
            self.body.push_str("</w:p>");
        }
        Ok(())
    }

    fn head(&mut self, s: &mut Story<'_>, id: BlockId, b: &Block, key: &str, above: &[Matter]) -> Result<()> {
        for matter in above {
            match matter {
                Matter::Words { key: name, label, attribute } => {
                    let style = self.design_style(&format!("page {key}"), name, label, None)?;
                    if let Some(key) = attribute {
                        self.attribute(s, id, b, Field { key, style: &style, extra: "", fallback: "" })?;
                        continue;
                    }
                    for line in label.text.lines().filter(|l| !l.trim().is_empty()) {
                        let runs = self.generated_field(s, line, &format!("page:{name}"))?;
                        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr>{runs}</w:p>"#)?;
                    }
                }
                Matter::Picture(image) => {
                    self.design_picture(s, image, r#"<w:spacing w:before="0" w:after="120"/>"#, 0.)?
                }
            }
        }
        Ok(())
    }

    /// The title of a page with what its template sets round it.
    fn title(
        &mut self,
        s: &mut Story<'_>,
        track: &mut Track,
        (id, b): (BlockId, &Block),
        key: &str,
        around: &Around,
        r: Range<usize>,
    ) -> Result<()> {
        self.head(s, id, b, key, &around.above)?;
        let at = BlockId { index: r.start, ..id };
        let block = s.source.chapters[id.chapter].block(r.start).unwrap();
        let frame = s.sheets.last().and_then(|sheet| {
            let BlockKind::Heading(level) = block.kind else { return None };
            sheet.template.frames().iter().find(|f| f["takes"] == *format!("h{level}")).cloned()
        });
        let boxed = match frame.as_ref().and_then(|f| f["style"].as_str()) {
            Some(style) => {
                let design = self.box_style(style)?;
                let fill = Color::read(&design.cfg["background"], Color::CLEAR);
                let set = design.known() && design.cfg["backgroundEnabled"] == true;
                (set && fill.a > 0 && fill != Color::WHITE).then_some(fill)
            }
            None => None,
        };
        let Some(fill) = boxed.or(around.band).filter(|_| !self.plain) else {
            self.walk(s, track, id.chapter, r)?;
            return Ok(());
        };
        let shade =
            format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{:02X}{:02X}{:02X}"/>"#, fill.r, fill.g, fill.b);
        let width = self.measure(s);
        self.table(1, width, false, "")?;
        write!(
            self.body,
            concat!(
                r#"<w:tr><w:trPr><w:cantSplit/></w:trPr><w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>{}<w:tcMar>"#,
                r#"<w:top w:w="100" w:type="dxa"/><w:left w:w="160" w:type="dxa"/><w:bottom w:w="100" w:type="dxa"/>"#,
                r#"<w:right w:w="160" w:type="dxa"/></w:tcMar></w:tcPr>"#
            ),
            width, shade
        )?;
        let badge = around.badge.as_ref().zip(around.number.as_deref());
        let anchors = track.anchors.get(&at).cloned().unwrap_or_default();
        self.band_title(s, at, key, badge, &anchors)?;
        self.body.push_str("</w:tc></w:tr></w:tbl>");
        self.spacer(120, true)?;
        s.no_indent = true;
        self.cited_pictures(s, track, at)
    }

    /// The plate that the number of a title stands on. Word has no disc.
    pub(super) fn plate(&self, badge: &Badge) -> Result<String> {
        let mut text = badge.label.style.text.clone();
        text.size = text.size.min(40. / 72. * self.styles.page.dpi);
        let mut props = self.formatted_face(&text, false, false)?;
        if let Some(c) = badge.fill {
            write!(props, r#"<w:shd w:val="clear" w:color="auto" w:fill="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b)?;
        }
        Ok(props)
    }

    fn frame(&mut self, s: &mut Story<'_>, track: &mut Track, id: BlockId, b: &Block, end: usize) -> Result<()> {
        self.band(s, id, Piece::Flow(false))?;
        let name = slot(b).unwrap_or_default();
        let frame = s.sheets.iter().rev().find_map(|t| t.template.frame(name).cloned()).unwrap_or(Value::Null);
        let own = b.attrs.get("style").map(|v| v.trim()).filter(|v| !v.is_empty());
        let style = own.or(frame["style"].as_str()).unwrap_or_default().to_owned();
        let tag = if name.is_empty() { "ptx:frame".to_owned() } else { format!("ptx:frame:{name}") };
        let boxed = !style.is_empty() && {
            let design = self.box_style(&style)?;
            design.known() && draws(&design.cfg)
        };
        if boxed {
            self.open_box(s, id, b, (&style, &tag, frame["span"] == "page"), end, &[])?;
            self.places(track, id)?;
        } else {
            self.control(&tag, Some(b))?;
            s.groups.push(Group::plain(usize::MAX, s.boxes.len(), self.body.len()));
            self.places(track, id)?;
            self.box_style("")?;
            for key in ["label", "title"] {
                self.attribute(s, id, b, Field { key, style: "PostextBoxTitle", extra: "", fallback: "" })?;
            }
        }
        self.walk(s, track, id.chapter, id.index + 1..end)?;
        for r in s.over.remove(&id.index).unwrap_or_default() {
            self.walk(s, track, id.chapter, r)?;
        }
        if boxed { self.close_callout(s) } else { self.close_group(s) }
    }

    /// Lines to write on.
    fn writing_lines(&mut self, (count, pitch, color): (usize, f64, Color)) -> Result<()> {
        let height = twips(pitch, self.styles.page.dpi).clamp(200, 2000);
        let color = format!("{:02X}{:02X}{:02X}", color.r, color.g, color.b);
        let rule = |side: &str| format!(r#"<w:{side} w:val="single" w:sz="4" w:space="1" w:color="{color}"/>"#);
        let border = format!("<w:pBdr>{}{}</w:pBdr>", rule("bottom"), rule("between"));
        for _ in 0..count {
            write!(
                self.body,
                r#"<w:p><w:pPr><w:pStyle w:val="Normal"/>{border}<w:spacing w:before="0" w:after="0" w:line="{height}" w:lineRule="exact"/><w:ind w:firstLine="0"/></w:pPr></w:p>"#
            )?;
        }
        Ok(())
    }

    /// The colour of a whole page, behind its text.
    fn ground(&mut self, color: Color) -> Result<()> {
        let page = &self.styles.page;
        let emu = |px: f64| (px * 914400. / page.dpi).round() as i64;
        let (w, h) = (emu(page.width), emu(page.height));
        self.drawing += 1;
        let i = self.drawing;
        let fill = format!("{:02X}{:02X}{:02X}", color.r, color.g, color.b);
        write!(
            self.body,
            concat!(
                r#"<w:p><w:pPr><w:keepNext/><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/><w:ind w:firstLine="0"/></w:pPr>"#,
                r#"<w:r><w:rPr><w:noProof/></w:rPr><w:drawing><wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="{i}" behindDoc="1" locked="1" layoutInCell="1" allowOverlap="1">"#,
                r#"<wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionH><wp:positionV relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
                r#"<wp:extent cx="{w}" cy="{h}"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/><wp:docPr id="{i}" name="ptx ground {i}"><a:extLst><a:ext uri="{{C183D7F6-B498-43B3-948B-1728B52AA6E4}}"><adec:decorative xmlns:adec="http://schemas.microsoft.com/office/drawing/2017/decorative" val="1"/></a:ext></a:extLst></wp:docPr>"#,
                r#"<wp:cNvGraphicFramePr/><a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp><wps:cNvSpPr/>"#,
                r#"<wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val="{fill}"/></a:solidFill><a:ln><a:noFill/></a:ln></wps:spPr>"#,
                r#"<wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r></w:p>"#
            ),
            i = i,
            w = w,
            h = h,
            fill = fill
        )?;
        Ok(())
    }
}

/// The blocks and the scopes that a scope holds directly.
fn children(s: &Story<'_>, track: &Track, id: BlockId, end: usize) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut at = id.index + 1;
    while at < end {
        let own = BlockId { index: at, ..id };
        let begins = matches!(s.source.chapters[id.chapter].block(at).map(|b| &b.kind), Some(BlockKind::Begin(_)));
        let stop = track.scopes.get(&own).copied().filter(|&e| begins && e < end).unwrap_or(at);
        out.push(at..stop + 1);
        at = stop + 1;
    }
    out
}
