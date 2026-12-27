//! The lines of a text, with a run for each segment at the place where it
//! is painted.
use super::{
    super::{
        fonts,
        input::{Inline, Line, Ruby, Rule, Run},
    },
    Map as _, Scene, source,
};
use crate::{tree::value::Value, utf16::Utf16 as _};
use serde_json::json;
use std::sync::Arc;

/// The faces and the colours that the segments of a line take.
#[derive(Clone, Copy, Default)]
pub(super) struct Look<'a> {
    pub faces: [Option<&'a str>; 4],
    pub color: &'a str,
    pub bold: Option<&'a str>,
    pub italic: Option<&'a str>,
    pub reference: Option<&'a str>,
    pub label: Option<&'a str>,
}

impl<'a> Look<'a> {
    pub fn faces(v: &'a Value, keys: [&str; 4]) -> [Option<&'a str>; 4] {
        keys.map(|k| v[k].as_str())
    }
    pub fn of(block: &'a Value) -> Self {
        Self {
            faces: Self::faces(block, ["fontString", "boldFontString", "italicFontString", "boldItalicFontString"]),
            color: block.text("color"),
            bold: block["boldColor"].as_str(),
            italic: block["italicColor"].as_str(),
            reference: block["refColor"].as_str(),
            label: None,
        }
    }
    fn face(&self, bold: bool, italic: bool) -> &'a str {
        let [plain, b, i, both] = self.faces;
        let own = [both.filter(|_| bold && italic), b.filter(|_| bold), i.filter(|_| italic)];
        own.into_iter().flatten().next().or(plain).unwrap_or_default()
    }
    fn ink<'b>(&'b self, seg: &'b Value) -> &'b str {
        let refers = !seg["refResourceId"].is_null() || seg.yes("refAnchor");
        let own = [
            seg["mathRender"]["color"].as_str(),
            seg["color"].as_str(),
            self.reference.filter(|_| refers),
            self.label.filter(|_| seg.yes("captionLabel")),
            self.bold.filter(|_| seg.yes("bold")),
            self.italic.filter(|_| seg.yes("italic")),
        ];
        own.into_iter().flatten().next().unwrap_or(self.color)
    }
}

/// How a line is set: where it starts, the width of its spaces if they
/// share its room, and the span that it fills.
struct Setting {
    start: f64,
    align: &'static str,
    space: Option<f64>,
    x: f64,
    width: f64,
}

/// The space after the last letter, which is no part of what it aligns.
fn trailing(line: &Value, tracking: f64) -> f64 {
    let parts = line.list("segments");
    let Some(last) = parts.iter().rev().find(|s| !s.yes("hangs")).or(parts.first()) else {
        let ends = line.text("text").ends_with(|c: char| !c.is_whitespace());
        return if ends { tracking } else { 0. };
    };
    if last["kind"] == "text" && !last.text("text").is_empty() { tracking + last.num("tracking") } else { 0. }
}

fn setting(line: &Value, block: &Value, composed: bool, tracking: f64) -> Setting {
    let area = &block["bbox"];
    let own = &line["measure"];
    let (x, width) = if own.is_object() {
        (own.num("x"), own.num("width"))
    } else {
        let x = line["bbox"].num("x");
        (x, area.num("width") - (x - area.num("x")))
    };
    let asked = block.text("textAlign");
    let align = match asked {
        _ if own.is_null() || own.yes("wrap") => asked,
        "right" => "left",
        "center" => "center",
        _ => "right",
    };
    let parts = line.list("segments");
    let hung = |s: &&Value| composed && s.yes("hangs");
    let content: f64 = parts.iter().filter(|s| !hung(s)).map(|s| s.num("width")).sum();
    if asked == "justify" && !parts.is_empty() {
        let stretches = |s: &&Value| s["kind"] == "space" && !(composed && s.yes("autospace"));
        let spaces = parts.iter().filter(|s| !hung(s)).filter(stretches);
        let (count, natural) = spaces.fold((0, 0.), |(n, w), s| (n + 1, w + s.num("width")));
        let loose = !line.yes("isLastLine") && !line.yes("ragged");
        if count > 0 && !line.yes("tabbed") && (loose || content > width) {
            let space = (width - (content - natural)) / f64::from(count);
            return Setting { start: x, align: "justify", space: Some(space), x, width };
        }
    }
    let align = match align {
        "center" => "center",
        "right" => "right",
        _ => "left",
    };
    let used = if parts.is_empty() { line["bbox"].num("width") } else { content };
    let slack = (width - (used - trailing(line, tracking))).max(0.);
    let start = x + match align {
        "center" => slack / 2.,
        "right" => slack,
        _ => 0.,
    };
    Setting { start, align, space: None, x, width }
}

