//! Words of closed lists in the plain sections: text, links, notes, line
//! numbers, code, comics, print and the viewers.
use super::{Review, SettingNotice, closest, fields, items, share, string};
use crate::language::tag::{normalized, parts};
use serde_json::Value;

const FIGURES: &str = "default oldstyle lining tabular proportional oldstyle-tabular oldstyle-proportional \
    lining-tabular lining-proportional";
const TRANSFORMS: &str = "none uppercase";

/// The words a balloon style starts from, by built-in identifier:
/// shape, tail, target, position and alignment.
fn balloon(id: &str) -> [&'static str; 5] {
    match id {
        "thought" => ["cloud", "bubbles", "head", "auto", "center"],
        "shout" => ["burst", "wedge", "mouth", "auto", "center"],
        "radio" => ["electric", "zigzag", "mouth", "auto", "center"],
        "caption" => ["rectangle", "none", "mouth", "top-start", "start"],
        "inner" => ["rounded", "none", "mouth", "auto", "start"],
        "note" => ["rectangle", "none", "mouth", "bottom-end", "start"],
        "sfx" => ["none", "none", "mouth", "auto", "center"],
        _ => ["oval", "curved", "mouth", "auto", "center"],
    }
}

/// A word of the list, or the fallback in its place.
fn known<'a>(value: &'a Value, list: &str, fallback: &'a str) -> &'a str {
    value.as_str().filter(|v| super::words(list).any(|w| w == *v)).unwrap_or(fallback)
}

impl Review {
    pub(super) fn choices(&mut self, c: &Value) {
        self.text(c);
        self.figures(c);
        self.links(c);
        self.comics(&c["comics"]);
        self.screens(c);
        self.line_numbers(c);
        self.resource_types(c);
        let code = &c["codeStyle"];
        self.choice(code.get("overflow"), "codeStyle.overflow", "wrap shrink clip", "wrap");
        self.choice(code.get("highlight"), "codeStyle.highlight", "builtin none", "builtin");
        self.choice(code.get("span"), "codeStyle.span", "column page", "column");
        self.tab_stops(c);
        self.drop_caps(c, "");
        self.drop_caps(&c["htmlViewer"]["overrides"], "htmlViewer.overrides.");
        if let Some(value) = c.get("numerals").filter(|v| *v != "auto")
            && value.as_str().and_then(crate::DigitSystem::from_name).is_none()
        {
            let used = crate::DigitSystem::resolve(None, c["locale"].as_str().unwrap_or("en")).name();
            self.0.push(SettingNotice::new("unknownNumerals", "numerals", string(value), used));
        }
    }

    fn text(&mut self, c: &Value) {
        let tag = normalized(c["locale"].as_str().unwrap_or("en"));
        let parts = parts(&tag);
        let arabic = matches!(parts.script, "arab" | "aran");
        let body = &c["bodyText"];
        self.plain(c.get("direction"), "direction", "auto ltr rtl", if parts.rtl() { "rtl" } else { "ltr" });
        let emphasis = if arabic { "bold" } else { "italic" };
        self.plain(body.get("emphasis"), "bodyText.emphasis", "auto italic bold color overline", emphasis);
        self.plain(body.get("tashkil"), "bodyText.tashkil", "keep strip strip-vowels", "keep");
        self.plain(body.get("kashida"), "bodyText.kashida", "auto none", if arabic { "auto" } else { "none" });
        self.plain(body.get("kashidaPatterns"), "bodyText.kashidaPatterns", "auto naskh simple nastaliq", "auto");
        for path in [
            "bodyText.shortListSplit",
            "bodyText.stacks",
            "bodyText.citationBreaks",
            "bodyText.operatorBreaks",
            "bodyText.wordTies",
            "bodyText.hyphenation.ladders",
            "bodyText.hyphenation.lastWord",
            "layout.openerFloats",
        ] {
            let value = path.split('.').try_fold(c, |node, key| node.get(key));
            self.plain(value, path, "allow warn avoid", "allow");
        }
    }

