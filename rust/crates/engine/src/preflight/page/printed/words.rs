//! Inspect exactly the lines exposed by the book, including generated text.
use super::{Check, Margin, Rect, Result, Sheet, Source, Value, closest, color, excerpt, items, number, rect};
use std::borrow::Cow;

fn font_px(font: &Value) -> Option<f64> {
    font.as_str()?.split_whitespace().find_map(|s| s.strip_suffix("px")?.parse().ok())
}

impl<'c> Sheet<'_, '_, 'c> {
    pub(super) fn block(&mut self, b: &'c Value, element: &'static str) -> Result<()> {
        if b["hidden"] == true {
            return Ok(());
        }
        let source = Source::of(b);
        let rb = &b["resourceBlock"];
        let overlay = &b["designOverlay"];
        let area = rect(&b["bbox"]);
        let lines = items(&b["lines"]);
        if !self.flow && self.state.limits.office > 0. && overlay.is_null() {
            if rb.is_object() {
                let part = if rb["table"].is_object() { "table" } else { "image" };
                self.margins.note(Margin {
                    element: "figure",
                    part,
                    rect: area,
                    source,
                    text: None,
                    id: rb["resource"]["id"].as_str(),
                });
            } else {
                for line in lines {
                    if let Some(text) = line["text"].as_str().filter(|s| !s.trim().is_empty()) {
                        self.margins.note(Margin {
                            element,
                            part: "text",
                            rect: rect(&line["bbox"]),
                            source,
                            text: Some(Cow::Borrowed(text)),
                            id: None,
                        });
                    }
                }
            }
        }
        if self.press {
            self.lines(lines, &b["fontString"], &b["color"], source, true);
            if rb.is_object() {
                self.resource(rb, area, source)?;
            }
        }
        self.slot(overlay, "overlay")?;
        if self.press {
            self.comic(&b["comic"])?
        }
        Ok(())
    }

    fn resource(&mut self, rb: &Value, area: Rect, source: Source) -> Result<()> {
        self.lines(items(&rb["captionLines"]), &rb["captionFontString"], &rb["captionColor"], source, false);
        let body = rect(&rb["bodyRect"]);
        let body = Rect::new(area.x + body.x, area.y + body.y, body.width, body.height);
        let id = rb["resource"]["id"].as_str();
        for label in items(&rb["labels"]) {
            let layout = &label["layout"];
            if !layout.is_object() {
                continue;
            }
            let source = Source::of(label);
            let lines = items(&layout["lines"]);
            self.lines(lines, &layout["fontString"], &layout["color"], source, false);
            self.coverage(&layout["halo"]["color"], None);
            self.coverage(&layout["background"]["color"], None);
            self.coverage(&layout["background"]["border"]["color"], None);
            for seg in lines.iter().flat_map(|l| items(&l["segments"])) {
                self.coverage(&seg["swatch"]["icon"]["color"], None);
            }
            if number(&rb["rotation"]) == 0. {
                if layout["leader"].is_object() {
                    self.leader(id, source, body);
                }
                if !self.flow && label["rect"].is_object() {
                    let r = rect(&label["rect"]);
                    let (d, _) = closest(self.state.trim, r);
                    if self.unsafe_distance(d) {
                        let text = lines.iter().filter_map(|l| l["text"].as_str()).collect::<Vec<_>>().join(" ");
                        self.safe(d, &text, r, source);
                    }
                }
            }
        }
        if let (Some(file), Some(id)) = (rb["resource"]["svg"]["fileId"].as_str(), id) {
            self.scan.drawing(file, id);
        }
        if rb["kind"] == "bitmap" {
            self.image(&rb["fileId"], id, body, [body.width, body.height], &rb["bodySource"], source)?;
            self.near(body);
        }
        let table = &rb["table"];
        if table.is_object() {
            let width = table["strokes"].as_array().map_or_else(
                || number(&table["borderWidthPx"]),
                |strokes| strokes.iter().map(|s| number(&s["widthPx"])).fold(f64::INFINITY, f64::min),
            );
            if width.is_finite() {
                self.rule(width, &table["borderColor"], body)
            }
            for cell in items(&table["cells"]) {
                let image = &cell["image"];
                if image["kind"] == "bitmap" {
                    let r = rect(&image["rect"]);
                    self.image(
                        &image["fileId"],
                        image["resourceId"].as_str(),
                        body,
                        [r.width, r.height],
                        &image["crop"],
                        source,
                    )?;
                }
            }
        }
        Ok(())
    }

