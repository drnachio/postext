//! The weights and slants that a book asks of each family, read as 1.x reads
//! them for the files that carry their fonts. Every family is asked for its
//! regular, its bold and their italics. Other weights come from the settings.
use super::{Document, Value, attributes, opens};
use crate::{Emphasis, Parser, Result, Styles, font::instances};
use std::collections::BTreeSet;

/// A weight, and whether the face is an italic.
pub(crate) type Cut = (u16, bool);

const STANDARD: [Cut; 4] = [(400, false), (700, false), (400, true), (700, true)];

/// The files of a family with features or axes are those of its base.
fn base(stack: &str) -> &str {
    let name = instances::first(stack);
    name.rsplit_once('@').map_or(name, |(base, _)| base).trim()
}

fn named(v: &Value) -> Option<&str> {
    v.as_str().map(base).filter(|s| !s.is_empty())
}

fn list<'a>(config: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    config[key].as_array().into_iter().flatten()
}

#[derive(Default)]
struct Asked(Vec<(String, Vec<Cut>)>);

impl Asked {
    fn family(&mut self, stack: &str) -> Option<&mut Vec<Cut>> {
        let name = base(stack);
        if name.is_empty() {
            return None;
        }
        let at = self.0.iter().position(|(own, _)| own.eq_ignore_ascii_case(name)).unwrap_or_else(|| {
            self.0.push((name.to_owned(), STANDARD.into()));
            self.0.len() - 1
        });
        Some(&mut self.0[at].1)
    }
    fn cut(&mut self, stack: &str, cut: Cut) {
        if let Some(cuts) = self.family(stack)
            && !cuts.contains(&cut)
        {
            cuts.push(cut);
        }
    }
    fn both(&mut self, stack: &str, weight: u16) {
        self.cut(stack, (weight, false));
        self.cut(stack, (weight, true));
    }

    /// Families of every part of the settings that is on.
    fn families(&mut self, node: &Value) {
        match node {
            Value::Array(list) => list.iter().for_each(|v| self.families(v)),
            Value::Object(map) if map.get("enabled") != Some(&Value::Bool(false)) => {
                if node["kind"] == "text" && node["content"].is_string() && node["fontFamily"].is_null() {
                    self.family("EB Garamond");
                }
                for (key, value) in map {
                    match value.as_str() {
                        Some(name) if key == "fontFamily" || key.ends_with("FontFamily") => _ = self.family(name),
                        Some(_) => (),
                        None => self.families(value),
                    }
                }
            }
            _ => (),
        }
    }

    /// The weight written beside a family. Headings have one of their own
    /// when they write none, so they are read from the styles.
    fn weights(&mut self, node: &Value, heading: bool) {
        match node {
            Value::Array(list) => list.iter().for_each(|v| self.weights(v, heading)),
            Value::Object(map) => {
                if let Some(name) = named(&node["fontFamily"]).filter(|_| !heading) {
                    let cut = (weight(&node["fontWeight"], 400), italic(node));
                    self.cut(name, cut);
                    if node["inlineMarks"] == true {
                        self.cut(name, (cut.0.max(700), cut.1));
                        self.cut(name, (cut.0, !cut.1));
                    }
                }
                for (key, value) in map {
                    self.weights(value, heading && key == "levels");
                }
            }
            _ => (),
        }
    }
}

fn weight(v: &Value, default: u16) -> u16 {
    v.as_u64().filter(|n| (1..=1000).contains(n)).map_or(default, |n| n as u16)
}

fn italic(node: &Value) -> bool {
    node["fontStyle"] == "italic" || node["italic"] == true
}