    fn figures(&mut self, c: &Value) {
        let mut check = |node: &Value, path: String| {
            self.plain(node.get("figureStyle"), format!("{path}.figureStyle"), FIGURES, "default");
        };
        check(&c["bodyText"], "bodyText".into());
        check(&c["headings"], "headings".into());
        let lists: [(&Value, &str); 3] = [
            (&c["headings"]["levels"], "headings.levels"),
            (&c["headingStyles"], "headingStyles"),
            (&c["paragraphStyles"], "paragraphStyles"),
        ];
        for (list, name) in lists {
            for (i, style) in items(list) {
                check(style, format!("{name}[{i}]"));
            }
        }
        check(&c["tableStyle"], "tableStyle".into());
        for (i, style) in items(&c["tableStyles"]) {
            check(style, format!("tableStyles[{i}]"));
        }
        check(&c["captionStyle"], "captionStyle".into());
        if let Some(head) = c["toc"]["groups"].get("head") {
            let level = head.as_f64().or_else(|| head.as_str().and_then(|s| s.trim().parse().ok()));
            if head != "part" && !level.is_some_and(|n| n.fract() == 0. && (1. ..=6.).contains(&n)) {
                self.bad("toc.groups.head", string(head), "part");
            }
        }
        for (list, name) in &lists[..2] {
            for (i, style) in items(list) {
                let path = format!("{name}[{i}].numberPosition");
                self.plain(style.get("numberPosition"), path, "before replace", "before");
            }
        }
    }

    fn links(&mut self, c: &Value) {
        let vertical = c["layout"]["writingMode"] == "vertical-rl";
        if c["footnotes"]["placement"] == "spread" && !vertical {
            self.bad("footnotes.placement", "spread", "column");
        }
        let links = &c["links"];
        for (key, list, used) in [
            ("print", "none inline notes", "none"),
            ("show", "url qr both", "url"),
            ("urlDisplay", "full short", "full"),
            ("repeat", "every first", "every"),
            ("visibleUrls", "skip note", "skip"),
        ] {
            self.plain(links.get(key), format!("links.{key}"), list, used);
        }
        let qr = &links["qr"];
        self.plain(qr.get("errorCorrection"), "links.qr.errorCorrection", "L M Q H", "M");
        self.plain(qr.get("side"), "links.qr.side", "start end", "end");
        if vertical
            && links["print"] == "notes"
            && let Some(show) = links["show"].as_str().filter(|s| matches!(*s, "qr" | "both"))
        {
            self.bad("links.show", show, "url");
        }
    }

    fn screens(&mut self, c: &Value) {
        let print = &c["print"];
        self.plain(print.get("standard"), "print.standard", "none pdfx1a pdfx4", "none");
        if let Some(profile) = print.get("outputProfile") {
            let found = match profile.as_str() {
                Some("custom") => print["customProfile"].as_str().is_some_and(|s| !s.is_empty()),
                Some(id) => crate::color::PressProfile::find(id).is_some(),
                None => false,
            };
            if !found {
                self.bad("print.outputProfile", string(profile), "fogra39");
            }
        }
        self.plain(print.get("renderingIntent"), "print.renderingIntent", "relative perceptual", "relative");
        self.plain(c["contrast"].get("level"), "contrast.level", "AA AAA", "AA");
        self.plain(c["contrast"].get("mode"), "contrast.mode", "auto screen print both", "auto");
        for key in ["pageGap", "rowGap"] {
            let Some(value) = c["canvasViewer"].get(key) else { continue };
            let n = value.as_f64();
            if !n.is_some_and(|n| n.fract() == 0. && (0. ..=200.).contains(&n)) {
                let used = n.map_or(24., |n| n.round().clamp(0., 200.));
                self.bad(format!("canvasViewer.{key}"), string(value), &used.to_string());
            }
        }
        for (key, used) in [("maxWords", "2"), ("maxChars", "24")] {
            if let Some(value) = c["checks"]["contentInConfig"].get(key)
                && !value.as_f64().is_some_and(|n| n.fract() == 0. && n >= 0.)
            {
                self.bad(format!("checks.contentInConfig.{key}"), string(value), used);
            }
        }
    }

    fn line_numbers(&mut self, c: &Value) {
        let numbers = &c["lineNumbers"];
        let restart = if numbers["count"] == "all" { "page" } else { "poem" };
        for (key, list, used) in [
            ("count", "verse all", "verse"),
            ("restart", "document chapter section page poem", restart),
            ("position", "outer inner left right start end side", "outer"),
            ("multiColumn", "each gutter outer-edges", "each"),
            ("align", "auto left right", "auto"),
        ] {
            self.choice(numbers.get(key), format!("lineNumbers.{key}"), list, used);
        }
        if numbers["enabled"] == true && c["layout"]["writingMode"] == "vertical-rl" {
            self.0.push(SettingNotice::new("lineNumbersUnsupported", "lineNumbers.enabled", "true", "false"));
        }
    }

    fn resource_types(&mut self, c: &Value) {
        for (i, kind) in items(&c["resourceTypes"]) {
            self.choice(kind.get("resetOn"), format!("resourceTypes[{i}].resetOn"), "never h1 h2 h3 h4 h5 h6", "h1");
            let Some(wrap) = kind["defaultPlacement"].get("wrap").filter(|v| *v != "none") else { continue };
            let path = format!("resourceTypes[{i}].defaultPlacement.wrap");
            let before = self.0.len();
            self.choice(Some(wrap), path.as_str(), "none left right start end", "none");
            if self.0.len() == before && c["layout"]["writingMode"] == "vertical-rl" {
                self.0.push(SettingNotice::new("wrapUnsupported", path, string(wrap), "none"));
            }
        }
    }

