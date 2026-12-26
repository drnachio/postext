use super::{Record, Sheet, block::face, font, hex, ink, line, rect};
use crate::{
    BlockId, Color, Rect, Snapshot, SourceRange, Transform,
    markup::Text,
    quality::clamped,
    vdt::{
        BoxPaint, Callout, CutText, Decoration, DecorationSource, Fragment, HeadingBand, HeadingContent,
        HeadingElement, HeadingText, Image, LineRole, PartContent, PartElement, PlacedLine, RunningElement,
        RunningKind, RunningOwner,
    },
};
use serde_json::{Value, json};

/// The whole text of an element that did not fit.
fn cut(out: &mut Record, slot: &str, element: Option<&str>, cut: Option<&CutText>) {
    if let Some(c) = cut {
        let text = c.text.as_ref();
        out.set("truncated", json!({"elementId":element,"slot":slot,"mode":c.mode.code(),"text":text}));
    }
}

/// What the page draws for one of its slots, in the order of painting.
pub(super) fn running(sheet: Sheet<'_>, slot: &str, ours: impl Fn(&DecorationSource) -> bool) -> Vec<Value> {
    let list = &sheet.page.running;
    let mut out = vec![];
    let mut under = None;
    for (i, e) in list.iter().enumerate().filter(|(_, e)| ours(&e.source)) {
        // The box of a text is part of its text.
        let next = list.get(i + 1).filter(|n| n.source == e.source && n.kind == RunningKind::Text);
        if e.kind == RunningKind::Box && next.is_some_and(|n| n.ordinal == e.ordinal && n.owner == e.owner) {
            under = e.panel.as_deref();
            continue;
        }
        out.extend(element(sheet, slot, e, under.take()));
    }
    out
}

/// The lines of a ruled frame that holds nothing, which the page draws.
pub(super) fn ruled(sheet: Sheet<'_>, frame: &crate::ComposedFrame) -> Vec<Value> {
    let path = format!("{}/rules", frame.config_path);
    // The frames that a grid repeats have the same path.
    let ours = |e: &&RunningElement| {
        matches!(&e.owner, RunningOwner::Template(p) if **p == *path) && frame.rect.intersects(e.bounds)
    };
    sheet.page.running.iter().filter(ours).flat_map(|e| element(sheet, "decoration", e, None)).collect()
}

/// The band above or below the text of a page.
pub(super) fn margin(sheet: Sheet<'_>, head: bool) -> Option<Value> {
    let page = sheet.page;
    let ours = |s: &DecorationSource| match s {
        DecorationSource::Header(_) => head,
        DecorationSource::Footer(_) => !head,
        _ => false,
    };
    let blocks = running(sheet, if head { "header" } else { "footer" }, ours);
    if blocks.is_empty() {
        return None;
    }
    let area = page.content;
    let bounds = if head {
        Rect::new(area.x, page.trim.y, area.width, area.y - page.trim.y)
    } else {
        Rect::new(area.x, area.bottom(), area.width, page.trim.bottom() - area.bottom())
    };
    Some(json!({"bbox":rect(bounds),"blocks":blocks}))
}

