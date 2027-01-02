//! Validation of authored settings, before inheritance and repair.
use super::{Findings, Issue, array, nonempty, string, written};
use serde_json::Value;

const TEMPLATE: &str = "id name extends spread gutter variants role page area grid frames groups decoration header footer overflowTemplate bodyStyle palette width grow shrink";
const PATCH: &str = "page area grid frames groups decoration header footer overflowTemplate bodyStyle palette";
const FRAME: &str = "name placement grid width height minWidth maxWidth minHeight maxHeight style layer rotate path pathUnit pathSegment pathAlign pathFit verticalAlign columns columnGap padding exclude wrap flow next takes pin grow shrink priority growWith fit overflow optional crossGutter writingMode direction rules look overlap remove";
const GROUP: &str = "name kind frames gap placement grid align remove columns columnGap rowGap rowAlign repeat modules overflow within templates";
const LABEL: &str = "id name paragraphStyle fontFamily fontSize fontWeight fontStyle color textTransform letterSpacing halo background padding minScale writingMode overlap align border radius kind leader";
const MODES: &str = "horizontal-tb vertical-rl";

impl Findings {
    fn page(&mut self, v: &Value, path: &str) {
        if !v.is_object() {
            self.bad(path.into(), string(v), "");
            return;
        }
        self.keys(v, path, "sizePreset width height margins");
        if let Some(raw) = v.get("sizePreset")
            && !crate::style::trim::names().any(|name| raw == name)
        {
            let issue = Issue::new("unknownConfigValue", format!("{path}/sizePreset"), string(raw), "custom");
            self.push(if raw.is_string() { issue.suggest(crate::style::trim::names()) } else { issue });
        }
        for key in ["width", "height"] {
            if let Some(size) = v.get(key)
                && !(size["value"].as_f64().is_some_and(|n| n > 0.) && size["unit"].is_string())
            {
                self.bad(format!("{path}/{key}"), size.to_string(), "");
            }
        }
        if let Some(margins) = v.get("margins") {
            let p = format!("{path}/margins");
            if margins.is_object() {
                self.keys(margins, &p, "top bottom left right mirror");
            } else {
                self.bad(p, string(margins), "");
            }
        }
    }

    pub(super) fn patch(&mut self, v: &Value, path: &str, side: Option<&str>) {
        self.keys(v, path, if side.is_some() { PATCH } else { TEMPLATE });
        if let Some(page) = v.get("page") {
            self.page(page, &format!("{path}/page"));
        }
        self.choice(v, path, "area", "content trim bleed", "content");
        self.keys(&v["grid"], &format!("{path}/grid"), "columns rows columnGap rowGap");
        self.keys(&v["decoration"], &format!("{path}/decoration"), "elements");
        for kind in ["frames", "groups"] {
            for (i, item) in array(&v[kind]).iter().enumerate() {
                let p = format!("{path}/{kind}/{i}");
                if !self.id(item, "name", &p) {
                    continue;
                }
                self.keys(item, &p, if kind == "frames" { FRAME } else { GROUP });
                self.placement(&item["placement"], &format!("{p}/placement"));
                self.keys(&item["grid"], &format!("{p}/grid"), "col row cols rows");
                if kind == "frames" {
                    self.frame(item, &p);
                } else {
                    self.group(item, &p);
                }
            }
        }
        if let Some(side) = side {
            let never = if side == "recto" { "even" } else { "odd" };
            for field in ["header", "footer", "decoration"] {
                for (i, e) in array(&v[field]["elements"]).iter().enumerate() {
                    if e["parity"] == never {
                        self.bad(format!("{path}/{field}/elements/{i}/parity"), never, "");
                    }
                }
            }
        }
    }

    fn placement(&mut self, v: &Value, path: &str) {
        if !v.is_object() {
            return;
        }
        self.keys(v, path, "anchor offset size");
        self.keys(&v["anchor"], &format!("{path}/anchor"), "to edge at");
        self.keys(&v["offset"], &format!("{path}/offset"), "x y");
        let s = &v["size"];
        let keys = "width height maxWidth minHeight";
        self.keys(s, &format!("{path}/size"), keys);
        for key in keys.split_ascii_whitespace() {
            if s[key].get("to").is_some() {
                self.keys(&s[key], &format!("{path}/size/{key}"), "to edge");
            }
        }
    }

