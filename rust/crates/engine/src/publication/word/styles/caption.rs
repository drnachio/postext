//! The paragraph styles of a caption and its note: those of the book, and
//! of a type of resource whose captions look otherwise.
use super::{Xml, fonts, side, size, twips};
use crate::publication::word::{Result, Writer, furniture};
use crate::style::dim;
use serde_json::Value;
use std::{borrow::Cow, fmt::Write};

/// Whether a style keeps its words whole, over that of the one it is based on.
fn whole(own: bool, base: Option<bool>) -> &'static str {
    match (own, base) {
        (false, Some(false)) | (true, None | Some(true)) => "",
        (false, _) => "<w:suppressAutoHyphens/>",
        (true, Some(false)) => r#"<w:suppressAutoHyphens w:val="0"/>"#,
    }
}

fn slug(name: &str) -> String {
    let slug: String = name.chars().filter(char::is_ascii_alphanumeric).take(100).collect();
    if slug.is_empty() { "X".into() } else { slug }
}

impl Writer<'_> {
    fn caption_edge(&self, v: &Value) -> &'static str {
        match v["align"].as_str() {
            Some("right") => side("right", self.styles.body.rtl),
            Some("center") => "center",
            Some("justify") => "both",
            _ => "left",
        }
    }

    /// The look of the captions of some settings.
    pub(super) fn caption_look(&self, c: &Value, base: Option<&Value>) -> Result<(String, String)> {
        let body = &self.styles.body.text;
        let dpi = self.styles.page.dpi;
        let em = dim(&c["fontSize"], dpi, body.size, body.size);
        let gap = twips(dim(&c["gap"], dpi, em, 0.), dpi);
        let line = twips(body.leading, dpi);
        let above = c["position"] == "above";
        let (before, after) = if above { (line, gap) } else { (gap, line) };
        // Its own leading, or that of the text to the size of the caption.
        let own = dim(&c["lineHeight"], dpi, em, 0.);
        let height = if own > 0. { twips(own, dpi) } else { (line as f64 * em / body.size).round() as i64 }.max(1);
        let whole = whole(c["hyphenation"] == true, base.map(|b| b["hyphenation"] == true));
        let p = format!(
            r#"{}<w:keepLines/>{whole}<w:spacing w:before="{before}" w:after="{after}" w:line="{height}" w:lineRule="atLeast"/><w:ind w:firstLine="0"/><w:contextualSpacing/><w:jc w:val="{}"/>"#,
            if above { "<w:keepNext/>" } else { "" },
            self.caption_edge(c)
        );
        let mut r = String::new();
        if let Some(family) = c["fontFamily"].as_str().filter(|f| !f.is_empty()) {
            let face = self.fonts.select(family, 400, false);
            r.push_str(&fonts(face.name));
            r.push_str(if face.bold { "<w:b/><w:bCs/>" } else { "" });
            r.push_str(if face.italic { "<w:i/><w:iCs/>" } else { "" });
        }
        write!(r, r#"<w:color w:val="{}"/>{}"#, furniture::hex(&c["color"]), size((em * 144. / dpi).round() as i64))?;
        Ok((p, r))
    }

    /// The style of the captions of a type, `Caption` when they look as those
    /// of the book do.
    fn typed_caption(&mut self, kind: &str, own: &Value) -> Result<String> {
        const LOOK: [&str; 8] =
            ["fontFamily", "fontSize", "color", "align", "gap", "position", "lineHeight", "hyphenation"];
        let styles = self.styles.clone();
        let book = &styles.settings["captionStyle"];
        if self.plain || LOOK.iter().all(|key| own[key] == book[key]) {
            return Ok("Caption".into());
        }
        let (p, r) = self.caption_look(own, Some(book))?;
        self.own_style(&format!("PostextCaption{}", slug(kind)), &format!("Caption: {kind}"), "Caption", (&p, &r))
    }

    /// Defines a style of the writer the first time that it is used. Names in
    /// other letters can come to the same identifier, which then has a number.
    pub(in crate::publication::word) fn own_style(
        &mut self,
        id: &str,
        name: &str,
        base: &str,
        (p, r): (&str, &str),
    ) -> Result<String> {
        let own = format!(r#"<w:name w:val="{}"/>"#, Xml(name));
        let ids = std::iter::once(id.to_owned()).chain((2..).map(|n| format!("{id}{n}")));
        for id in ids {
            match self.design_styles.get(&id) {
                Some(xml) if xml.contains(&own) => return Ok(id),
                Some(_) => (),
                None => {
                    let mut xml = String::new();
                    super::based_style(&mut xml, &id, name, false, p, r, base)?;
                    self.design_styles.insert(id.clone(), xml);
                    return Ok(id);
                }
            }
        }
        Ok(id.to_owned())
    }

    /// The style of the caption of a resource of a type.
    pub(in crate::publication::word) fn caption_id(&mut self, kind: &str, own: &Value) -> Result<String> {
        let base = self.typed_caption(kind, own)?;
        if self.plain || own["descriptionItalic"] != true {
            return Ok(base);
        }
        let tail = if base == "Caption" { String::new() } else { format!(" {kind}") };
        let id = format!("PostextCaptionitalic{}", if tail.is_empty() { tail.clone() } else { slug(kind) });
        self.own_style(&id, &format!("Postext Caption italic{tail}"), &base, ("", "<w:i/><w:iCs/>"))
    }

    /// The style of the note of a resource of a type: in its own size and ink.
    pub(in crate::publication::word) fn note_id(&mut self, kind: &str, own: &Value, typed: bool) -> Result<String> {
        let base = self.typed_caption(kind, own)?;
        let id = format!("PostextCaptionnote{}", if typed { slug(kind) } else { String::new() });
        let name = format!("Postext Caption note{}", if typed { format!(" {kind}") } else { String::new() });
        if self.plain {
            let p = r#"<w:spacing w:before="40"/><w:jc w:val="center"/>"#;
            return self.own_style(
                &id,
                &name,
                &base,
                (p, &format!(r#"<w:i w:val="0"/><w:iCs w:val="0"/>{}"#, size(18))),
            );
        }
        let dpi = self.styles.page.dpi;
        let note = &own["note"];
        let text = self.styles.body.text.size;
        let em = dim(&own["fontSize"], dpi, text, text);
        let px = dim(&note["fontSize"], dpi, em, em);
        let height = match dim(&note["lineHeight"], dpi, px, 0.) {
            own if own > 0. => format!(r#" w:line="{}" w:lineRule="atLeast""#, twips(own, dpi).max(1)),
            _ => String::new(),
        };
        let p = format!(
            r#"{}<w:spacing w:before="{}"{height}/><w:jc w:val="{}"/>"#,
            whole(note["hyphenation"] == true, Some(own["hyphenation"] == true)),
            twips(dim(&note["gap"], dpi, px, 0.), dpi),
            self.caption_edge(note)
        );
        let slant: Cow<'_, str> =
            if note["italic"] == true { "<w:i/><w:iCs/>" } else { r#"<w:i w:val="0"/><w:iCs w:val="0"/>"# }.into();
        let r = format!(
            r#"{slant}<w:color w:val="{}"/>{}"#,
            furniture::hex(&note["color"]),
            size((px * 144. / dpi).round() as i64)
        );
        self.own_style(&id, &name, &base, (&p, &r))
    }
}
