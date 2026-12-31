//! Decorations, running matter, designed headings and comic panels.
use super::{Margin, Result, Sheet, Source, Value, color, items, number, rect};
use std::borrow::Cow;

impl<'c> Sheet<'_, '_, 'c> {
    pub(super) fn slot(&mut self, slot: &'c Value, element: &'static str) -> Result<()> {
        for block in items(&slot["blocks"]) {
            let r = rect(&block["bbox"]);
            let id = block["elementId"].as_str();
            let mut source = Source::default();
            let mut text = None;
            let part = match block["kind"].as_str() {
                Some("text") => {
                    let shown =
                        items(&block["lines"]).iter().filter_map(|l| l["text"].as_str()).collect::<Vec<_>>().join(" ");
                    if shown.trim().is_empty() {
                        continue;
                    }
                    source = Source::of(block);
                    if self.press {
                        self.coverage(&block["box"]["backgroundColor"], Some(r));
                        self.run(&block["fontString"], &block["color"], &shown, Some(r), source, true);
                    }
                    text = Some(Cow::Owned(shown));
                    "text"
                }
                Some("image") => {
                    if self.press {
                        if block["imageKind"] != "svg" {
                            let size = if block["upright"] == true { [r.height, r.width] } else { [r.width, r.height] };
                            self.image(&block["fileId"], None, r, size, &block["crop"], source)?;
                        }
                        self.near(r);
                    }
                    "image"
                }
                Some("rule") => {
                    let width = number(&block["thicknessPx"]);
                    let ink = &block["color"];
                    if width <= 0. || color(ink).is_none() {
                        continue;
                    }
                    if self.press {
                        self.rule(width, ink, r)
                    }
                    "rule"
                }
                Some("box") => {
                    let b = &block["box"];
                    let sides = &b["borderSides"];
                    let mut lined = false;
                    let mut border = |width: f64, ink: &Value| {
                        if width > 0. && color(ink).is_some() {
                            if self.press {
                                self.rule(width, ink, r)
                            }
                            lined = true;
                        }
                    };
                    if sides.is_object() {
                        for key in ["top", "right", "bottom", "left"] {
                            let side = &sides[key];
                            border(number(&side["widthPx"]), &side["color"]);
                        }
                    } else {
                        border(number(&b["borderWidthPx"]), &b["borderColor"]);
                    }
                    let fill = &b["backgroundColor"];
                    if color(fill).is_some() {
                        if self.press {
                            self.coverage(fill, Some(r));
                            self.near(r);
                        }
                    } else if !lined {
                        continue;
                    }
                    if lined { "rule" } else { "box" }
                }
                Some("path") => {
                    let stroke = &block["stroke"];
                    let width = number(&stroke["widthPx"]);
                    let fill = &block["fill"];
                    if self.press {
                        self.rule(width, &stroke["color"], r);
                        if block["boxPart"] == "border"
                            && let Some(width) = block["borderWidthPx"].as_f64()
                        {
                            self.rule(width, fill, r);
                        } else if color(fill).is_some() {
                            self.coverage(fill, Some(r));
                            self.near(r);
                        }
                        for marker in items(&block["markers"]) {
                            self.coverage(&marker["color"], Some(r));
                        }
                    }
                    if width > 0. && color(&stroke["color"]).is_some() {
                        "rule"
                    } else if color(fill).is_some() {
                        "path"
                    } else {
                        continue;
                    }
                }
                Some("pathGroup") => "path",
                _ => continue,
            };
            if !self.flow {
                self.margins.note(Margin { element, part, rect: r, source, text, id });
            }
        }
        Ok(())
    }

    pub(super) fn comic(&mut self, comic: &Value) -> Result<()> {
        for panel in items(&comic["panels"]) {
            let border = &panel["border"];
            if border["style"] != "none" {
                self.rule(number(&border["width"]), &border["color"], rect(&panel["bbox"]));
            }
            for key in ["art", "pop"] {
                let art = &panel[key];
                if art["kind"] == "bitmap" {
                    let r = rect(&art["box"]);
                    self.image(
                        &art["fileId"],
                        art["resourceId"].as_str(),
                        r,
                        [r.width, r.height],
                        &Value::Null,
                        Source::of(panel),
                    )?;
                }
            }
        }
        Ok(())
    }
}
