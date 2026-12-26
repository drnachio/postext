//! The table of a band. Shading of a paragraph has no room at its edges,
//! and the cell of a table has, in every editor.
use super::{Body, Element, Props, Result, Sheet, Story, Writer, ends_with_table, hex, twips};
use crate::{Color, Rect, publication::word::flow::tables};
use std::fmt::Write;

/// A band being written.
pub(super) struct Band {
    /// The box of the design.
    pub fill: usize,
    width: i64,
    /// Above, below and at the sides.
    pad: [i64; 3],
    side: Option<(bool, i64)>,
    /// Which cell is open.
    cell: Option<bool>,
    /// Where the pieces in it end on the page.
    end: f64,
}
impl Band {
    /// The room of its text.
    pub fn inner(&self) -> i64 {
        (self.width - self.side.map_or(0, |s| s.1) - 2 * self.pad[2]).max(240)
    }
}

const NO_BORDERS: [&str; 6] = ["top", "left", "bottom", "right", "insideH", "insideV"];

/// Text in another ink, except where it has a colour of its own.
pub(super) fn inked(xml: &str, ink: Color) -> String {
    let own = format!(r#"<w:color w:val="{}"/>"#, hex(ink));
    let mut out = String::with_capacity(xml.len() + xml.len() / 8);
    for (i, piece) in xml.split("<w:r>").enumerate() {
        if i == 0 {
            out.push_str(piece);
            continue;
        }
        out.push_str("<w:r><w:rPr>");
        let Some(rest) = piece.strip_prefix("<w:rPr>") else {
            out.push_str(&own);
            out.push_str("</w:rPr>");
            out.push_str(piece);
            continue;
        };
        let end = rest.find("</w:rPr>").unwrap_or(0);
        let (props, tail) = rest.split_at(end);
        if props.contains("<w:color ") {
            out.push_str(props);
        } else {
            const AFTER: [&str; 14] = [
                "<w:spacing",
                "<w:w ",
                "<w:kern",
                "<w:position",
                "<w:sz ",
                "<w:szCs",
                "<w:highlight",
                "<w:u ",
                "<w:bdr",
                "<w:shd",
                "<w:vertAlign",
                "<w:rtl",
                "<w:em ",
                "<w:lang",
            ];
            let at = AFTER.iter().filter_map(|name| props.find(name)).min().unwrap_or(props.len());
            out.push_str(&props[..at]);
            out.push_str(&own);
            out.push_str(&props[at..]);
        }
        out.push_str(tail);
    }
    out
}

/// About the height of some paragraphs `width` wide.
fn height(xml: &str, width: f64, size: f64) -> f64 {
    let mut out = 0.;
    for p in xml.split("</w:p>").filter(|p| p.contains("<w:t")) {
        let letters: usize = p.split("</w:t>").filter_map(|t| t.rsplit_once('>')).map(|t| t.1.chars().count()).sum();
        let lines = (letters as f64 * size * 0.5 / width.max(size)).ceil().max(1.);
        out += lines * size * 1.5 + size * 0.5;
    }
    out
}

impl Writer<'_> {
    pub(super) fn open_band(&mut self, sheet: &Sheet, rest: &[Element], fill: usize, width: i64) -> Result<Band> {
        let dpi = self.styles.page.dpi;
        let bounds = sheet.fills[fill].bounds;
        let run = || rest.iter().take_while(|e| e.band == Some(fill));
        let inner = run().map(|e| e.bounds).reduce(Rect::union).unwrap_or(bounds);
        let clamp = |gap: f64, low: f64, high: f64| twips(gap.max(low * sheet.mm).min(high * sheet.mm), dpi);
        let pad = [
            clamp(inner.y - bounds.y, 2., 10.),
            clamp(bounds.bottom() - inner.bottom(), 2., 10.),
            clamp(inner.x - bounds.x.max(sheet.area.x), 4., 8.),
        ];
        let side = run().find_map(|e| e.side).map(|s| (s.right, twips(s.width, dpi).min(width / 2)));
        if ends_with_table(&self.body) {
            self.thin("")?;
        }
        write!(
            self.body,
            r#"<w:tbl><w:tblPr>{}<w:tblW w:w="5000" w:type="pct"/><w:tblBorders>"#,
            tables::order(self.styles.body.rtl)
        )?;
        for name in NO_BORDERS {
            write!(self.body, r#"<w:{name} w:val="nil"/>"#)?;
        }
        let layout = if side.is_some() { "fixed" } else { "autofit" };
        write!(
            self.body,
            concat!(
                r#"</w:tblBorders><w:tblLayout w:type="{}"/><w:tblCellMar><w:top w:w="{}" w:type="dxa"/>"#,
                r#"<w:left w:w="{3}" w:type="dxa"/><w:bottom w:w="{2}" w:type="dxa"/><w:right w:w="{3}" w:type="dxa"/></w:tblCellMar>"#,
                r#"<w:tblLook w:val="0000" w:firstRow="0" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="1" w:noVBand="1"/></w:tblPr><w:tblGrid>"#
            ),
            layout, pad[0], pad[1], pad[2]
        )?;
        let rtl = self.styles.body.rtl;
        let grid = match side {
            Some((right, w)) if right == rtl => vec![w, width - w],
            Some((_, w)) => vec![width - w, w],
            None => vec![width],
        };
        for w in grid {
            write!(self.body, r#"<w:gridCol w:w="{w}"/>"#)?;
        }
        self.body.push_str("</w:tblGrid><w:tr><w:trPr><w:cantSplit/></w:trPr>");
        Ok(Band { fill, width, pad, side, cell: None, end: inner.bottom() })
    }

    /// Goes to the cell of the words or to the one of the figure.
    pub(super) fn turn_cell(&mut self, sheet: &Sheet, band: &mut Band, figure: bool) -> Result<()> {
        if band.cell == Some(figure) {
            return Ok(());
        }
        if band.cell.is_some() {
            self.end_cell();
        }
        band.cell = Some(figure);
        let fill = &sheet.fills[band.fill];
        let (width, kind) = match band.side {
            Some((_, w)) => (if figure { w } else { band.width - w }, "dxa"),
            None => (5000, "pct"),
        };
        write!(self.body, r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="{kind}"/>"#)?;
        if let Some((color, height)) = fill.edge {
            // Word draws no border wider than six points.
            let size = (height * 576. / self.styles.page.dpi).round().clamp(4., 48.);
            write!(
                self.body,
                r#"<w:tcBorders><w:bottom w:val="single" w:sz="{size}" w:space="0" w:color="{}"/></w:tcBorders>"#,
                hex(color)
            )?;
        }
        write!(self.body, r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#, hex(fill.color))?;
        if let Some((right, _)) = band.side.filter(|_| figure) {
            let near = if right { "left" } else { "right" };
            write!(self.body, r#"<w:tcMar><w:{near} w:w="0" w:type="dxa"/></w:tcMar>"#)?;
        }
        self.body.push_str("</w:tcPr>");
        Ok(())
    }

    fn end_cell(&mut self) {
        if ends_with_table(&self.body) || self.body.ends_with("</w:tcPr>") {
            self.body.push_str("<w:p/>");
        }
        self.body.push_str("</w:tc>");
    }

    /// Ends the table of a band. The text of a part stays on it while the
    /// page has room for all of it, since a row cannot go on to another.
    pub(super) fn close_band(
        &mut self,
        s: &mut Story<'_>,
        sheet: &Sheet,
        band: Band,
        last: bool,
        text: Option<Body<'_>>,
    ) -> Result<()> {
        let dpi = self.styles.page.dpi;
        let mut after = None;
        if let Some(text) = text {
            let (top, ink) = (text.top, text.ink);
            let lists = self.list_starts.len();
            let xml = self.page_text(s, text)?;
            let size = self.styles.body.text.size;
            let tall = height(&xml, band.inner() as f64 * dpi / 1440., size);
            let room = sheet.area.bottom() - band.end - tall;
            if room < 10. * sheet.mm || xml.contains("<w:sectPr") {
                after = Some(xml);
            } else {
                let gap = (top - band.end).min(room - 30. * sheet.mm);
                if gap > 2. * sheet.mm {
                    self.spacer(twips(gap, dpi), true)?;
                }
                self.ink_lists(lists, ink);
                self.body.push_str(&inked(&xml, ink));
            }
        }
        self.end_cell();
        self.body.push_str("</w:tr>");
        let gap = if last { twips(sheet.after(band.fill, self.styles.body.text.leading), dpi) } else { 0 };
        if gap > 0 {
            let span = if band.side.is_some() { r#"<w:gridSpan w:val="2"/>"# } else { "" };
            write!(
                self.body,
                concat!(
                    r#"<w:tr><w:trPr><w:cantSplit/><w:trHeight w:val="{}" w:hRule="exact"/></w:trPr><w:tc><w:tcPr>"#,
                    r#"<w:tcW w:w="5000" w:type="pct"/>{}<w:tcMar><w:top w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/></w:tcMar></w:tcPr>"#
                ),
                gap, span
            )?;
            self.thin("")?;
            self.body.push_str("</w:tc></w:tr>");
        }
        self.body.push_str("</w:tbl>");
        self.body.push_str(&after.unwrap_or_default());
        Ok(())
    }

    /// A rule as the border of an empty line, as long as it is on the page
    /// and at the same side of its frame.
    pub(super) fn rule(
        &mut self,
        sheet: &Sheet,
        (e, color, thickness): (&Element, Color, f64),
        (band, width): (Option<Rect>, i64),
        mut props: Props,
    ) -> Result<()> {
        let dpi = self.styles.page.dpi;
        let area = sheet.area;
        let frame = band.and_then(|b| b.intersection(area)).unwrap_or(area);
        let size = (thickness * 576. / dpi).round().clamp(2., 96.) as i64;
        let length = twips(e.bounds.width, dpi).min(width);
        let room = width - length;
        let near = 3. * sheet.mm;
        let (before, after) = (e.bounds.x - frame.x, frame.right() - e.bounds.right());
        let left = if length as f64 >= width as f64 * 0.9 {
            0
        } else if (e.bounds.center().x - frame.center().x).abs() < near {
            room / 2
        } else if after < near && before > near {
            room
        } else {
            twips(before, dpi).clamp(0, room)
        };
        let start = if self.styles.body.rtl { room - left } else { left };
        props.border =
            format!(r#"<w:pBdr><w:top w:val="single" w:sz="{size}" w:space="0" w:color="{}"/></w:pBdr>"#, hex(color));
        write!(
            self.body,
            concat!(
                r#"<w:p><w:pPr><w:keepNext/>{}{}<w:spacing w:before="{}" w:after="0" w:line="{}" w:lineRule="exact"/>"#,
                r#"<w:ind w:left="{}" w:right="{}" w:firstLine="0"/><w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr></w:pPr></w:p>"#
            ),
            props.page,
            props.border,
            props.before.unwrap_or(0),
            (size * 5 / 2 + 80).max(60),
            start,
            room - start
        )?;
        Ok(())
    }
}