fn element(sheet: Sheet<'_>, slot: &str, e: &RunningElement, under: Option<&BoxPaint>) -> Vec<Value> {
    let items = &sheet.page.decorations[e.decorations.clone()];
    let mut list = vec![];
    match e.kind {
        RunningKind::Text => {
            let lines: Vec<_> =
                items.iter().filter_map(|d| if let Decoration::Text(l) = d { Some(l) } else { None }).collect();
            let mut out = Record::default();
            text(&mut out, sheet, e.bounds, &lines, e.clip, Transform::IDENTITY);
            let panel = e.panel.as_deref().or(under);
            out.some("box", panel.map(|p| ink::frame(p, Transform::IDENTITY)));
            if slot != "decoration" {
                cut(&mut out, slot, e.source.element().map(AsRef::as_ref), e.cut.as_deref());
            }
            list.push(out);
        }
        RunningKind::Rule => {
            let color = items.iter().find_map(|d| if let Decoration::Fill(_, c) = d { Some(*c) } else { None });
            list.push(rule(e.bounds, color.unwrap_or(Color::CLEAR)));
        }
        RunningKind::Image => list.extend(
            items
                .iter()
                .filter_map(|d| if let Decoration::Image(i) = d { Some(image(sheet, i, i.bounds)) } else { None }),
        ),
        RunningKind::Drawing => {
            let shapes = items.iter().filter_map(|d| if let Decoration::Drawing(s) = d { Some(s) } else { None });
            list.extend(shapes.map(|s| drawing(s, e.bounds, Transform::IDENTITY)));
        }
        RunningKind::Box => {
            if let Some(panel) = &e.panel {
                list.extend(ink::surface(e.bounds, panel, Transform::IDENTITY));
            }
        }
    }
    let path = match &e.owner {
        RunningOwner::Document => format!("/{slot}/elements/{}", e.ordinal),
        RunningOwner::Heading(i) => format!("/headingStyles/{i}/{slot}/elements/{}", e.ordinal),
        RunningOwner::Template(path) if path.contains("/elements/") => path.to_string(),
        RunningOwner::Template(path) => format!("{path}/elements/{}", e.ordinal),
    };
    // A field of the front matter leads back to its value.
    let content = sheet.book.styles().settings.pointer(&path).and_then(|e| e["content"].as_str());
    let field = content.and_then(|c| c.trim().strip_prefix('{')?.strip_suffix('}'));
    let field = field.filter(|n| matches!(*n, "title" | "subtitle" | "author" | "publishDate"));
    if let Some(name) = field.filter(|_| e.kind == RunningKind::Text)
        && let Some(first) = sheet.book.chapter(0)
        && let Some(span) = first.front.fields.get(name)
        && let Some(out) = list.first_mut()
    {
        let (start, end) = (span.start.utf16, span.end.utf16);
        out.set("sourceStart", start).set("sourceEnd", end);
        let front = crate::article::Front::new(sheet.book.document(), Some(first), &sheet.book.styles().locale);
        let value = front.text(name);
        if start < end && value.encode_utf16().count() == end - start {
            out.set("sourceText", &*value).set("sourceMap", (start..end).collect::<Vec<_>>());
        }
    }
    let finish = |mut out: Record| {
        out.some("elementId", e.source.element().map(AsRef::as_ref));
        // The lines of a ruled frame are no elements of the template.
        if !path.contains("/rules/elements/") {
            out.set("configPath", path.clone());
        }
        out.some("href", e.href.as_deref());
        out.some("compositing", e.effect.as_deref().map(|m| ink::mixed(m, e.bounds)));
        out.flag("over", matches!(e.source, DecorationSource::Template { over: true, .. }));
        out.into()
    };
    list.into_iter().map(finish).collect()
}

fn drawing(shapes: &[crate::Shape], bounds: Rect, axes: Transform) -> Record {
    if let [shape] = shapes { ink::path(shape, axes) } else { ink::group(shapes, bounds) }
}

pub(super) fn rule(bounds: Rect, color: Color) -> Record {
    let mut out = Record::default();
    let flat = bounds.width >= bounds.height;
    out.set("kind", "rule").set("bbox", rect(bounds)).set("color", hex(color));
    out.set("thicknessPx", if flat { bounds.height } else { bounds.width });
    out.set("direction", if flat { "horizontal" } else { "vertical" });
    out
}

