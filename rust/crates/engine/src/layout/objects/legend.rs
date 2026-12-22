//! Prepare authored text and styles once, including citation substitutions.
//! An upright picture can try more than one measure before placing them.
use super::{paragraph_lines, text, translated};
use crate::{
    Alignment, Color, Composer, Paragraph, ParagraphStyle, Point, Rect, Result,
    layout::Plan,
    markup::{Marks, Text},
    style::dim,
    vdt::{LineRole, Object, PlacedLine},
};
use serde_json::Value;
use std::sync::Arc;

struct Field {
    source: Arc<Text>,
    length: usize,
    style: ParagraphStyle,
    gap: f64,
}

struct Caption {
    field: Field,
    pad: f64,
    above: bool,
    background: Option<Color>,
    label: Option<(Color, Option<Alignment>)>,
}

pub(super) struct Legend {
    caption: Option<Caption>,
    note: Option<Field>,
}

/// Width and horizontal origin of the description and note. A side
/// legend runs from the top of the object instead of adding to its depth.
#[derive(Clone, Copy)]
pub(super) struct Slot {
    pub x: f64,
    pub width: f64,
    pub beside: bool,
}

impl Slot {
    pub fn full(width: f64) -> Self {
        Self { x: 0., width, beside: false }
    }
}

pub(super) struct Measured {
    caption: Option<Paragraph>,
    note: Option<Paragraph>,
    pub depth: f64,
}

impl Legend {
    pub fn new(
        plan: &Plan<'_>,
        spec: &Value,
        kind: Option<&Value>,
        key: &Arc<str>,
        style: &ParagraphStyle,
        fixed_vertical: bool,
    ) -> Result<Self> {
        let page = &plan.styles.page;
        let cs = plan.styles.caption_style(kind)?;
        let alignment = |value: &Value| match value.as_str() {
            Some("center") => Alignment::Center,
            Some("end" | "right") => Alignment::Right,
            Some("justify") => Alignment::Justify,
            _ if fixed_vertical => Alignment::Left,
            _ => Alignment::Start,
        };
        let caption = text(&spec["caption"]);
        let entry = plan.outline.resources.get(key);
        let label = entry.map_or("", |s| s.caption.as_str());
        let caption = if !caption.trim().is_empty()
            || kind.is_some_and(|k| k["captionPrefix"].as_str().is_some_and(|s| !s.is_empty()))
        {
            let settings = cs.as_ref();
            let mut c = style.overlay(settings, page)?;
            c.align = alignment(&settings["align"]);
            c.hyphenate = settings["hyphenation"] == true;
            c.text.bold_color = c.text.color;
            c.text.italic_color = c.text.color;
            let own =
                !label.is_empty() && settings["labelLine"] == "own" && entry.is_some_and(|s| !s.number.is_empty());
            let separator = if own { "\u{2028}" } else { entry.map_or("", |s| s.separator(settings)) };
            let prefix = if label.is_empty() { String::new() } else { format!("{label}{separator}") };
            let plain = crate::Parser::snippet(caption, plan.doc.config());
            #[cfg(feature = "csl")]
            let source = plan.outline.citation_pages.as_ref().and_then(|v| v.captions.get(key)).unwrap_or(&plain);
            #[cfg(not(feature = "csl"))]
            let source = &plain;
            let full = source.captioned(
                if caption.is_empty() { prefix.trim_end() } else { &prefix },
                Marks {
                    bold: settings["labelBold"] != false,
                    italic: settings["labelItalic"] == true,
                    ..Marks::default()
                },
                settings["descriptionItalic"] == true,
            );
            let label_style = (!label.is_empty()).then(|| {
                (
                    Color::read(&settings["labelColor"], c.text.color),
                    own.then(|| {
                        if settings["labelAlign"].is_string() { alignment(&settings["labelAlign"]) } else { c.align }
                    }),
                )
            });
            let painted = settings["backgroundEnabled"] == true;
            let pad = if painted { dim(&settings["padding"], page.dpi, c.text.size, 0.).max(0.) } else { 0. };
            let gap = dim(&settings["gap"], page.dpi, c.text.size, 0.);
            let field = Field { source: Arc::new(full), length: caption.encode_utf16().count(), style: c, gap };
            Some(Caption {
                field,
                pad,
                above: settings["position"] == "above",
                background: painted.then(|| Color::read(&settings["background"], Color::WHITE)),
                label: label_style,
            })
        } else {
            None
        };
        let note = text(&spec["note"]);
        let resource_note = if note.trim().is_empty() {
            None
        } else {
            let settings = &cs["note"];
            let mut c = style.overlay(settings, page)?;
            if let Some(f) = cs["fontFamily"].as_str() {
                c.text.family = f.into();
            }
            c.align = alignment(&settings["align"]);
            c.hyphenate = settings["hyphenation"] == true;
            c.text.bold_color = c.text.color;
            c.text.italic_color = c.text.color;
            #[cfg(feature = "csl")]
            let resolved = plan.outline.citation_pages.as_ref().and_then(|v| v.resource_notes.get(key));
            #[cfg(not(feature = "csl"))]
            let resolved: Option<&crate::markup::Text> = None;
            let source = resolved.cloned().unwrap_or_else(|| crate::Parser::snippet(note, plan.doc.config()));

            let gap = dim(&settings["gap"], page.dpi, c.text.size, 0.);
            Some(Field { source: Arc::new(source), length: note.encode_utf16().count(), style: c, gap })
        };
        Ok(Self { caption, note: resource_note })
    }

