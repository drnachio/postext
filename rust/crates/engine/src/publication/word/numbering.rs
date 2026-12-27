//! List marker geometry in twips. Word only needs the measured space
//! for the marker, the hanging indent and the alignment of the number.
use super::{
    Result, Writer, Xml,
    furniture::hex,
    styles::{fonts, size},
    twips,
};
use crate::{BlockKind, Color, markup::ListKind, style::pixels};
use serde_json::Value;
use std::fmt::Write;

pub(super) fn number_format(f: &str) -> (&'static str, f64) {
    match f {
        "lower-roman" => ("lowerRoman", 1.3),
        "upper-roman" => ("upperRoman", 1.6),
        "lower-alpha" => ("lowerLetter", 0.6),
        "upper-alpha" => ("upperLetter", 0.7),
        _ => ("decimal", 1.1),
    }
}
/// What a level of a list prints before its items.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Marker {
    Bullet,
    Ordered,
    /// An open task, or one that is done.
    Task(bool),
}

/// What the lists that look the same share.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Kind {
    pub(super) levels: [Marker; 9],
    /// The design of the box that it is in.
    pub(super) region: Option<usize>,
    /// The chapter style it is written in, from one.
    pub(super) dress: usize,
    /// The colour of its numbers on the ground of a page.
    pub(super) ink: Option<Color>,
}

/// A list of the document.
#[derive(Clone, Copy)]
pub(super) struct List {
    pub(super) kind: Kind,
    pub(super) start: usize,
}

/// The list that the items go on in.
#[derive(Clone, Copy)]
pub(super) struct Run {
    /// Its place among those of the document, from one.
    pub(super) list: usize,
    /// The same with its boxes ticked.
    pub(super) done: Option<usize>,
    pub(super) first: Marker,
}

impl Marker {
    pub(super) fn of(kind: &ListKind) -> Self {
        match kind {
            ListKind::Ordered => Self::Ordered,
            ListKind::Bullet => Self::Bullet,
            ListKind::Task(_) => Self::Task(false),
        }
    }

    /// The levels of the list that begins with some items, each as its first
    /// item is. Another kind of item at the first level begins another list.
    pub(super) fn levels<'a>(items: impl Iterator<Item = &'a BlockKind>) -> [Self; 9] {
        let mut known = [None; 9];
        for kind in items {
            let BlockKind::ListItem(kind, level, _) = kind else { break };
            let (at, own) = (usize::from(level.saturating_sub(1)).min(8), Self::of(kind));
            if at == 0 && known[0].is_some_and(|first| first != own) {
                break;
            }
            known[at].get_or_insert(own);
        }
        let mut last = Self::Bullet;
        known.map(|own| {
            last = own.unwrap_or(last);
            last
        })
    }
}

/// The boxes of a list of tasks, in the shapes that Arial has.
fn boxed(c: char) -> char {
    match c {
        '\u{2610}' => '\u{25a1}',
        '\u{2611}' | '\u{2612}' => '\u{25a0}',
        c => c,
    }
}

