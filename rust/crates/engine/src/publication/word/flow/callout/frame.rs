//! Word uses a percentage width for the actual box and an absolute
//! grid for layout hints. Only the inner grid is available to children.
use super::{Design, Result, Story, Writer, twips};
use crate::{
    publication::word::furniture::hex,
    style::{CalloutLabel, dim},
};
use std::fmt::Write;

const SIDES: [&str; 4] = ["top", "left", "bottom", "right"];
const LEFT: usize = 1;
const RIGHT: usize = 3;

pub(super) struct Frame {
    pub inner: i64,
    pub before: i64,
    pub after: i64,
    pub plate: String,
    width: i64,
    pad: Option<[i64; 4]>,
    borders: [Option<(String, i64)>; 4],
    fill: String,
}

impl Frame {
    pub fn new(writer: &Writer<'_>, design: &Design, s: &Story<'_>, span: bool, label: &str) -> Result<Self> {
        let sheet = writer.sheet(s);
        let page = &sheet.page;
        let dpi = page.dpi;
        let tw = |v| twips(v, dpi);
        let full = page.content_area(0).width;
        let measure = if writer.plain {
            dpi * 160. / 25.4
        } else if span {
            full
        } else {
            page.frames(0, false).first().map_or(full, |r| r.width)
        };
        let width = s.inner().unwrap_or_else(|| tw(measure)).max(240);
        let mut frame = Self {
            inner: (width - 216).max(240),
            before: 0,
            after: 0,
            plate: String::new(),
            width,
            pad: None,
            borders: Default::default(),
            fill: String::new(),
        };
        if !design.known() {
            return Ok(frame);
        }
        let (start, end) = if writer.styles.body.rtl { (RIGHT, LEFT) } else { (LEFT, RIGHT) };
        let cfg = &design.cfg;
        let mut pad = if writer.plain {
            frame.borders[start] = Some(("000000".into(), 6));
            frame.before = 120;
            frame.after = 120;
            [20, 160, 20, 0]
        } else {
            let px = |v| dim(v, dpi, writer.styles.body.text.size, 0.).max(0.);
            let border = &cfg["border"];
            if border["enabled"] == true {
                for (i, key) in SIDES.iter().enumerate() {
                    let edge = border["sides"].get(key).filter(|v| v.is_object()).unwrap_or(border);
                    let weight = edge.get("width").unwrap_or(&border["width"]);
                    if edge["enabled"] != false && px(weight) > 0. {
                        frame.borders[i] =
                            Some((hex(edge.get("color").unwrap_or(&border["color"])), writer.border_width(weight)));
                    }
                }
            }
            let stripe = &cfg["stripe"];
            if stripe["enabled"] == true {
                let i = match stripe["side"].as_str() {
                    Some("end") => end,
                    Some("left") => LEFT,
                    Some("right") => RIGHT,
                    Some("top") => 0,
                    _ => start,
                };
                frame.borders[i] = Some((hex(&stripe["color"]), writer.border_width(&stripe["width"])));
            }

            // In a narrow cell both horizontal insets together are
            // allowed one quarter of the grid before the marker gap.
            let mut pad = SIDES.map(|k| tw(px(&cfg["padding"][k])));
            let print = measure * 1440. / dpi;
            let mut scale = if s.inner().is_none() && print > width as f64 { width as f64 / print } else { 1. };
            let sides = pad[LEFT] as f64 + pad[RIGHT] as f64;
            if sides > 0. {
                scale = scale.min(width as f64 * 0.25 / sides);
            }
            for side in [LEFT, RIGHT] {
                pad[side] = (pad[side] as f64 * scale).round() as i64;
            }
            let marker = &cfg["marker"];
            let rule = &marker["rule"];
            if marker["kind"] != "none" && rule["enabled"] == true && px(&rule["width"]) > 0. {
                frame.borders[start].get_or_insert_with(|| (hex(&rule["color"]), writer.border_width(&rule["width"])));
                pad[start] = pad[start].max(tw(px(&marker["gap"])));
            }
            if cfg["backgroundEnabled"] == true {
                frame.fill = shading(&hex(&cfg["background"]));
            }
            frame.before = tw(px(&cfg["marginTop"]));
            frame.after = tw(px(&cfg["marginBottom"]));
            if frame.borders[0].is_some() || !frame.fill.is_empty() && frame.before == 0 {
                frame.before = frame.before.max(tw(writer.styles.body.text.leading * 0.5));
            }
            pad
        };
        frame.inner = width.saturating_sub(pad[LEFT]).saturating_sub(pad[RIGHT]).max(240);
        if !writer.plain
            && !label.is_empty()
            && let Some((_, tab)) = &design.label
            && tab.top
        {
            frame.plate = plate(tab, label, frame.inner, pad[0], dpi)?;
            pad[0] = 0;
        }
        frame.pad = Some(pad);
        Ok(frame)
    }

