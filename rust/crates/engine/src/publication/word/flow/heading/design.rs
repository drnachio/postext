//! A design as Word blocks, in its reading order. The words printed on one
//! box stand in a table with the colour of that box, a colour that covers
//! the page is drawn behind the text, and words on one line share it.
mod bands;
mod grounds;
mod labels;
use bands::inked;
pub(in crate::publication::word::flow) use labels::Face;

use super::super::{Track, group::ends_with_table};
use super::{CONTINUE, Heading, Look, PAGE, Result, Story, Writer, columns, twips};
use crate::{
    Block, BlockId, Color, SourceRange,
    layout::heading_story::{Content, Element, Projected, Sheet},
    publication::word::styles,
};
use bands::Band;
use std::{
    fmt::{self, Display, Write},
    ops::Range,
};

/// What a design is drawn for.
pub(in crate::publication::word::flow) enum Owner<'a> {
    /// A heading, and the source that holds its attributes.
    Heading(&'a Heading<'a>, SourceRange),
    /// The fence of a part.
    Part(BlockId, &'a Block),
}
impl Owner<'_> {
    fn slot(&self) -> &str {
        match self {
            Self::Heading(h, _) => &h.slot,
            Self::Part(..) => "part",
        }
    }
}

/// The text on the page of a part, which its design leaves room for.
pub(in crate::publication::word::flow) struct Body<'a> {
    pub track: &'a mut Track,
    pub chapter: usize,
    pub range: Range<usize>,
    pub ink: Color,
    /// Where it starts on the page.
    pub top: f64,
}

/// How a design begins.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::publication::word::flow) enum Opens {
    /// After the text before it.
    Here,
    /// On the page that its section starts.
    Section,
    /// On a page that its first paragraph starts.
    Page,
}

