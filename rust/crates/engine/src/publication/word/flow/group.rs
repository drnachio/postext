//! Named scopes that are not boxes. Each is a content control around its
//! blocks, so an editor sees where it begins and ends and the fences are
//! never set as text.
use super::{Block, BlockId, Piece, Result, Story, Writer, twips};
use crate::utf16::Utf16 as _;
use crate::{ParagraphStyle, publication::word::styles};
use std::{collections::BTreeMap, fmt::Write, sync::Arc};

/// A paragraph style of the book as Word has it.
#[derive(Clone)]
pub(crate) struct Named {
    pub id: String,
    pub paragraph: Arc<ParagraphStyle>,
    pub align: &'static str,
}

pub(super) struct Group {
    pub end: usize,
    pub style: Option<Named>,
    /// The boxes open when it began. Its style holds between those.
    depth: usize,
    body: usize,
    columns: Option<Columns>,
}
impl Group {
    pub fn plain(end: usize, depth: usize, body: usize) -> Self {
        Self { end, style: None, depth, body, columns: None }
    }
    /// A cell of a table, with the room in it.
    pub fn cell(depth: usize, body: usize, inner: i64) -> Self {
        let columns = Some(Columns { starts: vec![], cell: inner + 216 });
        Self { end: usize::MAX, style: None, depth, body, columns }
    }
}
/// Columns within a box, which Word can only set as a table.
struct Columns {
    /// Where each column after the first begins, the next one last.
    starts: Vec<usize>,
    cell: i64,
}

/// Scopes that only group what they hold.
pub(super) fn groups(name: &str) -> bool {
    !matches!(name, "callout" | "exercise" | "composedPage" | "module" | "frame" | "figure")
}
/// A solution or a hint outside an exercise prints nothing, as on the page.
/// Neither does a part in a book without part pages, which then only rules
/// the running heads and the contents.
pub(super) fn silent(writer: &Writer<'_>, b: &Block, name: &str) -> bool {
    match name {
        "solution" | "hint" => true,
        "part" => match b.attrs.get("page").map(String::as_str) {
            Some("false" | "no" | "0") => true,
            Some("true" | "yes" | "1") => false,
            _ => writer.styles.settings["parts"]["page"] == false,
        },
        _ => false,
    }
}
const CLOSE: &str = "</w:sdtContent></w:sdt>";

/// Whether the last block is a table, inside controls or not.
pub(super) fn ends_with_table(mut xml: &str) -> bool {
    while let Some(rest) = xml.strip_suffix(CLOSE) {
        xml = rest;
    }
    xml.ends_with("</w:tbl>")
}

impl Story<'_> {
    pub(super) fn nested(&self) -> bool {
        !self.boxes.is_empty() || !self.groups.is_empty()
    }
    /// The style of the innermost `:::paragraphs`, unless a box began since.
    pub(super) fn named(&self) -> Option<&Named> {
        let depth = self.boxes.len();
        self.groups.iter().rev().take_while(|g| g.depth == depth).find_map(|g| g.style.as_ref())
    }
    /// The width of the box or the column within it, in twips.
    pub(super) fn inner(&self) -> Option<i64> {
        let depth = self.boxes.len();
        let columns = self.groups.iter().rev().take_while(|g| g.depth == depth).find_map(|g| g.columns.as_ref());
        columns.map(|c| c.cell - 216).or_else(|| self.boxes.last().map(|o| o.inner))
    }
}

