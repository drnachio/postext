//! Prepare authored text and styles once, including citation substitutions.
//! An upright picture can try more than one measure before placing them.
use super::{paragraph_lines, text, translated};
use crate::utf16::Utf16 as _;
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
    /// What stands between the label and the words of a bare label.
    separator: Box<str>,
}

pub(super) struct Legend {
    caption: Option<Caption>,
    note: Option<Field>,
    strip: bool,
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

/// Keep each measured band separate. A resize changes the body
/// before the caption and the note are added in reading order.
#[derive(Clone, Copy)]
pub(super) struct Depths {
    caption: f64,
    note: f64,
}
impl Depths {
    pub fn total(self, body: f64) -> f64 {
        body + self.caption + self.note
    }
}

#[derive(Clone)]
pub(super) struct Measured {
    caption: Option<Paragraph>,
    note: Option<Paragraph>,
    pub depths: Depths,
}

/// The words around each part of a table that is cut.
pub(super) struct Parts {
    /// Of a part that holds every row that is kept.
    pub whole: Measured,
    pub first: Measured,
    pub middle: Measured,
    pub last: Measured,
    /// The description of the parts after the first.
    pub continued: Option<Arc<Text>>,
    /// "Continued", under a part that goes on, and the gap above it.
    pub marker: Option<(Paragraph, f64)>,
}

enum Source<'a> {
    Resource(&'a Value, &'a Arc<str>),
    Strip(crate::BlockId, &'a str),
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
        Self::resolve(plan, Source::Resource(spec, key), kind, style, fixed_vertical)
    }

    pub fn strip(
        plan: &Plan<'_>,
        id: crate::BlockId,
        caption: &str,
        kind: Option<&Value>,
        style: &ParagraphStyle,
    ) -> Result<Self> {
        Self::resolve(plan, Source::Strip(id, caption), kind, style, false)
    }

