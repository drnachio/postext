//! Elements of every design a configuration draws: running heads, heading
//! openers, part pages, contents rows, page decorations and boxes.
use super::{Review, head, items, quoted, share, string};
use serde_json::Value;

const SIDE_POSITIONS: &str = "start center end";
const BLEND_MODES: &str = "normal multiply screen overlay darken lighten color-dodge color-burn hard-light soft-light \
    difference exclusion hue saturation color luminosity";
const FILL_RULES: &str = "nonzero evenodd";
const CAPS: &str = "none dot arrow ring bar";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Running heads and feet, printed on pages with fenced text.
    Furniture,
    /// Page template artwork, the one place connectors join frames.
    Decoration { module: bool },
    /// Headings, part pages, contents rows and boxes.
    Other,
}

/// One list of elements and where it is written.
struct Slot<'a> {
    path: String,
    kind: Kind,
    elements: &'a Value,
}

impl<'a> Slot<'a> {
    fn each(&self) -> impl Iterator<Item = (String, &'a Value)> {
        items(self.elements)
            .filter(|(_, element)| element.is_object())
            .map(|(i, element)| (format!("{}.elements[{i}]", self.path), element))
    }
}

/// Every design slot, the book's before the viewer's overrides.
fn slots(settings: &Value) -> Vec<Slot<'_>> {
    let mut out = Vec::new();
    for (c, prefix) in [(settings, ""), (&settings["htmlViewer"]["overrides"], "htmlViewer.overrides.")] {
        level(c, prefix, &mut out);
    }
    out
}

fn level<'a>(c: &'a Value, prefix: &str, out: &mut Vec<Slot<'a>>) {
    let mut add = |slot: &'a Value, path: String, kind: Kind| {
        if slot["elements"].is_array() {
            out.push(Slot { path, kind, elements: &slot["elements"] });
        }
    };
    add(&c["header"], format!("{prefix}header"), Kind::Furniture);
    add(&c["footer"], format!("{prefix}footer"), Kind::Furniture);
    for (i, style) in items(&c["headings"]["levels"]) {
        let path = format!("{prefix}headings.levels[{i}].advancedDesign.slot");
        add(&style["advancedDesign"]["slot"], path, Kind::Other);
    }
    for (i, style) in items(&c["headingStyles"]) {
        let owner = format!("{prefix}headingStyles[{i}]");
        add(&style["advancedDesign"]["slot"], format!("{owner}.advancedDesign.slot"), Kind::Other);
        add(&style["header"], format!("{owner}.header"), Kind::Furniture);
        add(&style["footer"], format!("{owner}.footer"), Kind::Furniture);
    }
    for (i, template) in items(&c["pageTemplates"]) {
        let owner = format!("{prefix}pageTemplates[{i}]");
        let sides = &template["variants"];
        for (page, at) in [
            (template, owner.clone()),
            (&sides["recto"], format!("{owner}.variants.recto")),
            (&sides["verso"], format!("{owner}.variants.verso")),
        ] {
            let kind = Kind::Decoration { module: template["role"] == "module" };
            add(&page["decoration"], format!("{at}.decoration"), kind);
            add(&page["header"], format!("{at}.header"), Kind::Furniture);
            add(&page["footer"], format!("{at}.footer"), Kind::Furniture);
        }
    }
    add(&c["parts"]["design"], format!("{prefix}parts.design"), Kind::Other);
    add(&c["parts"]["versoDesign"], format!("{prefix}parts.versoDesign"), Kind::Other);
    add(&c["toc"]["parts"]["design"], format!("{prefix}toc.parts.design"), Kind::Other);
    for (i, style) in items(&c["calloutStyles"]) {
        add(&style["design"]["slot"], format!("{prefix}calloutStyles[{i}].design.slot"), Kind::Other);
    }
}

/// Whether path data cannot be drawn.
pub(super) fn path_fails(data: &str) -> bool {
    crate::paint::parse_path_data(data).is_err()
}

/// A view box is two positive lengths.
fn view_box_fails(value: &Value) -> bool {
    !value.as_array().is_some_and(|v| v.len() == 2 && v.iter().all(|n| n.as_f64().is_some_and(|n| n > 0.)))
}

/// Whether a connector joins a point inside a picture, which puts it over
/// the text unless the design says otherwise.
fn anchored(element: &Value) -> bool {
    let named = |end: &Value| end["anchor"].as_str().is_some_and(|a| !a.trim().is_empty());
    named(&element["from"]) || named(&element["to"]) || items(&element["to"]).any(|(_, end)| named(end))
}