/// The families of 1.x, in its order, for the text and the settings.
fn families(doc: &Document, styles: &Styles, asked: &mut Asked) {
    let config = doc.config();
    let body = &*styles.body.text.family;
    asked.family(body);
    if let Some(name) = config["symbolFont"].as_str() {
        asked.family(name);
    }
    asked.family(config["headings"]["fontFamily"].as_str().unwrap_or("Open Sans"));
    for level in &styles.headings {
        asked.family(&level.text.family);
    }
    for key in ["unorderedLists", "orderedLists"] {
        asked.family(config[key]["fontFamily"].as_str().unwrap_or(body));
    }
    for key in ["header", "footer"] {
        let slot = &config[key];
        asked.families(if slot.is_object() { slot } else { &crate::style::defaults()[key] });
    }
    asked.families(config);
    let (mut listing, mut comic) = (config["codeStyle"].is_object(), config["comics"].is_object());
    let mut inline = BTreeSet::new();
    for chapter in doc.chapters() {
        let text = chapter.source.text();
        attributes(&text, &mut inline);
        listing = listing || opens(&text, &["```", "~~~"]);
        comic = comic || opens(&text, &[":::page", ":::strip"]);
    }
    let code = &config["codeStyle"];
    if listing && code["blocks"] != false && named(&code["fontFamily"]).is_none() {
        asked.family("Source Code Pro");
    }
    if comic && let Ok(book) = crate::comics::lettering::Catalogue::resolve(config, doc.locale(), 96.) {
        book.styles().iter().for_each(|style| _ = asked.family(&style.family));
    }
    inline.iter().for_each(|name| _ = asked.family(name));
}

/// Weights other than those of the standard cuts.
fn weights(doc: &Document, styles: &Styles, asked: &mut Asked) {
    let config = doc.config();
    for (key, value) in config.as_object().into_iter().flatten() {
        asked.weights(value, matches!(key.as_str(), "headings" | "headingStyles"));
    }
    let body = &styles.body.text;
    let family = &*body.family;
    let slanted = styles.body.emphasis == Emphasis::Italic;
    asked.cut(family, (body.bold_weight, false));
    if slanted {
        asked.cut(family, (body.bold_weight, true));
    }
    let words = if slanted { slanted_headings(doc) } else { Default::default() };
    let all = std::iter::once(&styles.headings).chain(styles.named_headings.values());
    for (i, level) in all.flat_map(|levels| levels.iter().enumerate()) {
        let t = &level.text;
        if words.get(i) == Some(&true) {
            asked.both(&t.family, t.weight);
        }
        asked.cut(&t.family, (t.weight, t.italic));
        asked.cut(&t.family, (t.weight.max(body.bold_weight), t.italic));
    }
    let numbers = &config["lineNumbers"];
    if numbers["enabled"] == true && named(&numbers["fontFamily"]).is_none() {
        asked.cut(family, (weight(&numbers["fontWeight"], body.weight), numbers["italic"] == true));
    }
    let subtitle = &config["toc"]["subtitle"];
    if subtitle["enabled"] == true {
        let own = named(&subtitle["fontFamily"]).or_else(|| named(&config["toc"]["levels"][0]["fontFamily"]));
        asked.cut(own.unwrap_or(family), (weight(&subtitle["fontWeight"], body.weight), subtitle["italic"] != false));
    }
    let code = &config["codeStyle"];
    for own in [&code["fontFamily"], &code["inline"]["fontFamily"]].into_iter().filter_map(named) {
        asked.both(own, weight(&code["fontWeight"], 400));
        asked.both(own, weight(&code["boldFontWeight"], 700));
    }
    // A text that names no family has that of the body.
    let mut own = |node: &Value, bold: bool| {
        let name = named(&node["fontFamily"]).unwrap_or(family);
        if node["fontWeight"].is_number() {
            let w = weight(&node["fontWeight"], 400);
            asked.cut(name, (w, italic(node)));
            if slanted {
                asked.cut(name, (w, !italic(node)));
            }
        }
        if bold {
            asked.both(name, weight(&node["boldFontWeight"], body.bold_weight));
        }
    };
    list(config, "paragraphStyles").for_each(|style| own(style, true));
    for style in list(config, "calloutStyles").map(|s| &s["body"]) {
        own(style, !style["fontFamily"].is_null() || !style["boldFontWeight"].is_null());
    }
    for (key, heading) in [("paragraphStyles", false), ("headingStyles", true)] {
        for style in list(config, key).filter(|s| s["dropCap"].is_object()) {
            drop_cap(style, heading, styles, asked);
        }
    }
    for level in list(&config["headings"], "levels").filter(|l| l["dropCap"].is_object()) {
        drop_cap(level, true, styles, asked);
    }
    let mut bold = |v: &Value| {
        if let Some(name) = named(v) {
            asked.both(name, body.bold_weight);
        }
    };
    for style in std::iter::once(&config["tableStyle"]).chain(list(config, "tableStyles")) {
        bold(&style["bodyFontFamily"]);
        bold(&style["headerFontFamily"]);
    }
    bold(&config["captionStyle"]["fontFamily"]);
    list(config, "resourceTypes").for_each(|t| bold(&t["captionStyle"]["fontFamily"]));
    list(config, "chipStyles").filter(|s| !s["fontWeight"].is_number()).for_each(|s| bold(&s["fontFamily"]));
    list(config, "characterStyles").for_each(|s| bold(&s["fontFamily"]));
    for style in list(config, "exerciseStyles") {
        ["instruction", "number", "answers"].iter().for_each(|part| bold(&style[part]["fontFamily"]));
    }
    for style in list(config, "characterStyles").filter(|s| s["fontWeight"].is_number()) {
        asked.both(named(&style["fontFamily"]).unwrap_or(family), weight(&style["fontWeight"], 400));
    }
    // The heavier of its own weight and the bold of the body.
    let toc = &config["toc"];
    let index = &config["index"];
    let entries = std::iter::once(toc).chain(list(toc, "levels")).chain([&toc["unnumbered"]]);
    for (entry, all) in entries.map(|e| (e, toc)).chain([(index, index)]) {
        if let Some(name) = named(&entry["fontFamily"]).or_else(|| named(&all["fontFamily"])) {
            let own = weight(&entry["fontWeight"], weight(&all["fontWeight"], 400));
            asked.cut(name, (own.max(body.bold_weight), entry["italic"] == true));
        }
    }
}