    fn tab_stops(&mut self, c: &Value) {
        let mut check = |stops: &Value, path: String| {
            for (i, stop) in items(stops).filter(|(_, stop)| stop.is_object()) {
                self.plain(stop.get("align"), format!("{path}[{i}].align"), "start end center decimal", "start");
                let position = &stop["position"];
                if !tab_position(position) {
                    let written = match stop.get("position") {
                        None => "undefined".to_owned(),
                        Some(v) if v.is_object() || v.is_array() || v.is_null() => v.to_string(),
                        Some(v) => string(v),
                    };
                    self.bad(format!("{path}[{i}].position"), written, "none");
                }
            }
        };
        check(&c["bodyText"]["tabStops"], "bodyText.tabStops".into());
        for (i, style) in items(&c["paragraphStyles"]) {
            check(&style["tabStops"], format!("paragraphStyles[{i}].tabStops"));
        }
        for (i, style) in items(&c["calloutStyles"]) {
            check(&style["body"]["tabStops"], format!("calloutStyles[{i}].body.tabStops"));
        }
    }

    fn drop_caps(&mut self, c: &Value, prefix: &str) {
        for (list, name) in [
            (&c["paragraphStyles"], "paragraphStyles"),
            (&c["headings"]["levels"], "headings.levels"),
            (&c["headingStyles"], "headingStyles"),
        ] {
            for (i, style) in items(list) {
                let cap = &style["dropCap"];
                let path = format!("{prefix}{name}[{i}].dropCap");
                self.choice(cap.get("punctuation"), format!("{path}.punctuation"), "with-cap hang text", "with-cap");
                let short = format!("{path}.shortParagraph");
                self.choice(cap.get("shortParagraph"), short, "reserve shrink skip", "reserve");
                let whole = |v: &Value| v.as_f64().filter(|n| *n >= 1.).map(f64::floor);
                let lines = whole(&cap["lines"]).unwrap_or(3.);
                for (key, used) in [("lines", 3.), ("sink", lines), ("characters", 1.)] {
                    if let Some(value) = cap.get(key).filter(|v| whole(v).is_none()) {
                        self.bad(format!("{path}.{key}"), string(value), &used.to_string());
                    }
                }
            }
        }
    }

    fn comics(&mut self, c: &Value) {
        const BORDERS: &str = "solid none rough";
        const FITS: &str = "cover contain";
        self.choice(c.get("readingDirection"), "comics.readingDirection", "auto ltr rtl", "auto");
        self.choice(c.get("artDirection"), "comics.artDirection", "ltr rtl", "ltr");
        let panel = &c["panel"];
        self.choice(panel.get("borderStyle"), "comics.panel.borderStyle", BORDERS, "solid");
        self.choice(panel.get("fit"), "comics.panel.fit", FITS, "cover");
        for (i, style) in items(&c["panelStyles"]) {
            let border = known(&panel["borderStyle"], BORDERS, "solid");
            self.choice(style.get("borderStyle"), format!("comics.panelStyles[{i}].borderStyle"), BORDERS, border);
            let fit = known(&panel["fit"], FITS, "cover");
            self.choice(style.get("fit"), format!("comics.panelStyles[{i}].fit"), FITS, fit);
        }
        let lettering = &c["lettering"];
        self.choice(lettering.get("writingMode"), "comics.lettering.writingMode", "auto horizontal vertical", "auto");
        self.choice(lettering.get("textTransform"), "comics.lettering.textTransform", TRANSFORMS, "none");
        // The two answers besides `auto` are booleans, never words.
        if let Some(stop) = lettering.get("dropFinalStop").filter(|v| !v.is_boolean() && *v != "auto") {
            let written = string(stop);
            let suggestion = closest(&written, ["auto", "true", "false"]);
            self.bad("comics.lettering.dropFinalStop", written, "auto");
            if let Some(last) = self.0.last_mut() {
                last.suggestion = suggestion;
            }
        }
        let join = "comics.lettering.joinSameSpeaker";
        self.choice(lettering.get("joinSameSpeaker"), join, "butt connector none", "butt");
        let case = known(&lettering["textTransform"], TRANSFORMS, "none");
        for (i, style) in items(&c["balloonStyles"]) {
            let base = balloon(style["id"].as_str().unwrap_or_default());
            let lists = [
                ("shape", "oval rounded rectangle cloud burst wavy electric none"),
                ("tail", "curved wedge bubbles zigzag none"),
                ("target", "mouth head"),
                ("position", "auto top-start top-end bottom-start bottom-end top bottom"),
                ("align", "center start"),
            ];
            for ((key, list), used) in lists.into_iter().zip(base) {
                self.choice(style.get(key), format!("comics.balloonStyles[{i}].{key}"), list, used);
            }
            let path = format!("comics.balloonStyles[{i}].textTransform");
            self.choice(style.get("textTransform"), path, TRANSFORMS, case);
        }
    }