fn image(sheet: Sheet<'_>, i: &Image, bounds: Rect) -> Record {
    let mut out = Record::default();
    out.set("kind", "image").set("bbox", rect(bounds));
    out.set("fileId", i.file.as_deref().unwrap_or_default());
    let vector = sheet.book.document().resource(&i.id).map(|r| r.metadata()["kind"] == "svg");
    let vector = vector.unwrap_or_else(|| i.file.as_deref().is_some_and(|f| f.ends_with(".svg")));
    out.set("imageKind", if vector { "svg" } else { "bitmap" });
    if !i.decorative && !i.alt.is_empty() {
        out.set("altText", i.alt.as_ref());
    }
    // Slices bring the part of the picture that each one shows.
    out.some("crop", i.crop.filter(|_| i.slices.is_none()).map(rect));
    out.some("tint", i.tint.map(hex));
    if let Some(slices) = &i.slices {
        let at = i.bounds.origin();
        let whole = Rect::new(0., 0., 1., 1.);
        let piece = |p: &Image| json!({"src":rect(p.crop.unwrap_or(whole)),"dst":rect(p.bounds.translate(at))});
        out.set("slices", slices.pieces.iter().map(piece).collect::<Vec<_>>());
        if let Some((axis, insets, room)) = clamped(i, sheet.book.styles().page.dpi) {
            let clamped = json!({"axis":axis.code(),"insetsMm":insets,"availableMm":room,"resourceId":i.id.as_ref()});
            out.set("sliceClamped", clamped);
        }
    }
    out
}

/// Lines of a design, each on its own row, from the start of their box.
pub(super) fn text(
    out: &mut Record,
    sheet: Sheet<'_>,
    bounds: Rect,
    lines: &[&PlacedLine],
    clip: bool,
    axes: Transform,
) {
    let whole = bounds;
    let bounds = axes.bounds(bounds);
    out.set("kind", "text").set("bbox", rect(bounds)).set("clip", clip);
    let first = lines.iter().flat_map(|l| l.line.runs.iter()).min_by_key(|r| r.text.start);
    if let Some(run) = first {
        out.set("fontString", face(sheet.book, run)).set("color", hex(run.color));
    }
    out.some("letterSpacingPx", lines.iter().map(|l| l.line.letter_spacing).find(|n| *n != 0.));
    let fonts = sheet.book.fonts();
    let rows = lines.iter().map(|l| {
        let line = &l.line;
        let line_ = line;
        let width = if line.space_ratio.is_some() { line.advance } else { line.natural };
        let area = axes.bounds(l.bounds);
        let baseline = if line.writing.vertical() && axes == Transform::IDENTITY {
            bounds.right() - area.right() + l.exchange_baseline(fonts)
        } else if line.writing.vertical() {
            area.y + l.exchange_baseline(fonts)
        } else {
            l.baseline()
        };
        let mut row = Record::default();
        // A line can start further along than its box. On the axes of a page
        // that runs from right to left it starts from the other side.
        let inset = if line.writing.vertical() { l.bounds.y - whole.y } else { l.bounds.x - whole.x };
        let offset = inset + line.alignment;
        let offset = if axes.0[0] < 0. && !line.writing.vertical() { whole.width - offset - width } else { offset };
        row.set("text", l.text()).set("xOffset", offset).set("baselineY", baseline).set("width", width);
        // Words of one look are one text, unless their spaces are stretched
        // or they are read in two directions.
        let stretched = line.space_ratio.is_some();
        let turned = line.rtl || line.runs.iter().any(|r| r.rtl());
        let mut runs: Vec<_> = line.runs.iter().collect();
        runs.sort_by_key(|r| r.text.start);
        let mut pieces: Vec<(std::ops::Range<usize>, String, String, f64)> = vec![];
        for r in runs {
            let (font, color) = (face(sheet.book, r), hex(r.color));
            match pieces.last_mut() {
                Some(p) if !stretched && !turned && (&p.1, &p.2) == (&font, &color) && p.0.end == r.text.start => {
                    p.0.end = r.text.end;
                    p.3 += r.advance;
                }
                _ => pieces.push((r.text.clone(), font, color, r.advance)),
            }
        }
        let spaces = line.text.trim_end().chars().filter(|c| matches!(c, ' ' | '\u{a0}')).count();
        if stretched && spaces > 0 {
            row.set("wordSpacingPx", (line.advance - line.natural) / spaces as f64);
        }
        if pieces.len() > 1 {
            let piece = |(at, font, color, width): (std::ops::Range<usize>, String, String, f64)| json!({"text":&line.text[at],"fontString":font,"width":width,"color":color});
            row.set("runs", pieces.into_iter().map(piece).collect::<Vec<_>>());
        }
        row.some("wordDivided", line::divided(line_));
        Value::from(row)
    });
    out.set("lines", rows.collect::<Vec<_>>());
    if lines.iter().any(|l| l.line.rtl) {
        out.set("direction", "rtl");
    }
    // A column of vertical text on a page that is read across.
    if axes == Transform::IDENTITY && lines.iter().any(|l| l.line.writing.vertical()) {
        out.set("vertical", vertical(sheet.book, lines));
    }
}

