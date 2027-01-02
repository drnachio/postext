//! The words of a figure on its picture. A label takes no room, so all of
//! them are set once the page is made and the picture has its last size.
use super::{
    Plan,
    design::connector::{Stroke, dashes, line},
    objects::paragraph_lines,
};
use crate::utf16::Utf16 as _;
use crate::{
    Alignment, BlockId, Color, Composer, Emphasis, Paragraph, ParagraphStyle, Point, Rect, Result, Transform,
    WritingMode,
    markup::{FigureLabel, LabelSite, Text},
    paint::{Shape, faded},
    paragraph::{
        InlineBoxKind,
        baseline::{Baseline, OPEN},
    },
    style::{array, dim},
    vdt::{
        BoxPaint, Image, LineRole, Object, Page, PictureLabel, PictureLabels, PlacedLine, UndrawnLabel,
        label::{LeaderLine, describe},
    },
};
use serde_json::Value;
use std::sync::Arc;

/// Pitch of the lines in ems, unless a paragraph style gives another.
const PITCH: f64 = 1.15;
/// Room between bare words and their leader, in ems.
const CLEARANCE: f64 = 0.25;
/// Least depth to which a label must enter the fold to be moved.
const TOUCH: f64 = 0.5;

const START: f64 = 0.;
const MIDDLE: f64 = 0.5;
const END: f64 = 1.;

/// A label style as it applies to one label.
struct Look<'a> {
    settings: &'a Value,
    style: ParagraphStyle,
    /// Line pitch and tracking in ems.
    pitch: f64,
    tracking: f64,
    least: f64,
}

/// The free width, the least scale and the direction of the lines.
struct Room {
    width: Option<f64>,
    vertical: bool,
    rtl: bool,
}

struct Set {
    paragraph: Paragraph,
    widest: f64,
    cut: bool,
}

fn share(v: &Value) -> Option<f64> {
    Some(match v.as_str()? {
        "start" | "top" => START,
        "center" | "middle" => MIDDLE,
        "end" | "bottom" => END,
        _ => return None,
    })
}

fn point(v: &Value) -> Option<Point> {
    let (x, y) = v["x"].as_f64().zip(v["y"].as_f64())?;
    Some(Point::new(x, y))
}

impl<'a> Look<'a> {
    fn new(plan: &Plan<'_>, styles: &'a [Value], id: Option<&str>, around: Option<&str>) -> Result<Self> {
        let main = plan.main;
        let dpi = main.page.dpi;
        let settings = id.and_then(|id| styles.iter().find(|s| s["id"] == id)).unwrap_or(&Value::Null);
        let borrowed = settings["paragraphStyle"].as_str().and_then(|id| main.named.get(id));
        // The words of a figure start from those of the box that holds it.
        let own = around.and_then(|id| array(&main.settings["calloutStyles"]).iter().find(|s| s["id"] == id));
        let style = own.filter(|s| s["body"].is_object());
        let mut style = style.map_or_else(|| Ok(main.body.as_ref().clone()), |s| main.callout_body(&s["body"]))?;
        let mut pitch = PITCH;
        if let Some(p) = borrowed {
            style.text = p.text.clone();
            style.uppercase = p.uppercase;
            style.small_caps = p.small_caps;
            pitch = (p.text.leading / p.text.size).max(0.8);
        }
        let own = settings["fontWeight"].as_u64().unwrap_or(0) as u16;
        let t = &mut style.text;
        t.tracking = 0.;
        t.word_spacing = 0.;
        if let Some(family) = settings["fontFamily"].as_str() {
            t.set_family(family);
        }
        t.size = dim(&settings["fontSize"], dpi, t.size, t.size).max(0.01);
        t.weight = crate::style::weight(&settings["fontWeight"], t.weight);
        t.bold_weight = t.bold_weight.max(own);
        if let Some(slant) = settings["fontStyle"].as_str() {
            t.italic = slant == "italic";
        }
        t.color = Color::read(&settings["color"], t.color);
        (t.bold_color, t.italic_color) = (t.color, t.color);
        if let Some(case) = settings["textTransform"].as_str() {
            style.uppercase = case == "uppercase";
        }
        style.emphasis = Emphasis::Italic;
        style.align = crate::Alignment::Left;
        style.hyphenate = false;
        style.optimal = false;
        (style.first_indent, style.indent, style.inset, style.end_inset) = (0., 0., 0., None);
        style.runt.0 = 0.;
        style.tabs = None;
        style.strike = false;
        (style.fill, style.tighten) = (None, None);
        // A word that is too wide at the least size is divided with a hyphen.
        style.rows = Some(crate::style::Rows::Free);
        let tracking = settings["letterSpacing"].as_f64().unwrap_or(0.);
        let least = if settings.is_null() { 0.85 } else { settings["minScale"].as_f64().unwrap_or(0.85) };
        Ok(Self { settings, style, pitch, tracking, least: least.clamp(0.1, 1.) })
    }

