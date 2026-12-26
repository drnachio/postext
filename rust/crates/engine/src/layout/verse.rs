//! How the paragraphs of a poem stand in the flow, and what its fence and
//! the settings of the publication ask of its lines.
use super::inset::length;
use crate::paragraph::verse::{BaytSettings, LineSettings, Turnover, VerseSettings, Written};
use crate::style::dim;
use crate::{Alignment, Block, ParagraphStyle, Styles};
use std::sync::Arc;

/// A stanza of a poem, or a whole poem set in pairs.
pub(crate) struct Verse {
    pub settings: VerseSettings,
    /// Position among the paragraphs of the poem.
    pub index: usize,
    pub last: bool,
    /// The stanza is short enough to stay whole.
    pub whole: bool,
    /// Space below a stanza that another one follows.
    pub between: f64,
    /// The hyphenation zone, when the style of the poem divides words.
    divides: Option<f64>,
    snaps: bool,
    snaps_top: bool,
}

/// The written lines of a stanza, as the parser found them.
pub(crate) fn rows(b: &Block) -> Vec<Written> {
    let lines = b.model.as_ref().and_then(|m| m["lines"].as_array());
    lines.map_or_else(Vec::new, |rows| {
        rows.iter().map(|r| Written { indent: r[0].as_f64().unwrap_or(0.), stepped: r[1] == true }).collect()
    })
}

impl Verse {
    pub fn resolve(styles: &Styles, b: &Block, style: &ParagraphStyle) -> Option<Self> {
        let model = b.model.as_ref().filter(|_| b.verse)?;
        let body = &styles.settings["bodyText"];
        let cfg = &body["verse"];
        let attr = |k: &str| b.attrs.get(k).map(|s| s.trim());
        let (dpi, em) = (styles.page.dpi, style.text.size);
        let given = |k: &str| attr(k).and_then(|s| length(s, dpi, em));
        let named = attr("style").and_then(|id| {
            let list = styles.settings["paragraphStyles"].as_array()?;
            list.iter().find(|s| s["id"] == id)
        });
        let settings = named.and_then(|s| styles.named.get(s["id"].as_str()?));
        // A poem without a separator could only be set as single
        // hemistichs before it had a layout of its own.
        let paired = model["paired"] == true || (model["auto"] == true && cfg["layout"] == "bayt");
        let vertical = style.writing.vertical();
        let align = attr("align");
        let layout = if paired {
            VerseSettings::Bayts(BaytSettings {
                gap: given("gap").unwrap_or(2. * em),
                width: given("width").filter(|w| *w > 0.),
                centred: align != Some("start"),
                ornament: attr("ornament").filter(|s| !s.is_empty()).map(Arc::from),
                kashida: style.elongation(body, &styles.locale),
            })
        } else {
            VerseSettings::Lines(LineSettings {
                indent_step: given("indentStep").unwrap_or_else(|| dim(&cfg["indentStep"], dpi, em, 0.5 * em)).max(0.),
                turnover: match attr("turnover").filter(|v| matches!(*v, "right" | "hang")) {
                    Some("right") => Turnover::Right,
                    None if cfg["turnover"] == "right" => Turnover::Right,
                    _ => Turnover::Hang,
                },
                hang: given("hang")
                    .or_else(|| settings.map(|s| s.indent).filter(|w| *w > 0.))
                    .unwrap_or_else(|| dim(&cfg["hang"], dpi, em, 2. * em))
                    .max(0.),
                mark: b
                    .attrs
                    .get("turnoverMark")
                    .map_or_else(|| cfg["turnoverMark"].as_str().unwrap_or("["), |s| s)
                    .into(),
                centred: match align {
                    Some("center") => true,
                    Some("start") => false,
                    _ => !vertical,
                },
                tighten: match attr("tighten").map(str::to_ascii_lowercase).as_deref() {
                    Some("true" | "") => true,
                    Some("false") => false,
                    _ => cfg["tighten"] != false,
                },
            })
        };
        let digits = |s: &&str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
        let keep = attr("keepStanzas")
            .filter(digits)
            .and_then(|s| s.parse().ok())
            .or_else(|| cfg["keepStanzas"].as_u64())
            .unwrap_or(0);
        let written = model["lines"].as_array().map_or(0, Vec::len) as u64;
        let bare = |s: &str| {
            let plain = !s.is_empty() && !s.ends_with('.') && s.bytes().all(|c| c.is_ascii_digit() || c == b'.');
            s.parse::<f64>().ok().filter(|_| plain)
        };
        let between = attr("stanzaSpace")
            .and_then(|s| bare(s).map(|n| n * style.text.leading).or_else(|| length(s, dpi, em)))
            .unwrap_or_else(|| cfg["stanzaSpace"].as_f64().unwrap_or(1.) * style.text.leading);
        let index = model["stanza"].as_u64().unwrap_or(0) as usize;
        let last = model["last"] == true;
        let own = named.is_some_and(|s| s["hyphenation"] == true || s["hyphenation"]["enabled"] == true);
        Some(Self {
            index,
            last,
            whole: !paired && keep > 0 && written <= keep,
            between: if paired { 0. } else { between.max(0.) },
            divides: (own && !paired).then(|| dim(&body["hyphenation"]["zone"], dpi, em, 3. * em).max(0.)),
            snaps: settings.is_none_or(|s| s.snap_container) && (!paired || last),
            snaps_top: index == 0 && settings.map_or(body["snapTopToGrid"] == true, |s| s.snap_top == Some(true)),
            settings: layout,
        })
    }

    /// Whether its lines can part at a syllable.
    #[cfg(feature = "publication")]
    pub fn divides(&self) -> bool {
        self.divides.is_some()
    }

    /// The lines carry their own places, so the paragraph is set flush.
    pub fn dress(&self, style: &mut ParagraphStyle) {
        style.align = Alignment::Start;
        (style.first_indent, style.indent) = (0., 0.);
        style.hyphenate = self.divides.is_some();
        style.zone = self.divides;
        style.optimal = false;
        style.runt.0 = 0.;
        style.tighten = None;
        style.kashida = None;
        style.justify_tracking = 0.;
        if matches!(self.settings, VerseSettings::Bayts(_)) {
            (style.inset, style.end_inset) = (0., Some(0.));
        }
        if self.index > 0 {
            style.before = 0.;
        }
        if !self.last {
            style.after = self.between;
        } else if style.after >= 0. {
            style.after = style.after.max(style.between);
        }
        style.snap = self.snaps;
        style.carry_after = false;
        style.snap_top = Some(self.snaps_top);
    }
}
