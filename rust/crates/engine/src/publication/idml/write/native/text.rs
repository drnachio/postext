use super::{
    super::conditions::Cut,
    page::{key, tag},
    *,
};
use crate::{
    Alignment, EquationInk, Error, GlyphRun, Point,
    forms::{Argument, Calculation},
    markup,
    publication::svg,
};
use serde_json::{Value, json};

pub(super) enum Area {
    Ink,
    Design(Rect),
    Paragraph(Rect),
}

impl Area {
    fn bounds(&self, lines: &[PlacedLine], vertical: bool) -> Rect {
        if let Self::Design(area) = self {
            return *area;
        }
        let mut b = lines.iter().map(|l| l.bounds).reduce(Rect::union).unwrap_or_default();
        // Keep only this group's depth (it might share a fragment with a
        // marker or a drop cap). Measure indents against the full frame.
        if let Self::Paragraph(area) = self {
            if vertical {
                b.y = area.y;
                b.height = area.height;
            } else {
                b.x = area.x;
                b.width = area.width;
            }
        }
        b
    }
}

fn alignment(align: Alignment, rtl: bool) -> &'static str {
    match align {
        Alignment::Center => "center",
        Alignment::Justify => "justify",
        Alignment::Right => "right",
        Alignment::Start if rtl => "right",
        Alignment::End if !rtl => "right",
        _ => "left",
    }
}

fn calculation(expr: &Calculation) -> Value {
    let args: Vec<_> = expr
        .arguments()
        .iter()
        .map(|arg| match arg {
            Argument::Number(n) => json!(n),
            Argument::Field(f) => json!(f),
            Argument::Call(inner) => calculation(inner),
        })
        .collect();
    json!({"op":expr.operation().name(),"args":args})
}
fn chip(value: &crate::Chip) -> Inline {
    let field = value.form_field().map(|f| {
        let mut data = json!({"name":f.name,"kind":f.kind.name(),"options":f.options,
            "required":f.required,"readonly":f.readonly,"multiline":f.multiline,"tooltip":f.tooltip});
        if let Some(fmt) = f.format {
            data["format"] = json!(fmt.name())
        }
        if let Some(calc) = &f.calculation {
            data["calc"] = calculation(calc)
        }
        data
    });
    let mut paint = json!({"dx":value.left,"width":value.width,"ascent":value.ascent,"descent":value.descent,
        "strokeWidthPx":value.border,"radius":value.radius});
    if value.background.a > 0 {
        paint["fill"] = json!(ink(value.background))
    }
    if value.stroke.a > 0 {
        paint["stroke"] = json!(ink(value.stroke))
    }
    Inline {
        kind: "chip".into(),
        width_px: value.width,
        height_px: value.ascent + value.descent,
        ascent_px: Some(value.ascent),
        paint: Some(paint),
        field,
        ..Default::default()
    }
}

impl Run {
    pub(super) fn destination(&mut self, link: Option<Target>) {
        match link {
            Some(Target::Page(page)) => self.page_link = Some(page),
            Some(Target::Url(url)) => self.href = Some(url),
            None => {}
        }
    }
}

