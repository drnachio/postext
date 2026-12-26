//! Widget rectangles come from the same atomic boxes as the display list.
//! A field may have several widgets, including widgets on different pages.
mod actions;
mod tree;

use super::{
    Options, Output, Target,
    file::{File, Num, Ref, name, refs, string},
};
use crate::{
    Chip, Diagnostic, Error, FontId, GlyphRun, Result, ShapeOptions, Snapshot, Typesetter,
    forms::{Field, Kind, NumberFormat, NumberStyle},
};
use postext_shaping::ttf_parser::GlyphId;
use std::{collections::BTreeMap, fmt::Write};
use unicode_script::{Script, UnicodeScript};

pub(super) struct Forms {
    order: Vec<String>,
    fields: BTreeMap<String, WidgetSet>,
    style: NumberStyle,
    actions: bool,
    refresh: bool,
    stripped: bool,
    shaper: Option<Typesetter>,
}
struct WidgetSet {
    id: Ref,
    head: String,
    widgets: Vec<Ref>,
    spec: Field,
    font: Option<FontId>,
    display: String,
    size: f64,
    checked: bool,
}
impl Forms {
    pub fn new(view: &Snapshot, options: &Options, target: Target) -> Self {
        let doc = view.document();
        let style = NumberStyle::resolve(&doc.config()["pdfGeneration"]["forms"], doc.locale());
        Self {
            order: vec![],
            fields: BTreeMap::new(),
            style,
            actions: target.part == 0 && options.viewer_actions != Some(false),
            refresh: target.part == 0 && options.viewer_actions != Some(false),
            stripped: false,
            shaper: None,
        }
    }
}
impl Output<'_> {
    fn register(&mut self, mut spec: Field, c: &Chip, run: &GlyphRun) -> Result<WidgetSet> {
        let id = self.file.reserve();
        let mut flags = u32::from(spec.readonly) + 2 * u32::from(spec.required);
        let ty = match spec.kind {
            Kind::Checkbox => "Btn",
            Kind::Choice => {
                flags |= 1 << 17;
                "Ch"
            }
            Kind::Text if spec.multiline => {
                flags |= 1 << 12;
                "Tx"
            }
            _ => "Tx",
        };
        let mut head = format!("/FT /{ty}");
        if self.target.tagged || spec.tooltip.is_some() {
            write!(head, " /TU {}", string(spec.tooltip.as_deref().unwrap_or(&spec.name)))?;
        }
        let size = c.size * self.scale;
        let mut font = None;
        let mut checked = false;
        let mut display = String::new();
        if spec.kind == Kind::Checkbox {
            if spec.on.as_deref() == Some("Off") {
                self.log.push(Diagnostic::warning(
                    "pdfFieldState",
                    format!("field {} uses the reserved checkbox state Off", spec.name),
                ));
                spec.on = None
            }
            checked = c.attrs.get("checked").is_some_and(|s| s != "false");
            if checked {
                let state = name(spec.on.as_deref().unwrap_or("Yes"));
                write!(head, " /V {state} /DV {state}")?
            }
        } else {
            let font_id = c.label.as_ref().and_then(|l| l.line.runs.first()).map_or(run.font, |r| r.font);
            let face = self.book.view.fonts().get(font_id).ok_or_else(|| Error::InvalidFont("form font".into()))?;
            font = self.fonts.field(&mut self.file, font_id, face, self.cancel)?;
            let alias = if let Some(id) = font {
                format!("E{}", id.index())
            } else {
                flags |= 1;
                self.log.push(Diagnostic::warning(
                    "pdfReadOnlyFont",
                    format!("field {} needs an editable standalone TrueType font", spec.name),
                ));
                let font = self.fonts.select(&mut self.file, font_id, face)?;
                if let Some(g) = face.open()?.glyph_index(' ') {
                    font.cid(g.0, &[32]);
                }
                format!("F{}", font_id.index())
            };
            write!(
                head,
                " /DA (0 0 0 rg /{alias} {} Tf) /Q {}",
                Num(size),
                if spec.kind == Kind::Number { 2 } else { 0 }
            )?;
            let text = c.text();
            if !text.is_empty() && (spec.kind != Kind::Choice || spec.options.iter().any(|o| o == text)) {
                write!(head, " /V {} /DV {}", string(text), string(text))?;
                display = spec.display(text, &self.forms.style);
            }
            if let Some(n) = c.attrs.get("maxLength").and_then(|s| s.parse::<u32>().ok()).filter(|n| *n > 0) {
                write!(head, " /MaxLen {n}")?
            }
            if spec.kind == Kind::Choice {
                let options = spec.options.iter().map(|s| string(s)).collect::<Vec<_>>();
                write!(head, " /Opt [{}]", options.join(" "))?;
            }
        }
        write!(head, " /Ff {flags}")?;
        if spec.calculation.is_none() && c.attrs.get("calc").is_some_and(|s| !s.is_empty()) {
            self.log.push(Diagnostic::warning(
                "pdfFieldCalculation",
                format!("invalid calculation in field {}", spec.name),
            ));
        }
        if self.target.part > 0
            && self.options.pdf.viewer_actions != Some(false)
            && (spec.calculation.is_some() || spec.format.is_some_and(|f| f != NumberFormat::Percent))
        {
            if self.target.strict {
                return Err(Error::Export("archival PDF does not allow form scripts".into()));
            }
            if !self.forms.stripped {
                self.log.push(Diagnostic::warning("pdfaFormScript", "removed viewer actions from archived fields"));
                self.forms.stripped = true;
            }
        }
        Ok(WidgetSet { id, head, widgets: vec![], spec, font, display, size, checked })
    }

    pub(super) fn field(
        &mut self,
        field: &str,
        c: &Chip,
        run: &GlyphRun,
        rect: String,
        node: Option<usize>,
        page: Ref,
    ) -> Result<Ref> {
        let spec = c.form_field().ok_or_else(|| Error::Configuration("empty form field name".into()))?;
        if let Some(first) = self.forms.fields.get(field) {
            if first.spec != spec {
                self.log.push(Diagnostic::warning(
                    "pdfFieldConflict",
                    format!("kept the first definition of field {field}"),
                ));
            }
        } else {
            let set = self.register(spec, c, run)?;
            self.forms.order.push(field.into());
            self.forms.fields.insert(field.into(), set);
        }
        let widget = self.file.reserve();
        let f = self.forms.fields.get_mut(field).ok_or_else(|| Error::Export("unregistered PDF field".into()))?;
        f.widgets.push(widget);
        let parent = f.id;
        let description = string(f.spec.tooltip.as_deref().unwrap_or(field));
        let key = self.tags.object(node, page, widget);
        let w = (c.width * self.scale).max(0.01);
        let h = ((c.ascent + c.descent) * self.scale).max(0.01);
        let appearance = if f.spec.kind == Kind::Checkbox {
            let on = name(f.spec.on.as_deref().unwrap_or("Yes"));
            let state = if f.checked { on.as_str() } else { "/Off" };
            let dict = format!("/Type /XObject /Subtype /Form /BBox [0 0 {} {}] /Resources << >>", Num(w), Num(h));
            // A viewer may replace these two states independently of
            // page content. Preserve the hairline border in both states.
            let border = format!("0 G 0 w 0 0 {} {} re S", Num(w), Num(h));
            let blank = self.file.stream(&dict, format!("/Tx BMC q {border} Q EMC").as_bytes(), false)?;
            let side = w.min(h);
            let x = w * 0.5;
            let y = h * 0.5;
            let cross = format!(
                "/Tx BMC q {border} {} w {} {} m {} {} l {} {} l S Q EMC",
                Num((side / 7.).min(1.5)),
                Num(x - 0.3375 * side),
                Num(y - 0.038 * side),
                Num(x - 0.125 * side),
                Num(y - 0.245 * side),
                Num(x + 0.345 * side),
                Num(y + 0.2375 * side),
            );
            let mark = self.file.stream(&dict, cross.as_bytes(), false)?;
            format!(" /AS {state} /AP << /N << /Off {blank} {on} {mark} >> >>")
        } else {
            let normal = if f.font.is_some()
                && f.display.chars().all(|c| matches!(c.script(), Script::Latin | Script::Common))
                && c.label.as_ref().is_none_or(|l| l.line.runs.iter().all(|r| !r.rtl()))
            {
                self.simple_appearance(field, w, h)?
            } else {
                self.appearance(c, w, h)?
            };
            format!(" /AP << /N {normal} >>")
        };
        self.file.write(widget,&format!("<< /Type /Annot /Subtype /Widget /Parent {parent} /P {page} /Rect {rect} /Contents {description} /F 4 /Border [0 0 0]{key}{appearance} >>"))?;
        Ok(widget)
    }

    fn simple_appearance(&mut self, key: &str, w: f64, h: f64) -> Result<Ref> {
        let f = &self.forms.fields[key];
        let id = f.font.ok_or_else(|| Error::InvalidFont("editable form face".into()))?;
        let fonts = self.book.view.fonts();
        let face = fonts.get(id).ok_or_else(|| Error::InvalidFont("editable form face".into()))?;
        let font = self.fonts.editable(id)?;
        let mut data = String::from("/Tx BMC q\n");
        if !f.display.is_empty() {
            let size = f.size;
            let unit = size / f64::from(face.metrics().units_per_em);
            let shaper = self.forms.shaper.get_or_insert_with(|| Typesetter::new(fonts.clone()));
            let shaped = shaper.shape(id, &f.display, &ShapeOptions::default())?;
            let sfnt = face.open()?;
            let ascent = f64::from(sfnt.ascender()) * unit;
            let desc = f64::from(sfnt.descender()) * unit;
            let baseline = if f.spec.multiline { h - 1. - 1.2 * (ascent - desc) } else { (h - ascent) * 0.5 };
            let mut width = 0.;
            let mut hex = String::new();
            let units = f.display.encode_utf16().collect::<Vec<_>>();
            for (i, g) in shaped.iter().enumerate() {
                let end = shaped.get(i + 1).map_or(units.len(), |n| n.cluster as usize);
                let text = units.get(g.cluster as usize..end).unwrap_or_default();
                let cid = font.cid(g.id, text);
                write!(hex, "{cid:04X}")?;
                width += f64::from(sfnt.glyph_hor_advance(GlyphId(g.id)).unwrap_or(0)) * unit;
            }
            let x = if f.spec.kind == Kind::Number { w - 1. - width } else { 1. };
            // The outer border and the text inset are two same-winding
            // subpaths in the existing form appearances. Clipping only
            // to the inset cuts the lower row of a short multiline field.
            writeln!(data, "0 0 m 0 {0} l {1} {0} l {1} 0 l h", Num(h), Num(w))?;
            writeln!(
                data,
                "1 1 m 1 {0} l {1} {0} l {1} 1 l h W n BT 0 0 0 rg /E{2} {3} Tf 1 0 0 1 {4} {5} Tm <{hex}> Tj ET",
                Num((h - 1.).max(1.)),
                Num((w - 1.).max(1.)),
                id.index(),
                Num(size),
                Num(x),
                Num(baseline)
            )?;
        }
        data.push_str("Q EMC");
        let dict = format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 {} {}] /Resources << /Font << /E{} {} >> >>",
            Num(w),
            Num(h),
            id.index(),
            font.id
        );
        self.file.stream(&dict, data.as_bytes(), data.len() >= 200)
    }
}
impl Output<'_> {
    fn appearance(&mut self, c: &Chip, w: f64, h: f64) -> Result<Ref> {
        let mut data = String::from("/Tx BMC q\n");
        let mut faces = BTreeMap::new();
        if let Some(l) = &c.label {
            writeln!(data, "1 0 0 -1 0 {} cm", Num(h))?;
            let units = l.text().encode_utf16().collect::<Vec<_>>();
            for run in l.line.runs.iter() {
                let face =
                    self.book.view.fonts().get(run.font).ok_or_else(|| Error::InvalidFont("form appearance".into()))?;
                let r = crate::Letters {
                    origin: l.origin(),
                    run,
                    face,
                    glyphs: &l.line.glyphs[run.glyphs.clone()],
                    text: &l.line.text[run.text.clone()],
                    color: run.color,
                    ink: Default::default(),
                };
                let id = self.paint_glyphs(&mut data, &units, r)?;
                faces.insert(run.font.index(), id);
            }
        }
        data.push_str("Q EMC");
        let mut fonts = String::new();
        for (index, id) in faces {
            write!(fonts, " /F{index} {id}")?
        }
        let dict = format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 {} {}] /Resources << /Font <<{fonts} >> /ExtGState {} /ColorSpace {} >>",
            Num(w.max(0.01)),
            Num(h.max(0.01)),
            self.inks.states,
            self.inks.spaces
        );
        self.file.stream(&dict, data.as_bytes(), data.len() >= 200)
    }
}