    fn resolve(
        plan: &Plan<'_>,
        source: Source<'_>,
        kind: Option<&Value>,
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
        let (caption, note, entry) = match source {
            Source::Resource(spec, key) => {
                (text(&spec["caption"]), text(&spec["note"]), plan.outline.resources.get(key))
            }
            Source::Strip(id, raw) => (raw, "", plan.outline.strip_labels.get(&id)),
        };
        #[cfg(feature = "csl")]
        let key = match source {
            Source::Resource(_, k) => Some(k),
            Source::Strip(..) => None,
        };
        let label = entry.map_or("", |s| s.caption.as_str());
        let caption = if !caption.trim().is_empty()
            || kind.is_some_and(|k| k["captionPrefix"].as_str().is_some_and(|s| !s.is_empty()))
        {
            let settings = cs.as_ref();
            let mut c = style.overlay(settings, page)?;
            c.emphasis = crate::Emphasis::Italic;
            c.text.word_spacing = 0.;
            c.align = alignment(&settings["align"]);
            c.snippet_breaks(&plan.styles.settings["bodyText"], c.align, settings["hyphenation"] == true);
            c.text.bold_color = c.text.color;
            c.text.italic_color = c.text.color;
            let own =
                !label.is_empty() && settings["labelLine"] == "own" && entry.is_some_and(|s| !s.number.is_empty());
            let separator = if own { "\u{2028}" } else { entry.map_or("", |s| s.separator(settings)) };
            let prefix = if label.is_empty() { String::new() } else { format!("{label}{separator}") };
            let mut plain = crate::Parser::snippet(caption, plan.doc.config());
            crate::layout::symbols::attach(&mut plain, plan.doc);
            #[cfg(feature = "csl")]
            let source =
                plan.outline.citation_pages.as_ref().and_then(|v| v.captions.get(key?, caption)).unwrap_or(&plain);
            #[cfg(not(feature = "csl"))]
            let source = &plain;
            let source = plan.outline.described(source.clone(), plan.labels);
            let full = source.captioned(
                if caption.is_empty() { ended(&prefix) } else { &prefix },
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
            let field = Field { source: Arc::new(full), length: caption.utf16_len(), style: c, gap };
            Some(Caption {
                field,
                pad,
                above: settings["position"] == "above",
                background: painted.then(|| Color::read(&settings["background"], Color::WHITE)),
                label: label_style,
                separator: if caption.is_empty() { prefix[ended(&prefix).len()..].into() } else { Box::default() },
            })
        } else {
            None
        };
        let resource_note = if note.trim().is_empty() {
            None
        } else {
            let settings = &cs["note"];
            let mut c = note_style(cs.as_ref(), style, page)?;
            c.align = alignment(&settings["align"]);
            c.snippet_breaks(&plan.styles.settings["bodyText"], c.align, settings["hyphenation"] == true);
            c.text.bold_color = c.text.color;
            c.text.italic_color = c.text.color;
            #[cfg(feature = "csl")]
            let resolved = plan.outline.citation_pages.as_ref().and_then(|v| v.resource_notes.get(key?, note));
            #[cfg(not(feature = "csl"))]
            let resolved: Option<&crate::markup::Text> = None;
            let mut source = resolved.cloned().unwrap_or_else(|| crate::Parser::snippet(note, plan.doc.config()));
            crate::layout::symbols::attach(&mut source, plan.doc);
            let source = plan.outline.described(source, plan.labels);
            let gap = dim(&settings["gap"], page.dpi, c.text.size, 0.);
            Some(Field { source: Arc::new(source), length: note.utf16_len(), style: c, gap })
        };
        Ok(Self { caption, note: resource_note, strip: matches!(source, Source::Strip(..)) })
    }

    pub fn measure(&self, worker: &mut Composer, width: f64) -> Result<Measured> {
        let mut depths = Depths { caption: 0., note: 0. };
        let caption = if let Some(c) = &self.caption {
            let f = &c.field;
            let measure = (width - 2. * c.pad).max(1.);
            let p = if self.strip {
                worker.strip_legend(&f.source, f.length, &f.style, measure, c.label)?
            } else {
                worker.legend(&f.source, f.length, &f.style, measure, c.label)?
            };
            depths.caption = p.depth + 2. * c.pad + f.gap;
            Some(p)
        } else {
            None
        };
        let note = if let Some(f) = &self.note {
            let p = worker.legend(&f.source, f.length, &f.style, width, None)?;
            if p.lines.is_empty() {
                None
            } else {
                depths.note = f.gap + p.depth;
                Some(p)
            }
        } else {
            None
        };
        Ok(Measured { caption, note, depths })
    }

    /// Set the words of a table that may be cut, once for its first part and
    /// once for the others.
    pub fn parts(
        &self,
        plan: &Plan<'_>,
        worker: &mut Composer,
        whole: Measured,
        (kind, style, settings): (Option<&Value>, &ParagraphStyle, &Value),
        width: f64,
    ) -> Result<Parts> {
        let bare = |m: &Measured| Measured { note: None, depths: Depths { note: 0., ..m.depths }, ..m.clone() };
        let first = bare(&whole);
        let (marker, suffix) = crate::project::continued(&plan.styles.settings, &style.text.language);
        let suffix = settings["continuedSuffix"].as_str().unwrap_or(suffix).trim();
        let (mut last, mut continued) = (whole.clone(), None);
        if let Some(c) = self.caption.as_ref().filter(|_| !suffix.is_empty()) {
            let source = Arc::new(c.field.source.continued(&c.separator, suffix));
            let field = Field {
                source: source.clone(),
                length: c.field.length,
                style: c.field.style.clone(),
                gap: c.field.gap,
            };
            let own = Self {
                caption: Some(Caption {
                    field,
                    pad: c.pad,
                    above: c.above,
                    background: c.background,
                    label: c.label,
                    separator: Box::default(),
                }),
                note: None,
                strip: false,
            };
            let set = own.measure(worker, width)?;
            last.caption = set.caption;
            last.depths.caption = set.depths.caption;
            continued = Some(source);
        }
        let marker = settings["continuesMarker"].as_str().unwrap_or(marker).trim();
        let marker = if settings["continuesMarkerEnabled"] == false || marker.is_empty() {
            None
        } else {
            let cs = plan.styles.caption_style(kind)?;
            let page = &plan.styles.page;
            let mut c = note_style(cs.as_ref(), style, page)?;
            c.text.italic = true;
            c.writing = crate::WritingMode::default();
            c.align = Alignment::Left;
            c.hyphenate = false;
            c.optimal = false;
            let gap = dim(&cs["note"]["gap"], page.dpi, c.text.size, 0.);
            Some((worker.plain(marker, &c, width)?, gap))
        };
        Ok(Parts { middle: bare(&last), whole, first, last, continued, marker })
    }

    pub(super) fn strip_lines(&self, lines: &[PlacedLine], extent: f64) -> Arc<[crate::StripLine]> {
        let Some(c) = &self.caption else { return Arc::default() };
        let top = if c.above { 0. } else { extent + c.field.gap };
        let mut y = 0.;
        lines
            .iter()
            .map(|line| {
                let baseline = y + line.line.alphabetic_baseline() + top + c.pad;
                let mut bounds = line.bounds;
                bounds.y = y + top + c.pad;
                y += bounds.height;
                crate::StripLine { bounds, baseline }
            })
            .collect()
    }
    pub fn above(&self) -> bool {
        self.caption.as_ref().is_some_and(|c| c.above)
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
        object: Option<&mut Object>,
        depth: &mut f64,
        lines: &mut Vec<PlacedLine>,
    ) -> Option<Arc<(Rect, Color)>> {
        let Slot { x, width, beside } = slot;
        let picture_depth = *depth;
        if beside {
            *depth = 0.;
        }
        let mut background = None;
        // The outer lines of a table reach half their width beyond it, and
        // the band of its caption reaches as far.
        let over = match &object {
            Some(Object::Table(t)) => t.stroke_width / 2.,
            _ => 0.,
        };
        if let (Some(c), Some(p)) = (&self.caption, &measured.caption) {
            let height = p.depth + 2. * c.pad;
            let gap = if beside { 0. } else { c.field.gap };
            let top = if beside {
                0.
            } else if c.above {
                let by = Point::new(0., height + c.field.gap);
                if let Some(object) = object {
                    *object = translated(object, by);
                }
                for line in &mut *lines {
                    line.bounds = line.bounds.translate(by);
                }
                0.
            } else {
                *depth + gap
            };
            if let Some(color) = c.background {
                background = Some(Arc::new((Rect::new(x - over, top, width + 2. * over, height), color)));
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

/// A label with nothing after it. An ideographic space is a sign of its own
/// and stays.
fn ended(prefix: &str) -> &str {
    prefix.trim_end_matches(' ')
}

pub(crate) fn note_style(cs: &Value, style: &ParagraphStyle, page: &crate::PageStyle) -> Result<ParagraphStyle> {
    let mut c = style.overlay(&cs["note"], page)?;
    c.emphasis = crate::Emphasis::Italic;
    c.text.word_spacing = 0.;
    if let Some(f) = cs["fontFamily"].as_str() {
        c.text.set_family(f);
    }
    Ok(c)
}