impl Review {
    /// Each family of checks reads every slot before the next one starts,
    /// as the public checker orders its report.
    pub(super) fn designs(&mut self, settings: &Value) {
        let slots = slots(settings);
        let each = || slots.iter().flat_map(Slot::each);
        let kinds = || slots.iter().flat_map(|slot| slot.each().map(|(path, element)| (slot.kind, path, element)));
        for (path, element) in each() {
            self.placement(&element["placement"], &format!("{path}.placement"));
        }
        for (path, element) in each().filter(|(_, element)| element["kind"] == "path") {
            self.path_data(element.get("d"), format!("{path}.d"));
            self.view_box(element.get("viewBox"), format!("{path}.viewBox"));
            self.aspect(element, &path);
        }
        for slot in &slots {
            // In addition to running slots, page decorations, opening
            // titles and part sheets can query the first physical page.
            let first_page = slot.kind != Kind::Other
                || slot.path.ends_with(".advancedDesign.slot")
                || matches!(
                    slot.path.trim_start_matches("htmlViewer.overrides."),
                    "parts.design" | "parts.versoDesign"
                );
            for (path, element) in slot.each() {
                self.element_keys(element, &path, first_page);
            }
        }
        for (path, element) in each() {
            self.link(element.get("link"), format!("{path}.link"));
        }
        for (path, element) in each().filter(|(_, e)| e["kind"] != "connector" && e["kind"] != "cut") {
            self.compositing(element, &path);
        }
        self.box_shapes(settings);
        for (path, element) in each() {
            for key in ["style", "box"] {
                let shape = &element[key];
                let at = format!("{path}.{key}");
                self.box_keys(
                    &shape["borderRadius"],
                    &shape["borderSides"],
                    &format!("{at}.borderRadius"),
                    &format!("{at}.borderSides"),
                );
            }
        }
        for (kind, path, element) in kinds().filter(|(.., element)| element["kind"] == "connector") {
            if matches!(kind, Kind::Decoration { .. }) {
                self.connector(element, &path);
            } else {
                self.bad(format!("{path}.kind"), "connector", "");
            }
        }
        for (kind, path, element) in kinds().filter(|(.., element)| element["kind"] == "text") {
            let Kind::Decoration { module } = kind else { continue };
            self.choice(element.get("overlap"), format!("{path}.overlap"), "check allow", "check");
            if let Some(over) = element.get("over").filter(|v| !v.is_boolean()) {
                self.bad(format!("{path}.over"), string(over), if module { "true" } else { "false" });
            }
        }
        for (kind, path, element) in kinds() {
            for key in ["when", "unless"] {
                let Some(value) = element.get(key) else { continue };
                let named = value.as_str().is_some_and(|v| !v.trim().is_empty());
                if !named || kind == Kind::Other {
                    self.bad(format!("{path}.{key}"), quoted(value), "");
                }
            }
        }
    }

    fn placement(&mut self, placement: &Value, path: &str) {
        self.position(placement["anchor"].get("at"), format!("{path}.anchor.at"), "");
        for key in ["width", "height", "maxWidth"] {
            let size = &placement["size"][key];
            if size.get("to").is_none() {
                continue;
            }
            // A size drawn to a neighbour has to say to which edge.
            let edge = size.get("edge");
            let at = format!("{path}.size.{key}.edge");
            match edge {
                None => self.bad(at, "undefined", "fill"),
                edge => self.choice(edge, at, "top bottom left right center", "fill"),
            }
        }
    }

    /// A point along a side: a word, or a share from zero to one.
    fn position(&mut self, value: Option<&Value>, path: String, used: &str) {
        match value.and_then(Value::as_f64) {
            Some(n) if (0. ..=1.).contains(&n) => {}
            Some(n) => self.bad(path, n.to_string(), &share(n)),
            None => self.choice(value, path, SIDE_POSITIONS, used),
        }
    }

    fn path_data(&mut self, data: Option<&Value>, path: String) {
        const SAMPLE: usize = 60;
        if data.and_then(Value::as_str).is_some_and(|d| !path_fails(d)) {
            return;
        }
        let text = data.map_or_else(|| "undefined".to_owned(), string);
        let long = text.chars().count() > SAMPLE;
        self.bad(path, if long { head(&text, SAMPLE - 1) + "…" } else { text }, "");
    }

    fn view_box(&mut self, value: Option<&Value>, path: String) {
        if let Some(value) = value.filter(|v| view_box_fails(v)) {
            self.bad(path, value.to_string(), "");
        }
    }

    fn aspect(&mut self, element: &Value, path: &str) {
        let at = format!("{path}.preserveAspectRatio");
        self.choice(element.get("preserveAspectRatio"), at, "none meet", "none");
    }

    fn link(&mut self, link: Option<&Value>, path: String) {
        let Some(link) = link else { return };
        let Some(address) = link.as_str().map(str::trim) else {
            return self.bad(path, link.to_string(), "");
        };
        // A placeholder is an address only on the page it is printed.
        if !address.is_empty() && !address.contains('{') && crate::layout::destination(address).is_none() {
            self.bad(path, address, "");
        }
    }

