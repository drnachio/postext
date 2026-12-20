use super::super::super::format::{Capitalization, Justification, TabAlignment};
use super::*;
pub(super) fn tabs(l: &Look<'_>, origin: f64) -> Option<Value> {
    let p = &l.pf;
    if p.tabs.is_empty() {
        return None;
    }
    let mut values: Vec<_> = p
        .tabs
        .iter()
        .map(|t| {
            let align = match t.alignment {
                TabAlignment::LeftAlign => "start",
                TabAlignment::CenterAlign => "center",
                TabAlignment::RightAlign => "end",
                TabAlignment::CharacterAlign => "decimal",
            };
            let mut v = json!({"position":pt((t.position-origin).max(0.)),"align":align});
            if !t.leader.trim().is_empty() {
                v["leader"] = t.leader.as_str().into()
            }
            if t.alignment == TabAlignment::CharacterAlign && !matches!(t.alignment_character.as_str(), "" | ".") {
                v["decimalChar"] = t.alignment_character.as_str().into()
            }
            v
        })
        .collect();
    if p.first_line_indent < 0.
        && p.left_indent > 0.
        && !p.tabs.iter().any(|t| t.position <= p.left_indent + 0.5 && t.position > p.left_indent + p.first_line_indent)
    {
        values.push(json!({"position":pt((p.left_indent-origin).max(0.)),"align":"start"}));
        let key = |v: &Value| v["position"]["value"].as_f64().unwrap_or(f64::INFINITY);
        values.sort_by(|a, b| key(a).total_cmp(&key(b)));
    }
    Some(Value::Array(values))
}

pub(super) fn report(rep: &mut Reporter, l: &Look<'_>) {
    let (p, c) = (&l.pf, &l.cf);
    let at = format!("{}: {}", l.path, l.sample);
    for (flag, id, severity, message) in [
        (
            p.rule_above.is_some() || p.rule_below.is_some(),
            "paragraphRules",
            Loss,
            "Paragraph rules (a line above or below a paragraph) are not drawn: the paragraph is set without them, at the same place (Postext paragraph styles have no rules)",
        ),
        (
            p.shading.is_some(),
            "paragraphShading",
            Loss,
            "Paragraph shading is not drawn: the paragraph is set on the page's own ground (Postext shades boxes, not paragraphs)",
        ),
        (
            p.border.is_some(),
            "paragraphBorder",
            Loss,
            "Paragraph borders are not drawn: the paragraph is set without a frame about it",
        ),
        (
            p.span_columns.is_some() && !matches!(l.role, Role::Heading(_)),
            "spanColumns",
            Warning,
            "A paragraph that spans the columns of its frame is set in its column (only headings span in Postext)",
        ),
        (p.last_line_indent != 0., "lastLineIndent", Info, "A last-line indent is not carried"),
        (
            c.horizontal_scale != 100. || c.vertical_scale != 100.,
            "glyphScaling",
            Warning,
            "Horizontally or vertically scaled characters are set at their natural width",
        ),
        (
            matches!(p.justification, Justification::ToBindingSide | Justification::AwayFromBindingSide),
            "alignToSpine",
            Warning,
            "Text aligned towards or away from the spine is set flush left",
        ),
        (
            matches!(
                p.justification,
                Justification::CenterJustified | Justification::RightJustified | Justification::FullyJustified
            ),
            "lastLineAlignment",
            Info,
            "Justified text whose last line is centred, flush right or spread is justified with its last line flush left",
        ),
    ] {
        if flag {
            rep.count(id, severity, message, Some(&at), l.paragraphs)
        }
    }
    if !c.open_type.is_empty() {
        rep.add("openTypeFeatures",Info,"OpenType features switched on in InDesign (figures, ligature sets, alternates) are left to the font's defaults",Some(&format!("{}: {}",l.path,c.open_type.join(", "))));
    }
}