/// A space between two words of one line under them or through them.
fn marked(parts: &[Value], i: usize, key: &str) -> bool {
    let own = &parts[i][key];
    if own.is_object() && own["from"].is_null() {
        return true;
    }
    if parts[i]["kind"] != "space" || i == 0 {
        return false;
    }
    let (before, after) = (&parts[i - 1][key], parts.get(i + 1).map_or(&Value::Null, |s| &s[key]));
    before.is_object()
        && after.is_object()
        && before["id"] == after["id"]
        && before["to"].as_f64().is_none_or(|n| n >= source::shown(&parts[i - 1]).utf16_len() as f64)
        && after["from"].as_f64().is_none_or(|n| n == 0.)
}

/// The box of a label, from where its first run starts.
fn frame(chip: &Value, inset: f64) -> serde_json::Value {
    let mut out = json!({"dx":inset + chip.num("marginLeft"),"width":chip.num("boxWidth"),
        "ascent":chip.num("ascent"),"descent":chip.num("descent")});
    if let Some(color) = chip["background"].as_str() {
        out["fill"] = color.into();
    }
    if let Some(color) = chip["borderColor"].as_str().filter(|_| chip.num("borderWidth") > 0.) {
        out["stroke"] = color.into();
        out["strokeWidthPx"] = chip.num("borderWidth").into();
    }
    if chip.num("borderRadius") > 0. {
        out["radius"] = chip.num("borderRadius").into();
    }
    if let Some(kind) = chip["underline"].as_str() {
        out["underline"] = kind.into();
    }
    out
}

/// The runs of a label, each in its own face. The first has its box and the
/// room before its words, the last the room after them.
pub(super) fn label(out: &mut Vec<Run>, run: Run, chip: &Value, inset: f64, ink: impl Fn(&Value) -> Option<Arc<str>>) {
    let named = Some(Box::new(json!({"kind":"chip","id":chip.text("styleId")})));
    let inline = Inline {
        kind: "chip".into(),
        width_px: run.width,
        height_px: chip.num("ascent") + chip.num("descent"),
        ascent_px: Some(chip.num("ascent")),
        paint: Some(frame(chip, inset)),
        field: chip.get("field").filter(|f| f.is_object()).map(Into::into),
        ..Default::default()
    };
    let own: Option<Arc<str>> = chip["color"].as_str().map(Into::into);
    let parts: Vec<_> = chip.list("runs").iter().filter(|r| !r.text("text").is_empty()).collect();
    if parts.is_empty() || parts.iter().map(|r| r.text("text")).collect::<String>() != run.text {
        let color = own.unwrap_or_else(|| run.color.clone());
        out.push(Run { color, inline: Some(Box::new(inline)), named_style: named, ..run });
        return;
    }
    let lead = inset + chip.num("marginLeft") + chip.num("borderWidth") + chip.num("paddingX");
    let mut inline = Some(Box::new(inline));
    let (mut x, mut start) = (run.x, run.text_start.unwrap_or(0));
    for (i, r) in parts.iter().enumerate() {
        let before = if i == 0 { lead } else { 0. };
        let last = i + 1 == parts.len();
        let width = if last { run.x + run.width - x } else { r.num("width") + before };
        let after = width - r.num("width") - before;
        out.push(Run {
            text: r.text("text").into(),
            x,
            width,
            font_string: r.text("fontString").into(),
            color: own.clone().or_else(|| ink(r)).unwrap_or_else(|| run.color.clone()),
            text_start: Some(start),
            named_style: named.clone(),
            baseline_shift: -r.num("baselineShift"),
            rtl: run.rtl || r.yes("rtl"),
            inline: inline.take(),
            pad_start: before.max(0.),
            pad_end: if last { after.max(0.) } else { 0. },
            ..run.clone()
        });
        x += width;
        start += r.text("text").utf16_len();
    }
}

