//! Figures and tables, with their captions, their notes and the words that
//! are set on them.
use super::{
    super::{
        input::{Cell, Halo, Inline, Item, Line, Picture, Rectangle, Rule, Run, Source, Table, Text},
        sections::Target,
    },
    Map as _, Scene,
    blocks::Site,
    lines::Look,
    marks, place, shapes, source,
};
use crate::{Rect, Result, Transform, tree::value::Value, utf16::Utf16 as _, vdt};
use serde_json::json;
use std::sync::Arc;

/// Lines of a figure, and the text of it that they come from.
struct Words<'v> {
    lines: &'v [Value],
    look: Look<'v>,
    role: &'static str,
    key: String,
    text: Option<&'v str>,
    area: Option<Rect>,
}

/// The place of each character of the lines in the text that they print.
/// The label, and what the layout adds, have none.
fn places(words: &Words<'_>, placed: &mut [Line]) {
    let mut units: Vec<u16> = vec![];
    let mut atoms: Vec<source::Atom> = vec![];
    for line in words.lines {
        for seg in line.list("segments") {
            let own: Vec<u16> = source::shown(seg).encode_utf16().collect();
            if seg.yes("captionLabel") || !seg["leader"].is_null() || seg.yes("inserted") {
                units.resize(units.len() + own.len(), 0);
                continue;
            }
            match (source::atom(seg), atoms.last_mut()) {
                (_, Some(last)) if seg.yes("refContinues") && last.2 == "ref" && last.0 + last.1 == units.len() => {
                    last.1 += own.len()
                }
                (Some(kind @ ("ref" | "math" | "footnote" | "swatch")), _) => {
                    atoms.push((units.len(), own.len(), kind))
                }
                _ => (),
            }
            units.extend(own);
        }
    }
    let map = match words.text {
        Some(text) => source::align(&units, text, &atoms),
        None => vec![-1; units.len()],
    };
    let mut map = map.into_iter();
    for line in placed {
        line.map = map.by_ref().take(line.text.utf16_len()).collect();
    }
}

