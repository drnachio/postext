//! Flowing page furniture uses native fields for values known only after
//! the receiving office application paginates the edited text.
mod band;
use self::band::{Band, Item, Rule};
use super::{Result, Writer, Xml, columns::measure, flow::Foot, inline::text_run, twips};
use crate::{
    Color, DesignRole, PageStyle, Rect, Styles,
    article::Front,
    layout::furniture::{
        PageTotals, RunningChapter,
        flowing::{self, Hold, Hung},
    },
    style::{array, pixels},
};
use serde_json::Value;
use std::{collections::BTreeMap, fmt::Write, sync::Arc};

/// Marks that stand for a field in the words of a running head.
const PAGE: &str = "\u{1}";
const TOTAL: &str = "\u{2}";
const TITLE: &str = "\u{3}";
/// Where the drawings of a part go.
const DRAWN: &str = "<!-- drawn -->";

/// What a section prints round its text.
pub(super) struct Running<'a> {
    pub chapter: &'a RunningChapter,
    /// Another chapter begins before the section ends.
    pub several: bool,
    pub part: Option<crate::Part>,
    /// The heading style whose section it is, with heads of its own.
    pub section: Option<usize>,
    /// The same on the pages after its first.
    pub later: Option<usize>,
    /// In the colours of its part.
    pub styles: Arc<Styles>,
    pub page: PageStyle,
    /// The same with the margins that the editor is given.
    pub poured: PageStyle,
    pub meta: &'a Value,
    pub opener: Option<DesignRole<'a>>,
    /// The side of its first page, when it is known.
    pub recto: Option<bool>,
    /// It begins the book.
    pub first: bool,
    pub bare: [bool; 2],
    /// The chapter and the heading style of the section that goes on after
    /// this one on its page, when it has heads of its own.
    pub after: Option<(&'a RunningChapter, Option<usize>)>,
}

#[derive(Default)]
struct Words {
    runs: String,
    em: f64,
    width: f64,
    height: f64,
}

fn rtl(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')
}

/// About how wide a letter is, in ems.
fn advance(c: char, uppercase: bool) -> f64 {
    match c {
        // A number of a page, or of all of them.
        '\u{1}' | '\u{2}' => 1.2,
        '\u{1100}'..='\u{115f}' | '\u{2e80}'..='\u{a4cf}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' => 1.,
        '\u{fe30}'..='\u{fe4f}' | '\u{ff00}'..='\u{ff60}' | '\u{20000}'..='\u{3ffff}' => 1.,
        ' ' | '.' | ',' | ':' | ';' | '\'' | '’' | 'i' | 'l' | '|' if !uppercase => 0.27,
        c if c.is_whitespace() => 0.27,
        c if uppercase || c.is_uppercase() => 0.66,
        _ => 0.5,
    }
}

