//! Native form controls with explicit on/off appearances and reversible
//! labels for application values that InDesign cannot execute.
use super::{
    Ids, Writer, fonts,
    frame::sheet_rect,
    geometry::polygon,
    input::{Rectangle, Run, Text},
    markup::{Attr, Body, N, attr},
};
use crate::{Point, Rect};
use serde_json::Value;
use std::fmt::Write;

fn calculation(expr: &Value, depth: usize) -> String {
    if depth > 48 {
        return String::new();
    }
    if let Some(s) = expr.as_str() {
        return s.into();
    }
    if let Some(n) = expr.as_f64() {
        return n.to_string();
    }
    let Some(op) = expr["op"].as_str() else { return String::new() };
    let args = expr["args"].as_array().into_iter().flatten().map(|arg| calculation(arg, depth + 1)).collect::<Vec<_>>();
    format!("{op}({})", args.join(", "))
}

struct Appearance {
    center: Point,
    x: f64,
    y: f64,
    paint: String,
    ink: String,
    size: f64,
}
impl Appearance {
    fn box_xml(&self, ids: &mut Ids) -> String {
        let (x, y) = (self.x, self.y);
        let path = polygon(&[Point::new(-x, -y), Point::new(-x, y), Point::new(x, y), Point::new(x, -y)], false);
        format!(
            r#"<Rectangle Self="{}" ContentType="GraphicType" ItemTransform="1 0 0 1 0 0" AppliedObjectStyle="ObjectStyle/$ID/[None]"{}>{path}</Rectangle>"#,
            ids.next(),
            self.paint
        )
    }
    fn state(&self, ids: &mut Ids, active: bool, checked: bool) -> String {
        let mut items = self.box_xml(ids);
        let kind = if checked {
            let s = self.x.min(self.y);
            let path = polygon(
                &[Point::new(-0.55 * s, 0.), Point::new(-0.15 * s, 0.45 * s), Point::new(0.6 * s, -0.5 * s)],
                true,
            );
            write!(items,r#"<Polygon Self="{}" ContentType="Unassigned" ItemTransform="1 0 0 1 0 0" AppliedObjectStyle="ObjectStyle/$ID/[None]" FillColor="Swatch/None" StrokeColor="{}" StrokeWeight="{}" EndCap="RoundEndCap" EndJoin="RoundEndJoin">{path}</Polygon>"#,ids.next(),Attr(&self.ink),N((0.2*s).max(0.5))).expect("String writer");
            "UpOn"
        } else {
            "UpOff"
        };
        format!(
            r#"<State Self="{}" Active="{active}" Enabled="true"><Properties><Statetype type="enumeration">{kind}</Statetype></Properties><Group Self="{}" ItemTransform="1 0 0 1 0 0" AppliedObjectStyle="ObjectStyle/$ID/[None]">{items}</Group></State>"#,
            ids.next(),
            ids.next()
        )
    }
    fn field(&self, ids: &mut Ids, f: &Value, value: &str) -> String {
        let tag = match f["kind"].as_str() {
            Some("checkbox") => "CheckBox",
            Some("choice") => "ComboBox",
            _ => "TextBox",
        };
        let mut out = format!(
            r#"<{tag} Self="{}" Name="{}" Description="{}" ReadOnly="{}" Required="{}" PrintableInPdf="true" HiddenUntilTriggered="false" VisibilityInPdf="VisibleInPdf" Visible="true" ItemLayer="ulayer" AppliedObjectStyle="ObjectStyle/$ID/[None]" ItemTransform="1 0 0 1 {} {}""#,
            ids.next(),
            Attr(f["name"].as_str().unwrap_or_default()),
            Attr(f["tooltip"].as_str().unwrap_or_default()),
            f["readonly"] == true,
            f["required"] == true,
            N(self.center.x),
            N(self.center.y)
        );
        let checked = !matches!(value.to_ascii_lowercase().as_str(), "" | "0" | "false" | "no" | "off");
        let mut prop = String::new();
        match tag {
            "CheckBox" => {
                attr(&mut out, "CheckedByDefault", checked);
                attr(&mut out, "ExportValue", "Yes")
            }
            "ComboBox" => {
                let options =
                    f["options"].as_array().into_iter().flatten().filter_map(Value::as_str).collect::<Vec<_>>();
                if options.iter().any(|s| s.contains(char::is_whitespace)) {
                    prop.push_str(r#"<ChoiceList type="list">"#);
                    for s in options {
                        write!(prop, r#"<ListItem type="string">{}</ListItem>"#, Body(s)).expect("String writer")
                    }
                    prop.push_str("</ChoiceList>");
                } else {
                    attr(&mut out, "ChoiceList", Attr(&options.join(" ")))
                }
                attr(&mut out, "SortChoices", false);
                attr(&mut out, "FontSize", N(self.size));
            }
            _ => {
                attr(&mut out, "Multiline", f["multiline"] == true);
                out.push_str(r#" Password="false" Scrollable="true""#);
                attr(&mut out, "FontSize", N(self.size))
            }
        }
        write!(
            out,
            r#"><Properties><PathBoundingBox Left="{}" Top="{}" Right="{}" Bottom="{}"/>{prop}"#,
            N(-self.x),
            N(-self.y),
            N(self.x),
            N(self.y)
        )
        .expect("String writer");
        let calc = calculation(&f["calc"], 0);
        let mut labels = String::new();
        for (key, v) in [
            ("value", if tag == "CheckBox" { "" } else { value }),
            ("format", f["format"].as_str().unwrap_or_default()),
            ("calc", calc.as_str()),
        ] {
            if !v.is_empty() {
                write!(labels, r#"<KeyValuePair Key="postext:{key}" Value="{}"/>"#, Attr(v)).expect("String writer")
            }
        }
        if !labels.is_empty() {
            write!(out, "<Label>{labels}</Label>").expect("String writer")
        }
        out.push_str("</Properties>");
        if tag == "CheckBox" {
            out.push_str(&self.state(ids, !checked, false));
            out.push_str(&self.state(ids, checked, true))
        } else {
            out.push_str(&self.box_xml(ids))
        }
        write!(out, "</{tag}>").expect("String writer");
        out
    }
}
pub(super) fn chip_box(run: &Run, baseline: f64, b: &Value) -> Rectangle {
    let n = |key: &str| b[key].as_f64().unwrap_or_default();
    let rect = Rect::new(run.x + n("dx"), baseline - n("ascent"), n("width"), n("ascent") + n("descent"));
    Rectangle {
        rect,
        fill: b["fill"].as_str().map(str::to_owned),
        stroke: b["stroke"].as_str().map(str::to_owned),
        stroke_width_px: n("strokeWidthPx"),
        radius: n("radius"),
        ..Default::default()
    }
}
impl Writer<'_> {
    pub(super) fn chips(&mut self, out: &mut String, text: &Text, fields: bool) {
        let alternate = self.alternative(text);
        for (row, line) in text.lines.iter().enumerate() {
            for (i, r) in line.runs.iter().enumerate() {
                let Some(item) = r.inline.as_deref().filter(|v| v.kind == "chip") else { continue };
                let Some(b) = &item.paint else { continue };
                if self.is_field(r) != fields {
                    continue;
                }
                if alternate.is_some_and(|a| a.shapes.iter().any(|s| s.line == row && s.run == i)) {
                    continue;
                }
                let mut shape = chip_box(r, line.baseline, b);
                let end = shape.rect.right();
                if line.vertical && text.rotate == 0. {
                    shape.rect = sheet_rect(shape.rect)
                }
                if !fields {
                    out.push_str(&self.rectangle(&shape, None));
                    continue;
                }
                let Some(f) = &item.field else { continue };
                let mut raw = r.text.clone();
                for extra in &line.runs[i + 1..] {
                    if extra.inline.is_none() && extra.x < end - 0.01 {
                        raw.push_str(&extra.text)
                    }
                }
                let clean = raw.replace('\u{e1a0}', "");
                let value = clean.trim();
                if text.rotate != 0. {
                    self.warn(
                        "field.rotated",
                        format!(
                            "Form field \"{}\" stands in turned text; it is written unturned",
                            f["name"].as_str().unwrap_or_default()
                        ),
                    )
                }
                if !value.is_empty() && f["kind"] != "checkbox" {
                    self.warn("field.value","InDesign form fields have no default value: a field's value is kept as its script label postext:value")
                }
                if f.get("format").is_some() || f.get("calc").is_some() {
                    self.warn("field.script","InDesign form fields have no number format or calculation: they are kept as the script labels postext:format and postext:calc")
                }
                let rect = shape.rect;
                let paint = self.rect_paint(&shape).0;
                let ink = self.colors.paint(&r.color).map_or_else(|| "Color/Black".to_owned(), |p| p.id.to_string());
                let size = f["sizePx"].as_f64().unwrap_or_else(|| fonts::parse(&r.font_string).3) * self.k;
                let a = Appearance {
                    center: self.space.to_spread(rect.center()),
                    x: rect.width * self.k / 2.,
                    y: rect.height * self.k / 2.,
                    paint,
                    ink,
                    size,
                };
                out.push_str(&a.field(&mut self.ids, f, value));
            }
        }
    }
}
