use super::super::{
    markup::{Attr, Body, N},
    style::Props,
};
use super::{Piece, Writer};
use std::fmt::Write;

pub(in super::super) const NO_CHARACTER: &str = "CharacterStyle/$ID/[No character style]";

fn content(out: &mut String, text: &str) {
    let clean;
    let text = if text.contains(['\u{2060}', '\u{feff}']) {
        clean = text.replace(['\u{2060}', '\u{feff}'], "");
        &clean
    } else {
        text
    };
    for (i, s) in text.split(' ').enumerate() {
        if i > 0 {
            out.push_str("<Content> </Content>")
        }
        if !s.is_empty() {
            write!(out, "<Content>{}</Content>", Body(s)).expect("String writer")
        }
    }
}

impl Writer<'_> {
    pub(in super::super) fn range(
        &mut self,
        out: &mut String,
        r: &Piece,
        style: &Props,
        leading: Option<f64>,
        keep: bool,
        vertical: bool,
    ) {
        let hidden = r.mark.as_ref().is_some_and(|m| m.hidden);
        if hidden {
            out.push_str("<HiddenText>")
        }
        if let Some(target) = &r.target {
            let id = self.ids.next();
            write!(
                out,
                r#"<HyperlinkTextSource Self="{id}" Name="Link {}" Hidden="false" AppliedCharacterStyle="n">"#,
                self.links.len() + 1
            )
            .expect("String writer");
            self.links.push((super::super::sections::Source::Text(id), target.clone()));
        }
        let p = &r.props;
        let fallback;
        let name = if r.object.is_some() {
            None
        } else if let Some(name) = r.named.as_deref() {
            Some(name)
        } else if p.position.is_some()
            || p.stroke.is_some()
            || (p.font == style.font && (p.size - style.size).abs() < 0.01)
        {
            None
        } else {
            fallback = p.face();
            Some(fallback.as_str())
        };
        let base;
        let (id, style) = if let Some(name) = name.filter(|s| !s.is_empty()) {
            let (id, combined) = self.styles.character(name, p, style);
            base = combined;
            (id, &base)
        } else {
            (NO_CHARACTER, style)
        };
        write!(out, r#"<CharacterStyleRange AppliedCharacterStyle="{}""#, Attr(id)).expect("String writer");
        p.attrs(out, Some(style));
        out.push_str(&r.extra);
        if vertical {
            out.push_str(r#" KerningMethod="$ID/None""#)
        }
        if keep {
            out.push_str(r#" NoBreak="true""#)
        }
        if let Some(mark) = &r.mark {
            mark.attr(out)
        }
        out.push('>');
        if p.font != style.font || leading.is_some() {
            out.push_str("<Properties>");
            if p.font != style.font {
                write!(out, r#"<AppliedFont type="string">{}</AppliedFont>"#, Body(&p.font)).expect("String writer")
            }
            if let Some(v) = leading {
                write!(out, r#"<Leading type="unit">{}</Leading>"#, N(v)).expect("String writer")
            }
            out.push_str("</Properties>");
        }
        if let Some(xml) = &r.object {
            out.push_str(xml)
        } else if let Some(variable) = &r.variable {
            self.variable(out, variable)
        } else {
            content(out, &r.text)
        }
        out.push_str("</CharacterStyleRange>");
        if r.target.is_some() {
            out.push_str("</HyperlinkTextSource>")
        }
        if hidden {
            out.push_str("</HiddenText>")
        }
    }
}