    fn color(&self, key: &str) -> Color {
        let fallback = if key == "border" { Color::BLACK } else { Color::WHITE };
        Color::read(&self.settings[key]["color"], fallback)
    }

    fn at(&self, scale: f64) -> ParagraphStyle {
        let mut style = self.style.clone();
        style.text.size *= scale;
        style.text.leading = style.text.size * self.pitch;
        style.text.tracking = style.text.size * self.tracking;
        style
    }

    fn set(&self, worker: &mut Composer, text: &Text, length: usize, room: &Room, scale: f64) -> Result<Set> {
        let mut style = self.at(scale);
        style.rtl = room.rtl;
        style.writing = if room.vertical { WritingMode::VerticalRl } else { WritingMode::Horizontal };
        let width = room.width.unwrap_or(OPEN);
        let paragraph = worker.again(text, length, &style, &crate::Measures::uniform(&width))?;
        let widest = paragraph.lines.iter().map(|l| l.natural).fold(0., f64::max);
        let cut = room.width.is_some_and(|width| {
            widest > width + 0.01
                || paragraph.lines.iter().any(|l| l.word_divided.is_some() || l.hyphenated && !l.hard_hyphen)
        });
        Ok(Set { paragraph, widest, cut })
    }

    /// The largest size at which the words fit, down to the least one.
    fn fit(&self, worker: &mut Composer, text: &Text, length: usize, room: &Room) -> Result<(Set, f64)> {
        let mut scale = 1.;
        let mut set = self.set(worker, text, length, room, scale)?;
        let Some(width) = room.width.filter(|_| set.cut) else { return Ok((set, scale)) };
        // The widest word gives the first guess.
        let mut word = 0f64;
        let free = Room { width: None, ..*room };
        for piece in pieces(&text.value) {
            let line = self.set(worker, &Text::plain(piece, 0), piece.utf16_len(), &free, 1.)?;
            word = word.max(line.widest);
        }
        if word > width {
            scale = self.least.max(width / word * 0.999);
            set = self.set(worker, text, length, room, scale)?;
        }
        for _ in 0..6 {
            if !set.cut || scale <= self.least + 1e-6 {
                break;
            }
            scale = self.least.max(scale * (width / set.widest.max(width + 1e-6)).min(0.97));
            set = self.set(worker, text, length, room, scale)?;
        }
        Ok((set, scale))
    }
}

/// Two backslashes that end a word divide the line, as in a caption. As many
/// letters take their place, so that the ranges hold.
fn forced(text: &Arc<Text>) -> Arc<Text> {
    let mut value = String::new();
    let mut from = 0;
    for (at, mark) in text.value.match_indices("\\\\") {
        if text.value[at + 2..].chars().next().is_none_or(char::is_whitespace) {
            value += &text.value[from..at];
            value += "\n ";
            from = at + mark.len();
        }
    }
    if from == 0 {
        return text.clone();
    }
    value += &text.value[from..];
    let mut broken = (**text).clone();
    broken.value = value.into();
    Arc::new(broken)
}

/// What no line can divide: the words, and each ideograph.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    let ideograph = |c: char| {
        matches!(c, '\u{2e80}'..='\u{303f}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}'
            | '\u{ac00}'..='\u{d7af}' | '\u{ff00}'..='\u{ffef}')
    };
    text.split(char::is_whitespace).filter(|s| !s.is_empty()).flat_map(move |word| {
        word.split_inclusive(ideograph).flat_map(move |part| {
            let last = part.char_indices().next_back().filter(|(at, c)| *at > 0 && ideograph(*c));
            let (head, tail) = part.split_at(last.map_or(part.len(), |l| l.0));
            [head, tail].into_iter().filter(|s| !s.is_empty())
        })
    })
}

