//! Style groups have a different scope in the viewer. Keep the three
//! passes in public warning order, independent of JSON object interleaving.
use super::{Review, Value, vocabulary::*};

fn items(node: &Value) -> impl Iterator<Item = (usize, &Value)> {
    node.as_array().into_iter().flatten().enumerate().filter(|(_, v)| v.is_object())
}

impl Review {
    fn entries(&mut self, node: &Value, prefix: &str, name: &str, keys: Names) {
        for (i, entry) in items(node) {
            self.check(entry, &format!("{prefix}{name}[{i}]"), keys, &[]);
        }
    }

    pub(super) fn styles(&mut self, node: &Value, prefix: &str) {
        if let Some(headings) = node.get("headings") {
            self.check(headings, &format!("{prefix}headings"), HEADINGS_KEYS, &[]);
            self.check(&headings["balancing"], &format!("{prefix}headings.balancing"), BALANCING_KEYS, &[]);
            self.entries(&headings["levels"], prefix, "headings.levels", HEADING_LEVEL_KEYS);
        }
        self.entries(&node["headingStyles"], prefix, "headingStyles", HEADING_STYLE_KEYS);
        self.entries(&node["paragraphStyles"], prefix, "paragraphStyles", PARAGRAPH_STYLE_KEYS);
    }

    pub(super) fn tabs(&mut self, node: &Value) {
        self.entries(&node["bodyText"]["tabStops"], "", "bodyText.tabStops", TAB_STOP_KEYS);
        for (name, list) in [("paragraphStyles", &node["paragraphStyles"]), ("calloutStyles", &node["calloutStyles"])] {
            for (i, style) in items(list) {
                let (owner, suffix) =
                    if name == "calloutStyles" { (&style["body"], ".body.tabStops") } else { (style, ".tabStops") };
                if let Some(stops) = owner.get("tabStops") {
                    self.entries(stops, &format!("{name}[{i}]"), suffix, TAB_STOP_KEYS);
                }
            }
        }
    }

    pub(super) fn initials(&mut self, node: &Value, prefix: &str) {
        for (name, list) in [
            ("paragraphStyles", &node["paragraphStyles"]),
            ("headings.levels", &node["headings"]["levels"]),
            ("headingStyles", &node["headingStyles"]),
        ] {
            for (i, style) in items(list) {
                if let Some(cap) = style.get("dropCap").filter(|c| c.is_object()) {
                    let path = format!("{prefix}{name}[{i}].dropCap");
                    self.check(cap, &path, DROP_CAP_KEYS, &[]);
                    if let Some(lead) = cap.get("leadIn") {
                        self.check(lead, &format!("{path}.leadIn"), DROP_CAP_LEAD_IN_KEYS, &[]);
                    }
                }
            }
        }
    }

    pub(super) fn extras(&mut self, c: &Value) {
        self.check(&c["lineNumbers"], "lineNumbers", LINE_NUMBERS_KEYS, &[]);
        self.check(&c["canvasViewer"], "canvasViewer", CANVAS_VIEWER_KEYS, &[]);
        self.check(&c["checks"], "checks", CHECKS_KEYS, &[]);
        self.check(&c["checks"]["contentInConfig"], "checks.contentInConfig", CONTENT_IN_CONFIG_KEYS, &[]);
        if let Some(code) = c.get("codeStyle") {
            self.check(code, "codeStyle", CODE_STYLE_KEYS, &[]);
            if let Some(tokens) = code["tokens"].as_object() {
                self.check(&code["tokens"], "codeStyle.tokens", CODE_TOKEN_KIND_KEYS, &[]);
                for (kind, style) in tokens {
                    if CODE_TOKEN_KIND_KEYS.iter().any(|k| k == kind) {
                        self.check(style, &format!("codeStyle.tokens.{kind}"), CODE_TOKEN_STYLE_KEYS, &[]);
                    }
                }
            }
            self.check(&code["inline"], "codeStyle.inline", INLINE_CODE_KEYS, &[]);
            self.check(&code["callouts"], "codeStyle.callouts", CODE_CALLOUTS_KEYS, &[]);
            self.check(&code["callouts"]["list"], "codeStyle.callouts.list", CODE_CALLOUT_LIST_KEYS, &[]);
        }
        if let Some(comics) = c.get("comics") {
            self.check(comics, "comics", COMICS_KEYS, &[]);
            self.parts(
                comics,
                "comics.",
                &[("frame", COMICS_FRAME_KEYS), ("gutter", COMICS_GUTTER_KEYS), ("panel", PANEL_STYLE_KEYS)],
            );
            self.entries(&comics["panelStyles"], "comics.", "panelStyles", NAMED_PANEL_STYLE_KEYS);
            self.check(&comics["lettering"], "comics.lettering", LETTERING_KEYS, &[]);
            self.entries(&comics["balloonStyles"], "comics.", "balloonStyles", BALLOON_STYLE_KEYS);
            self.entries(&comics["cast"], "comics.", "cast", CAST_KEYS);
        }
    }
}