    pub fn begin(&self, out: &mut String) -> Result<usize> {
        out.push_str(r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="pct"/><w:tblBorders>"#);
        for (side, border) in SIDES.iter().zip(&self.borders) {
            if let Some((color, size)) = border {
                write!(out, r#"<w:{side} w:val="single" w:sz="{size}" w:space="0" w:color="{color}"/>"#)?;
            } else {
                write!(out, r#"<w:{side} w:val="nil"/>"#)?;
            }
        }
        write!(
            out,
            r#"<w:insideH w:val="nil"/><w:insideV w:val="nil"/></w:tblBorders>{}<w:tblLayout w:type="autofit"/>"#,
            self.fill
        )?;
        if let Some(pad) = self.pad {
            out.push_str("<w:tblCellMar>");
            for (side, margin) in SIDES.iter().zip(pad) {
                write!(out, r#"<w:{side} w:w="{margin}" w:type="dxa"/>"#)?;
            }
            out.push_str("</w:tblCellMar>");
        }
        write!(
            out,
            r#"<w:tblLook w:val="0000" w:firstRow="0" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="1" w:noVBand="1"/></w:tblPr><w:tblGrid><w:gridCol w:w="{}"/></w:tblGrid><w:tr>"#,
            self.width
        )?;
        let row = out.len();
        write!(out, r#"<w:tc><w:tcPr><w:tcW w:w="5000" w:type="pct"/>{}</w:tcPr>"#, self.fill)?;
        Ok(row)
    }
}

fn shading(fill: &str) -> String {
    format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>"#)
}

// Indent a shaded paragraph to an approximate word width. Keeping the
// paragraph with its neighbour avoids a separate floating text frame.
fn plate(tab: &CalloutLabel, text: &str, width: i64, gap: i64, dpi: f64) -> Result<String> {
    let em = tab.paragraph.text.size;
    let letters = text
        .chars()
        .map(|ch| match ch as u32 {
            0x1100..=0x11ff
            | 0x2e80..=0xa4cf
            | 0xac00..=0xd7a3
            | 0xf900..=0xfaff
            | 0xfe30..=0xfe4f
            | 0xff00..=0xff60
            | 0xffe0..=0xffe6
            | 0x20000..=0x3ffff => 1.,
            _ => 0.62,
        })
        .sum::<f64>();
    let pad = twips(tab.padding, dpi).max(60);
    let w = twips(letters * em, dpi).saturating_add(pad.saturating_mul(2)).saturating_add(60).min(width);
    let height = twips(tab.height, dpi).max(200);
    let space = ((height - twips(em * 1.2, dpi)) as f64 / 40.).round().clamp(0., 31.) as i64;
    let inset = twips(tab.inset, dpi).clamp(0, width - w);
    let rest = width - w - inset;
    let (left, right) = if tab.at_end { (rest, inset) } else { (inset, rest) };
    let after = (gap - height / 2 - height % 2).max(0);
    let c = tab.background;
    let fill = format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b);
    let mut out = String::from("<w:keepNext/><w:pBdr>");
    for side in ["top", "bottom"] {
        write!(out, r#"<w:{side} w:val="single" w:sz="4" w:space="{space}" w:color="{fill}"/>"#)?;
    }
    write!(
        out,
        r#"</w:pBdr>{}<w:spacing w:before="0" w:after="{after}"/><w:ind w:left="{left}" w:right="{right}" w:firstLine="0"/>"#,
        shading(&fill)
    )?;
    Ok(out)
}
