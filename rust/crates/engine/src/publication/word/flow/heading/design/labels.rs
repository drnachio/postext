//! The texts of a design. One alone is a paragraph in a style with its
//! look, and those that stand on one line share the paragraph of the first,
//! each at a tab stop where the page sets it.
use super::super::{HIDDEN_SPACING, Look, hide};
use super::{BlockId, Content, Element, Owner, Props, Result, Sheet, Story, Writer, twips};
use crate::{
    Block, Rect,
    layout::heading_story::Label,
    publication::word::{flow::figures::range, styles},
};
use std::fmt::Write;

/// The look of a text that shares a line with one in another style.
#[derive(Default)]
pub(in crate::publication::word::flow) struct Face {
    pub props: String,
    /// The space that a pill keeps round its words.
    pub pad: bool,
}
impl Face {
    /// The marks that Word shows on the text, which are none of the source.
    pub fn flags(&self) -> &'static str {
        let on = |name: &str| self.props.contains(&format!(r#"<w:{name} w:val="1"/>"#));
        match (on("b"), on("i")) {
            (true, true) => "bi",
            (true, false) => "b",
            (false, true) => "i",
            _ => "",
        }
    }
}

impl Writer<'_> {
    /// The colour of the box of a text, when it shows on the paper.
    pub(in crate::publication::word::flow) fn pill(&self, label: &Label) -> Option<crate::Color> {
        let light = crate::quality::luminance;
        let paper = light(self.paper());
        label.fill.filter(|&c| !self.plain && (light(c) < 0.85 || (light(c) - paper).abs() > 0.04))
    }

    /// The runs of each line of a text.
    fn label_lines(&mut self, s: &mut Story<'_>, owner: &Owner<'_>, e: &Element, face: &Face) -> Result<Vec<String>> {
        let Content::Label(label) = &e.content else { return Ok(vec![]) };
        let role = format!("design:{}", e.key);
        match (owner, &label.field) {
            (Owner::Heading(_, envelope), Some((key, own))) => {
                if let Some(src) = envelope.units(s.source.document, own.clone()) {
                    // Every print owns the same typed field. The reader
                    // reconciles any competing edits before application.
                    return self.design_field(s, src, key, face);
                }
            }
            (Owner::Part(id, b), Some((key, _))) => {
                let source = &s.source.document.chapter(id.chapter).unwrap().source;
                if let Some(at) = s.source.chapters[id.chapter].container_attribute(source, id.index, key)? {
                    let mut runs = self.pad(s, face)?;
                    runs.push_str(&self.mapped_run(s, at, &b.attrs[key], &format!("attr:part:{key}"), face)?);
                    runs.push_str(&self.pad(s, face)?);
                    return Ok(vec![runs]);
                }
            }
            _ => {}
        }
        let mut out = vec![];
        for line in label.text.lines().filter(|l| !l.trim().is_empty()) {
            let mut runs = self.pad(s, face)?;
            runs.push_str(&self.generated_face(s, line, &role, face)?);
            runs.push_str(&self.pad(s, face)?);
            out.push(runs);
        }
        Ok(out)
    }

    /// The space that the box of a text leaves at its sides.
    pub(in crate::publication::word::flow) fn pad(&mut self, s: &mut Story<'_>, face: &Face) -> Result<String> {
        if face.pad { self.generated_face(s, "\u{a0}", "design:pill", face) } else { Ok(String::new()) }
    }

    pub(super) fn labels(
        &mut self,
        s: &mut Story<'_>,
        owner: &Owner<'_>,
        sheet: &Sheet,
        row: &[Element],
        (band, room, keep): (Option<Rect>, i64, bool),
        mut props: Props,
    ) -> Result<()> {
        let e = &row[0];
        let Content::Label(label) = &e.content else { return Ok(()) };
        let style = self.design_style(owner.slot(), &e.key, label, None, e.on, keep)?;
        let pad = self.pill(label);
        let face = Face { pad: pad.is_some(), ..Face::default() };
        if row.len() > 1 {
            return self.label_line(s, owner, sheet, row, (band, room), (&style, props));
        }
        if e.side.is_some() {
            props.after = Some(0);
        }
        if let Some(fill) = pad.filter(|_| e.on.is_some() && e.band.is_none()) {
            // LibreOffice paints a paragraph over a picture, and no run.
            let text = &label.style.text;
            let letters = label.text.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f64;
            let each = text.size * if label.uppercase { 0.55 } else { 0.48 } + text.tracking;
            let width = twips(letters * each + text.size * 1.2, self.styles.page.dpi);
            let free = (room - width).max(0);
            props.shade = Some(fill);
            props.indent = Some(match label.align {
                "center" => (free / 2, free / 2),
                "right" => (free, 0),
                _ => (0, free),
            });
        }
        for (i, runs) in self.label_lines(s, owner, e, &face)?.into_iter().enumerate() {
            let first =
                if i == 0 { props.to_string() } else { Props { page: "", before: None, ..props.clone() }.to_string() };
            write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{first}</w:pPr>{runs}</w:p>"#)?;
        }
        Ok(())
    }

