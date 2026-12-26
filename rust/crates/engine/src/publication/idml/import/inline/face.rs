use super::super::super::{
    format::{Capitalization, CharacterFormat, Position},
    story::Direction,
};
use super::super::{
    Context, Result, Run,
    Severity::*,
    editions::slug,
    escape::clean,
    json,
    looks::{italic, weight},
    marks::Segment,
    setup::rounded,
    style::pt,
};
use crate::utf16::Utf16 as _;

#[derive(Hash, PartialEq, Eq)]
pub(in super::super) struct FaceKey {
    source: String,
    family: Option<String>,
    size: u64,
    weight: u16,
    italic: bool,
    hex: String,
    tracking: u64,
    small: bool,
}
pub(super) fn small(c: Capitalization) -> bool {
    matches!(c, Capitalization::SmallCaps | Capitalization::CapToSmallCap)
}
fn shifted(p: Position) -> Option<&'static str> {
    match p {
        Position::Normal => None,
        Position::Superscript | Position::OtSuperscript | Position::OtNumerator => Some("sup"),
        Position::Subscript | Position::OtSubscript | Position::OtDenominator => Some("sub"),
    }
}
fn dots(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "KentenSesameDot" => r#"{style="sesame"}"#,
        "KentenWhiteSesameDot" => r#"{style="sesame" fill="open"}"#,
        "KentenBlackCircle" => r#"{style="circle" fill="filled"}"#,
        "KentenWhiteCircle" => r#"{style="circle"}"#,
        "KentenSmallBlackCircle" => r#"{style="dot"}"#,
        "KentenSmallWhiteCircle" => r#"{style="dot" fill="open"}"#,
        _ => return None,
    })
}
fn changed_face(a: &CharacterFormat, b: &CharacterFormat) -> bool {
    a.font_family.as_ref().is_some_and(|s| !s.is_empty())
        && b.font_family.as_ref().is_some_and(|s| !s.is_empty())
        && a.font_family != b.font_family
}
impl Context<'_> {
    fn span(&mut self, run: &Run, fmt: &CharacterFormat, index: usize) -> Result<Option<String>> {
        let Some(style) =
            run.character_style.as_ref().and_then(|id| self.doc.resources.styles.character.get(id)).filter(|s| !s.root)
        else {
            return Ok(None);
        };
        let base = &self.looks.all[index].cf;
        if !changed_face(fmt, base)
            && ((fmt.point_size - base.point_size).abs() <= 0.01 || shifted(fmt.position).is_some())
            && fmt.tracking == base.tracking
        {
            return Ok(None);
        }
        let color = self.palette.color(&mut self.rep, fmt.fill_color.as_deref(), fmt.fill_tint, Some("text"))?;
        let key = FaceKey {
            source: style.id.clone(),
            family: fmt.font_family.clone(),
            size: fmt.point_size.to_bits(),
            weight: weight(&fmt.font_style),
            italic: italic(&fmt.font_style) || fmt.skew != 0.,
            tracking: fmt.tracking.to_bits(),
            hex: color.as_ref().and_then(|v| v["hex"].as_str()).unwrap_or_default().into(),
            small: small(fmt.capitalization),
        };
        if let Some(id) = self.span_ids.get(&key) {
            return Ok(Some(id.clone()));
        }
        let id = self.style_ids.take(&slug(&style.name, "span", false));
        let mut v = json!({"id":id,"name":style.path(),"fontSize":pt(fmt.point_size),"fontWeight":key.weight,"italic":key.italic});
        if let Some(name) = fmt.font_family.as_deref().filter(|s| !s.is_empty()) {
            v["fontFamily"] = name.into()
        }
        if let Some(ink) = color {
            v["color"] = ink
        }
        if fmt.tracking != 0. {
            v["letterSpacing"] = json!({"value":rounded(fmt.tracking,1.)/1000.,"unit":"em"})
        }
        if key.small {
            v["smallCaps"] = true.into()
        }
        self.char_styles.insert(id.clone(), v);
        self.span_ids.insert(key, id.clone());
        Ok(Some(id))
    }
    fn marks(&mut self, run: &Run, f: &CharacterFormat, index: usize, sample: &str) -> Result<Segment> {
        let span = self.span(run, f, index)?;
        let l = &self.looks.all[index];
        let base = &l.cf;
        let mut seg = Segment {
            span,
            underline: f.underline && !base.underline,
            strike: f.strike_thru && !base.strike_thru,
            script: shifted(f.position),
            dir: f
                .character_direction
                .filter(|&d| d != l.pf.direction)
                .map(|d| if d == Direction::Rtl { "rtl" } else { "ltr" }),
            ..Default::default()
        };
        let mut ink = None;
        if seg.span.is_none() {
            let w = weight(&f.font_style);
            if w >= 600 && l.weight < 600 {
                seg.bold = true;
            } else if w < 600 && l.weight >= 600 {
                self.rep.add("lighterRun",Warning,"Text lighter than the paragraph it stands in is set at the paragraph's weight: Postext marks bold, not its absence",Some(sample));
            }
            seg.italic = (italic(&f.font_style) || f.skew != 0.) != l.italic;
            seg.small_caps = small(f.capitalization) && !small(base.capitalization);
            if f.fill_color != base.fill_color || f.fill_tint.unwrap_or(-1.) != base.fill_tint.unwrap_or(-1.) {
                let own = self.palette.color(&mut self.rep, f.fill_color.as_deref(), f.fill_tint, Some("text"))?;
                let parent = self.palette.color(&mut self.rep, base.fill_color.as_deref(), base.fill_tint, None)?;
                if let Some(color) = own
                    && parent.as_ref().is_none_or(|v| v["hex"] != color["hex"])
                {
                    ink = Some(color);
                    self.rep.add(
                        "colouredText",
                        Info,
                        "Coloured words are set with a mark style that changes only the colour of the text",
                        Some(sample),
                    );
                }
            }
            let name = run
                .character_style
                .as_ref()
                .and_then(|k| self.doc.resources.styles.character.get(k))
                .filter(|v| !v.name.is_empty())
                .map(|v| format!(" (character style {})", v.name))
                .unwrap_or_default();
            if changed_face(f, base) {
                let face = f.font_family.as_deref().unwrap_or_default();
                self.rep.add("inlineFontFamily",Loss,"Words set in another typeface than their paragraph by hand, in no character style, keep the paragraph's (a character style that changes the face becomes one of the book's)",Some(&format!("{face}{name}: {sample}")));
            }
            if (f.point_size - base.point_size).abs() > 0.01 && seg.script.is_none() {
                self.rep.add("inlineFontSize",Loss,"Words set in another size than their paragraph by hand, in no character style, keep the paragraph's (a character style that changes the size becomes one of the book's)",Some(&format!("{} pt{name}: {sample}",f.point_size)));
            }
            if f.tracking != base.tracking {
                self.rep.add(
                    "inlineTracking",
                    Warning,
                    "Tracking set on some words of a paragraph is not carried: Postext tracks whole styles",
                    Some(&format!("{}{name}: {sample}", f.tracking)),
                );
            }
        }
        if f.baseline_shift != 0. && f.baseline_shift != base.baseline_shift {
            self.rep.add("baselineShift", Warning, "A baseline shift is not carried", Some(sample))
        }
        if (f.horizontal_scale != 100. || f.vertical_scale != 100.)
            && (f.horizontal_scale != base.horizontal_scale || f.vertical_scale != base.vertical_scale)
        {
            self.rep.add(
                "glyphScaling",
                Warning,
                "Horizontally or vertically scaled characters are set at their natural width",
                Some(sample),
            )
        }
        if f.stroke_color != base.stroke_color
            && f.stroke_weight.unwrap_or(0.) > 0.
            && f.stroke_color.as_ref().is_some_and(|s| !s.is_empty() && !s.ends_with("None"))
        {
            self.rep.add("strokedText", Warning, "A stroke on characters is not carried", Some(sample));
        }
        if let Some(color) = ink {
            seg.mark = Some(self.ink_style(color))
        }
        Ok(seg)
    }
}
pub(super) struct Text<'r> {
    pub run: &'r Run,
    pub fmt: CharacterFormat,
    pub index: usize,
    pub sample: &'r str,
    pub when: Option<String>,
    pub href: Option<String>,
    pub marks: Option<Segment>,
    pub kept: bool,
}
impl Text<'_> {
    pub fn push(&mut self, ctx: &mut Context<'_>, segs: &mut Vec<Segment>, s: &str) -> Result<()> {
        if s.is_empty() {
            return Ok(());
        }
        let mut text = clean(s);
        if text.is_empty() {
            return Ok(());
        }
        let f = &self.fmt;
        if f.capitalization == Capitalization::AllCaps
            && ctx.looks.all[self.index].cf.capitalization != Capitalization::AllCaps
        {
            if f.language_tag.as_deref().is_some_and(|s| matches!(s.split('-').next(), Some("tr" | "az"))) {
                text = text.replace('i', "İ");
            }
            text = text.to_uppercase();
            ctx.rep.add(
                "allCapsRun",
                Info,
                "Words set in all capitals by a character setting are written in capitals",
                Some(self.sample),
            );
        }
        if f.no_break && !self.kept {
            text = text.replace(' ', "\u{a0}")
        }
        let n = text.trim().utf16_len();
        if n > 0
            && let Some(family) = f.font_family.as_ref().filter(|s| !s.is_empty())
        {
            *ctx.faces.entry((family.clone(), f.font_style.clone())).or_default() += n;
        }
        if let Some(tag) =
            f.language_tag.clone().or_else(|| f.language.as_ref().filter(|s| !s.is_empty()).map(|s| format!("?{s}")))
        {
            *ctx.languages.entry(tag).or_default() += n;
        }
        if self.marks.is_none() {
            self.marks = Some(ctx.marks(self.run, f, self.index, self.sample)?)
        }
        let mut seg = self.marks.as_ref().expect("resolved run").clone();
        seg.text = text;
        seg.when.clone_from(&self.when);
        seg.href.clone_from(&self.href);
        if let Some(r) = &f.ruby {
            seg.ruby = Some((r.text.clone(), r.kind == "GroupRuby"))
        } else if f.tatechuyoko {
            seg.tcy = true
        } else if let Some(k) = &f.kenten {
            seg.dots = Some(dots(&k.kind).unwrap_or(""))
        }
        if let Some(k) = &f.kenten
            && dots(&k.kind).is_none()
        {
            ctx.rep.add(
                "kentenShape",
                Warning,
                "An emphasis mark of a shape Postext has not is set as the default mark",
                Some(&k.kind),
            );
        }
        segs.push(seg);
        Ok(())
    }
}