/// How columns of text are painted on a page that is read across.
pub(super) fn vertical(book: &crate::Snapshot, lines: &[&PlacedLine]) -> Value {
    let mut centres = serde_json::Map::new();
    for run in lines.iter().flat_map(|l| l.line.runs.iter()) {
        if let Some(font) = book.fonts().get(run.font) {
            centres.insert(font.descriptor().family.to_string(), font.central_baseline().into());
        }
    }
    let cjk = &book.styles().settings["cjk"];
    json!({"region":cjk["region"],"uprightDigits":cjk["uprightDigits"],"centralBaselines":centres})
}

/// An icon that the engine draws beside the words of a box.
fn icon(e: &HeadingElement) -> bool {
    matches!(&*e.id, "icon" | "marker" | "marker-rule" | "label-icon")
}

/// The blocks of a design, each with the place of its element in the list.
fn designed(sheet: Sheet<'_>, list: &[HeadingElement], lines: &[PlacedLine], title: bool) -> Vec<(Value, usize)> {
    let axes = sheet.axes;
    let mut out = vec![];
    for (at, e) in list.iter().enumerate() {
        let bounds = axes.bounds(e.bounds);
        let drawn = icon(e);
        let parts = match &e.content {
            HeadingContent::Text { lines: range, panel, cut: lost, .. } => {
                let mut out = Record::default();
                let lines = &lines[range.clone()];
                text(&mut out, sheet, e.bounds, &lines.iter().collect::<Vec<_>>(), false, axes);
                if let Some(t) = e.blank.as_deref().filter(|_| !out.0.contains_key("fontString")) {
                    out.set("fontString", font(&t.family, t.weight, t.italic, t.size)).set("color", hex(t.color));
                }
                out.some("box", panel.as_deref().map(|p| ink::frame(p, axes)));
                cut(&mut out, "heading", Some(&e.id), lost.as_deref().filter(|_| title));
                if drawn {
                    out.0.remove("direction");
                    out.flag("artifact", &*e.id == "label-icon");
                }
                vec![out]
            }
            HeadingContent::Rule(color) => vec![rule(bounds, *color)],
            HeadingContent::Box(panel) if drawn => vec![ink::ring(bounds, panel)],
            HeadingContent::Box(panel) => ink::surface(e.bounds, panel, axes),
            HeadingContent::Image(i) => {
                let mut out = image(sheet, i, bounds);
                // The picture is turned back on the axes of a vertical page.
                out.flag("upright", title && sheet.page.writing.vertical());
                vec![out]
            }
            HeadingContent::Drawing(shapes) => vec![drawing(shapes, bounds, axes)],
        };
        out.extend(parts.into_iter().map(|mut out| {
            if !drawn {
                out.set("elementId", e.id.as_ref());
            } else if out.0["kind"] == "path" {
                out.set("drawnIcon", true);
            }
            out.some("href", e.href.as_deref());
            out.some("compositing", e.effect.as_deref().map(|m| ink::mixed(m, bounds)));
            (out.into(), at)
        }));
    }
    out
}