/// What a paragraph sets over its style, in the order of the schema.
#[derive(Clone, Default)]
struct Props {
    page: &'static str,
    border: String,
    shade: Option<Color>,
    tabs: String,
    before: Option<i64>,
    after: Option<i64>,
    /// The start, the end.
    indent: Option<(i64, i64)>,
    start: bool,
}
impl Display for Props {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.page)?;
        f.write_str(&self.border)?;
        if let Some(c) = self.shade {
            write!(f, r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#, hex(c))?;
        }
        if !self.tabs.is_empty() {
            write!(f, "<w:tabs>{}</w:tabs>", self.tabs)?;
        }
        if self.before.is_some() || self.after.is_some() {
            f.write_str("<w:spacing")?;
            for (name, value) in [("before", self.before), ("after", self.after)] {
                if let Some(v) = value {
                    write!(f, r#" w:{name}="{v}""#)?;
                }
            }
            f.write_str("/>")?;
        }
        if let Some((left, right)) = self.indent {
            write!(f, r#"<w:ind w:left="{left}" w:right="{right}" w:firstLine="0"/>"#)?;
        }
        if self.start {
            f.write_str(r#"<w:jc w:val="left"/>"#)?;
        }
        Ok(())
    }
}

fn hex(c: Color) -> String {
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}
fn is_title(e: &Element) -> bool {
    matches!(e.content, Content::Title { .. })
}

/// Where the text has come to on a page that the design starts.
struct Fall {
    /// Nothing holds the pieces of the page together.
    free: bool,
    breaking: bool,
    placed: bool,
    y: f64,
}
impl Fall {
    /// The space above a piece that stands low on its page.
    fn drop(&mut self, sheet: &Sheet, elements: &[Element], i: usize) -> f64 {
        let e = &elements[i];
        let (b, area, mm) = (e.bounds, sheet.area, sheet.mm);
        if self.free && self.placed && i + 1 == elements.len() && !matches!(e.content, Content::Image(_)) {
            let gap = b.y - self.y;
            let room = area.bottom() - 30. * mm - b.height - self.y;
            return if gap >= 40. * mm { gap.min(room).max(0.) } else { 0. };
        }
        self.y = self.y.max(b.y) + b.height;
        if std::mem::replace(&mut self.placed, true) || !self.breaking || e.band.is_some() {
            return 0.;
        }
        let gap = b.y - area.y;
        if gap < 20. * mm {
            return 0.;
        }
        let most = if elements.iter().any(|e| e.behind) {
            let rest = elements[i..].iter().filter(|e| !e.behind).map(|e| e.bounds.height + 2. * mm).sum::<f64>();
            area.height - 10. * mm - rest
        } else {
            area.height * 0.4
        };
        gap.min(most).max(0.)
    }
}

impl Writer<'_> {
    /// Writes a design, and the text of the page when it is a part.
    pub(in crate::publication::word::flow) fn design(
        &mut self,
        s: &mut Story<'_>,
        owner: &Owner<'_>,
        plan: Projected,
        opens: Opens,
        mut body: Option<Body<'_>>,
    ) -> Result<()> {
        let Projected { elements, columns, sheet, prefix, .. } = plan;
        let Some(sheet) = sheet else {
            // A hidden heading has no design to draw.
            return self.design_title(s, owner, Hidden { prefix: &prefix, props: "" }.into());
        };
        let dpi = self.styles.page.dpi;
        let t = |px: f64| twips(px, dpi);
        let breaking = opens != Opens::Here;
        let first = elements.first();
        let table = columns.first().is_some_and(|c| c.start == 0);
        let boxed = first.is_some_and(|e| e.band.is_some());
        let thin = table || boxed || sheet.ground.is_some();
        let part = matches!(owner, Owner::Part(..));
        // Whatever stands above the title starts its page.
        let moved = breaking && first.is_some_and(|e| thin || part || !is_title(e));
        let mut page = if moved && opens == Opens::Page { PAGE } else { "" };
        let missing = !elements.iter().any(is_title);
        let banded = elements.iter().any(|e| e.band.is_some());
        let free = !self.styles.page.writing.vertical()
            && if sheet.ground.is_some() { !banded } else { sheet.fills.is_empty() };
        let mut fall = Fall { free: free && breaking, breaking, placed: false, y: sheet.area.y };
        self.grounds(&sheet, &mut page)?;
        if boxed && breaking && sheet.ground.is_none() {
            self.thin(std::mem::take(&mut page))?;
        }
        let breaks = columns::boundaries(&columns, sheet.area.width, dpi, !page.is_empty() && table)?;
        if table {
            page = "";
        }
        let width = s.inner().unwrap_or_else(|| t(sheet.area.width));
        let mut open: Option<Band> = None;
        let mut done = sheet.area.y;
        let mut i = 0;
        while i < elements.len() {
            s.cancel.check()?;
            let e = &elements[i];
            let row = 1 + elements[i + 1..].iter().take_while(|e| e.joined).count();
            if let Some(text) = body.take_if(|b| {
                sheet.ground.is_some() && open.is_none() && b.top <= e.bounds.y && self.on_ground(&sheet, b.top)
            }) {
                self.ground_body(s, &sheet, text, done)?;
            }
            if let Some(boundary) = breaks.get(&i) {
                self.body.push_str(boundary);
            }
            if let Some(b) = e.band.filter(|b| open.as_ref().is_none_or(|o| o.fill != *b)) {
                open = Some(self.open_band(&sheet, &elements[i..], b, width)?);
            }
            if let Some(band) = &mut open {
                self.turn_cell(&sheet, band, e.side.is_some())?;
            }
            let room = open.as_ref().map_or(width, Band::inner);
            let gap = fall.drop(&sheet, &elements, i);
            let mut props = Props { page: std::mem::take(&mut page), ..Props::default() };
            if gap > 0. {
                props.before = Some(t(gap));
            }
            match &e.content {
                Content::Title { label, prefix, suffix } => {
                    let role = format!("design:{}", e.key);
                    let base = match owner {
                        Owner::Heading(h, _) => (h.base.as_str(), h.outline),
                        Owner::Part(..) => ("PostextPart", 0),
                    };
                    let style = self.design_style(owner.slot(), "title", label, Some(base), e.on, true)?;
                    if moved && props.page.is_empty() {
                        props.page = CONTINUE;
                    }
                    let look = Look {
                        style: &style,
                        props: &props.to_string(),
                        hidden: false,
                        before: prefix,
                        after: suffix,
                        generated: &role,
                        plate: None,
                    };
                    self.design_title(s, owner, look)?;
                }
                Content::Label(_) => {
                    let band = open.as_ref().map(|o| sheet.fills[o.fill].bounds);
                    let keep = i + row < elements.len();
                    self.labels(s, owner, &sheet, &elements[i..i + row], (band, room, keep), props)?;
                }
                Content::Image(image) if e.behind => self.backdrop(&sheet, s, image, e.bounds, props.page)?,
                Content::Image(image) => {
                    let next = elements.get(i + 1).map_or(0., |n| n.bounds.y - e.bounds.bottom());
                    if next > sheet.mm {
                        props.after = Some(t(next.min(10. * sheet.mm)));
                    }
                    let inside = |e: &&Element| e.bounds.y < sheet.area.bottom();
                    let below = elements[i + 1..].iter().filter(inside).map(|e| e.bounds.height + 3. * sheet.mm);
                    self.design_picture(s, image, &props.to_string(), below.sum(), Some(room))?;
                }
                Content::Rule { color, thickness } => {
                    if e.on.is_some() || !styles::pale(*color, self.paper()) {
                        let band = open.as_ref().map(|o| sheet.fills[o.fill].bounds);
                        self.rule(&sheet, (e, *color, *thickness), (band, room), props)?;
                    }
                }
            }
            done = done.max(e.bounds.bottom());
            i += row;
            if open.as_ref().is_some_and(|o| elements.get(i).is_none_or(|e| e.band != Some(o.fill))) {
                let band = open.take().expect("open");
                let last = i == elements.len();
                let text = body.take_if(|b| last && sheet.band_at(sheet.area.x + 1., b.top) == Some(band.fill));
                self.close_band(s, &sheet, band, last, text)?;
            }
        }
        if let Some(boundary) = breaks.get(&elements.len()) {
            self.body.push_str(boundary);
        }
        if missing {
            let props = if elements.is_empty() { page } else { CONTINUE };
            self.design_title(s, owner, Hidden { prefix: &prefix, props }.into())?;
        }
        if let Some(text) = body {
            if self.on_ground(&sheet, text.top) {
                self.ground_body(s, &sheet, text, done)?;
            } else {
                self.walk(s, text.track, text.chapter, text.range)?;
            }
        }
        let foot = self.page_foot(owner, &sheet)?;
        if foot.is_some() && opens == Opens::Section {
            s.section.foot(foot);
        }
        Ok(())
    }

    /// Whether a place of the page is on its ground and on no band.
    fn on_ground(&self, sheet: &Sheet, y: f64) -> bool {
        sheet.ground.is_some() && sheet.band_at(sheet.area.x + 1., y).is_none()
    }

    /// The colour of the paper of the Word page.
    pub(super) fn paper(&self) -> Color {
        let paper = self.styles.page.background;
        if paper.a == 0 || self.plain { Color::WHITE } else { paper }
    }

    /// The text of a part on the ground of its page.
    fn ground_body(&mut self, s: &mut Story<'_>, sheet: &Sheet, text: Body<'_>, done: f64) -> Result<()> {
        let gap = (text.top - done).min(sheet.area.height * 0.25);
        if gap > 2. * sheet.mm {
            self.spacer(twips(gap, self.styles.page.dpi), true)?;
        }
        let ink = text.ink;
        let lists = self.list_starts.len();
        let xml = self.page_text(s, text)?;
        self.ink_lists(lists, ink);
        self.body.push_str(&inked(&xml, ink));
        Ok(())
    }

    /// The text of a part, taken out of the document for its place.
    fn page_text(&mut self, s: &mut Story<'_>, text: Body<'_>) -> Result<String> {
        let at = self.body.len();
        self.walk(s, text.track, text.chapter, text.range)?;
        Ok(self.body.split_off(at))
    }

    /// An empty line between two tables, or before one that starts a page.
    fn thin(&mut self, page: &str) -> Result<()> {
        write!(
            self.body,
            concat!(
                r#"<w:p><w:pPr><w:keepNext/>{}<w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/>"#,
                r#"<w:ind w:firstLine="0"/><w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr></w:pPr></w:p>"#
            ),
            page
        )?;
        Ok(())
    }

    fn design_title(&mut self, s: &mut Story<'_>, owner: &Owner<'_>, look: Look<'_>) -> Result<()> {
        match owner {
            Owner::Heading(h, _) => {
                let style = if look.style.is_empty() { &h.base } else { look.style };
                self.heading_title(s, h, Look { style, ..look })
            }
            Owner::Part(id, b) => self.part_title(s, *id, b, look),
        }
    }
}

/// A title that the design does not print.
struct Hidden<'a> {
    prefix: &'a str,
    props: &'a str,
}
impl<'a> From<Hidden<'a>> for Look<'a> {
    fn from(h: Hidden<'a>) -> Self {
        Look { style: "", props: h.props, hidden: true, before: h.prefix, after: "", generated: "number", plate: None }
    }
}