    // The native leader already knows the bend and cap geometry.
    fn leader(&mut self, id: Option<&str>, source: Source, body: Rect) {
        for image in self.state.page.images().filter(|i| Some(i.id.as_ref()) == id) {
            let Some(labels) = &image.labels else { continue };
            for label in labels.items.iter() {
                let Some(place) = self.scan.view.label_source(labels.owner, label.index) else { continue };
                if Some(place.start.utf16 as u64) != source.0 {
                    continue;
                }
                let transform = crate::Transform::translation(body.origin());
                for shape in label.leader.iter() {
                    if let (Some(pen), Some(r)) = (shape.line(), shape.bounds()) {
                        self.scan.rule(&self.state, pen.width, pen.color, transform.bounds(r));
                    }
                }
                return;
            }
        }
    }

    fn unsafe_distance(&self, d: f64) -> bool {
        let safe = self.state.limits.safe;
        d < safe - 1e-6 && d > -safe
    }
    fn safe(&mut self, d: f64, text: &str, r: Rect, source: Source) {
        let limits = self.state.limits;
        self.issue(
            Check::SafeZone { distance: limits.mm(d.max(0.)), minimum: limits.mm(limits.safe), text: excerpt(text) },
            Some(r),
            source,
        );
    }
    fn lines(&mut self, lines: &[Value], font: &Value, base: &Value, source: Source, absolute: bool) {
        let mut worst: Option<(f64, &str, Rect)> = None;
        for l in lines {
            let text = l["text"].as_str().unwrap_or_default();
            let bounds = absolute.then(|| rect(&l["bbox"]));
            if let Some(r) = bounds
                && !self.folds.empty()
            {
                let physical = if self.flow {
                    self.state.page.flow_axes(&self.scan.view.styles().page).inverse().map_or(r, |map| map.bounds(r))
                } else {
                    r
                };
                self.folds.line(physical, text, source);
            }
            let segments = items(&l["segments"]);
            if segments.is_empty() {
                self.run(font, base, text, bounds, source, false);
            } else {
                for seg in segments.iter().filter(|s| s["kind"] == "text") {
                    let font = seg.get("fontString").unwrap_or(font);
                    let ink = seg.get("color").unwrap_or(base);
                    self.run(font, ink, seg["text"].as_str().unwrap_or_default(), bounds, source, false);
                }
            }
            if !self.flow
                && let Some(r) = bounds
                && !text.trim().is_empty()
            {
                let (d, _) = closest(self.state.trim, r);
                if self.unsafe_distance(d) && worst.is_none_or(|(old, _, _)| d < old) {
                    worst = Some((d, text, r))
                }
            }
        }
        if let Some((d, text, r)) = worst {
            self.safe(d, text, r, source)
        }
    }

    pub(super) fn run(
        &mut self,
        font: &Value,
        ink: &Value,
        text: &str,
        bounds: Option<Rect>,
        source: Source,
        design: bool,
    ) {
        if text.trim().is_empty() {
            return;
        }
        let Some(c) = color(ink).map(|c| c.opaque()) else { return };
        let limits = self.state.limits;
        let size = font_px(font).filter(|n| *n < limits.small - 1e-6);
        if !self.scan.cmyk && size.is_none() {
            return;
        }
        let count = self.scan.color(c, self.state.page, bounds);
        if count > 1
            && let Some(size) = size
            && (design || self.state.small.insert((c, size.to_bits())))
        {
            self.issue(
                Check::SmallProcessText { size: limits.pt(size, 10.), inks: count, color: c, text: excerpt(text) },
                bounds,
                source,
            );
        }
    }
}
