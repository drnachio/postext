//! Poems. A stanza is one fragment with a paragraph for each line, so that
//! the end of a long line hangs from its own start. A poem in pairs of
//! hemistichs is a paragraph with line breaks, whose tab reaches the end of
//! the block: Word would stretch a justified line that ends in a break.
use super::{super::twips, Block, BlockId, Result, SourceRange, Story, Writer};
use crate::{
    layout::Verse,
    paragraph::verse::{BaytSettings, LineSettings, VerseSettings},
};
use std::fmt::Write;

/// The advance of a character, in em. A hemistich cannot be measured without
/// fonts, and one wider than its place would push the other half away.
const ADVANCE: f64 = 0.55;
/// Joined letters run narrower.
const ADVANCE_JOINED: f64 = 0.4;

fn hemistich(text: &str, em: f64) -> f64 {
    let mark = |c: char| matches!(c, '\u{300}'..='\u{36f}' | '\u{591}'..='\u{5c7}' | '\u{610}'..='\u{61a}' | '\u{64b}'..='\u{65f}' | '\u{670}' | '\u{6d6}'..='\u{6ed}');
    let joined = |c: char| matches!(c, '\u{5d0}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}');
    text.trim().chars().filter(|c| !mark(*c)).map(|c| if joined(c) { ADVANCE_JOINED } else { ADVANCE } * em).sum()
}

/// Where the block of a poem in pairs starts and ends in a measure.
fn block(set: &BaytSettings, text: &str, em: f64, measure: f64) -> (f64, f64) {
    let pairs = text.split('\n').filter_map(|line| line.split_once('\t'));
    let widest = pairs.flat_map(|(a, b)| [a, b]).map(|half| hemistich(half, em)).fold(0., f64::max);
    let total = 2. * set.width.unwrap_or(widest).min(((measure - set.gap) / 2.).max(0.)) + set.gap;
    let start = if set.centred { ((measure - total) / 2.).max(0.) } else { 0. };
    (start, (start + total).min(measure))
}

/// The properties of each line of a stanza, after its style.
fn lines(poem: &Verse, set: &LineSettings, b: &Block, left: f64, dpi: f64) -> Result<Vec<String>> {
    let rows = crate::layout::verse_rows(b);
    let last = rows.len().max(1) - 1;
    let hang = twips(set.hang, dpi);
    let mut out = Vec::with_capacity(last + 1);
    for i in 0..=last {
        let mut p = String::new();
        if poem.whole && i < last {
            p.push_str("<w:keepNext/>");
        }
        if !poem.divides() {
            p.push_str("<w:suppressAutoHyphens/>");
        }
        let above = if i > 0 || poem.index > 0 { r#" w:before="0""# } else { "" };
        let below = match i {
            _ if i < last => r#" w:after="0""#.to_owned(),
            _ if poem.last => String::new(),
            _ => format!(r#" w:after="{}""#, twips(poem.between, dpi)),
        };
        if !above.is_empty() || !below.is_empty() {
            write!(p, "<w:spacing{above}{below}/>")?;
        }
        // The end of a long line stands deeper than the line.
        let start = twips(left + rows.get(i).map_or(0., |r| r.indent) * set.indent_step, dpi);
        write!(p, r#"<w:ind w:left="{}" w:hanging="{hang}"/>"#, start + hang)?;
        // Between two stanzas the style would drop the space.
        p.push_str(r#"<w:contextualSpacing w:val="0"/><w:jc w:val="left"/>"#);
        out.push(p);
    }
    Ok(out)
}

impl Writer<'_> {
    pub(super) fn verse(
        &mut self,
        s: &mut Story<'_>,
        (id, r): (BlockId, SourceRange),
        b: &Block,
        anchors: &[String],
    ) -> Result<()> {
        let sheet = self.tone().clone();
        let own = match b.attrs.get("style") {
            Some(key) => self.paragraph_style(key.trim())?,
            None => None,
        };
        let own = own.or_else(|| s.named().cloned());
        let region = s.boxes.last().map(|o| &o.design);
        let (style, base) = match (&own, region) {
            (Some(own), _) => (own.id.clone(), own.paragraph.clone()),
            (None, Some(design)) => (design.body.clone(), design.paragraph.clone()),
            _ => ("PostextVerse".to_owned(), sheet.body.clone()),
        };
        let dpi = sheet.page.dpi;
        let mut looks = Vec::new();
        if let Some(poem) = Verse::resolve(&sheet, b, &base) {
            looks = match &poem.settings {
                VerseSettings::Lines(set) => {
                    // The pages centre a poem on its longest line, which
                    // Word cannot do. It stands in as a quotation does.
                    let left = if own.is_some() || region.is_some() { base.inset } else { sheet.quote.inset };
                    lines(&poem, set, b, left, dpi)?
                }
                VerseSettings::Bayts(set) => {
                    let column = sheet.page.frames(0, false).first().map_or(sheet.page.width, |r| r.width);
                    let measure = s.inner().map_or(column, |w| w as f64 * dpi / 1440.);
                    let end = base.end_inset.unwrap_or(0.);
                    let (from, to) = block(set, &b.text.value, base.text.size, (measure - end).max(1.));
                    let (from, to) = (twips(from, dpi), twips(to, dpi));
                    vec![format!(
                        r#"<w:tabs><w:tab w:val="right" w:pos="{}"/></w:tabs><w:suppressAutoHyphens/><w:ind w:left="{from}" w:right="{from}" w:firstLine="0"/><w:jc w:val="left"/>"#,
                        to.max(from + 360)
                    )]
                }
            };
        }
        let open = |look: &str| format!(r#"<w:p><w:pPr><w:pStyle w:val="{style}"/>{look}</w:pPr>"#);
        let mut looks = looks.iter().map(|look| open(look));
        self.body.push_str(&looks.next().unwrap_or_else(|| open("")));
        for name in anchors {
            self.review.anchor(name, &mut self.body)?;
        }
        s.verses = looks.collect::<Vec<_>>().into_iter();
        let text = s.source.outline.title(id, b);
        let (runs, f) = self.runs(s, id, r, text, false)?;
        s.verses = Vec::new().into_iter();
        s.no_indent = false;
        self.review.wrap(&mut self.body, &runs, f, s.origin(r, "verse", false))?;
        self.body.push_str("</w:p>");
        Ok(())
    }
}
