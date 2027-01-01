//! Text-frame positioning is independent of the story order. Convert a
//! vertical line's local axes back to sheet coordinates only at the frame.
use super::{
    Writer,
    input::{Frame, Text},
    markup::{Attr, N, attr},
    story::Entry,
};
use crate::{Point, Rect};
use std::fmt::Write;

pub(super) const LABEL_SLOT: &str = "\0thread-label\0";
const CLEAR: &str = r#" FillColor="Swatch/None" StrokeColor="Swatch/None" StrokeWeight="0""#;

pub(super) fn turn(mut a: f64) -> f64 {
    a %= 360.;
    if a > 180. {
        a -= 360.
    } else if a <= -180. {
        a += 360.
    }
    if a.abs() < 1e-9 { 0. } else { a }
}
pub(super) fn sheet_rect(b: Rect) -> Rect {
    Rect::new(-b.bottom(), b.x, b.height, b.width)
}
fn aligned(t: &Text) -> Option<&'static str> {
    if t.rotate != 0.
        || matches!(t.role.as_str(), "body" | "list" | "quote" | "footnote" | "code" | "marker" | "dropCap" | "cell")
    {
        return None;
    }
    let mut alignment = None;
    for l in &t.lines {
        if l.align != "left" || l.rtl || l.vertical {
            return None;
        }
        let tol = (l.line_height * 0.25).max(2.);
        let before = l.x - t.bbox.x;
        let after = t.bbox.right() - (l.x + l.width);
        if before < -tol || after < -2. * tol {
            return None;
        }
        let own = if before <= tol {
            "left"
        } else if (before - after).abs() <= tol {
            "center"
        } else if after <= tol {
            "right"
        } else {
            return None;
        };
        if alignment.is_some_and(|s| s != own) {
            return None;
        }
        alignment = Some(own);
    }
    alignment
}
pub(super) fn scale(t: &mut Text, c: Point, s: f64) {
    let x = |x: f64| c.x + (x - c.x) * s;
    let y = |y: f64| c.y + (y - c.y) * s;
    let rect = |r: Rect| Rect::new(x(r.x), y(r.y), r.width * s, r.height * s);
    t.clip = t.clip.map(rect);
    t.bbox = rect(t.bbox);
    for l in &mut t.lines {
        l.x = x(l.x);
        l.width *= s;
        l.baseline = y(l.baseline);
        l.line_height *= s;
        for r in &mut l.runs {
            r.x = x(r.x);
            r.width *= s;
            r.tracking *= s;
            r.baseline_shift *= s;
            r.pad_start *= s;
            r.pad_end *= s;
            if let Some((prefix, rest)) = r.font_string.split_once("px") {
                let i = prefix.rfind(char::is_whitespace).map_or(0, |i| i + 1);
                if let Some(token) = prefix.get(i..)
                    && let Ok(n) = token.parse::<f64>()
                {
                    r.font_string = format!("{}{}px{rest}", &prefix[..i], n * s).into()
                }
            }
            if let Some(inline) = &mut r.inline {
                inline.width_px *= s;
                inline.height_px *= s;
                if let Some(h) = &mut inline.ascent_px {
                    *h *= s
                }
                if let Some(b) = &mut inline.paint {
                    for key in ["dx", "width", "ascent", "descent", "strokeWidthPx", "radius"] {
                        if let Some(x) = b[key].as_f64() {
                            b[key] = (x * s).into()
                        }
                    }
                }
                if let Some(field) = &mut inline.field
                    && let Some(size) = field["sizePx"].as_f64()
                {
                    field["sizePx"] = (size * s).into()
                }
            }
        }
    }
}

/// The name of the paragraph styles in a frame.
pub(super) fn style_name(f: &Frame) -> String {
    f.style_id.clone().unwrap_or_else(|| super::shapes::frame_name(&f.name).to_owned())
}

pub(super) fn prepared<'a>(t: &'a Text, frame: Option<&Frame>, turned: bool) -> Entry<'a> {
    let mut e = Entry::new(t);
    if let Some(f) = frame {
        e.frame = f.id.clone();
        e.style = Some(style_name(f));
        if let Some(s) = f.scale.filter(|s| s.is_finite() && *s > 0. && (s - 1.).abs() > 1e-9) {
            e.scale = s;
            let t = e.text.to_mut();
            scale(t, t.bbox.center(), s);
        }
        let vertical = f.writing_mode.as_deref().map_or(turned, |s| s == "vertical-rl");
        if !vertical && t.vertical() {
            for l in &mut e.text.to_mut().lines {
                l.vertical = false
            }
        }
    }
    if let Some(align) = aligned(&e.text) {
        let t = e.text.to_mut();
        for l in &mut t.lines {
            l.x = t.bbox.x;
            l.width = t.bbox.width;
            l.align = align.into()
        }
    }
    if e.text.vertical() {
        let t = e.text.to_mut();
        let c = t.bbox.center();
        let delta = Point::new(c.y - c.x, -(c.x + c.y));
        t.bbox = t.bbox.translate(delta);
        t.clip = t.clip.map(|r| r.translate(delta));
        for l in &mut t.lines {
            l.x += delta.x;
            l.baseline += delta.y;
            for r in &mut l.runs {
                r.x += delta.x
            }
        }
        t.rotate = turn(t.rotate - 90.);
    }
    e
}
#[derive(Default)]
pub(super) struct Placement<'a> {
    pub name: Option<&'a str>,
    pub rect: Option<Rect>,
    pub rotate: Option<f64>,
    pub id: Option<&'a str>,
    pub story: Option<&'a str>,
    pub prev: Option<&'a str>,
    pub next: Option<&'a str>,
    pub thread: bool,
    pub first: bool,
    pub paint: Option<&'a str>,
    pub anchor: Option<&'a str>,
    pub vertical: bool,
}