    fn stroke(&mut self, element: &Value, path: &str) {
        self.opacity(element.get("fillOpacity"), format!("{path}.fillOpacity"));
        self.opacity(element.get("strokeOpacity"), format!("{path}.strokeOpacity"));
        self.choice(element.get("fillRule"), format!("{path}.fillRule"), FILL_RULES, "nonzero");
        self.choice(element.get("cap"), format!("{path}.cap"), "butt round square", "butt");
        self.choice(element.get("join"), format!("{path}.join"), "miter round bevel", "miter");
    }

    fn compositing(&mut self, element: &Value, path: &str) {
        self.opacity(element.get("opacity"), format!("{path}.opacity"));
        self.choice(element.get("blendMode"), format!("{path}.blendMode"), BLEND_MODES, "normal");
        let clip = &element["clip"];
        self.choice(clip.get("kind"), format!("{path}.clip.kind"), "rect path", "rect");
        if clip["kind"] == "path" {
            self.path_data(clip.get("d"), format!("{path}.clip.d"));
            self.view_box(clip.get("viewBox"), format!("{path}.clip.viewBox"));
            self.choice(clip.get("fillRule"), format!("{path}.clip.fillRule"), FILL_RULES, "nonzero");
        }
        if element["kind"] == "path" {
            self.stroke(element, path);
        } else if element["kind"] == "pathGroup" && element["paths"].is_array() {
            self.view_box(element.get("viewBox"), format!("{path}.viewBox"));
            self.aspect(element, path);
            for (i, item) in items(&element["paths"]).filter(|(_, item)| item.is_object()) {
                let at = format!("{path}.paths[{i}]");
                self.path_data(item.get("d"), format!("{at}.d"));
                self.opacity(item.get("opacity"), format!("{at}.opacity"));
                self.choice(item.get("blendMode"), format!("{at}.blendMode"), BLEND_MODES, "normal");
                self.stroke(item, &at);
            }
        }
    }

    fn connector(&mut self, element: &Value, path: &str) {
        self.choice(element.get("routing"), format!("{path}.routing"), "straight elbow tree", "elbow");
        self.choice(element.get("startCap"), format!("{path}.startCap"), CAPS, "none");
        self.choice(element.get("endCap"), format!("{path}.endCap"), CAPS, "none");
        self.opacity(element.get("opacity"), format!("{path}.opacity"));
        if let Some(over) = element.get("over").filter(|v| !v.is_boolean()) {
            self.bad(format!("{path}.over"), string(over), if anchored(element) { "true" } else { "false" });
        }
        self.connector_end(&element["from"], &format!("{path}.from"));
        self.connector_end(&element["to"], &format!("{path}.to"));
        for (i, end) in items(&element["to"]) {
            self.connector_end(end, &format!("{path}.to[{i}]"));
        }
    }

    fn connector_end(&mut self, end: &Value, path: &str) {
        self.choice(end.get("side"), format!("{path}.side"), "top bottom left right start end", "");
        if let Some(anchor) = end.get("anchor")
            && anchor.as_str().is_none_or(|a| a.trim().is_empty())
        {
            self.bad(format!("{path}.anchor"), string(anchor), "");
        }
        self.position(end.get("at"), format!("{path}.at"), "center");
    }

