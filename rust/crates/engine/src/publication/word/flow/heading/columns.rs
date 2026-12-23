//! Keep source paragraphs in the cells they belong to. A page break
//! must precede the table, since it is ineffective inside the first cell.
use super::super::{Result, twips};
use crate::layout::heading_story::Columns;
use std::collections::BTreeMap;
use std::fmt::Write;

fn spacer(out: &mut String, page: bool) {
    out.push_str("<w:p><w:pPr><w:keepNext/>");
    if page {
        out.push_str(super::PAGE);
    }
    out.push_str(concat!(
        r#"<w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/><w:ind w:firstLine="0"/>"#,
        r#"<w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr></w:pPr></w:p>"#
    ));
}

pub(super) fn boundaries(groups: &[Columns], width: f64, dpi: f64, page: bool) -> Result<BTreeMap<usize, String>> {
    let mut out = BTreeMap::<usize, String>::new();
    let width = twips(width, dpi) as f64;
    for table in groups {
        let sizes: Vec<_> = table.cells.iter().map(|(f, _)| ((width * f).round() as i64).max(240)).collect();
        let first = out.entry(table.start).or_default();
        spacer(first, page && table.start == 0);
        write!(first, r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:tblBorders>"#, sizes.iter().sum::<i64>())?;
        for key in ["top", "left", "bottom", "right", "insideH", "insideV"] {
            write!(first, r#"<w:{key} w:val="nil"/>"#)?;
        }
        first.push_str(r#"</w:tblBorders><w:tblLayout w:type="fixed"/><w:tblCellMar>"#);
        for key in ["top", "left", "bottom", "right"] {
            write!(first, r#"<w:{key} w:w="0" w:type="dxa"/>"#)?;
        }
        first.push_str(r#"</w:tblCellMar><w:tblLook w:val="0000" w:noHBand="1" w:noVBand="1"/></w:tblPr><w:tblGrid>"#);
        for w in &sizes {
            write!(first, r#"<w:gridCol w:w="{w}"/>"#)?;
        }
        first.push_str("</w:tblGrid><w:tr><w:trPr><w:cantSplit/></w:trPr>");
        let mut at = table.start;
        for ((_, n), w) in table.cells.iter().zip(sizes) {
            write!(
                out.entry(at).or_default(),
                r#"<w:tc><w:tcPr><w:tcW w:w="{w}" w:type="dxa"/><w:vAlign w:val="center"/></w:tcPr>"#
            )?;
            at += n;
            out.entry(at).or_default().push_str("</w:tc>");
        }
        let last = out.entry(at).or_default();
        last.push_str("</w:tr></w:tbl>");
        spacer(last, false);
    }
    Ok(out)
}