/// Whether the first letter runs from right to left.
fn leftward(text: &Text) -> bool {
    let strong = |c: char| match postext_bidi::class_code(c as u32) {
        postext_bidi::L => Some(false),
        postext_bidi::R | postext_bidi::AL => Some(true),
        _ => None,
    };
    let letters = text.value.chars().filter(|c| !matches!(c, '\u{fffc}' | '\u{2064}'));
    letters.into_iter().find_map(strong).unwrap_or(false)
}

/// The symbols that open the rows of a key, centred in a column as wide as
/// the widest of them.
fn hang(lines: &mut [PlacedLine], rtl: bool) {
    let symbol = |l: &PlacedLine| {
        let first = l.line.runs.iter().filter(|r| !r.space).min_by_key(|r| r.text.start)?;
        first.chip.as_ref().filter(|c| c.kind == InlineBoxKind::Symbol).map(|c| c.advance())
    };
    let column = lines.iter().filter_map(symbol).fold(0., f64::max);
    for placed in lines {
        let Some(extra) = symbol(placed).map(|w| column - w).filter(|e| *e > 1e-9) else { continue };
        // The words move by the difference, and the symbol by half of it.
        let line = Arc::make_mut(&mut placed.line);
        let runs = Arc::make_mut(&mut line.runs);
        let first = runs.iter_mut().filter(|r| !r.space).min_by_key(|r| r.text.start);
        if let Some(chip) = first.and_then(|r| r.chip.as_mut()) {
            Arc::make_mut(chip).left -= if rtl { -extra / 2. } else { extra / 2. };
        }
        if !rtl {
            placed.bounds.x += extra;
        }
        placed.bounds.width += extra;
    }
}

/// Where the parts of a leader go, on the axes of the picture.
struct Leader<'a> {
    label: &'a PictureLabel,
    look: &'a Look<'a>,
    own: &'a Value,
    to: Point,
    dpi: f64,
}

impl Leader<'_> {
    fn get(&self, key: &str) -> &Value {
        self.own.get(key).unwrap_or(&self.look.settings["leader"][key])
    }

    fn line(&self) -> LeaderLine {
        let em = self.look.style.text.size;
        let px = |key: &str, default: f64| dim(self.get(key), self.dpi, em, default).max(0.);
        let width = px("width", self.dpi / 96.);
        let cap = |key: &str, default: Option<&'static str>| match self.get(key).as_str() {
            Some("dot") => Some("dot"),
            Some("arrow") => Some("arrow"),
            Some("ring") => Some("ring"),
            Some("bar") => Some("bar"),
            Some("none") => None,
            _ => default,
        };
        LeaderLine {
            to: self.to,
            elbow: self.get("routing") == "elbow",
            color: Color::read(self.get("color"), self.look.style.text.color),
            width,
            dash: dashes(self.get("dash"), self.dpi, em),
            size: px("capSize", 3. * width),
            caps: [cap("startCap", None), cap("endCap", Some("dot"))],
            opacity: self.get("opacity").as_f64().map_or(1., |v| v.clamp(0., 1.)),
            gap: if self.label.plate.is_some() { 0. } else { em * self.label.scale * CLEARANCE },
        }
    }

    /// From the middle of the side that looks at the point.
    fn shapes(&self, spec: &LeaderLine) -> Vec<Shape> {
        let map = self.label.placement(Point::ZERO);
        let Some(q) = map.inverse().map(|m| m.apply(self.to)) else { return vec![] };
        let r = self.label.extent().expand(spec.gap);
        let (down, up, right, left) = (q.y - r.bottom(), r.y - q.y, q.x - r.right(), r.x - q.x);
        let (v, h) = (down.max(up), right.max(left));
        if v <= 0. && h <= 0. {
            return vec![];
        }
        let c = r.center();
        let (start, bend) = if v >= h {
            (Point::new(c.x, if down >= up { r.bottom() } else { r.y }), Point::new(c.x, q.y))
        } else {
            (Point::new(if right >= left { r.right() } else { r.x }, c.y), Point::new(q.x, c.y))
        };
        let mut points: Vec<_> = if spec.elbow { vec![start, bend, q] } else { vec![start, q] };
        points.iter_mut().for_each(|p| *p = map.apply(*p));
        let length: f64 = points.windows(2).map(|w| w[0].distance_squared(w[1]).sqrt()).sum();
        if length < spec.size.max(1.) {
            return vec![];
        }
        let [start, end] = spec.caps.map(|cap| Value::from(cap.unwrap_or("none")));
        let color = faded(spec.color, spec.opacity);
        let stroke = Stroke { color, width: spec.width, dash: spec.dash.clone(), size: spec.size };
        line(&mut points, &stroke, [&start, &end])
    }
}