/// The words of the manuscript that a design prints, and the place of each
/// character. Those that a line leaves out or adds are not looked at. `value`
/// is an attribute that the design prints as it is written.
fn written(
    out: &mut Value,
    book: &Snapshot,
    id: BlockId,
    (printed, value): (&[&str], Option<&str>),
    span: SourceRange,
) {
    let bare = |s: &str| {
        let letters = s.chars().filter(|c| !c.is_whitespace() && !matches!(c, '-' | '\u{ad}' | '\u{2026}'));
        letters.flat_map(char::to_lowercase).collect::<String>()
    };
    let own: String = printed.iter().map(|l| bare(l)).collect();
    if own.is_empty() {
        return;
    }
    let source = book.document().chapter(id.chapter).and_then(|c| c.source.slice(span.bytes()).ok());
    if let Some(source) = source.filter(|s| bare(s) == own || value == Some(&**s)) {
        out["sourceText"] = source.into();
        out["sourceMap"] = (span.start.utf16..span.end.utf16).collect::<Vec<_>>().into();
        return;
    }
    let (Some(whole), Some(title)) = (book.resolved_text(id), book.block(id).map(|b| &b.text)) else { return };
    let (Some(base), words) = (book.source(id), bare(&title.value)) else { return };
    // A short title can also be some letters of another word.
    let mut edges = vec![0];
    for word in printed.iter().flat_map(|l| l.split_whitespace()) {
        let last = edges.last().copied().unwrap_or(0);
        edges.push(last + bare(word).len());
    }
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphabetic());
    let edge =
        |at: usize| edges.contains(&at) || !letter(own[..at].chars().next_back()) || !letter(own[at..].chars().next());
    let place = own.match_indices(&words).map(|(at, _)| at).find(|&at| edge(at) && edge(at + words.len()));
    // The capital that opens the text is painted apart.
    if words.is_empty() || !(place.is_some() || words.ends_with(&own) || words.starts_with(&own)) {
        return;
    }
    let prefix = whole.units().saturating_sub(title.units());
    // The number of the title, and the first letter after it.
    let at = place.unwrap_or(0);
    let opening = own[at..].chars().next().map_or(own.len(), |c| at + c.len_utf8());
    let numbered = prefix > 0 && bare(&whole.value).starts_with(&own[..opening]) && !own.starts_with(&words);
    let origin = Some(line::Made::Part(span.start.utf16));
    // What the design writes around the title stands at the ends of it.
    let shown = printed.concat();
    let found = shown.match_indices(&*title.value).map(|(i, _)| i).find(|&i| Some(bare(&shown[..i]).len()) == place);
    if let Some(from) = found.filter(|_| !numbered && own != words) {
        let units = |s: &str| s.encode_utf16().count();
        let (before, after) = (units(&shown[..from]), units(&shown[from + title.value.len()..]));
        let mut map = vec![span.start.utf16; before];
        map.extend(line::Words::new(Some(title)).map(0, base.start.utf16, origin));
        map.resize(map.len() + after, span.end.utf16);
        out["sourceMap"] = map.into();
        out["sourceText"] = shown.into();
        if before > 0 {
            out["sourcePrefixLen"] = before.into();
        }
        return;
    }
    let (text, prefix) = if numbered { (whole, prefix) } else { (title, 0) };
    out["sourceMap"] = line::Words::new(Some(text)).map(0, base.start.utf16, origin).into();
    out["sourceText"] = text.value.as_ref().into();
    if prefix > 0 {
        out["sourcePrefixLen"] = prefix.into();
    }
}

/// The design of a part in a list of contents.
pub(super) fn contents(sheet: Sheet<'_>, f: &Fragment) -> Option<Value> {
    let design = f.contents_design()?;
    let axes = f.transform.then(sheet.axes);
    let blocks = design.elements.iter().filter_map(|e| piece(sheet, e, &design.lines, axes));
    let blocks: Vec<_> = blocks.map(Value::from).collect();
    Some(json!({"bbox":rect(axes.bounds(f.bounds)),"blocks":blocks}))
}

/// One element of the design of a part.
fn piece(sheet: Sheet<'_>, e: &PartElement, set: &[PlacedLine], axes: Transform) -> Option<Record> {
    let mut out = match &e.content {
        PartContent::Text { lines, cut: lost, .. } => {
            let mut out = Record::default();
            // The number of the page is never shortened.
            let clip = e.id.as_deref() == Some("tocPartPage");
            text(&mut out, sheet, e.bounds, &set[lines.clone()].iter().collect::<Vec<_>>(), clip, axes);
            cut(&mut out, "part", e.id.as_deref(), lost.as_deref());
            out
        }
        PartContent::Box(color) => return ink::surface(e.bounds, &BoxPaint::solid(*color), axes).pop(),
        PartContent::Rule(color) => rule(axes.bounds(e.bounds), *color),
        PartContent::Image(i) => image(sheet, i, axes.bounds(i.bounds)),
    };
    out.some("elementId", e.id.as_deref());
    Some(out)
}