impl Scene<'_> {
    /// The words of a figure as one text, before they are placed.
    fn figure_words(&mut self, words: Words<'_>, vertical: bool) -> Option<Text> {
        let mut lines: Vec<_> = words.lines.iter().map(|l| self.plain_line(l, &words.look, vertical)).collect();
        if lines.is_empty() {
            return None;
        }
        places(&words, &mut lines);
        self.mark_whole(&mut lines);
        let areas = words.lines.iter().filter_map(|l| l["bbox"].area());
        Some(Text {
            bbox: words.area.or_else(|| areas.reduce(Rect::union)).unwrap_or_default(),
            role: words.role.into(),
            source: Some(Source { block_key: Some(words.key) }),
            lines,
            ..Default::default()
        })
    }

    pub fn vector(&mut self, picture: &mut Picture, svg: &str) {
        let mut serial = self.assets.len() + 1;
        let id = loop {
            let name = format!("postext-vector-{serial}.svg");
            if !self.assets.contains_key(&name) {
                break name;
            }
            serial += 1
        };
        self.assets.insert(id.clone(), Arc::from(svg.as_bytes()));
        (picture.file_id, picture.image_kind) = (id, "svg".into());
    }

    fn file(&mut self, id: &str) -> bool {
        if !self.assets.contains_key(id)
            && let Ok(data) = self.view.document().file(id)
        {
            self.assets.insert(id.into(), data);
        }
        self.assets.contains_key(id)
    }

    /// Bring the bytes of a picture, and those of its versions for print.
    /// One without bytes keeps an empty frame. `drawn` is a picture that the
    /// engine makes.
    pub fn asset(&mut self, picture: &mut Picture, drawn: Option<&vdt::Image>) -> Result<()> {
        if let Some(svg) = drawn.and_then(|i| i.svg.as_deref()) {
            if svg.len() > self.limit {
                return Err(crate::Error::Limit("IDML image bytes"));
            }
            self.vector(picture, svg);
            return Ok(());
        }
        let id = picture.file_id.clone();
        if self.file(&id) {
            let svg = crate::publication::media::identify(&self.assets[&id]) == Some("image/svg+xml");
            picture.image_kind = if svg { "svg" } else { "bitmap" }.into();
        }
        // A manifest names files directly. The live editor supplies nested
        // entries. Prefer the actual resource when two share a screen preview.
        let doc = self.view.document();
        let resource = drawn
            .and_then(|image| doc.resource(&image.id))
            .filter(|r| r.file() == Some(id.as_str()))
            .or_else(|| doc.resources().iter().find(|r| r.file() == Some(id.as_str())));
        let Some(resource) = resource else { return Ok(()) };
        let of = resource.editorial(doc);
        let companion = |v: &serde_json::Value| v.as_str().map(str::to_owned);
        let (pdf, original) = (companion(&of["svg"]["pdfFileId"]), companion(&of["bitmap"]["printFileId"]));
        picture.pdf_file_id = pdf.filter(|id| self.file(id));
        picture.original = original.filter(|id| self.file(id));
        Ok(())
    }

    fn table(&mut self, rb: &Value, body: Rect, site: &Site, key: &str) -> Result<Vec<Item>> {
        let t = &rb["table"];
        let rows = &rb["resource"]["table"]["model"]["rows"];
        let look = |keys: [&str; 4], color: &str| Look {
            faces: Look::faces(t, keys),
            color: t[color].as_str().unwrap_or_default(),
            reference: rb["linkColor"].as_str(),
            ..Default::default()
        };
        let plain = look(["fontString", "boldFontString", "italicFontString", "boldItalicFontString"], "color");
        let head = look(
            ["headerFontString", "headerBoldFontString", "headerItalicFontString", "headerBoldItalicFontString"],
            "headerColor",
        );
        let edges: Vec<f64> = t.list("rowEdges").iter().filter_map(Value::as_f64).collect();
        let mut out = Table {
            rect: Rect::new(body.x, body.y, body.width, edges.last().copied().unwrap_or(body.height)),
            row_edges: edges,
            border_color: t["borderColor"].as_str().map(Into::into),
            border_width_px: if t["strokes"].is_null() { t.num("borderWidthPx") } else { 0. },
            rules: t["rules"].as_str().filter(|r| !matches!(*r, "booktabs" | "grid")).map(Into::into),
            frame_radii: t.list("frameRadii").iter().filter_map(Value::as_f64).collect(),
            ..Default::default()
        };
        let (mut under, mut over) = (vec![], vec![]);
        for cell in t.list("cells") {
            self.cancel.check()?;
            let (row, col) = (cell.num("row") as usize, cell.num("col") as usize);
            let header = cell.yes("isHeader");
            let look = if header { head } else { plain };
            let rect = cell["rect"].area().unwrap_or_default();
            let lines = cell.list("lines");
            let text = rows[row][col]["content"].as_str();
            let words = Words { lines, look, role: "cell", key: key.into(), text, area: Some(rect) };
            let item = self.figure_words(words, site.vertical);
            under.extend(lines.iter().flat_map(|l| marks::bands(l, site.map)));
            over.extend(lines.iter().flat_map(|l| marks::lines(l, look.color, site.map)));
            let ground = match cell {
                _ if !cell["background"].is_null() => &cell["background"],
                _ if header => &t["headerBackground"],
                _ if cell.yes("alternate") && !t["bodyAlternateBackground"].is_null() => &t["bodyAlternateBackground"],
                _ => &t["bodyBackground"],
            };
            let image = match cell["image"]["rect"].area() {
                Some(rect) => {
                    let v = &cell["image"];
                    let id = v.text("resourceId");
                    let spec = self.view.document().resource(id).map(|r| r.metadata());
                    let mut picture = Picture {
                        rect,
                        file_id: v.text("fileId").into(),
                        image_kind: v.text("kind").into(),
                        alt: v.text("altText").into(),
                        // A cell can show the caption for want of a description.
                        alt_is_label: v.yes("altIsLabel")
                            || spec.is_some_and(|s| s["altText"].is_null() && s["alt"].is_null()),
                        crop: v["crop"].area(),
                        ..Default::default()
                    };
                    let drawn = self.drawing(id).map(|d| d.0);
                    self.asset(&mut picture, drawn)?;
                    Some(picture)
                }
                None => None,
            };
            out.cells.push(Cell {
                row,
                col,
                row_span: cell.num("rowSpan").max(1.) as usize,
                col_span: cell.num("colSpan").max(1.) as usize,
                rect,
                item,
                image,
                background: ground.as_str().map(Into::into),
            });
        }
        out.column_edges = place::columns(&out);
        under.push(Item::Table(place::table(site.map, out)));
        under.extend(over);
        for s in t.list("strokes") {
            let (x, y) = (body.x, body.y);
            let rule = Rule {
                x1: x + s.num("x1"),
                y1: y + s.num("y1"),
                x2: x + s.num("x2"),
                y2: y + s.num("y2"),
                color: t.text("borderColor").into(),
                width_px: s.num("widthPx"),
                ..Default::default()
            };
            under.push(Item::Rule(place::rule(site.map, rule)));
        }
        Ok(under)
    }

    /// The words on a picture, each over its plate, and the lines that join
    /// them to their points.
    fn labels(&mut self, out: &mut Vec<Item>, rb: &Value, body: Rect, site: &Site, key: &str) {
        let drawn = rb.list("labels").iter().filter(|l| l["layout"].is_object()).map(|l| &l["layout"]);
        if drawn.clone().next().is_none() {
            return;
        }
        if let Some((image, axes)) = self.drawing(rb["resource"].text("id")) {
            let place = Transform::translation(image.bounds.origin()).then(axes);
            let leaders = image.labels.iter().flat_map(|l| l.items.iter()).flat_map(|l| l.leader.iter());
            out.extend(leaders.map(|s| shapes::drawn(&s.transformed(place), None)));
        }
        for layout in drawn {
            let turn = Transform::rotation(layout.num("rotate").to_radians(), crate::Point::ZERO);
            let at = crate::Point::new(body.x + layout.num("x"), body.y + layout.num("y"));
            let map = turn.then(Transform::translation(at)).then(site.map);
            if layout["background"].is_object() {
                Self::plate(out, &layout["background"], map);
            }
            let look = Look { reference: rb["linkColor"].as_str(), ..Look::of(layout) };
            let vertical = !layout["vertical"].is_null();
            let area = layout["box"].area();
            let words = Words { lines: layout.list("lines"), look, role: "label", key: key.into(), text: None, area };
            let Some(mut text) = self.figure_words(words, vertical) else { continue };
            let halo = &layout["halo"];
            text.halo = Some(Halo { color: halo.text("color").into(), width_px: halo.num("widthPx") })
                .filter(|h| h.width_px > 0.);
            out.push(Item::Text(place::text(map, text)));
        }
    }

    /// A figure or a table and the words around it.
    pub fn resource(&mut self, out: &mut Vec<Item>, block: &Value, site: &Site) -> Result<()> {
        let rb = &block["resourceBlock"];
        let own = &rb["rotation"];
        let mut site = site.clone();
        let mut corner = block["bbox"].area().unwrap_or_default().origin();
        let upright = site.vertical && own.is_null();
        if own.is_object() {
            // It is laid out upright on axes of its own.
            let (x, y) = (own.num("originX"), own.num("originY"));
            let turn = if own["direction"] == "ccw" { [0., -1., 1., 0., x, y] } else { [0., 1., -1., 0., x, y] };
            site.map = Transform(turn).then(site.map);
            site.vertical = false;
            corner = crate::Point::ZERO;
        }
        let body = rb["bodyRect"].area().unwrap_or_default().translate(corner);
        let id = rb["resource"].text("id");
        let key = format!("r{id}");
        let kind = rb.text("kind");
        if kind == "table" {
            out.extend(self.table(rb, body, &site, &key)?);
        } else {
            let drawn = self.drawing(id).map(|d| d.0);
            // The file of a film is no picture of it.
            if let Some(Err(e @ crate::Error::Unsupported(_))) =
                drawn.filter(|_| kind == "video").map(|i| i.artwork_file(self.view.document()))
            {
                return Err(e);
            }
            let poster = !rb["fileId"].is_null() && (kind != "video" || self.file(rb.text("fileId")));
            if poster || drawn.is_some_and(|i| i.svg.is_some()) {
                let alt = drawn.and_then(|i| i.labels.as_ref()?.alternative.as_deref());
                let mut picture = Picture {
                    rect: body,
                    file_id: rb.text("fileId").into(),
                    image_kind: if kind == "svg" { "svg" } else { "bitmap" }.into(),
                    alt: alt.or_else(|| rb["resource"]["altText"].as_str()).unwrap_or_default().into(),
                    alt_is_label: rb["resource"].yes("decorative"),
                    crop: rb["bodySource"].area(),
                    link: drawn.and_then(|i| i.video_link()).map(|l| Target::Url(l.to_owned())),
                    ..Default::default()
                };
                if let Some(link) = rb["href"].as_str() {
                    picture.link = self.destination(link);
                }
                self.asset(&mut picture, drawn)?;
                out.push(Item::Image(if upright {
                    Picture { rect: site.map.bounds(body), ..picture }
                } else {
                    place::picture(site.map, picture)
                }));
            } else if let Some((bounds, svg, alt, axes)) = self.artwork_of(id) {
                let mut picture = Picture { rect: bounds, alt: alt.into(), ..Default::default() };
                self.vector(&mut picture, svg);
                out.push(Item::Image(place::picture(axes, picture)));
            }
            if kind == "video" {
                if !poster {
                    let fill = Some("#1f1f1f".into());
                    let link = drawn.and_then(|i| i.video_link()).map(|l| Target::Url(l.to_owned()));
                    let ground = Rectangle { rect: body, fill, link, ..Default::default() };
                    out.push(Item::Rect(place::rect(site.map, ground)));
                }
                out.extend(marks::video(&rb["video"], body, site.map));
            }
            self.labels(out, rb, body, &site, &key);
        }
        if let Some(rect) = rb["captionBar"]["rect"].area() {
            let fill = rb["captionBar"]["background"].as_str().map(Into::into);
            out.push(Item::Rect(place::rect(site.map, Rectangle { rect, fill, ..Default::default() })));
        }
        let reference = rb["linkColor"].as_str();
        let caption = Look {
            faces: Look::faces(
                rb,
                [
                    "captionFontString",
                    "captionBoldFontString",
                    "captionItalicFontString",
                    "captionBoldItalicFontString",
                ],
            ),
            color: rb.text("captionColor"),
            label: rb["captionLabelColor"].as_str(),
            reference,
            ..Default::default()
        };
        let note = Look {
            faces: Look::faces(
                rb,
                ["noteFontString", "noteBoldFontString", "noteItalicFontString", "noteBoldItalicFontString"],
            ),
            color: rb.text("noteColor"),
            reference,
            ..Default::default()
        };
        let field = |key: &str| rb["resource"][key].as_str();
        // The caption that a later part repeats is no text of the figure.
        let own = field("caption").filter(|_| !rb["slice"].yes("continued"));
        let texts = [
            ("captionLines", "caption", caption, own),
            ("noteLines", "note", note, field("note")),
            ("continuesLines", "continues", note, None),
        ];
        for (lines, role, look, text) in texts {
            let lines = rb.list(lines);
            let words = Words { lines, look, role, key: key.clone(), text, area: None };
            let Some(words) = self.figure_words(words, site.vertical) else { continue };
            out.extend(lines.iter().flat_map(|l| marks::bands(l, site.map)));
            out.push(Item::Text(place::text(site.map, words)));
            out.extend(lines.iter().flat_map(|l| marks::lines(l, look.color, site.map)));
        }
        Ok(())
    }

    /// The drawing of a segment that is no word: a formula, a stave, a
    /// sample of colour or a picture.
    pub fn drawn(&mut self, run: &mut Run, seg: &Value, look: &Look<'_>) {
        let (kind, width) = (seg.text("kind"), seg.num("width"));
        let svg = |v: &Value| v["svg"].as_str().map(|s| Arc::from(s.replace("currentColor", &run.color)));
        let inline = if let Some(m) = seg.get("mathRender").filter(|m| kind == "math" && m.is_object()) {
            Inline {
                kind: "math".into(),
                svg: self.equation(m, &run.color).or_else(|| svg(m)),
                width_px: width,
                height_px: m.num("heightPx"),
                ascent_px: m["ascentPx"].as_f64(),
                ..Default::default()
            }
        } else if let Some(s) = seg.get("scoreSystem").filter(|s| kind == "score" && s.is_object()) {
            let k = if s.num("widthPx") > 0. { width / s.num("widthPx") } else { 1. };
            let height = s.num("heightPx") * k;
            let (kind, svg) = ("score".into(), svg(s));
            Inline { kind, svg, width_px: width, height_px: height, ascent_px: Some(height), ..Default::default() }
        } else if kind == "swatch" {
            let own = &seg["swatch"];
            if own["icon"].is_object() {
                self.symbol(run, &own["icon"])
            } else {
                let mut sample = json!({"ink":own["borderColor"].as_str().unwrap_or(look.color)});
                for key in ["color", "side", "borderWidth", "radius"] {
                    if !own[key].is_null() {
                        sample[key] = (&own[key]).into();
                    }
                }
                Inline {
                    kind: kind.into(),
                    width_px: width,
                    height_px: own["side"].as_f64().unwrap_or(width),
                    swatch: Some(sample),
                    ..Default::default()
                }
            }
        } else {
            return;
        };
        run.inline = Some(Box::new(inline)).filter(|i| !i.kind.is_empty());
    }

    /// A picture or a line sample is anchored in the text as artwork. A
    /// glyph stays a character.
    fn symbol(&mut self, run: &mut Run, icon: &Value) -> Inline {
        let (w, h) = (icon.num("widthPx"), icon.num("heightPx"));
        let svg = match icon.text("kind") {
            "glyph" => {
                run.text = icon.text("glyph").into();
                run.font_string = icon.text("fontString").into();
                if let Some(color) = icon["color"].as_str() {
                    run.color = color.into();
                }
                return Inline::default();
            }
            "line" => {
                let pen = icon.num("strokePx");
                let dash = match icon.text("line") {
                    "dashed" => format!(r#" stroke-dasharray="{}""#, pen * 3.),
                    "dotted" => format!(r#" stroke-dasharray="0 {}" stroke-linecap="round""#, pen * 2.),
                    _ => String::new(),
                };
                let color = icon["color"].as_str().unwrap_or(&run.color);
                format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><path d="M0 {y}H{w}" stroke="{color}" stroke-width="{pen}"{dash}/></svg>"#,
                    y = h / 2.
                )
            }
            _ => {
                let id = icon.text("fileId").to_owned();
                if !self.file(&id) {
                    return Inline::default();
                }
                let data = self.assets[&id].clone();
                let mime = crate::publication::media::identify(&data).unwrap_or("image/png");
                if mime == "image/svg+xml" {
                    String::from_utf8_lossy(&data).into_owned()
                } else {
                    let mut svg = format!(
                        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}"><image width="{w}" height="{h}" preserveAspectRatio="none" href=""#
                    );
                    crate::publication::media::Asset::new(mime, data).append_url(&mut svg);
                    svg.push_str("\"/></svg>");
                    svg
                }
            }
        };
        Inline {
            kind: "icon".into(),
            svg: Some(svg.into()),
            width_px: w,
            height_px: h,
            ascent_px: Some(h - icon.num("dropPx")),
            ..Default::default()
        }
    }
}