impl Projection<'_> {
    /// A picture or a line sample is anchored in the text as artwork. A
    /// glyph stays a character.
    fn symbol(&self, value: &crate::Chip) -> Result<Option<Inline>> {
        if value.kind != crate::InlineBoxKind::Symbol {
            return Ok(None);
        }
        let (w, h) = (value.width, value.ascent + value.descent);
        let svg = if let Some(img) = &value.picture {
            let asset = crate::publication::media::Asset::read(self.view.document(), img, None)?;
            if asset.bytes.len() > self.limit {
                return Err(crate::Error::Limit("IDML image bytes"));
            }
            if asset.mime == "image/svg+xml" {
                String::from_utf8_lossy(&asset.bytes).into_owned()
            } else {
                let mut svg = format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><image width="{w}" height="{h}" preserveAspectRatio="none" href=""#
                );
                asset.append_url(&mut svg);
                svg.push_str("\"/></svg>");
                svg
            }
        } else if value.label.is_none() && value.stroke.a > 0 {
            let dash = match value.attrs.get("line").map(|s| s.trim().to_ascii_lowercase()).as_deref() {
                Some("dashed") => format!(r#" stroke-dasharray="{}""#, value.border * 3.),
                Some("dotted") => format!(r#" stroke-dasharray="0 {}" stroke-linecap="round""#, value.border * 2.),
                _ => String::new(),
            };
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><path d="M0 {y}H{w}" stroke="{}" stroke-width="{}"{dash}/></svg>"#,
                value.stroke.css_hex(),
                value.border,
                y = h / 2.
            )
        } else {
            return Ok(None);
        };
        Ok(Some(Inline {
            kind: "icon".into(),
            svg: Some(svg.into()),
            width_px: w,
            height_px: h,
            ascent_px: Some(value.ascent),
            ..Default::default()
        }))
    }

    pub(super) fn destination(&self, href: &str) -> Option<Target> {
        if let Some(key) = href.strip_prefix('#') {
            self.target(key).map(Target::Page)
        } else {
            Some(Target::Url(href.to_owned()))
        }
    }

    pub(super) fn fragment(
        &mut self,
        out: &mut Vec<Item>,
        f: &Fragment,
        clip: Option<Rect>,
        frame: Option<&str>,
    ) -> Result<()> {
        let b = self.view.block(f.block);
        let measured = self.view.paragraph_style(f.block).cloned().map(Arc::new);
        let style = measured.or_else(|| b.map(|b| self.view.styles().of(b)));
        let mut lines = f.lines.as_ref();
        while let Some(first) = lines.first() {
            let role = first.role;
            let n = lines.iter().take_while(|l| l.role == role).count();
            let (group, rest) = lines.split_at(n);
            lines = rest;
            let name = match role {
                // Ruby annotations belong on the base character ranges.
                LineRole::Annotation | LineRole::Cell(..) | LineRole::CalloutTitle | LineRole::CalloutLabel => continue,
                LineRole::Caption => "caption",
                LineRole::ResourceNote => "resourceNote",
                LineRole::Marker => "marker",
                LineRole::Body | LineRole::Initial | LineRole::Hanging | LineRole::Generated => tag(f),
            };
            let source = match role {
                LineRole::Generated => f.generated.as_deref().map(|g| &g.text),
                LineRole::Body | LineRole::Initial | LineRole::Hanging => b.map(|b| &b.text),
                _ => f.resource_text(role),
            };
            let area = if role == LineRole::Body && f.object.is_none() && f.callout.is_none() {
                Area::Paragraph(f.bounds)
            } else {
                Area::Ink
            };
            let mut t = self.framed_text(group, source, name, f.transform, style.as_ref().map(|s| s.align), area)?;
            if let Role::Heading(n) = f.role {
                t.level = Some(n.into())
            }
            if role.is_text() || matches!(role, LineRole::Generated | LineRole::Marker) {
                t.source = Some(Source { block_key: Some(key(f)) });
                t.clip = clip;
                t.frame = frame.map(str::to_string);
                if role == LineRole::Body {
                    t.paragraph_style = b.and_then(|b| style_of(b, self.passages.get(&f.block))).map(str::to_string);
                }
            }
            out.push(Item::Text(t));
        }
        Ok(())
    }

    pub(super) fn text(
        &mut self,
        lines: &[PlacedLine],
        source: Option<&markup::Text>,
        role: &str,
        transform: Transform,
        align: Option<Alignment>,
    ) -> Result<Text> {
        self.framed_text(lines, source, role, transform, align, Area::Ink)
    }

    pub(super) fn framed_text(
        &mut self,
        lines: &[PlacedLine],
        source: Option<&markup::Text>,
        role: &str,
        transform: Transform,
        align: Option<Alignment>,
        area: Area,
    ) -> Result<Text> {
        let vertical = lines.first().is_some_and(|l| l.line.writing.vertical());
        let local = area.bounds(lines, vertical);
        let (mut bbox, mut rotate) = sheet_rect(local, transform);
        let mut delta = Point::new(bbox.x - local.x, bbox.y - local.y);
        if vertical {
            // The writer uses the inline axis as x, then rotates the frame
            // about its own centre. Put the transformed sheet centre there.
            let p = bbox.center();
            let c = local.center();
            delta = Point::new(p.x - c.y, p.y + c.x);
            bbox = Rect::new(p.x - bbox.height / 2., p.y - bbox.width / 2., bbox.height, bbox.width);
            rotate += 90.;
        }
        let mut text =
            Text { bbox, role: role.into(), rotate, lines: Vec::with_capacity(lines.len()), ..Default::default() };
        for (i, p) in lines.iter().enumerate() {
            self.cancel.check()?;
            let l = &p.line;
            let x = if vertical { p.bounds.y } else { p.bounds.x } + delta.x;
            let baseline = if vertical { -p.baseline() } else { p.baseline() } + delta.y;
            // A short final line consumes only part of its available
            // span. Retain the actual inset and any local exclusion.
            let width = if matches!(area, Area::Paragraph(_)) { l.measure } else { l.writing.measure(p.bounds) };
            let mut runs = Vec::with_capacity(l.runs.len());
            for r in l.runs.iter() {
                runs.push(self.run(l, r, source, x + l.alignment)?);
            }
            // Only the two edges are needed to distinguish discarded
            // spaces from a continuous word when joining lines.
            let map = if l.plain.is_empty() { vec![] } else { vec![l.plain.start as i64, (l.plain.end - 1) as i64] };
            let hard_break = l.last && i + 1 < lines.len();
            text.lines.push(Line {
                x,
                width,
                baseline,
                text: l.text.to_string(),
                line_height: l.height,
                runs,
                map,
                // Last lines and ragged fallbacks use natural spaces.
                // IDML makes the frame allowance and paragraph decisions
                // from the alignment the engine actually applied.
                align: alignment(
                    match align {
                        Some(Alignment::Justify) if l.space_ratio.is_none() => Alignment::Start,
                        Some(a) => a,
                        None => Alignment::Start,
                    },
                    l.rtl,
                )
                .into(),
                last: l.last,
                rtl: l.rtl,
                vertical,
                hard_break,
                added_hyphen: l.hyphenated && !l.hard_hyphen,
                repeated_hyphen: l.repeated_hyphen,
            });
        }
        Ok(text)
    }
    fn target(&self, key: &str) -> Option<usize> {
        self.view.reference_location(key).map(|loc| loc.page)
    }
    fn run(&mut self, l: &crate::Line, r: &GlyphRun, source: Option<&markup::Text>, origin: f64) -> Result<Run> {
        let font = self.view.fonts().get(r.font).ok_or_else(|| Error::Export("unregistered IDML font".into()))?;
        let family = &font.descriptor().family;
        let css = |size| format!("{}{} {size}px {family}", if r.italic { "italic " } else { "" }, r.weight);
        let mut out = Run {
            text: l.run_text(r).unwrap_or_default().into(),
            x: origin + r.start,
            width: r.advance,
            font_string: css(r.size).into(),
            color: ink(r.color).into(),
            text_start: Some(r.text.start),
            bold: r.weight >= 700,
            italic: r.italic,
            rtl: r.rtl(),
            tracking: l.letter_spacing + l.tracking,
            underline: r.underline,
            strike: r.strike,
            tcy: r.combined,
            orientation: l.writing.vertical().then(|| if r.rotation == 0 { "upright" } else { "sideways" }.into()),
            ..Default::default()
        };
        let span = |i: u32| source?.spans.get(i as usize);
        if let Some(s) = r.hyperlink_span().or(r.span).and_then(span) {
            if let Some(link) = s.hyperlink() {
                out.destination(self.destination(link));
            } else if let crate::Inline::Reference(id) = &s.role {
                out.page_link = self.target(id);
            }
        }
        if let Some(s) = r.span.and_then(span) {
            match &s.role {
                crate::Inline::Ruby(text, group) => {
                    out.ruby = Some(Box::new(Ruby {
                        text: text.to_string(),
                        font_string: css(r.size * 0.5),
                        group: *group,
                        position: "over".into(),
                    }))
                }
                crate::Inline::Mark(name) if matches!(name.as_ref(), "sup" | "sub") => {
                    out.script = Some(name.to_string())
                }
                crate::Inline::Mark(name) if name.as_ref() == "smallcaps" => out.small_caps = true,
                _ => {}
            }
        }
        if let Some(value) = &r.chip {
            out.text = value.text().to_owned();
            out.inline = Some(Box::new(self.symbol(value)?.unwrap_or_else(|| chip(value))));
        } else if let Some(equation) = &r.equation {
            let ink = EquationInk { equation, run: r, transform: Transform::IDENTITY };
            let svg = svg::equation_picture(ink, &mut self.glyphs, self.limit)?;
            out.text = equation.formula.tex().into();
            out.inline = Some(Box::new(Inline {
                kind: "math".into(),
                svg: Some(svg.into()),
                width_px: equation.layout.width,
                height_px: equation.layout.height(),
                ascent_px: Some(equation.layout.ascent),
                ..Default::default()
            }))
        }
        if let (Some(plan), Some(place)) = (self.plan, &self.place) {
            let own = source.is_some_and(|text| std::ptr::eq(text, place.text));
            out.cuts = if own { plan.cuts(place, l, r) } else { vec![] };
            if !own && place.whole.is_some() {
                out.cuts.push(Cut { at: 0, mark: place.whole.clone(), variable: None });
            }
        }
        Ok(out)
    }
}
