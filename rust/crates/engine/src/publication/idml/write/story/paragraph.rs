use super::super::{
    markup::{Attr, N, attr},
    runs::{Common, NO_CHARACTER},
    style::{Format, Style},
};
use std::{fmt::Write, ops::Range, sync::Arc};

pub(super) struct Paragraph {
    pub style: Arc<Style>,
    pub attrs: String,
    pub format: Format,
    pub before: Option<f64>,
    pub ranges: String,
    pub joins: bool,
    pub ending: Option<&'static str>,
    pub kinsoku: Option<&'static str>,
    /// The conditions of its text.
    pub marks: Common,
}
/// When a condition becomes visible InDesign uses the paragraph inside
/// HiddenText. Omitting that paragraph resets the spacing to its defaults.
fn open_hidden(out: &mut String, head: Range<usize>) {
    write!(out, r#"<CharacterStyleRange AppliedCharacterStyle="{NO_CHARACTER}"><HiddenText>"#).expect("String writer");
    out.extend_from_within(head);
}

const CLOSE_HIDDEN: &str = "</ParagraphStyleRange></HiddenText></CharacterStyleRange>";

impl Paragraph {
    pub fn render(&self, out: &mut String, end: bool) {
        let start = out.len();
        let s = &self.style;
        write!(out, r#"<ParagraphStyleRange AppliedParagraphStyle="{}"{}"#, Attr(&s.id), self.attrs)
            .expect("String writer");
        self.format.attrs(out, Some(&s.format));
        if let Some(before) = self.before {
            attr(out, "SpaceBefore", N(before))
        }
        out.push('>');
        let tabs = self.format.tabs != s.format.tabs && self.format.tabs() != s.format.tabs();
        if self.kinsoku.is_some() || tabs {
            out.push_str("<Properties>");
            if let Some(name) = self.kinsoku {
                write!(out, r#"<KinsokuSet type="enumeration">{name}</KinsokuSet>"#).expect("String writer");
                if name == "Nothing" {
                    out.push_str(r#"<Mojikumi type="enumeration">Nothing</Mojikumi>"#)
                }
            }
            if tabs {
                out.push_str(&self.format.tabs())
            }
            out.push_str("</Properties>");
        }
        let head = start..out.len();
        // These are paired delimiters from the run and anchor writers.
        // Authored text is already escaped. Copy ordinary text in one go.
        let mut rest = self.ranges.as_str();
        while let Some((visible, hidden)) = rest.split_once("<HiddenText>") {
            let (inner, after) = hidden.split_once("</HiddenText>").expect("paired hidden range");
            out.push_str(visible);
            open_hidden(out, head.clone());
            out.push_str(inner);
            out.push_str(CLOSE_HIDDEN);
            rest = after;
        }
        out.push_str(rest);
        if !end {
            if let Some(kind) = self.ending {
                write!(out,r#"<CharacterStyleRange AppliedCharacterStyle="{NO_CHARACTER}" ParagraphBreakType="{kind}"><Br/></CharacterStyleRange>"#).expect("String writer");
            } else if self.marks.any {
                // A paragraph whose whole text is conditional ends under its
                // conditions. One with some conditional words does not.
                let mark = self.marks.mark.as_deref();
                let hidden = mark.is_some_and(|m| m.hidden);
                if hidden {
                    open_hidden(out, head);
                }
                write!(out, r#"<CharacterStyleRange AppliedCharacterStyle="{NO_CHARACTER}""#).expect("String writer");
                if let Some(mark) = mark {
                    mark.attr(out)
                }
                out.push_str("><Br/></CharacterStyleRange>");
                if hidden {
                    out.push_str(CLOSE_HIDDEN);
                }
            } else if out.ends_with("</CharacterStyleRange>") {
                out.truncate(out.len() - "</CharacterStyleRange>".len());
                out.push_str("<Br/></CharacterStyleRange>");
            } else {
                write!(
                    out,
                    r#"<CharacterStyleRange AppliedCharacterStyle="{NO_CHARACTER}"><Br/></CharacterStyleRange>"#
                )
                .expect("String writer")
            }
        }
        out.push_str("</ParagraphStyleRange>")
    }
}

pub(super) fn serialize(paras: &[Paragraph], end: bool) -> String {
    let mut out = String::new();
    for (i, p) in paras.iter().enumerate() {
        p.render(&mut out, (end && i + 1 == paras.len()) || paras.get(i + 1).is_some_and(|p| p.joins));
    }
    out
}