/// The fold of a spread on one of its pages, with the band that the binding
/// takes on both sides of it.
#[derive(Clone, Copy)]
pub(super) struct Fold {
    pub at: f64,
    pub band: f64,
    /// The second page of the spread is at the left of the first.
    pub leftward: bool,
}

impl Fold {
    /// How far a box has to move along the sheet to be read on one page.
    fn push(self, r: Rect, point: Point) -> f64 {
        let (lo, hi) = (self.at - self.band / 2., self.at + self.band / 2.);
        if r.right() <= lo + TOUCH || r.x >= hi - TOUCH {
            return 0.;
        }
        // A point on the fold belongs to the first page.
        let left = if self.leftward { point.x < self.at - TOUCH } else { point.x <= self.at + TOUCH };
        if left { lo - r.right() } else { hi - r.x }
    }
}

struct Setter<'a, 'b> {
    plan: &'a Plan<'b>,
    worker: &'a mut Composer,
    styles: &'a [Value],
    fold: Option<Fold>,
    /// The style of the box or the frame that holds the picture.
    around: Option<Arc<str>>,
}

impl Setter<'_, '_> {
    fn label(
        &mut self,
        (index, label): (usize, &FigureLabel),
        length: usize,
        anchors: &[Value],
        (image, axes): (&Image, Transform),
    ) -> Result<Option<PictureLabel>> {
        let none = &Value::Null;
        let (name, spec, to) = match &label.site {
            LabelSite::Point(p) => (None, none, *p),
            LabelSite::Anchor(name) => {
                let Some(spec) = anchors.iter().find(|a| a["id"] == **name) else { return Ok(None) };
                let Some(at) = point(spec) else { return Ok(None) };
                (Some(name), spec, at)
            }
        };
        let mut text = label.text.clone();
        super::symbols::attach(&mut text, self.plan.doc);
        let text = Arc::new(self.plan.outline.described(text, self.plan.labels));
        if text.value.trim().is_empty() {
            return Ok(None);
        }
        let whole = image.destination();
        let place =
            |p: Point| Point::new(whole.x + p.x * whole.width, whole.y + p.y * whole.height) - image.bounds.origin();
        let away = point(&spec["labelAt"]);
        let named = label.style.as_deref().or(spec["style"].as_str());
        let look = Look::new(self.plan, self.styles, named, self.around.as_deref())?;
        let vertical = match spec["writingMode"].as_str() {
            Some(mode) => mode == "vertical-rl",
            None => look.settings["writingMode"] == "vertical-rl",
        };
        let rtl = !vertical && leftward(&text);
        let path = label
            .path
            .as_ref()
            .filter(|_| !vertical)
            .and_then(|path| Baseline::read(&path.data, Some(&path.align), Some(&path.fit)));
        let extent = if vertical { whole.height } else { whole.width };
        let width = spec["width"].as_f64().filter(|w| *w > 0. && path.is_none()).map(|w| w * extent);
        let (set, scale) = look.fit(self.worker, &forced(&text), length, &Room { width, vertical, rtl })?;
        let mut lines = vec![];
        paragraph_lines(&set.paragraph, 0., 0., LineRole::Generated, &mut lines);
        if lines.is_empty() {
            return Ok(None);
        }
        let legend = look.settings["kind"] == "legend" && !vertical && path.is_none();
        if legend {
            hang(&mut lines, rtl);
        }
        let along = if legend { lines.iter().map(|l| l.bounds.width).fold(0., f64::max) } else { set.widest };
        let deep: f64 = lines.iter().map(|l| l.line.height).sum();
        // A side of the label is one of its own text.
        let side = |v: f64| if rtl { 1. - v } else { v };
        let stands = side(share(&spec["align"]).unwrap_or(MIDDLE));
        let own = share(&look.settings["align"]).map(side);
        let own = own.unwrap_or(if legend { side(START) } else { stands });
        let (left, top) = (-along * stands, -deep * share(&spec["verticalAlign"]).unwrap_or(MIDDLE));
        let mut down = top;
        for placed in &mut lines {
            let b = placed.bounds;
            // Room at the left of a row that a symbol has moved.
            let lead = if legend { b.x } else { 0. };
            let height = placed.line.height;
            placed.bounds = if vertical {
                let slack = (along - placed.line.natural).max(0.) * own;
                Rect::new(-down - height, left + slack, height, placed.line.natural)
            } else {
                Rect::new(left + (along - b.width).max(0.) * own + lead, down, placed.line.natural, height)
            };
            down += height;
        }
        let mut bounds =
            if vertical { Rect::new(-top - deep, left, deep, along) } else { Rect::new(left, top, along, deep) };
        let mut overflow = set.cut;
        let mut scale = scale;
        if let Some(path) = path
            && let [row] = lines.as_mut_slice()
            && let Some(excess) = path.place(self.worker, row, Point::ZERO)?
        {
            bounds = row.bounds;
            overflow = excess > 0.01;
            let l = &row.line;
            if let Some(axes) = l.runs.first().and_then(|r| r.cluster_transform(l.glyphs.first()?)) {
                scale *= axes.factor();
            }
        }
        let (dpi, em) = (self.plan.main.page.dpi, look.style.text.size);
        let size = |v: &Value| dim(v, dpi, em, 0.).max(0.);
        let settings = look.settings;
        let border = size(&settings["border"]["width"]);
        let filled = settings["background"].is_object() || settings["background"].is_string();
        let plate = (filled || border > 0.).then(|| {
            let area = bounds.expand(size(&settings["padding"]));
            let fill = if filled { Color::read(&settings["background"], Color::WHITE) } else { Color::CLEAR };
            let line = if border > 0. { look.color("border") } else { Color::CLEAR };
            (area, BoxPaint::even(area, fill, (line, border), size(&settings["radius"])))
        });
        let halo = Some(size(&settings["halo"]["width"]) * scale).filter(|w| *w > 0.);
        let turn = spec["rotate"].as_f64().filter(|t| t.is_finite()).unwrap_or(0.) % 360.;
        let mut out = PictureLabel {
            index,
            text,
            anchor: name.cloned(),
            style: settings["id"].as_str().map(Arc::from),
            at: place(away.unwrap_or(to)),
            turn: if turn.abs() > 1e-9 { turn } else { 0. },
            lines: lines.into(),
            bounds,
            plate,
            halo: halo.map(|w| (look.color("halo"), w)),
            leader: Arc::default(),
            line: None,
            align: match own {
                START if vertical => Alignment::Start,
                END if vertical => Alignment::End,
                START => Alignment::Left,
                END => Alignment::Right,
                _ => Alignment::Center,
            },
            face: look.at(scale).into(),
            scale,
            overflow,
            legend,
        };
        if let Some(fold) = self.fold.filter(|_| spec["gutter"] != "cross") {
            let origin = image.bounds.origin();
            let r = out.placement(origin).then(axes).bounds(out.extent());
            let by = fold.push(r, axes.apply(origin + out.at));
            if by != 0.
                && let Some(back) = axes.inverse()
            {
                out.at = out.at + (back.apply(Point::new(by, 0.)) - back.apply(Point::ZERO));
            }
        }
        // An anchor can ask for the line or refuse it. Otherwise it is for
        // words away from their point whose style gives it a look.
        let leader = &spec["leader"];
        let on = label.leader.unwrap_or(match leader {
            Value::Null => away.is_some() && settings["leader"].is_object(),
            v => *v != false,
        });
        if on && name.is_some() {
            let leader = Leader { label: &out, look: &look, own: leader, to: place(to), dpi };
            let spec = leader.line();
            let shapes = leader.shapes(&spec);
            (out.leader, out.line) = (shapes.into(), Some(spec.into()));
        }
        Ok(Some(out))
    }
}

