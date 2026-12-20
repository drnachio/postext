//! Word uses these named styles to distinguish design choices from
//! author markup during a review, even when both choose the same face.
use super::super::{Result, Xml, styles::fonts};
use std::fmt::Write;

const ZERO: &str = r#"<w:pPr><w:widowControl w:val="0"/><w:suppressAutoHyphens/><w:autoSpaceDE w:val="0"/><w:autoSpaceDN w:val="0"/><w:adjustRightInd w:val="0"/><w:snapToGrid w:val="0"/><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:ind w:left="0" w:right="0" w:firstLine="0"/></w:pPr>"#;

pub(in crate::publication::word) fn sheet(language: &str) -> Result<String> {
    let mut xml = format!(
        r#"<w:docDefaults><w:rPrDefault><w:rPr>{}<w:kern w:val="1"/><w:sz w:val="20"/><w:szCs w:val="20"/>"#,
        fonts("Times New Roman")
    );
    if !language.is_empty() {
        write!(xml, r#"<w:lang w:val="{}"/>"#, Xml(language))?;
    }
    write!(
        xml,
        r#"</w:rPr></w:rPrDefault><w:pPrDefault>{ZERO}</w:pPrDefault></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/>{ZERO}</w:style>"#
    )?;
    xml.push_str(concat!(
        r#"<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont"><w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/><w:unhideWhenUsed/></w:style>"#,
        r#"<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/><w:uiPriority w:val="99"/><w:semiHidden/><w:unhideWhenUsed/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="0" w:type="dxa"/><w:bottom w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="PostextAnchor"><w:name w:val="Postext Page Anchor"/><w:basedOn w:val="Normal"/><w:semiHidden/><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/></w:pPr><w:rPr><w:sz w:val="2"/><w:szCs w:val="2"/></w:rPr></w:style>"#
    ));
    for name in [
        "Body",
        "Heading 1",
        "List",
        "Quote",
        "Code",
        "Caption",
        "Note",
        "Footnote",
        "Callout",
        "Running Head",
        "Folio",
        "Opener",
        "Design",
        "Label",
        "Cell",
        "Drop Cap",
        "Marker",
        "Lettering",
        "Heading 2",
        "Heading 3",
        "Heading 4",
        "Heading 5",
        "Heading 6",
    ] {
        let id = name.replace(' ', "");
        write!(
            xml,
            r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="Postext{id}"><w:name w:val="Postext {name}"/><w:basedOn w:val="Normal"/><w:qFormat/></w:style>"#
        )?;
    }
    for (w, weight, b) in [("", "", ""), ("W", " Weight", "<w:b/><w:bCs/>")] {
        for (s, slant, i) in [("", "", ""), ("S", " Slant", "<w:i/><w:iCs/>")] {
            for script in ["", "Superscript", "Subscript"] {
                if w.is_empty() && s.is_empty() && script.is_empty() {
                    continue;
                }
                let name = format!("Postext Face{weight}{slant} {script}");
                write!(
                    xml,
                    r#"<w:style w:type="character" w:customStyle="1" w:styleId="PostextFace{w}{s}{script}"><w:name w:val="{}"/><w:basedOn w:val="DefaultParagraphFont"/>"#,
                    name.trim_end()
                )?;
                if !b.is_empty() || !i.is_empty() {
                    write!(xml, "<w:rPr>{b}{i}</w:rPr>")?;
                }
                xml.push_str("</w:style>");
            }
        }
    }
    Ok(xml)
}