    /// Labels of the box styles: where they stand and the sign beside them.
    pub(super) fn boxes(&mut self, c: &Value) {
        for (i, style) in items(&c["calloutStyles"]) {
            let icon = &style["label"]["icon"];
            if !icon.is_object() {
                continue;
            }
            let path = format!("calloutStyles[{i}].label.icon");
            self.keys(
                icon,
                &path,
                "kind resourceId width gap placement tint glyph fontFamily fontWeight scale color shape strokeWidth",
            );
            let glyph = icon["resourceId"].as_str().is_none_or(str::is_empty)
                && icon["glyph"].as_str().is_some_and(|g| !g.is_empty());
            let kind = if glyph { "glyph" } else { "resource" };
            self.choice(icon.get("kind"), format!("{path}.kind"), "resource glyph shape", kind);
            self.choice(icon.get("placement"), format!("{path}.placement"), "beside inside", "beside");
            self.choice(icon.get("shape"), format!("{path}.shape"), "ring dot", "ring");
            if let Some(scale) = icon.get("scale").filter(|v| !v.as_f64().is_some_and(|n| n > 0.)) {
                self.bad(format!("{path}.scale"), string(scale), "1");
            }
        }
    }

    /// Corners and sides of a box, and where its label sits.
    pub(super) fn box_shapes(&mut self, c: &Value) {
        const POSITIONS: &str = "top-right top-left top-start top-end bottom-right bottom-left bottom-start bottom-end";
        for (i, style) in items(&c["calloutStyles"]).filter(|(_, style)| style.is_object()) {
            let path = format!("calloutStyles[{i}]");
            self.box_keys(
                &style["borderRadius"],
                &style["border"]["sides"],
                &format!("{path}.borderRadius"),
                &format!("{path}.border.sides"),
            );
            let label = &style["label"];
            let below = label["position"].as_str().is_some_and(|p| p.starts_with("bottom-"));
            let used = if below { "bottom-left" } else { "top-left" };
            self.choice(label.get("position"), format!("{path}.label.position"), POSITIONS, used);
            if label["joined"] == true
                && let Some(offset) = label["offset"]["value"].as_f64().filter(|n| *n != 0.)
            {
                self.bad(format!("{path}.label.offset"), offset.to_string(), "0");
            }
        }
    }

    pub(super) fn box_keys(&mut self, radius: &Value, sides: &Value, radius_path: &str, sides_path: &str) {
        const SIDES: &str = "top right bottom left";
        if !(radius.get("value").is_some() && radius.get("unit").is_some()) {
            self.keys(radius, radius_path, "topLeft topRight bottomRight bottomLeft");
        }
        self.keys(sides, sides_path, SIDES);
        for (side, rule) in fields(sides).filter(|(side, _)| super::words(SIDES).any(|w| w == side.as_str())) {
            self.keys(rule, &format!("{sides_path}.{side}"), "enabled color width");
        }
    }

    /// An opacity outside zero to one, or no number at all.
    pub(super) fn opacity(&mut self, value: Option<&Value>, path: String) {
        let Some(value) = value else { return };
        match value.as_f64() {
            Some(n) if (0. ..=1.).contains(&n) => {}
            Some(n) => self.bad(path, n.to_string(), &share(n)),
            None => self.bad(path, string(value), "1"),
        }
    }
}

fn tab_position(value: &Value) -> bool {
    const UNITS: [&str; 7] = ["cm", "mm", "in", "pt", "px", "em", "rem"];
    if value.is_object() {
        return value["value"].is_number() && value["unit"].as_str().is_some_and(|u| UNITS.contains(&u));
    }
    let Some(text) = value.as_str().map(|s| s.trim().to_lowercase()) else { return false };
    let number = |s: &str| {
        let s = s.trim_end();
        s.ends_with(|c: char| c.is_ascii_digit())
            && s.bytes().all(|b| b.is_ascii_digit() || b == b'.')
            && s.parse::<f64>().is_ok()
    };
    if text == "end" || text.strip_suffix('%').is_some_and(number) {
        return true;
    }
    let length = text.strip_prefix('-').unwrap_or(&text);
    // A bare number is in points. `rem` also ends in `em`.
    number(length) || UNITS.iter().rev().any(|unit| length.strip_suffix(unit).is_some_and(number))
}