    fn element_keys(&mut self, element: &Value, path: &str, first_page: bool) {
        const COMMON: &str = "kind id parity pages when unless pin";
        const PLACED: &str = "kind id parity pages when unless pin opacity blendMode rotate clip mask avoidOverlapWith \
            reserve placement link";
        const PATH: &str = "d fill fillOpacity fillRule stroke strokeOpacity width dash cap join";
        let Some(kind) = element["kind"].as_str() else {
            if element.get("kind").is_none() && element["remove"] == true {
                self.keys(element, path, "id remove");
            }
            return;
        };
        let mut known = match kind {
            "text" => format!(
                "{PLACED} content fontFamily figureStyle fontSize fontWeight italic color align direction verticalAlign \
                 lineHeight letterSpacing overflow hyphenate textTransform box dropCap paragraphIndent inlineMarks \
                 stroke dotted repeat writingMode over overlap"
            ),
            "rule" => format!("{PLACED} direction color thickness"),
            "box" => format!("{PLACED} style over"),
            "image" => format!("{PLACED} resourceId decorative fit focus crop slice over"),
            "path" => format!("{PLACED} {PATH} viewBox preserveAspectRatio over"),
            "pathGroup" => format!("{PLACED} viewBox preserveAspectRatio paths over"),
            "connector" => {
                format!("{COMMON} from to routing radius trunk color opacity width dash startCap endCap capSize over")
            }
            "cut" => format!("{COMMON} placement die d viewBox preserveAspectRatio leaves wrap process"),
            _ => return,
        };
        if first_page {
            known.push_str(" hideOnFirstPage");
        }
        self.keys(element, path, &known);
        // Connectors have endpoints, and inherited slot patches can
        // change a single field without supplying a new element.
        if kind != "connector" && element["id"].is_string() {
            let at = &element["placement"];
            if !at.is_object() {
                self.bad(format!("{path}.placement"), string(at), "top-left of container");
            } else if !at["anchor"].is_object() {
                self.bad(format!("{path}.placement.anchor"), string(&at["anchor"]), "top-left of container");
            }
            if kind == "text" && !element["content"].is_string() {
                self.bad(format!("{path}.content"), string(&element["content"]), "empty text");
            }
        }
        let placement = &element["placement"];
        let at = format!("{path}.placement");
        self.keys(placement, &at, "anchor offset size");
        self.keys(&placement["anchor"], &format!("{at}.anchor"), "to edge at");
        self.keys(&placement["offset"], &format!("{at}.offset"), "x y");
        let size = &placement["size"];
        self.keys(size, &format!("{at}.size"), "width height maxWidth minHeight");
        for key in ["width", "height", "maxWidth", "minHeight"] {
            if size[key].get("to").is_some() {
                self.keys(&size[key], &format!("{at}.size.{key}"), "to edge");
            } else if let Some(unit) = size[key].get("unit")
                && unit.as_str().is_none_or(|u| crate::style::length_px(1., u, 1., 1.).is_err())
            {
                let used = if unit.is_string() { "0px" } else { "px" };
                self.bad(format!("{at}.size.{key}.unit"), string(unit), used);
            }
        }
        match kind {
            "image" => self.keys(&element["slice"], &format!("{path}.slice"), "top right bottom left edges center"),
            "pathGroup" => {
                for (i, item) in items(&element["paths"]) {
                    self.keys(item, &format!("{path}.paths[{i}]"), &format!("{PATH} opacity blendMode"));
                }
            }
            "connector" => {
                const END: &str = "to side at gap anchor";
                self.keys(&element["from"], &format!("{path}.from"), END);
                self.keys(&element["to"], &format!("{path}.to"), END);
                for (i, end) in items(&element["to"]) {
                    self.keys(end, &format!("{path}.to[{i}]"), END);
                }
            }
            "text" => {
                self.box_style_keys(&element["box"], &format!("{path}.box"));
                for (part, known) in [
                    ("dropCap", "lines fontFamily fontWeight fontSize color gap"),
                    ("stroke", "width color hollow"),
                    ("dotted", "spacing size"),
                    ("repeat", "gap count"),
                ] {
                    self.keys(&element[part], &format!("{path}.{part}"), known);
                }
            }
            "box" => self.box_style_keys(&element["style"], &format!("{path}.style")),
            _ => {}
        }
    }

    fn box_style_keys(&mut self, style: &Value, path: &str) {
        self.keys(style, path, "backgroundColor borderColor borderWidth borderRadius borderSides padding");
        self.keys(&style["padding"], &format!("{path}.padding"), "top right bottom left");
    }
}

/// Every element that a page fence can turn on or off, and every
/// attribute that an element prints: its path, `when`, `unless` or
/// `attr`, and the name of the attribute.
pub(crate) fn fence_attributes(settings: &Value) -> Vec<(String, &'static str, &str)> {
    let slots = slots(settings);
    let mut out = Vec::new();
    for (path, element) in slots.iter().filter(|slot| slot.kind != Kind::Other).flat_map(Slot::each) {
        for key in ["when", "unless"] {
            if let Some(name) = element[key].as_str().map(str::trim).filter(|name| !name.is_empty()) {
                out.push((format!("{path}.{key}"), key, name));
            }
        }
    }
    for (path, element) in slots.iter().flat_map(Slot::each) {
        printed(element, &path, &mut out);
    }
    out
}

fn printed<'a>(node: &'a Value, path: &str, out: &mut Vec<(String, &'static str, &'a str)>) {
    match node {
        Value::String(text) => {
            for piece in text.split("{attr.").skip(1) {
                let name = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-');
                if let Some((key, _)) = piece.split_once('}')
                    && !key.is_empty()
                    && key.chars().all(name)
                {
                    out.push((path.to_owned(), "attr", key));
                }
            }
        }
        Value::Array(list) => list.iter().enumerate().for_each(|(i, v)| printed(v, &format!("{path}[{i}]"), out)),
        Value::Object(map) => map.iter().for_each(|(k, v)| printed(v, &format!("{path}.{k}"), out)),
        _ => (),
    }
}