impl Writer<'_> {
    pub(super) fn frame(&mut self, entries: &[Entry<'_>], spec: Placement<'_>) -> String {
        let mut texts = entries.iter().map(|e| e.text.as_ref()).filter(|t| !t.lines.is_empty());
        let Some(first) = texts.clone().next() else {
            if spec.story.is_none() || spec.rect.is_none() {
                return String::new();
            }
            let placeholder = Text { bbox: spec.rect.unwrap_or_default(), ..Default::default() };
            return self.frame_xml(entries, &placeholder, placeholder.bbox, spec.vertical, spec);
        };
        let vertical = texts.clone().any(Text::vertical);
        let text = texts.by_ref().map(|t| t.bbox).reduce(Rect::union).unwrap_or_default();
        self.frame_xml(entries, first, text, vertical, spec)
    }
    fn frame_xml(
        &mut self,
        entries: &[Entry<'_>],
        first: &Text,
        text: Rect,
        vertical: bool,
        spec: Placement<'_>,
    ) -> String {
        let mut b = spec.rect.unwrap_or(text);
        let angle = spec.rotate.unwrap_or(first.rotate);
        let lines = entries.iter().flat_map(|e| &e.text.lines);
        // The safety margin for text must not enlarge the painted surface.
        if self.keep() && spec.paint.is_none() && angle == 0. && !first.lines.is_empty() {
            if let Some(last) = lines.clone().next_back() {
                let mut need = last.baseline + last.line_height * 0.75;
                if spec.thread {
                    need = (last.baseline + last.line_height * 0.3).max(need.min(b.bottom() + 3. / self.k))
                }
                if need > b.bottom() {
                    b.height = need - b.y
                }
            }
            if !vertical && lines.clone().all(|l| l.align == "left" && !l.rtl) {
                b.width += if spec.thread { 3. / self.k } else { 6. / self.k }
            }
        } else if spec.rect.is_none() {
            b.height += lines.clone().next().map_or(0., |l| l.line_height * 0.5)
        }
        let left = ((text.x - b.x) * self.k).max(0.);
        let right = ((b.right() - text.right()) * self.k).max(0.);
        // A hanging stop can extend past the vertical measure. InDesign
        // subtracts the ending inset before fitting even a NoBreak range.
        // Leave this extra space outside the authored measure and its insets.
        if vertical
            && spec.rect.is_none()
            && spec.paint.is_none()
            && angle == 0.
            && !first.lines.is_empty()
            && lines.clone().all(|l| l.align == "left" && !l.rtl)
        {
            b.width += lines.map(|l| l.line_height).fold(6. / self.k, f64::max);
        }
        let (matrix, mut path) = self.space.geometry(if vertical { sheet_rect(b) } else { b }, angle);
        let top = ((text.y - b.y) * self.k).max(0.);
        let offset = ((first.lines.first().map_or(text.y, |l| l.baseline) - text.y) * self.k).max(0.);
        let story_id = spec.story.map_or_else(|| self.ids.next(), str::to_owned);
        let label = if spec.story.is_none() {
            self.emit_story(&story_id, entries, self.keep() && self.halo.is_none() && self.threaded)
        } else if spec.first {
            LABEL_SLOT.into()
        } else {
            String::new()
        };
        if !label.is_empty() {
            path.insert_str("<Properties>".len(), &label)
        }
        if let Some(anchor) = spec.anchor {
            path.push_str(anchor)
        }
        let start = path.len();
        let inset = if vertical { [left, 0., right, top] } else { [top, left, 0., right] };
        write!(path, r#"<TextFramePreference TextColumnCount="1" FirstBaselineOffset="FixedHeight" MinimumFirstBaselineOffset="{}" VerticalJustification="TopAlign" AutoSizingType="Off" IgnoreWrap="false">"#, N(offset)).expect("String writer");
        // InDesign silently resets a space-separated attribute to zero.
        path.push_str(r#"<Properties><InsetSpacing type="list">"#);
        for v in inset {
            write!(path, r#"<ListItem type="unit">{}</ListItem>"#, N(v)).expect("String writer");
        }
        path.push_str("</InsetSpacing></Properties></TextFramePreference>");
        let style = if self.styles.ready && spec.anchor.is_some() && inset.iter().any(|v| *v != inset[0]) {
            self.styles.box_style(&path[start..])
        } else {
            "$ID/[None]"
        };
        let id = spec.id.map_or_else(|| self.ids.next(), str::to_owned);
        let mut out = format!(
            r#"<TextFrame Self="{id}" ParentStory="{story_id}" PreviousTextFrame="{}" NextTextFrame="{}" ContentType="TextType" ItemLayer="ulayer" ItemTransform="{matrix}" AppliedObjectStyle="ObjectStyle/{style}"{}"#,
            spec.prev.unwrap_or("n"),
            spec.next.unwrap_or("n"),
            spec.paint.unwrap_or(CLEAR)
        );
        if let Some(name) = spec.name {
            attr(&mut out, "Name", Attr(name))
        }
        out.push('>');
        out.push_str(&path);
        out.push_str("</TextFrame>");
        out
    }
}