/// Levels of the headings that have words in emphasis.
fn slanted_headings(doc: &Document) -> [bool; 6] {
    let mut out = [false; 6];
    for chapter in doc.chapters() {
        let mut open = None;
        for line in chapter.source.text().lines() {
            let line = line.trim_start();
            let fence = ["```", "~~~"].into_iter().find(|mark| line.starts_with(mark));
            if open.is_some() || fence.is_some() {
                open = match open {
                    None => fence,
                    Some(_) if open == fence => None,
                    _ => open,
                };
                continue;
            }
            let level = line.bytes().take_while(|b| *b == b'#').count();
            if !(1..=6).contains(&level) || out[level - 1] || !line[level..].contains(['*', '_']) {
                continue;
            }
            // The words of the attributes are not in the heading.
            let words = line[level..].split(" {").next().unwrap_or_default().trim();
            out[level - 1] = Parser::snippet(words, doc.config()).spans.iter().any(|s| s.marks.italic);
        }
    }
    out
}

fn drop_cap(style: &Value, heading: bool, styles: &Styles, asked: &mut Asked) {
    let (cap, body) = (&style["dropCap"], &styles.body.text);
    if named(&cap["fontFamily"]).is_none() {
        let own = if heading { &Value::Null } else { style };
        let usual = weight(&own["fontWeight"], body.weight);
        let name = named(&own["fontFamily"]).unwrap_or(&body.family);
        asked.cut(name, (weight(&cap["fontWeight"], usual), cap["italic"] == true));
    }
}

impl Document {
    /// A conservative request for each family used by the document, before
    /// reading any font files. Each pair is a weight and an italic flag.
    ///
    /// The built-in template sets its folios in upright Open Sans 600.
    /// That adds a face to Open Sans only. Explicit weights in the book
    /// remain available in either slant, including in inherited styles.
    ///
    /// ```
    /// let book = postext_engine::Document::markdown("An example.");
    /// let faces = book.font_requests();
    /// assert!(faces["Open Sans"].contains(&(600, false)));
    /// assert!(!faces["EB Garamond"].contains(&(600, true)));
    /// ```
    pub fn font_requests(&self) -> std::collections::BTreeMap<String, BTreeSet<(u16, bool)>> {
        let mut template = Asked::default();
        template.weights(crate::style::defaults(), false);
        let mut explicit = BTreeSet::new();
        super::weights(self.config(), &mut explicit);
        let mut authored = BTreeSet::from(STANDARD);
        for weight in explicit {
            authored.extend([(weight, false), (weight, true)]);
        }
        self.font_families()
            .into_iter()
            .map(|name| {
                let mut requests = authored.clone();
                if let Some((_, cuts)) = template.0.iter().find(|(family, _)| family.eq_ignore_ascii_case(&name)) {
                    requests.extend(cuts);
                }
                (name, requests)
            })
            .collect()
    }