impl Writer<'_> {
    /// The list of an item: that of the items before it, or a new one, and
    /// whether it opens it.
    pub(super) fn list_of(
        &mut self,
        last: Option<Run>,
        (kind, level, start): (&ListKind, u8, usize),
        region: Option<usize>,
        levels: impl FnOnce() -> [Marker; 9],
    ) -> (Run, usize, bool) {
        let own = Marker::of(kind);
        let mut run = last.filter(|run| level > 1 || run.first == own);
        let first = run.is_none();
        let mut run = run.take().unwrap_or_else(|| {
            let levels = levels();
            let kind = Kind { levels, region, dress: self.dress, ink: None };
            self.list_starts.push(List { kind, start });
            Run { list: self.list_starts.len(), done: None, first: levels[0] }
        });
        if !matches!(kind, ListKind::Task(true)) {
            return (run, run.list, first);
        }
        let done = run.done.unwrap_or_else(|| {
            let mut kind = self.list_starts[run.list - 1].kind;
            kind.levels = kind.levels.map(|m| if m == Marker::Task(false) { Marker::Task(true) } else { m });
            self.list_starts.push(List { kind, start: 1 });
            self.list_starts.len()
        });
        run.done = Some(done);
        (run, done, first)
    }

    /// Sets the numbers of the lists of the text in the ink of their page.
    pub(super) fn ink_lists(&mut self, from: usize, ink: Color) {
        for list in self.list_starts[from..].iter_mut().filter(|l| l.kind.region.is_none()) {
            list.kind.ink = Some(ink);
        }
    }

    /// The lists of the file: their kinds, then the lists.
    pub(super) fn numbering(&mut self) -> Result<String> {
        let mut s = String::new();
        let mut kinds: Vec<Kind> = vec![];
        let mut lists = String::new();
        for i in 0..self.list_starts.len() {
            let List { kind, start } = self.list_starts[i];
            let id = match kinds.iter().position(|&k| k == kind) {
                Some(id) => id,
                None => {
                    self.wear(kind.dress);
                    self.kind(&mut s, &kind, kinds.len())?;
                    kinds.push(kind);
                    kinds.len() - 1
                }
            };
            write!(lists, r#"<w:num w:numId="{}"><w:abstractNumId w:val="{id}"/>"#, i + 1)?;
            for (level, _) in kind.levels.iter().enumerate().filter(|(_, m)| **m == Marker::Ordered) {
                let n = if level == 0 { start } else { 1 };
                write!(lists, r#"<w:lvlOverride w:ilvl="{level}"><w:startOverride w:val="{n}"/></w:lvlOverride>"#)?;
            }
            lists.push_str("</w:num>");
        }
        self.wear(0);
        s.push_str(&lists);
        Ok(s)
    }

    /// Writes the definition of a kind of list.
    fn kind(&self, s: &mut String, kind: &Kind, abstract_id: usize) -> Result<()> {
        let dpi = self.styles.page.dpi;
        let plain = self.plain;
        let tw = |px| twips(px, dpi);
        {
            let local = kind.region.map(|k| self.callouts.regions[k].as_ref());
            let em = if plain {
                11. * dpi / 72.
            } else {
                local.map_or(self.styles.body.text.size, |d| d.paragraph.text.size)
            };
            // A number taller than its line would open it.
            let line = local.map_or(self.styles.body.text.leading, |d| d.paragraph.text.leading);
            write!(
                s,
                r#"<w:abstractNum w:abstractNumId="{abstract_id}"><w:multiLevelType w:val="hybridMultilevel"/>"#
            )?;
            let mut left = 0;
            for level in 0..9 {
                let mark = kind.levels[level];
                let ordered = mark == Marker::Ordered;
                let settings = crate::style::ListSettings::new(&self.styles, ordered, local.map(|d| &d.lists));
                let config = settings.base;
                if level == 0 {
                    left = if plain {
                        tw(em)
                    } else {
                        tw(pixels(settings.dimension("indent"), dpi, em).unwrap_or_default())
                    };
                }
                let gap = if plain {
                    tw(em * 0.5)
                } else {
                    tw(pixels(settings.dimension("gap"), dpi, em).unwrap_or(em * 0.5))
                };
                let right = ordered && !plain && config["numberAlign"] != "start";
                let jc = if right { "right" } else { "left" };
                let chosen = if local.is_some() {
                    settings.level(level)
                } else {
                    config["levels"]
                        .as_array()
                        .and_then(|a| a.iter().find(|l| l["level"] == level + 1))
                        .unwrap_or(&Value::Null)
                };
                let marker_style = local.map(|d| settings.face(chosen, &d.paragraph, &self.styles)).transpose()?;
                let text = marker_style.as_ref().map(|p| &p.text);
                let pick = |key: &str| chosen.get(key).unwrap_or(&config[key]);
                let font = chosen
                    .get("fontSize")
                    .unwrap_or(&config[if ordered { "numberFontSize" } else { "bulletFontSize" }]);
                let px = if plain { em } else { text.map_or_else(|| pixels(font, dpi, em).unwrap_or(em), |t| t.size) };
                let (fmt, label, marker) = if ordered {
                    let (fmt, width) =
                        number_format(if plain { "arabic" } else { pick("numberFormat").as_str().unwrap_or_default() });
                    let prefix = if plain { "" } else { pick("prefix").as_str().unwrap_or_default() };
                    let sep = if plain { "." } else { pick("separator").as_str().unwrap_or(".") };
                    let text = format!("{}%{}{}", prefix.replace('%', ""), level + 1, sep.replace('%', ""));
                    (fmt, text, tw(px * (width + 0.3)))
                } else {
                    let label = if let Marker::Task(done) = mark {
                        let (key, own) = if done { ("taskCheckedChar", "☑") } else { ("taskCheckboxChar", "☐") };
                        config[key].as_str().filter(|s| !s.is_empty()).unwrap_or(own)
                    } else if plain {
                        if !chosen.is_null() && level % 2 == 1 { "–" } else { "•" }
                    } else {
                        if local.is_some() {
                            settings.bullet(chosen)
                        } else {
                            pick("bulletChar").as_str().unwrap_or("•")
                        }
                    };
                    let label: String =
                        if matches!(mark, Marker::Task(_)) { label.chars().map(boxed).collect() } else { label.into() };
                    (
                        if label.is_empty() { "none" } else { "bullet" },
                        label.clone(),
                        tw(px * 0.6 * label.chars().count() as f64),
                    )
                };
                if !plain && let Ok(v) = pixels(&chosen["indent"], dpi, em) {
                    left = tw(v);
                }
                left += marker + gap;
                let hanging = if right { gap } else { marker + gap };
                let mut run = String::new();
                let face = if let Some(t) = text {
                    self.fonts.select(&t.family, t.weight, t.italic)
                } else {
                    self.fonts.select(
                        pick("fontFamily").as_str().unwrap_or(&self.styles.body.text.family),
                        pick("fontWeight").as_u64().unwrap_or(400).min(1000) as u16,
                        pick("italic") == true,
                    )
                };
                // Every system has the boxes of Arial.
                let task = matches!(mark, Marker::Task(_));
                if task {
                    run.push_str(&fonts("Arial"));
                } else if !plain {
                    run.push_str(&fonts(face.name));
                }
                if !plain && !task && face.bold {
                    run.push_str("<w:b/><w:bCs/>");
                } else {
                    run.push_str(r#"<w:b w:val="0"/><w:bCs w:val="0"/>"#);
                }
                if !plain && !task && face.italic {
                    run.push_str("<w:i/><w:iCs/>");
                } else {
                    run.push_str(r#"<w:i w:val="0"/><w:iCs w:val="0"/>"#);
                }
                if !plain {
                    if let Some(c) = kind.ink.or(text.map(|t| t.color)) {
                        write!(run, r#"<w:color w:val="{:02X}{:02X}{:02X}"/>"#, c.r, c.g, c.b)?;
                    } else {
                        write!(run, r#"<w:color w:val="{}"/>"#, hex(pick("color")))?;
                    }
                }
                let cap = if ordered && !plain { (tw(line) as f64 / 10.).round() as i64 } else { i64::MAX };
                run.push_str(&size(((px * 144. / dpi).round() as i64).min(cap.max(2))));
                let suff = if gap == 0 || fmt == "none" { r#"<w:suff w:val="nothing"/>"# } else { "" };
                write!(
                    s,
                    r#"<w:lvl w:ilvl="{level}"><w:start w:val="1"/><w:numFmt w:val="{fmt}"/>{suff}<w:lvlText w:val="{}"/><w:lvlJc w:val="{jc}"/><w:pPr><w:ind w:left="{left}" w:hanging="{hanging}"/></w:pPr><w:rPr>{run}</w:rPr></w:lvl>"#,
                    Xml(&label)
                )?;
            }
            s.push_str("</w:abstractNum>");
        }
        Ok(())
    }
}