fn field(xml: &mut String, instruction: &str, result: &str, r: &str) -> Result<()> {
    for value in [
        r#"<w:fldChar w:fldCharType="begin"/>"#.to_string(),
        format!(r#"<w:instrText xml:space="preserve"> {instruction} </w:instrText>"#),
        r#"<w:fldChar w:fldCharType="separate"/>"#.into(),
        format!(r#"<w:t xml:space="preserve">{}</w:t>"#, Xml(result)),
        r#"<w:fldChar w:fldCharType="end"/>"#.into(),
    ] {
        write!(xml, "<w:r><w:rPr>{r}</w:rPr>{value}</w:r>")?;
    }
    Ok(())
}
pub(super) fn hex(value: &Value) -> String {
    let c = Color::read(value, Color::BLACK);
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}
/// Variant selection is a document setting. A named heading can
/// introduce different running matter after the first chapter.
#[derive(Default)]
pub(super) struct Slots {
    pub present: bool,
    pub parity: bool,
    pub hide_first: bool,
}

impl Slots {
    pub(super) fn read(settings: &Value) -> Self {
        let mut slots = Self::default();
        for (i, owner) in
            std::iter::once(settings).chain(settings["headingStyles"].as_array().into_iter().flatten()).enumerate()
        {
            for name in ["header", "footer"] {
                let slot = &owner[name];
                if slot["enabled"] == false {
                    continue;
                }
                for el in slot["elements"].as_array().into_iter().flatten() {
                    if el["enabled"] == false
                        || !el["when"].is_null()
                        || !matches!(el["kind"].as_str(), Some("text" | "rule"))
                    {
                        continue;
                    }
                    slots.present = true;
                    slots.parity |= matches!(el["parity"].as_str(), Some("even" | "odd"));
                    if i == 0 {
                        slots.hide_first |= el["hideOnFirstPage"] == true;
                    }
                }
            }
        }
        slots
    }
}

impl Writer<'_> {
    pub(super) fn border_width(&self, value: &Value) -> i64 {
        let dpi = self.styles.page.dpi;
        (pixels(value, dpi, self.styles.body.text.size).unwrap_or(dpi / 144.) * 576. / dpi).round().clamp(2., 96.)
            as i64
    }

    /// The words of a text of the design, and the room that they take.
    fn running(&self, e: &Value, run: &Running<'_>) -> Result<Option<Words>> {
        let content = e["content"].as_str().unwrap_or_default();
        // Word finds the title of each page, and not its number.
        let counted = content.contains("chapterNumber");
        let front = Front::merged(run.meta, &self.styles.locale);
        let total = PageTotals::marked(TOTAL);
        let named = RunningChapter { title: TITLE.into(), ..run.chapter.clone() };
        let values = flowing::Values {
            front: &front,
            chapter: if run.several && !counted { &named } else { run.chapter },
            part: run.part.as_ref(),
            page: PAGE,
            total: &total,
        };
        let text = flowing::words(&run.styles, &values, content);
        let text = text.trim();
        let mark = |c: char| matches!(c, '\u{1}'..='\u{3}');
        if !text.chars().any(|c| c.is_alphanumeric() || mark(c)) {
            return Ok(None);
        }
        let mut style = run.styles.body.overlay(e, &run.page)?;
        if let Some(n) = e["fontWeight"].as_u64() {
            style.text.weight = n.min(1000) as u16;
        }
        let uppercase = e["textTransform"] == "uppercase";
        let face = self.formatted_face(&self.shown(&style.text), uppercase, false)?;
        let mut words = Words { em: style.text.size, height: style.text.leading, ..Words::default() };
        for part in text.split_inclusive(mark) {
            let plain = part.trim_end_matches(mark);
            let right = plain.chars().any(rtl);
            text_run(&mut words.runs, plain, &if right { format!("{face}<w:rtl/>") } else { face.clone() })?;
            match part.chars().next_back() {
                Some('\u{1}') => field(&mut words.runs, "PAGE", "1", &face)?,
                Some('\u{2}') => field(&mut words.runs, "NUMPAGES", "1", &face)?,
                Some('\u{3}') => {
                    let right = run.chapter.title.chars().any(rtl);
                    let face = if right { format!("{face}<w:rtl/>") } else { face.clone() };
                    field(&mut words.runs, r#"STYLEREF "heading 1" \l"#, &run.chapter.title, &face)?;
                }
                _ => {}
            }
        }
        let shown = text.replace(TITLE, &run.chapter.title);
        let line = |s: &str| s.chars().map(|c| advance(c, uppercase)).sum::<f64>();
        let tracking = style.text.tracking * shown.chars().count() as f64;
        words.width = shown.lines().map(line).fold(0., f64::max) * words.em + tracking;
        words.height *= shown.lines().count().max(1) as f64;
        Ok(Some(words))
    }

    /// What a kind of page prints over its text and under it.
    fn bands(
        &self,
        run: &Running<'_>,
        section: Option<usize>,
        recto: bool,
        first: bool,
        role: DesignRole<'_>,
    ) -> Result<[Band; 2]> {
        let page = &run.page;
        let index = usize::from(page.recto(0) != recto);
        let (sheet, trim) = (run.poured.content_area(index), page.trim());
        let area = Rect { x: sheet.x - trim.x, y: sheet.y - trim.y, ..sheet };
        let blank = |header| Band::new(header, self.styles.body.rtl, page.dpi, area, page.height);
        let mut out = [blank(true), blank(false)];
        for (own, name) in ["header", "footer"].into_iter().enumerate() {
            let settings = &run.styles.settings;
            let local = section.map(|i| &settings["headingStyles"][i][name]).filter(|v| v.is_object());
            let slot = local.unwrap_or(&settings[name]);
            if slot["enabled"] == false || run.bare[own] {
                continue;
            }
            let elements = array(&slot["elements"]);
            let mut words = BTreeMap::new();
            for (i, e) in elements.iter().enumerate().filter(|(_, e)| e["kind"] == "text") {
                if let Some(text) = self.running(e, run)? {
                    words.insert(i, text);
                }
            }
            let place = |e: &Value| elements.iter().position(|other| std::ptr::eq(e, other));
            let side = flowing::Side { header: own == 0, recto, first, role };
            let (area, hung) = flowing::hung(&run.styles, page, elements, side, |e| {
                words.get(&place(e)?).map(|w| (w.width, w.height))
            });
            for h in hung {
                let tall = place(h.definition).and_then(|i| words.get(&i)).map_or(h.bounds.height, |w| w.height);
                let lower = h.bounds.y + tall.min(h.bounds.height) / 2. > page.height / 2.;
                let band = &mut out[if h.contained { own } else { usize::from(lower) }];
                match h.definition["kind"].as_str() {
                    Some("rule") => self.rule_of(&h, page, area, band),
                    Some("text") => {
                        let Some(w) = place(h.definition).and_then(|i| words.remove(&i)) else { continue };
                        self.text_of(h, w, area, band)?;
                    }
                    _ => {}
                }
            }
        }
        out.iter_mut().for_each(Band::arrange);
        Ok(out)
    }

    /// A rule along the lines goes among them. One down the page, or across
    /// the text, is drawn at its place on the sheet.
    fn rule_of(&self, h: &Hung<'_>, page: &PageStyle, area: Rect, band: &mut Band) {
        let e = h.definition;
        let mut b = h.bounds;
        let down = e["direction"] == "vertical";
        let stroke = crate::style::dim(&e["thickness"], page.dpi, self.styles.body.text.size, page.dpi / 144.);
        let ink = Color::read(&e["color"], Color::BLACK);
        if stroke <= 0. || ink.a == 0 || b.width <= 0. || b.height <= 0. {
            return;
        }
        // Half a point at least, so that the line shows on a screen.
        let thick = stroke.max(page.dpi / 144.);
        if down {
            b.width = thick;
        } else {
            b.height = thick;
        }
        let across = b.y >= area.y && b.bottom() <= area.bottom();
        if down || across && !h.contained {
            band.painted.push((b, ink));
        } else {
            b.height = stroke;
            band.rules.push(Rule { bounds: b, size: self.border_width(&e["thickness"]), color: hex(&e["color"]) });
        }
    }

    fn text_of(&self, h: Hung<'_>, words: Words, area: Rect, band: &mut Band) -> Result<()> {
        let rtl = self.styles.body.rtl;
        let align = h.definition["align"].as_str().unwrap_or("start");
        // In a box of its own a text holds on to the side it is set to.
        let hold = match align {
            _ if !h.sized => h.hold,
            "center" => Hold::Middle,
            "right" => Hold::Right,
            "left" => Hold::Left,
            "end" if !rtl => Hold::Right,
            "start" | "justify" if rtl => Hold::Right,
            _ => Hold::Left,
        };
        let b = h.bounds;
        let x = match hold {
            Hold::Left => b.x,
            Hold::Middle => b.center().x - words.width / 2.,
            Hold::Right => b.right() - words.width,
        };
        let own = Rect { x, width: words.width, height: words.height.min(b.height.max(words.em)), ..b };
        let aside = |r: Rect| r.x >= area.right() - 1. || r.right() <= area.x + 1.;
        let level = b.y < area.bottom() && b.bottom() > area.y;
        let middle = own.center().y;
        let over = !h.contained && middle > area.y && middle < area.bottom();
        if over || level && (if h.sized { aside(b) } else { aside(own) }) {
            // A note beside the text, or words over a page that leaves them
            // room, in a frame where the design has them. On a line they
            // would push the text down.
            let slack = if h.sized { 0. } else { words.em };
            let from = match hold {
                Hold::Left => b.x,
                Hold::Middle => b.x - slack / 2.,
                Hold::Right => b.x - slack,
            };
            let t = |px: f64| twips(px, self.styles.page.dpi).max(0);
            let jc = ["left", "center", "right"][hold as usize];
            let kind = if band.header { "Header" } else { "Footer" };
            let bidi = if rtl { r#"<w:bidi w:val="0"/>"# } else { "" };
            write!(
                band.frames,
                r#"<w:p><w:pPr><w:pStyle w:val="{kind}"/><w:framePr w:w="{}" w:wrap="around" w:vAnchor="page" w:hAnchor="page" w:x="{}" w:y="{}"/>{bidi}<w:spacing w:before="0" w:after="0" w:line="{}" w:lineRule="atLeast"/><w:ind w:left="0" w:right="0" w:firstLine="0"/><w:jc w:val="{jc}"/></w:pPr>{}</w:p>"#,
                t(b.width + slack).max(20),
                t(from).max(1),
                t(b.y).max(1),
                t(words.em * 1.2),
                words.runs,
            )?;
            return Ok(());
        }
        band.items.push(Item { hold, bounds: own, em: words.em, beside: h.beside, runs: words.runs });
        Ok(())
    }

    /// Registers the parts of a section and writes what leads to them.
    /// Returns whether its first page has parts of its own, and how far
    /// they all are from the edges of the page.
    pub(super) fn furniture_refs(&mut self, run: &Running<'_>, foot: Option<&Foot>) -> Result<(bool, [i64; 2])> {
        let parity = self.slots.parity;
        let mut kinds = vec![("default", self.bands(run, run.later, true, false, DesignRole::Body)?)];
        if parity {
            kinds.push(("even", self.bands(run, run.later, false, false, DesignRole::Body)?));
        }
        // The pages after an opener without running heads, as the masthead of
        // a newspaper, have those of the section that follows it. Word takes
        // them from there, and other editors from the section of the opener.
        if let Some((chapter, section)) = run.after.filter(|_| run.opener.is_some()) {
            let next = Running {
                chapter,
                styles: run.styles.clone(),
                page: run.page.clone(),
                poured: run.poured.clone(),
                part: run.part.clone(),
                ..*run
            };
            for own in 0..2 {
                if kinds.iter().any(|(_, b)| !b[own].is_empty()) {
                    continue;
                }
                for (name, bands) in &mut kinds {
                    let [head, feet] = self.bands(&next, section, *name == "default", false, DesignRole::Body)?;
                    bands[own] = if own == 0 { head } else { feet };
                }
            }
        }
        let role = run.opener.or(foot.map(|_| DesignRole::Body));
        if let Some(role) = role {
            let mut own = self.bands(run, run.section, run.recto != Some(false), run.first, role)?;
            if parity && run.recto.is_none() {
                let even = self.bands(run, run.section, false, run.first, role)?;
                // Word has one for both sides. It is left out when either
                // side prints what its other pages do.
                let same = |a: &[Band; 2], b: &[Band; 2]| (0..2).all(|i| a[i].xml(0., "") == b[i].xml(0., ""));
                if foot.is_none() && same(&own, &kinds[0].1) && same(&even, &kinds[1].1) {
                    // Every page takes the one of its side.
                } else {
                    if own.iter().all(Band::is_empty) {
                        own = even;
                    }
                    kinds.push(("first", own));
                }
            } else {
                kinds.push(("first", own));
            }
        }
        let mut places = [0; 2];
        let margins = self.styles.page.margins;
        for (own, place) in places.iter_mut().enumerate() {
            let header = own == 0;
            let nearest = kinds.iter().filter_map(|(_, b)| b[own].distance()).min_by(f64::total_cmp);
            let half = if header { margins.top } else { margins.bottom } / 2.;
            let mut distance = nearest.unwrap_or(half);
            if let Some(foot) = foot.filter(|_| !header) {
                distance = foot.distance as f64 * self.styles.page.dpi / 1440.;
            }
            *place = twips(distance, self.styles.page.dpi);
            let (kind, prefix) = if header { ("header", "Hdr") } else { ("footer", "Ftr") };
            for (name, bands) in &kinds {
                let n = match foot.filter(|_| *name == "first" && !header) {
                    Some(foot) => self.part_of(header, &foot.xml, &[])?,
                    None if bands[own].is_empty() => self.part_of(header, "<w:p/>", &[])?,
                    None => self.part_of(header, &bands[own].xml(distance, DRAWN), &bands[own].painted)?,
                };
                write!(self.body, r#"<w:{kind}Reference w:type="{name}" r:id="rId{prefix}{n}"/>"#)?;
            }
        }
        Ok((kinds.iter().any(|(name, _)| *name == "first"), places))
    }

    /// The number of a part. Two sections that print the same share one.
    fn part_of(&mut self, header: bool, xml: &str, painted: &[(Rect, Color)]) -> Result<usize> {
        let key = format!("{header} {painted:?} {xml}");
        if let Some(&n) = self.running.get(&key) {
            return Ok(n);
        }
        let mut runs = String::new();
        for (bounds, color) in painted {
            runs.push_str(&self.painted_run(*bounds, *color)?);
        }
        let parts = if header { &mut self.headers } else { &mut self.footers };
        parts.push(xml.replace(DRAWN, &runs));
        let n = parts.len();
        self.running.insert(key, n);
        Ok(n)
    }

    pub(super) fn separators(&self) -> String {
        let (sep, page) = (&self.styles.settings["footnotes"], &self.styles.page);
        let line = &sep["separator"];
        let paragraph = if self.plain {
            // A neutral half-point rule above the note, independent of
            // the colour, width and visibility of the print rule.
            r#"<w:pPr><w:pBdr><w:top w:val="single" w:sz="4" w:space="0" w:color="000000"/></w:pBdr><w:spacing w:before="0" w:after="0" w:line="80" w:lineRule="exact"/><w:ind w:left="0" w:right="6350" w:firstLine="0"/></w:pPr>"#.to_owned()
        } else if line["enabled"] == false {
            r#"<w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#.to_owned()
        } else {
            // The rule is a share of the column that the notes are set in.
            let width = twips(measure(page), page.dpi);
            let indent = width as f64 * (1. - line["width"].as_f64().unwrap_or(0.3).clamp(0.02, 1.));
            let sz = self.border_width(&line["lineWidth"]).min(24);
            let ink = hex(if line["color"].is_null() { &sep["color"] } else { &line["color"] });
            let gap = crate::style::dim(&sep["spaceBelowRule"], page.dpi, self.styles.body.text.size, 0.);
            format!(
                r#"<w:pPr><w:pBdr><w:top w:val="single" w:sz="{sz}" w:space="0" w:color="{ink}"/></w:pBdr><w:spacing w:before="0" w:after="0" w:line="{}" w:lineRule="exact"/><w:ind w:left="0" w:right="{}" w:firstLine="0"/></w:pPr>"#,
                twips(gap, page.dpi).max(40),
                indent.round() as i64,
            )
        };
        format!(
            r#"<w:footnote w:type="separator" w:id="-1"><w:p>{paragraph}</w:p></w:footnote><w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"#
        )
    }
}