    pub fn measure(&self, worker: &mut Composer, width: f64) -> Result<Measured> {
        let mut depth = 0.;
        let caption = if let Some(c) = &self.caption {
            let f = &c.field;
            let p = worker.legend(&f.source, f.length, &f.style, (width - 2. * c.pad).max(1.), c.label)?;
            depth += p.depth + 2. * c.pad + f.gap;
            Some(p)
        } else {
            None
        };
        let note = if let Some(f) = &self.note {
            let p = worker.legend(&f.source, f.length, &f.style, width, None)?;
            if p.lines.is_empty() {
                None
            } else {
                depth += f.gap + p.depth;
                Some(p)
            }
        } else {
            None
        };
        Ok(Measured { caption, note, depth })
    }

    pub fn caption(&self) -> Option<Arc<Text>> {
        self.caption.as_ref().map(|c| c.field.source.clone())
    }
    pub fn note(&self) -> Option<Arc<Text>> {
        self.note.as_ref().map(|n| n.source.clone())
    }

    pub fn place(
        &self,
        measured: &Measured,
        slot: Slot,
        object: &mut Object,
        depth: &mut f64,
        lines: &mut Vec<PlacedLine>,
    ) -> Option<Arc<(Rect, Color)>> {
        let Slot { x, width, beside } = slot;
        let picture_depth = *depth;
        if beside {
            *depth = 0.;
        }
        let mut background = None;
        if let (Some(c), Some(p)) = (&self.caption, &measured.caption) {
            let height = p.depth + 2. * c.pad;
            let gap = if beside { 0. } else { c.field.gap };
            let top = if beside {
                0.
            } else if c.above {
                let by = Point::new(0., height + c.field.gap);
                *object = translated(object, by);
                for line in &mut *lines {
                    line.bounds = line.bounds.translate(by);
                }
                0.
            } else {
                *depth + gap
            };
            if let Some(color) = c.background {
                background = Some(Arc::new((Rect::new(x, top, width, height), color)));
            }
            paragraph_lines(p, x + c.pad, top + c.pad, LineRole::Caption, lines);
            // Preserve the published association of additions. A grouped
            // caption and note depth can shift later frames by one ulp.
            *depth += height + gap;
        }
        if let (Some(n), Some(p)) = (&self.note, &measured.note) {
            *depth += n.gap;
            paragraph_lines(p, x, *depth, LineRole::ResourceNote, lines);
            *depth += p.depth;
        }
        if beside {
            *depth = depth.max(picture_depth);
        }
        background
    }
}
