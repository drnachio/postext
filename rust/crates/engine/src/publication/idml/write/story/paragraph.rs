use super::super::{
    markup::{Attr, N, attr},
    runs::{Common, NO_CHARACTER},
    style::{Format, Style},
};
use std::{fmt::Write, sync::Arc};

pub(super) struct Paragraph {
    pub style: Arc<Style>,
    pub attrs: String,
    pub format: Format,
    pub before: Option<f64>,
    pub ranges: String,
    pub joins: bool,
    pub ending: Option<&'static str>,
    pub vertical: bool,
    /// The conditions of its text.
    pub marks: Common,
}
impl Paragraph {
    pub fn render(&self, out: &mut String, end: bool) {
        let s = &self.style;
        write!(out, r#"<ParagraphStyleRange AppliedParagraphStyle="{}"{}"#, Attr(&s.id), self.attrs)
            .expect("String writer");
        self.format.attrs(out, Some(&s.format));
        if let Some(before) = self.before {
            attr(out, "SpaceBefore", N(before))
        }
        out.push('>');
        let tabs = self.format.tabs != s.format.tabs && self.format.tabs() != s.format.tabs();
        if self.vertical || tabs {
            out.push_str("<Properties>");
            if self.vertical {
                out.push_str(r#"<KinsokuSet type="enumeration">Nothing</KinsokuSet><Mojikumi type="enumeration">Nothing</Mojikumi>"#)
            }
            if tabs {
                out.push_str(&self.format.tabs())
            }
            out.push_str("</Properties>");
        }
        out.push_str(&self.ranges);
        if !end {
            if let Some(kind) = self.ending {
                write!(out,r#"<CharacterStyleRange AppliedCharacterStyle="{NO_CHARACTER}" ParagraphBreakType="{kind}"><Br/></CharacterStyleRange>"#).expect("String writer");
            } else if self.marks.any {
                // A paragraph whose whole text is conditional ends under its
                // conditions. One with some conditional words does not.
                let mark = self.marks.mark.as_deref();
                let (open, close) =
                    if mark.is_some_and(|m| m.hidden) { ("<HiddenText>", "</HiddenText>") } else { ("", "") };
                write!(out, r#"{open}<CharacterStyleRange AppliedCharacterStyle="{NO_CHARACTER}""#)
                    .expect("String writer");
                if let Some(mark) = mark {
                    mark.attr(out)
                }
                write!(out, "><Br/></CharacterStyleRange>{close}").expect("String writer");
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