    /// The families that this edition sets text in, first asked first, and
    /// the faces that it asks of each. This reads no font file.
    pub(crate) fn font_cuts(&self) -> Result<Vec<(String, Vec<Cut>)>> {
        let styles = self.resolved_styles()?;
        let mut asked = Asked::default();
        families(self, &styles, &mut asked);
        let known = asked.0.len();
        weights(self, &styles, &mut asked);
        asked.0.truncate(known);
        // A name of fontVariations is set from the files of its base.
        for alias in list(self.config(), "fontVariations") {
            let (Some(name), Some(family)) = (alias["name"].as_str(), named(&alias["family"])) else { continue };
            if let Some(at) = asked.0.iter().position(|(own, _)| own.eq_ignore_ascii_case(name.trim())) {
                let (_, cuts) = asked.0.remove(at);
                cuts.into_iter().for_each(|cut| asked.cut(family, cut));
            }
        }
        Ok(asked.0)
    }
}

/// The face that CSS takes for a cut among those of a family.
pub(crate) fn matching(asked: Cut, faces: &[Cut]) -> Option<Cut> {
    let italic = asked.1 && faces.iter().any(|f| f.1);
    let (want, far) = (asked.0, |w: u16| asked.0.abs_diff(w));
    let order = |w: u16| match want {
        400..=500 if (want..=500).contains(&w) => (0, far(w)),
        400..=500 if w < want => (1, far(w)),
        400..=500 => (2, far(w)),
        _ if w == want || (want < 400) == (w < want) => (0, far(w)),
        _ => (1, far(w)),
    };
    let slant = |f: &&Cut| f.1 == italic;
    let any = faces.iter().any(|f| slant(&f));
    faces.iter().filter(|f| !any || slant(f)).copied().min_by_key(|f| order(f.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn template_weights_stay_with_their_own_family_and_slant() {
        let book = Document::markdown("A paragraph.");
        let requests = book.font_requests();
        assert_eq!(requests["EB Garamond"], BTreeSet::from(STANDARD));
        let mut open_sans = BTreeSet::from(STANDARD);
        open_sans.insert((600, false));
        assert_eq!(requests["Open Sans"], open_sans);
        let weights: BTreeSet<_> = requests.values().flatten().map(|&(w, _)| w).collect();
        assert_eq!(weights, book.font_weights());
    }

    #[test]
    fn an_explicit_weight_can_be_inherited_and_emphasized() {
        let doc = Document::markdown("A *slanted* word.").with_config(json!({"bodyText":{"fontWeight":600}})).unwrap();
        for cuts in doc.font_requests().values() {
            assert!(cuts.contains(&(600, false)) && cuts.contains(&(600, true)));
        }
    }

    #[test]
    fn asks_only_for_what_the_settings_set() {
        let book = Document::markdown("Text.").with_config(json!({
            "bodyText": {"fontFamily": "Source Serif 4"},
            "headings": {"fontFamily": "Archivo", "levels": [{"level": 1, "fontWeight": 800}]},
            "header": {"elements": []}, "footer": {"elements": []},
            "paragraphStyles": [{"id": "lead", "fontWeight": 300}],
        }));
        let cuts = book.unwrap().font_cuts().unwrap();
        let names: Vec<_> = cuts.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["Source Serif 4", "Archivo"]);
        assert_eq!(cuts[0].1[4..], [(300, false), (300, true)]);
        assert_eq!(cuts[1].1[4..], [(800, false)]);
    }

    #[test]
    fn emphasis_in_a_heading_asks_for_the_italics_of_its_weight() {
        let cuts = |text: &str| {
            let config = json!({"headings": {"fontFamily": "Archivo", "fontWeight": 600}});
            let book = Document::markdown(text).with_config(config).unwrap().font_cuts().unwrap();
            book.into_iter().find(|(name, _)| name == "Archivo").unwrap().1
        };
        assert!(cuts("# A *new* start").contains(&(600, true)));
        // Attributes and listings set no words in a heading.
        assert!(!cuts("# A start {by=\"A*, B*\"}\n\n```\n# a *b* c\n```").contains(&(600, true)));
    }

    #[test]
    fn a_missing_weight_takes_the_one_of_css() {
        let faces = [(300, false), (400, false), (500, false), (900, false), (400, true)];
        assert_eq!(matching((600, false), &faces), Some((900, false)));
        assert_eq!(matching((450, false), &faces), Some((500, false)));
        assert_eq!(matching((700, true), &faces), Some((400, true)));
        assert_eq!(matching((400, true), &faces[..4]), Some((400, false)));
    }
}