/// The style of the nearest box around a fragment, or that of its frame.
fn holder(sheet: &Option<Arc<crate::ComposedPage>>, fragments: &[crate::Fragment], at: usize) -> Option<Arc<str>> {
    let outer = |i: &usize| fragments.get(*i).and_then(|f| f.parent);
    let boxed = std::iter::successors(outer(&at), outer).find_map(|i| fragments[i].callout.as_ref());
    if let Some(boxed) = boxed {
        return Some(boxed.style.clone());
    }
    sheet.as_ref()?.frames.iter().find(|f| f.fragments.contains(&at))?.style.clone()
}

/// Set the labels of every picture of a page that is ready.
pub(super) fn set(
    plan: &Plan<'_>,
    worker: &mut Composer,
    page: &mut Page,
    fold: Option<Fold>,
    findings: &mut Vec<crate::Diagnostic>,
) -> Result<()> {
    if plan.chapters.iter().all(|c| c.labels.is_none()) {
        return Ok(());
    }
    let source = |f: &crate::Fragment| {
        let Some(Object::Image(image)) = f.object.as_deref() else { return None };
        let chapter = plan.chapters.get(f.block.chapter)?;
        // A picture that floats has the words of the first figure that gives
        // it any. One in the text has those of its own figure.
        let index = if f.floating { chapter.labels.as_ref()?.get(&image.id).copied()? } else { f.block.index };
        let labels = &chapter.block(index)?.figure.as_ref()?.labels;
        (!labels.is_empty()).then(|| (BlockId { index, ..f.block }, labels.clone()))
    };
    let found: Vec<_> = page.fragments.iter().enumerate().filter_map(|(i, f)| Some((i, source(f)?))).collect();
    if found.is_empty() {
        return Ok(());
    }
    let styles = plan.main.templates().label_styles();
    let mut setter = Setter { plan, worker, styles: &styles, fold, around: None };
    let fragments = Arc::make_mut(&mut page.fragments);
    for (i, (owner, labels)) in found {
        setter.around = holder(&page.composed, fragments, i);
        let f = &mut fragments[i];
        let axes = f.transform;
        let Some(Object::Image(image)) = f.object.as_mut().map(Arc::make_mut) else { continue };
        if image.bounds.width <= 0. || image.bounds.height <= 0. {
            continue;
        }
        let Some(resource) = plan.doc.resource(&image.id) else { continue };
        let anchors = array(&resource.metadata()["anchors"]);
        let (mut items, mut undrawn) = (vec![], vec![]);
        for (n, label) in labels.iter().enumerate() {
            let length = plan.chapters[owner.chapter].block(owner.index).map_or(0, |b| b.length.utf16);
            let anchor = match &label.site {
                LabelSite::Anchor(name) => Some(name),
                LabelSite::Point(_) => None,
            };
            let known = |name: &Arc<str>| anchors.iter().any(|a| a["id"] == **name && point(a).is_some());
            if image.video.is_none() && anchor.is_none_or(known) {
                let ready = setter.label((n, label), length, anchors, (image, axes))?;
                if let Some(path) = &label.path
                    && (!matches!(&*path.align, "start" | "center" | "end")
                        || !matches!(&*path.fit, "none" | "tracking" | "shrink")
                        || !ready.as_ref().is_some_and(|l| l.lines.iter().any(|r| r.line.is_on_path())))
                {
                    let mut issue = crate::Diagnostic::warning(
                        "textPath",
                        format!(
                            "Check the baseline, alignment, fit and single line of label {} on {}",
                            n + 1,
                            image.id
                        ),
                    );
                    issue.page = Some(page.index);
                    issue.source = plan.chapters.get(owner.chapter).and_then(|c| c.range(owner.index));
                    findings.push(issue);
                }
                items.extend(ready);
            } else {
                let text = label.plain().into();
                undrawn.push(UndrawnLabel { index: n, anchor: anchor.cloned(), text });
            }
        }
        if items.is_empty() && undrawn.is_empty() {
            continue;
        }
        let named = !undrawn.is_empty() && !image.decorative;
        let alternative = named.then(|| describe(image.alternative(plan.doc), &undrawn).into());
        image.labels =
            Some(Arc::new(PictureLabels { owner, items: items.into(), undrawn: undrawn.into(), alternative }));
    }
    Ok(())
}