fn em(thousandths: f64) -> Value {
    json!({"value":rounded(thousandths,1.)/1000.,"unit":"em"})
}
impl Pass<'_, '_> {
    pub(super) fn paragraph(&mut self, l: &Look<'_>, body: Option<&Look<'_>>) -> Result<Value> {
        let (p, c) = (&l.pf, &l.cf);
        let indent = (p.left_indent + p.first_line_indent.min(0.)).max(0.);
        let mut v = json!({
            "id":l.id,"name":l.path,"fontSize":pt(c.point_size),"lineHeight":pt(c.leading),
            "textAlign":p.align,"fontWeight":l.weight,"italic":l.italic,"hyphenation":p.hyphenation,
            "color":self.color(l)?,"boldColor":self.color(l)?,"italicColor":self.color(l)?,
            "indent":pt(indent),"endIndent":pt(p.right_indent),"firstLineIndent":pt(p.first_line_indent.max(0.)),
            "hangingIndent":pt((-p.first_line_indent).max(0.)),"spaceBetween":pt(0.),
            "marginTop":pt(l.space_above()),"marginBottom":pt(p.space_after),"snapToGrid":false
        });
        if let Some(name) = c.font_family.as_deref().filter(|s| !s.is_empty())
            && Some(name) != body.and_then(|b| b.cf.font_family.as_deref())
        {
            v["fontFamily"] = name.into();
        }
        match c.capitalization {
            Capitalization::AllCaps => v["textTransform"] = "uppercase".into(),
            Capitalization::SmallCaps | Capitalization::CapToSmallCap => v["smallCaps"] = true.into(),
            _ => {}
        }
        if c.tracking != 0. {
            v["letterSpacing"] = em(c.tracking)
        }
        if let Some(stops) = tabs(l, indent) {
            v["tabStops"] = stops
        }
        if let Some(drop) = &p.drop_cap {
            v["dropCap"] = json!({"lines":drop.lines,"characters":drop.characters,"each":true})
        }
        Ok(v)
    }
    pub(super) fn heading(&mut self, l: &Look<'_>) -> Result<Value> {
        let (p, c) = (&l.pf, &l.cf);
        let before = match p.start_paragraph.as_deref() {
            Some("NextPage") => json!({"enabled":true,"parity":"any"}),
            Some("NextOddPage") => json!({"enabled":true,"parity":"odd"}),
            Some("NextEvenPage") => json!({"enabled":true,"parity":"even"}),
            _ => json!({"enabled":false}),
        };
        let mut v = json!({
            "fontSize":pt(c.point_size),"lineHeight":pt(c.leading),"color":self.color(l)?,
            "fontWeight":l.weight,"italic":l.italic,"marginTop":pt(l.space_above()),"marginBottom":pt(p.space_after),
            "numberingTemplate":"","snapToGrid":false,
            "textTransform":if c.capitalization==Capitalization::AllCaps{"uppercase"}else{"none"},
            "letterSpacing":em(c.tracking),"breakBefore":before
        });
        if let Some(name) = c.font_family.as_deref().filter(|s| !s.is_empty()) {
            v["fontFamily"] = name.into()
        }
        if p.span_columns.is_some() {
            v["span"] = "page".into()
        }
        if p.left_indent != 0. {
            v["indent"] = pt(p.left_indent)
        }
        Ok(v)
    }

    pub(super) fn body(&mut self, body: &Look<'_>, raw: super::super::super::format::Cascade<'_>) -> Result<Value> {
        let (p, c) = (&body.pf, &body.cf);
        let spacing = p.space_before + p.space_after;
        let mut v = json!({"fontSize":pt(c.point_size),"lineHeight":pt(c.leading),
            "textAlign":p.align,"fontWeight":body.weight,"color":self.color(body)?,
            "boldColor":self.color(body)?,"italicColor":self.color(body)?,
            "firstLineIndent":pt(p.first_line_indent.max(0.)),"paragraphSpacing":if spacing>0.{pt(spacing)}else{Value::Bool(false)},
            "hyphenation":{"enabled":p.hyphenation},"orphanMinLines":p.keep.last_lines.max(1.),"widowMinLines":p.keep.first_lines.max(1.)
        });
        if let Some(name) = c.font_family.as_deref().filter(|s| !s.is_empty()) {
            v["fontFamily"] = name.into()
        }
        let number = |key: &str| raw.attr(key)?.trim().parse::<f64>().ok().filter(|v| v.is_finite());
        let target = number("DesiredWordSpacing").unwrap_or(100.);
        if target > 0. {
            if let Some(min) = number("MinimumWordSpacing")
                && min / target >= 0.5
                && min <= target
            {
                v["minWordSpacing"] = rounded(min / target, 100.).into()
            }
            if let Some(max) = number("MaximumWordSpacing")
                && max >= target
                && max / target <= 3.
            {
                v["maxWordSpacing"] = rounded(max / target, 100.).into()
            }
        }
        if let Some(letter) = number("MaximumLetterSpacing")
            && letter != 0.
        {
            v["maxJustifyTracking"] = rounded(letter * 10., 1.).into()
        }
        if let Some(stops) = tabs(body, 0.) {
            v["tabStops"] = stops
        } else {
            v["tabInterval"] = pt(36.)
        }
        if p.left_indent != 0. || p.right_indent != 0. {
            self.rep.add(
                "bodyIndent",
                Warning,
                "The body text's left and right indents are not carried: Postext's body text fills its column",
                Some(&body.path),
            );
        }
        if p.hyphenation
            && let Some(n) = number("HyphenationLadderLimit")
        {
            self.rep.add(
                "hyphenationSettings",
                Info,
                "Hyphenation limits (word length, letters before and after, ladder) are left to Postext's own rules",
                Some(&format!("{}: ladder {n}", body.path)),
            );
        }
        Ok(v)
    }
}