/// The design of the page that opens a part.
pub(super) fn part(sheet: Sheet<'_>) -> Option<Value> {
    let page = sheet.page;
    let band = page.part_band.as_deref()?;
    let f = &page.fragments[band.fragment];
    let axes = sheet.axes;
    let span = page.part_opener().and_then(|_| sheet.book.part_title_source(page.index));
    let element = |e: &PartElement| {
        let out = piece(sheet, e, &f.lines, axes)?;
        let mut out = Value::from(out);
        if let (PartContent::Text { lines, .. }, Some(span)) = (&e.content, span) {
            let printed = f.lines[lines.clone()].iter().map(|l| l.text()).collect::<String>();
            let title = page.part_opener().map_or("", |p| p.title.as_ref());
            // The number stands before the title with a space of its own.
            if let Some(prefix) = printed.strip_suffix(title).map(|p| p.encode_utf16().count())
                && !title.is_empty()
            {
                let units = printed.encode_utf16().count();
                out["sourceStart"] = span.start.utf16.into();
                out["sourceEnd"] = span.end.utf16.into();
                out["sourceMap"] =
                    (0..units).map(|n| span.start.utf16 + n.saturating_sub(prefix)).collect::<Vec<_>>().into();
                out["sourceText"] = printed.into();
                if prefix > 0 {
                    out["sourcePrefixLen"] = prefix.into();
                }
            }
        }
        Some(out)
    };
    let blocks: Vec<_> = band.elements.iter().filter_map(element).collect();
    Some(json!({"bbox":rect(page.trim),"blocks":blocks}))
}

pub(super) fn heading(sheet: Sheet<'_>, at: usize, f: &Fragment, band: &HeadingBand) -> Value {
    let mut blocks = designed(sheet, &band.elements, &f.lines, true);
    let place = crate::vdt::Location { page: sheet.page.index, fragment: at };
    for (block, i) in &mut blocks {
        let HeadingContent::Text { lines, origin, .. } = &band.elements[*i].content else { continue };
        let Some(span) = sheet.book.heading_element_source(place, *i) else { continue };
        block["sourceStart"] = span.start.utf16.into();
        block["sourceEnd"] = span.end.utf16.into();
        let mut value = None;
        if let HeadingText::Attribute { key, marked } = origin {
            block["attr"] = key.as_ref().into();
            let attrs = sheet.book.block(f.block).filter(|_| !marked).map(|b| &b.attrs);
            value = attrs.and_then(|a| a.get(key.as_ref())).map(String::as_str);
        }
        let text: Vec<_> = f.lines[lines.clone()].iter().map(|l| l.text()).collect();
        written(block, sheet.book, f.block, (&text, value), span);
    }
    // The letter that opens a text is listed after it.
    for n in 1..blocks.len() {
        let (letter, text) = (blocks[n - 1].1, blocks[n].1);
        let content = &band.elements[letter].content;
        if text == letter + 1 && matches!(content, HeadingContent::Text { origin: HeadingText::Initial, .. }) {
            blocks.swap(n - 1, n);
        }
    }
    let blocks: Vec<_> = blocks.into_iter().map(|(b, _)| b).collect();
    json!({"bbox":rect(sheet.axes.bounds(band.bounds)),"blocks":blocks})
}