impl Writer<'_> {
    /// A paragraph style by its id or its name.
    pub(super) fn paragraph_style(&mut self, key: &str) -> Result<Option<Named>> {
        let list = self.styles.settings["paragraphStyles"].as_array().map_or(&[][..], Vec::as_slice);
        let Some(value) = list.iter().find(|v| v["id"] == key || v["name"] == key) else {
            return Ok(None);
        };
        let name = value["name"].as_str().filter(|s| !s.is_empty());
        let breaks = value["hyphenation"].as_bool();
        let Some(own) = value["id"].as_str().or(name) else { return Ok(None) };
        if let Some((known, _)) = self.paragraph_styles.get(own) {
            return Ok(Some(known.clone()));
        }
        let (own, name) = (own.to_owned(), name.unwrap_or(own).to_owned());
        let Some(paragraph) = self.styles.named.get(own.as_str()).cloned() else { return Ok(None) };
        let slug: String = own.chars().filter(char::is_ascii_alphanumeric).take(100).collect();
        let base = format!("PostextPara{}", if slug.is_empty() { "X" } else { &slug });
        let mut id = base.clone();
        let mut n = 1;
        while self.paragraph_styles.values().any(|(s, _)| s.id == id) {
            n += 1;
            id = format!("{base}{n}");
        }
        let align = if self.plain { "left" } else { styles::edge(paragraph.align, paragraph.rtl) };
        let body = self.divides();
        let (p, r) = self.named_look(&paragraph, align, breaks.unwrap_or(body))?;
        let mut xml = String::new();
        styles::style(&mut xml, &id, &name, false, &p, &r)?;
        let named = Named { id, paragraph, align };
        self.paragraph_styles.insert(own, (named.clone(), xml));
        Ok(Some(named))
    }

    pub(super) fn named_look(&self, s: &ParagraphStyle, align: &str, breaks: bool) -> Result<(String, String)> {
        let mut p = String::new();
        if self.plain || !breaks {
            p.push_str("<w:suppressAutoHyphens/>");
        }
        if self.plain {
            return Ok((p, String::new()));
        }
        let t = |px| twips(px, s.dpi);
        // The margins of a style stand above and below its group. With no
        // space between the paragraphs Word drops them inside the group.
        let between = t(s.between);
        let after = if between == 0 { t(s.after) } else { between };
        write!(
            p,
            r#"<w:spacing w:before="{}" w:after="{}" w:line="{}" w:lineRule="atLeast"/>"#,
            t(s.before).max(0),
            after.max(0),
            t(s.text.leading).max(20)
        )?;
        let (left, turned) = (t(s.inset), t(s.indent).max(0));
        write!(p, r#"<w:ind w:left="{}""#, left + turned)?;
        if let Some(end) = s.end_inset.map(t).filter(|&end| end != 0) {
            write!(p, r#" w:right="{end}""#)?;
        }
        // A first line may still stand in from the edge the turned lines hang from.
        let first = t(s.first_indent) - turned;
        let side = if first < 0 { "hanging" } else { "firstLine" };
        write!(p, r#" w:{side}="{}"/>"#, first.abs())?;
        if between == 0 {
            p.push_str("<w:contextualSpacing/>");
        }
        write!(p, r#"<w:jc w:val="{align}"/>"#)?;
        Ok((p, self.soft_face(&s.text, s.uppercase, s.small_caps)?))
    }

    /// Opens a scope that ends at the block `end`. Returns true when nothing
    /// of it is set.
    pub(super) fn open_group(
        &mut self,
        s: &mut Story<'_>,
        id: BlockId,
        b: &Block,
        name: &str,
        end: usize,
        anchors: &[String],
    ) -> Result<bool> {
        if silent(self, b, name) {
            return Ok(true);
        }
        let attr = |k: &str| b.attrs.get(k).map(String::as_str);
        self.band(s, id, Piece::Flow(attr("span") == Some("page")))?;
        let at = self.body.len();
        let own = if name == "paragraphs" { attr("style") } else { None };
        let style = match own {
            Some(key) => self.paragraph_style(key)?,
            None => None,
        };
        let columns =
            (name == "columns" && !self.plain && !s.boxes.is_empty()).then(|| self.columns(s, id, b, end)).flatten();
        let tag = own.map_or_else(|| name.to_owned(), |style| format!("{name}:{style}"));
        self.control(&format!("ptx:{tag}"), Some(b))?;
        let body = self.body.len();
        if let Some(c) = &columns {
            let order = super::tables::order(self.styles.body.rtl);
            write!(self.body, r#"<w:tbl><w:tblPr>{order}<w:tblW w:w="5000" w:type="pct"/><w:tblBorders>"#)?;
            for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
                write!(self.body, r#"<w:{side} w:val="nil"/>"#)?;
            }
            self.body.push_str(r#"</w:tblBorders><w:tblLayout w:type="fixed"/><w:tblLook w:val="0000" w:firstRow="0" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="1" w:noVBand="1"/></w:tblPr><w:tblGrid>"#);
            for _ in 0..=c.starts.len() {
                write!(self.body, r#"<w:gridCol w:w="{}"/>"#, c.cell)?;
            }
            self.body.push_str("</w:tblGrid><w:tr><w:trPr><w:cantSplit/></w:trPr>");
            open_cell(&mut self.body, c.cell)?;
        }
        for name in anchors {
            write!(self.body, "<w:p><w:pPr><w:pStyle w:val=\"PostextFigure\"/></w:pPr>")?;
            self.review.anchor(name, &mut self.body)?;
            self.body.push_str("</w:p>");
        }
        s.last_list = None;
        s.groups.push(Group { end, style, depth: s.boxes.len(), body, columns });
        if name == "part" {
            self.part_head(s, id, b)?;
        }
        // The first paragraph of a box can open a group in it.
        if let Some(open) = s.boxes.last_mut().filter(|o| o.body_start == at) {
            open.body_start = self.body.len();
        }
        Ok(false)
    }

    /// The first tag of a content control, which the caller closes.
    pub(super) fn control(&mut self, tag: &str, b: Option<&Block>) -> Result<()> {
        // Discard oversize aliases before allocating the JSON string.
        // Count at least six bytes of punctuation per attribute. A
        // UTF-16 unit encodes at most three UTF-8 bytes.
        let mut name = String::new();
        if let Some(b) = b.filter(|b| !b.attrs.is_empty())
            && b.attrs.iter().map(|(k, v)| k.len() + v.len() + 6).sum::<usize>() <= 3 * 255
        {
            let alias = serde_json::to_string(&b.attrs).map_err(|e| crate::Error::Export(e.to_string()))?;
            if alias.utf16_len() <= 255 {
                name = alias;
            }
        }
        self.named_control(tag, &name)
    }

    /// Opens a control with a name that the editor shows.
    pub(super) fn named_control(&mut self, tag: &str, name: &str) -> Result<()> {
        self.controls += 1;
        self.body.push_str("<w:sdt><w:sdtPr>");
        if !name.is_empty() {
            write!(self.body, r#"<w:alias w:val="{}"/>"#, super::super::Xml(name))?;
        }
        write!(
            self.body,
            r#"<w:tag w:val="{}"/><w:id w:val="{}"/><w15:appearance w15:val="hidden"/></w:sdtPr><w:sdtContent>"#,
            super::super::Xml(tag),
            self.controls
        )?;
        Ok(())
    }

    /// Where the columns of a group begin: at the blocks that `breaks`
    /// counts, or in even parts.
    fn columns(&self, s: &Story<'_>, id: BlockId, b: &Block, end: usize) -> Option<Columns> {
        let chapter = &s.source.chapters[id.chapter];
        let mut depth = 0;
        let mut children = vec![];
        for index in id.index + 1..end {
            let block = chapter.block(index)?;
            if depth == 0 && block.footnote.is_none() {
                children.push(index);
            }
            match block.kind {
                crate::BlockKind::Begin(_) => depth += 1,
                crate::BlockKind::End(_) => {
                    depth -= 1;
                    if depth == 0 {
                        // The fence belongs to the child that it closes.
                        continue;
                    }
                }
                _ => {}
            }
        }
        let n = children.len();
        let count = b.attrs.get("count").and_then(|v| v.trim().parse().ok()).filter(|&c| c > 0).unwrap_or(2).min(n);
        let given = b.attrs.get("breaks").map_or("", String::as_str).split(|c: char| c == ',' || c.is_whitespace());
        let mut starts: Vec<usize> =
            given.filter_map(|v| v.parse::<usize>().ok()?.checked_sub(1)).filter(|&k| k > 0 && k < n).collect();
        starts.sort_unstable();
        starts.dedup();
        if starts.is_empty() {
            starts = (1..count).map(|k| (k as f64 * n as f64 / count as f64).round() as usize).collect();
        }
        if starts.is_empty() {
            return None;
        }
        let cell = s.inner()?.max(240) / (starts.len() as i64 + 1);
        Some(Columns { starts: starts.into_iter().rev().map(|k| children[k]).collect(), cell })
    }

    /// Begins the column that starts at this block, if one does.
    pub(super) fn turn_column(&mut self, s: &mut Story<'_>, index: usize) -> Result<()> {
        let Some(c) = s.groups.last_mut().and_then(|g| g.columns.as_mut()) else { return Ok(()) };
        while c.starts.last().is_some_and(|&at| at <= index) {
            c.starts.pop();
            close_cell(&mut self.body);
            open_cell(&mut self.body, c.cell)?;
            s.last_list = None;
        }
        Ok(())
    }

    pub(super) fn close_group(&mut self, s: &mut Story<'_>) -> Result<()> {
        let group = s.groups.pop().expect("paired opening control");
        if let Some(c) = group.columns {
            for _ in c.starts {
                close_cell(&mut self.body);
                open_cell(&mut self.body, c.cell)?;
            }
            close_cell(&mut self.body);
            self.body.push_str("</w:tr></w:tbl>");
        }
        if self.body.len() == group.body {
            self.body.push_str("<w:p/>");
        }
        if !s.nested() {
            s.section.close(ends_with_table(&self.body));
        }
        self.body.push_str(CLOSE);
        s.last_list = None;
        Ok(())
    }

    /// The number and the title of a part. The page breaks once, before the
    /// first of them.
    fn part_head(&mut self, s: &mut Story<'_>, id: BlockId, b: &Block) -> Result<()> {
        let at = self.body.len();
        // A file without the design has the number when the design prints it.
        let designed = self.styles.settings["parts"]["design"]["elements"].as_array().is_some_and(|e| !e.is_empty());
        let bare = self.plain && designed && !crate::layout::heading_story::numbered(&self.styles);
        for key in ["number", "title"] {
            if bare && key == "number" {
                continue;
            }
            let extra = if self.body.len() == at { "" } else { r#"<w:pageBreakBefore w:val="0"/>"# };
            self.attribute(s, id, b, super::callout::Field { key, style: "PostextPart", extra, fallback: "" })?;
        }
        Ok(())
    }
}

fn open_cell(out: &mut String, width: i64) -> Result<()> {
    write!(out, r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr>"#)?;
    Ok(())
}
fn close_cell(out: &mut String) {
    if ends_with_table(out) || out.ends_with("</w:tcPr>") {
        out.push_str("<w:p/>");
    }
    out.push_str("</w:tc>");
}

/// The paragraph styles in use, by the id of the book.
pub(crate) type Catalog = BTreeMap<String, (Named, String)>;