    fn look(&mut self, v: &Value, path: &str, named: bool) {
        if !v.is_object() {
            return;
        }
        self.keys(
            v,
            path,
            if named {
                "background border stripe icon marker titleStyle body label id name"
            } else {
                "background border stripe icon marker titleStyle body label"
            },
        );
        for key in ["border", "stripe", "icon", "marker", "titleStyle", "body", "label"] {
            let fields = match key {
                "label" => "color background rule",
                "marker" => "color rule",
                "body" => "color boldColor italicColor letterSpacing wordSpacing minWordSpacing maxWordSpacing",
                _ => "color",
            };
            self.keys(&v[key], &format!("{path}/{key}"), fields);
            if matches!(key, "marker" | "label") {
                self.keys(&v[key]["rule"], &format!("{path}/{key}/rule"), "color");
            }
        }
    }
    fn frame(&mut self, v: &Value, path: &str) {
        if let Some(raw) = v.get("path")
            && crate::paragraph::baseline::Baseline::frame(v).is_none()
        {
            if let Some(segment) = v.get("pathSegment") {
                self.bad(format!("{path}/pathSegment"), string(segment), "");
            } else {
                self.bad(format!("{path}/path"), string(raw), "");
            }
        }
        for (key, names) in [
            ("pathSegment", "start end reverse transform"),
            ("fit", "shrinkText minScale scaleImages imageMinScale preferContinue"),
            ("overflow", "continueIn mark fromMark"),
            ("padding", "top right bottom left"),
            ("rules", "every color width inset"),
        ] {
            self.keys(&v[key], &format!("{path}/{key}"), names);
        }
        self.look(&v["look"], &format!("{path}/look"), false);
        for (k, allowed, used) in [
            ("verticalAlign", "top middle bottom justify", "top"),
            ("pathAlign", "start center end", "start"),
            ("pathUnit", "px pt", "px"),
            ("pathFit", "none tracking shrink", "none"),
            ("exclude", "none push", "none"),
            ("wrap", "box contour", "box"),
            ("overlap", "check allow", "check"),
            ("takes", "h1 h2 h3 h4 h5 h6 toc", ""),
            ("writingMode", MODES, ""),
            ("direction", "ltr rtl", ""),
        ] {
            self.choice(v, path, k, allowed, used);
        }
        if let Some(g) = v.get("growWith")
            && g != "children"
        {
            if let Some(a) = g.as_array() {
                for (k, n) in a.iter().enumerate() {
                    if n.as_str().is_none_or(|s| s.trim().is_empty()) {
                        self.bad(format!("{path}/growWith/{k}"), string(n), "");
                    }
                }
            } else {
                let issue = Issue::new("unknownConfigValue", format!("{path}/growWith"), written(g), "");
                self.push(if g.is_string() { issue.suggest(["children"]) } else { issue });
            }
        }
    }