    /// Texts on one line.
    fn label_line(
        &mut self,
        s: &mut Story<'_>,
        owner: &Owner<'_>,
        sheet: &Sheet,
        row: &[Element],
        (band, room): (Option<Rect>, i64),
        (style, mut props): (&str, Props),
    ) -> Result<()> {
        let (dpi, rtl) = (self.styles.page.dpi, self.styles.body.rtl);
        let frame = band.and_then(|b| b.intersection(sheet.area)).unwrap_or(sheet.area);
        let mut stops: Vec<(i64, &str)> = vec![];
        let mut runs = String::new();
        for (i, e) in row.iter().enumerate() {
            let Content::Label(label) = &e.content else { continue };
            let b = e.bounds;
            let start = if rtl { frame.right() - b.right() } else { b.x - frame.x };
            let side = styles::side(label.align, rtl);
            // A text that ends short of the line, right after another, keeps
            // its start: its width is not known.
            let short = i > 0 && start + b.width < frame.width - 2. * sheet.mm;
            let (stop, at) = match side {
                "center" => ("center", start + b.width / 2.),
                "right" if !short => ("right", start + b.width),
                _ => ("left", start),
            };
            let at = if stop == "right" && at >= frame.width - 2. { room } else { twips(at, dpi).clamp(0, room) };
            if i > 0 && e.follows.as_ref() == Some(&row[i - 1].key) {
                runs.push_str(&self.generated_field(s, " ", "design:gap")?);
            } else if i > 0 || stop != "left" || at > 0 {
                stops.push((at.max(i64::from(stop == "right")), stop));
                runs.push_str(&self.generated_field(s, "\t", "design:tab")?);
            }
            let mut face = Face { pad: self.pill(label).is_some(), ..Face::default() };
            if i > 0 {
                face.props = self.design_face(label, e.on)?;
            }
            runs.push_str(&self.label_lines(s, owner, e, &face)?.concat());
        }
        stops.sort_by_key(|s| s.0);
        stops.dedup_by_key(|s| s.0);
        for (at, kind) in stops {
            write!(props.tabs, r#"<w:tab w:val="{kind}" w:pos="{at}"/>"#)?;
        }
        props.start = true;
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{props}</w:pPr>{runs}</w:p>"#)?;
        Ok(())
    }

    /// The title of a part, which is an attribute of its fence.
    pub(super) fn part_title(&mut self, s: &mut Story<'_>, id: BlockId, b: &Block, look: Look<'_>) -> Result<()> {
        let Some(text) = b.attrs.get("title").filter(|t| !t.trim().is_empty()) else { return Ok(()) };
        let mut runs = String::new();
        if !look.before.is_empty() {
            runs.push_str(&self.generated_field(s, look.before, look.generated)?);
        }
        let source = &s.source.document.chapter(id.chapter).unwrap().source;
        let at = s.source.chapters[id.chapter].container_attribute(source, id.index, "title")?;
        runs.push_str(&match at {
            Some(at) => self.mapped_run(s, at, text, "attr:part:title", &Face::default())?,
            None => self.generated_field(s, text, "attr:part:title")?,
        });
        if !look.after.is_empty() {
            runs.push_str(&self.generated_field(s, look.after, look.generated)?);
        }
        let style = if look.style.is_empty() { "PostextPart" } else { look.style };
        let (keep, small, level) = if look.hidden {
            runs = hide(&runs);
            ("<w:keepNext/>", HIDDEN_SPACING, r#"<w:outlineLvl w:val="9"/>"#)
        } else {
            ("", "", "")
        };
        let props = look.props;
        write!(self.body, r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{keep}{props}{small}{level}</w:pPr>{runs}</w:p>"#)?;
        Ok(())
    }

    /// Words that the engine makes, in a look of their own.
    fn generated_face(&mut self, s: &mut Story<'_>, text: &str, role: &str, face: &Face) -> Result<String> {
        let mut log = crate::publication::word::map::Fragment::default();
        log.text = text.into();
        text.encode_utf16().for_each(|_| log.unit(None));
        log.format(0, face.flags(), None);
        let origin = s.origin(range(s.chapter, ""), role, false);
        let (mut xml, close) = self.review.delimit(log, origin, Some(serde_json::json!({"kind":"generated"})))?;
        crate::publication::word::inline::text_run(&mut xml, text, &face.props)?;
        xml.push_str(&close);
        Ok(xml)
    }
}