/// Everything that a box draws around its text.
pub(super) fn boxed(sheet: Sheet<'_>, f: &Fragment, c: &Callout) -> Value {
    let axes = sheet.axes;
    let mut blocks: Vec<Value> = vec![];
    let mut put = |list: Vec<Record>| blocks.extend(list.into_iter().map(Value::from));
    if ink::seen(&c.paint) {
        put(ink::surface(c.backing, &c.paint, axes));
    }
    if let Some((r, paint)) = &c.stripe {
        put(ink::surface(*r, paint, axes));
    }
    for (r, color) in c.highlights.iter() {
        put(ink::surface(*r, &BoxPaint::solid(*color), axes));
    }
    // An icon is painted over the title and the tab.
    let art = c.art.as_deref();
    let (drawn, design) =
        art.map_or_else(Default::default, |a| a.elements.iter().cloned().partition::<Vec<_>, _>(icon));
    let art = |list: &[HeadingElement]| art.map_or(vec![], |a| designed(sheet, list, &a.lines, false));
    blocks.extend(art(&design).into_iter().map(|(b, _)| b));
    let authored = |key: &str| sheet.book.block(f.block).is_some_and(|b| b.attrs.contains_key(key));
    let mut words = |lines: &[&PlacedLine], role: LineRole, source: Option<&Text>| {
        let Some(first) = lines.first() else { return };
        let bounds = lines.iter().fold(first.bounds, |r, l| r.union(l.bounds));
        // An indent moves the start of the box.
        let lead = lines.iter().map(|l| l.line.offset).fold(f64::INFINITY, f64::min);
        let across = if first.line.writing.vertical() {
            Rect { y: c.body.y + lead, height: c.body.height - lead, ..bounds }
        } else if first.line.rtl {
            Rect { x: c.body.x, width: c.body.width, ..bounds }
        } else {
            Rect { x: c.body.x + lead, width: c.body.width - lead, ..bounds }
        };
        let mut out = Record::default();
        let place = if role == LineRole::CalloutLabel { bounds } else { across };
        text(&mut out, sheet, place, lines, false, axes);
        let span = sheet.book.callout_source(f, role).filter(|_| source.is_some());
        // A title of the style is no text of the manuscript.
        let written = role == LineRole::CalloutTitle && authored("title");
        let (source, span) = (source, span.filter(|_| written));
        if written && source.is_some() {
            out.set("attr", "title");
            out.set("sourceText", source.map(|t| t.value.as_ref()));
        }
        if let Some(span) = span {
            out.set("sourceStart", span.start.utf16).set("sourceEnd", span.end.utf16);
            if c.origin(role).is_some_and(|o| o.direct) {
                out.set("sourceMap", (span.start.utf16..span.end.utf16).collect::<Vec<_>>());
            }
        }
        out.flag("artifact", source.is_none());
        blocks.push(out.into());
    };
    let title: Vec<_> = c.header.iter().collect();
    // The title of a listing is in the line of its fence, with no place of
    // its own. With a tab the words are there.
    let listing = sheet.book.block(f.block).is_some_and(|b| matches!(b.kind, crate::BlockKind::Code(_)));
    let fenced = listing && c.label.is_none() && authored("title");
    let continued = f.first_line > 0 || c.title_origin.is_none() && !fenced;
    words(&title, LineRole::CalloutTitle, (!continued).then_some(&*c.title));
    let onward: Vec<_> = c.onward.iter().collect();
    words(&onward, LineRole::Generated, None);
    if let Some(tab) = &c.label {
        let mut list = vec![];
        if let Some(paint) = &tab.paint {
            list = ink::surface(tab.bounds, paint, axes);
        } else if tab.background.a != 0 {
            list = ink::surface(tab.bounds, &BoxPaint::solid(tab.background), axes);
        }
        let mut out = Record::default();
        text(&mut out, sheet, tab.bounds, &[&tab.line], false, axes);
        list.push(out);
        if let Some((r, color)) = tab.rule {
            list.push(rule(axes.bounds(r), color));
        }
        blocks.extend(list.into_iter().map(Value::from));
    }
    blocks.extend(art(&drawn).into_iter().map(|(b, _)| b));
    blocks.extend(c.column_rules().map(|(r, color)| Value::from(rule(axes.bounds(*r), *color))));
    json!({"bbox":rect(axes.bounds(f.transform.bounds(f.bounds))),"blocks":blocks})
}