    fn group(&mut self, v: &Value, path: &str) {
        self.choice(v, path, "kind", "stack row grid", "stack");
        self.choice(v, path, "align", "start center end space-between", "start");
        self.choice(v, path, "rowAlign", "start center end stretch", "stretch");
        if let Some(n) = v.get("columns")
            && n.as_f64().is_none_or(|n| n < 1.)
        {
            self.bad(format!("{path}/columns"), string(n), "1");
        }
        self.keys(&v["repeat"], &format!("{path}/repeat"), "frames max");
        if let Some(n) = v["repeat"].get("max")
            && n.as_f64().is_none_or(|n| n < 1.)
        {
            self.bad(format!("{path}/repeat/max"), string(n), "");
        }
        self.keys(&v["overflow"], &format!("{path}/overflow"), "continueIn");
        if let Some(m) = v.get("modules")
            && !m.is_boolean()
        {
            self.bad(format!("{path}/modules"), string(m), "false");
        }
        let modules = v["modules"] == true;
        let list = |v: &Value| array(v).iter().map(string).collect::<Vec<_>>().join(", ");
        if modules && !array(&v["frames"]).is_empty() {
            self.bad(format!("{path}/frames"), list(&v["frames"]), "");
        }
        if modules && v["repeat"].is_object() {
            self.bad(format!("{path}/repeat"), written(&v["repeat"]), "");
        }
        let nested = modules && nonempty(&v["within"]).is_some() && v["within"] != v["name"];
        if let Some(parent) = v.get("within")
            && !nested
        {
            self.bad(format!("{path}/within"), string(parent), "");
        }
        if let Some(t) = v.get("templates")
            && !(nested && t.as_array().is_some_and(|a| a.iter().all(Value::is_string)))
        {
            self.bad(format!("{path}/templates"), if t.is_array() { list(t) } else { string(t) }, "");
        }
        if let Some(dest) = v["overflow"].get("continueIn")
            && !(modules && !nested && dest.as_str().is_some_and(|s| s == "next-page" || s.starts_with("template:")))
        {
            self.bad(format!("{path}/overflow/continueIn"), string(dest), "");
        }
    }
    fn leader(&mut self, v: &Value, path: &str) {
        if !v.is_object() {
            return;
        }
        self.keys(v, path, "color opacity width dash startCap endCap capSize routing");
        self.choice(v, path, "startCap", "none dot arrow ring bar", "none");
        self.choice(v, path, "endCap", "none dot arrow ring bar", "dot");
        self.choice(v, path, "routing", "straight elbow", "straight");
        if let Some(op) = v.get("opacity")
            && op.as_f64().is_none_or(|n| !(0.0..=1.).contains(&n))
        {
            self.bad(format!("{path}/opacity"), string(op), &op.as_f64().unwrap_or(1.).clamp(0., 1.).to_string());
        }
    }
    pub(super) fn labels(&mut self, v: &Value) {
        for (i, s) in array(&v["labelStyles"]).iter().enumerate() {
            let p = format!("/labelStyles/{i}");
            if !self.id(s, "id", &p) {
                continue;
            }
            self.keys(s, &p, LABEL);
            for (k, allowed, used) in [
                ("fontStyle", "normal italic", "normal"),
                ("textTransform", "none uppercase", "none"),
                ("writingMode", MODES, "horizontal-tb"),
                ("overlap", "check allow", "check"),
                ("align", "start center end", ""),
                ("kind", "legend", ""),
            ] {
                self.choice(s, &p, k, allowed, used);
            }
            self.keys(&s["border"], &format!("{p}/border"), "color width");
            self.leader(&s["leader"], &format!("{p}/leader"));
        }
        for (i, s) in array(&v["frameLooks"]).iter().enumerate() {
            let p = format!("/frameLooks/{i}");
            if self.id(s, "id", &p) {
                self.look(s, &p, true);
            }
        }
    }
    pub(super) fn resources(&mut self, v: &Value, resources: &[Value]) {
        let styles = array(&v["labelStyles"]).iter().filter_map(|s| s["id"].as_str()).collect::<Vec<_>>();
        for (i, r) in resources.iter().enumerate() {
            for (j, a) in array(&r["anchors"]).iter().enumerate() {
                let path = format!("/resources/{i}/anchors/{j}");
                if let Some(at) = a.get("labelAt")
                    && !(at["x"].is_number() && at["y"].is_number())
                {
                    self.bad(format!("{path}/labelAt"), at.to_string(), "");
                }
                if let Some(l) = a.get("leader") {
                    let lp = format!("{path}/leader");
                    if !l.is_boolean() && !l.is_object() {
                        self.bad(lp, string(l), "");
                    } else {
                        self.leader(l, &lp);
                    }
                }
                if let Some(id) = a["style"].as_str()
                    && !styles.contains(&id)
                {
                    let mut w = Issue::new("labelStyleUnknown", format!("{path}/style"), id, "").suggest(&styles);
                    w.resource_id = r["id"].as_str().map(str::to_owned);
                    self.push(w);
                }
            }
        }
    }
}