impl Scene<'_> {
    /// The East Asian setting of a segment.
    fn annotate(run: &mut Run, seg: &Value) {
        if let Some(r) = seg.get("ruby").filter(|r| r.is_object()) {
            run.ruby = Some(Box::new(Ruby {
                text: r.text("text").into(),
                font_string: r.text("fontString").into(),
                position: r.text("position").into(),
                group: r.yes("group"),
            }));
        }
        run.tcy = seg.yes("tcy");
        run.orientation = seg["orientation"].as_str().map(Into::into);
        let whole = |key: &str| seg.get(key).filter(|v| v.is_object()).map(|v| Box::new(v.into()));
        (run.warichu, run.kunten) = (whole("warichu"), whole("kunten"));
    }

    /// The runs of a line, and the rules that lead across it.
    fn runs(
        &mut self,
        line: &Value,
        set: &Setting,
        composed: bool,
        look: &Look<'_>,
        tracking: f64,
    ) -> (Vec<Run>, Vec<Rule>) {
        let parts = line.list("segments");
        let even = |s: &Value| s["kind"] == "space" && !(composed && s.yes("autospace"));
        let advance = |s: &Value| set.space.filter(|_| even(s)).unwrap_or_else(|| s.num("width"));
        let mut places = vec![0.; parts.len()];
        let mut x = set.start;
        let order: Vec<usize> = line.list("order").iter().filter_map(|n| Some(n.as_u64()? as usize)).collect();
        let order = if order.len() == parts.len() { order } else { (0..parts.len()).collect() };
        for i in order.into_iter().filter(|i| *i < parts.len()) {
            places[i] = x;
            x += advance(&parts[i]);
        }
        let (mut runs, mut rules) = (Vec::with_capacity(parts.len()), vec![]);
        let mut start = 0;
        for (i, seg) in parts.iter().enumerate() {
            let text = source::shown(seg);
            let space = seg["kind"] == "space";
            let face = seg["fontString"].as_str().unwrap_or_else(|| look.face(seg.yes("bold"), seg.yes("italic")));
            let units = text.utf16_len();
            let mut run = Run {
                x: places[i],
                width: advance(seg),
                font_string: face.into(),
                color: look.ink(seg).into(),
                text_start: Some(start),
                bold: seg.yes("bold"),
                italic: seg.yes("italic"),
                small_caps: face.split_whitespace().any(|w| w == "small-caps"),
                tracking: if space { 0. } else { tracking + seg.num("tracking") },
                script: seg["script"].as_str().map(Into::into),
                baseline_shift: -seg.num("baselineShift"),
                strike: marked(parts, i, "strike"),
                underline: marked(parts, i, "underline"),
                rtl: seg.yes("rtl"),
                leader: !seg["leader"].is_null(),
                text,
                ..Default::default()
            };
            start += units;
            self.lead(&mut run, seg);
            if let Some(id) = seg["charStyle"]["style"].as_str() {
                run.named_style = Some(Box::new(json!({"kind":"span","id":id})));
            }
            Self::annotate(&mut run, seg);
            if seg["leader"] == "rule" {
                let size = fonts::parse(&run.font_string).3;
                rules.push(Rule { x1: run.x, x2: run.x + run.width, width_px: size, ..Default::default() });
            }
            if seg["chip"].is_object() && !matches!(seg.text("kind"), "math" | "score" | "swatch") {
                let ink = |r: &Value| {
                    let own = look.bold.filter(|_| r.yes("bold")).or(look.italic.filter(|_| r.yes("italic")));
                    Some(own.unwrap_or(look.color).into())
                };
                label(&mut runs, run, &seg["chip"], 0., ink);
                continue;
            }
            self.drawn(&mut run, seg, look);
            runs.push(run);
        }
        (runs, rules)
    }

    /// Where a segment leads. A mention of a figure or of a title goes to
    /// its page.
    fn lead(&self, run: &mut Run, seg: &Value) {
        if let Some(link) = seg["href"].as_str() {
            match link.strip_prefix('#') {
                Some(key) => run.page_link = self.page_of(key),
                None => run.href = Some(link.into()),
            }
        } else if let Some(page) = seg["pageLink"].as_u64().or_else(|| seg["refPageIndex"].as_u64()) {
            run.page_link = Some(page as usize);
        } else if let Some(id) = seg["refResourceId"].as_str() {
            run.page_link = self.page_of(id);
        }
    }

    /// A line of a paragraph. `ink` is that of its block.
    pub fn body_line(&mut self, line: &Value, block: &Value, vertical: bool, mirrored: bool) -> (Line, Vec<Rule>) {
        let tracking = block.num("letterSpacing") + line.num("letterSpacing");
        let composed = line.yes("cjkComposed") || vertical;
        let set = setting(line, block, composed, tracking);
        let look = Look::of(block);
        let map = source::line(block, line);
        let (mut out, rules) = self.finish(line, &look, &set, composed, tracking, map);
        out.rtl = block["direction"] == "rtl" || mirrored && block["direction"] != "ltr";
        out.vertical = vertical;
        (out, rules)
    }

    /// A line of a caption, of a note or of a cell, from the start of its own box.
    pub fn plain_line(&mut self, line: &Value, look: &Look<'_>, vertical: bool) -> Line {
        let (x, width) = (line["bbox"].num("x"), line["bbox"].num("width"));
        let set = Setting { start: x, align: "left", space: None, x, width };
        let composed = line.yes("cjkComposed") || vertical;
        let mut out = self.finish(line, look, &set, composed, line.num("letterSpacing"), vec![]).0;
        out.vertical = vertical;
        out
    }

    fn finish(
        &mut self,
        line: &Value,
        look: &Look<'_>,
        set: &Setting,
        composed: bool,
        tracking: f64,
        map: Vec<i64>,
    ) -> (Line, Vec<Rule>) {
        let parts = line.list("segments");
        let text: String =
            if parts.is_empty() { line.text("text").into() } else { parts.iter().map(source::shown).collect() };
        let (mut runs, rules) = self.runs(line, set, composed, look, tracking);
        if runs.is_empty() && !text.is_empty() {
            runs.push(Run {
                text: text.clone(),
                x: set.start,
                width: line["bbox"].num("width"),
                font_string: look.face(false, false).into(),
                color: look.color.into(),
                text_start: Some(0),
                tracking,
                ..Default::default()
            });
        }
        let out = Line {
            text,
            x: set.x,
            width: set.width,
            baseline: line.num("baseline"),
            line_height: line["bbox"].num("height"),
            align: set.align.into(),
            runs,
            map,
            last: line.yes("isLastLine"),
            hard_break: line.yes("hardBreak"),
            added_hyphen: line.yes("hyphenated") && !line.yes("hardHyphen"),
            repeated_hyphen: line.yes("repeatedHyphen"),
            ..Default::default()
        };
        (out, rules)
    }
}
