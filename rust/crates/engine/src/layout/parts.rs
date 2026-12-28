//! A part owns one physical opening. The running mark survives the
//! end of its style scope and can start on a preceding parity blank.
mod art;
mod number;
#[cfg(feature = "publication")]
mod words;
use super::{Content, Control, Item, Plan};
use crate::utf16::Utf16 as _;
use crate::{Block, BlockId, Error, Page, Part, Result, Styles, vdt::Role};
#[cfg(feature = "publication")]
pub(super) use art::row_look;
pub(super) use art::{Opening, design_rows, verso};
use std::collections::BTreeMap;
use std::sync::Arc;
#[cfg(feature = "publication")]
pub(crate) use words::opening_words;

/// Whether a part that starts here comes under the break of the one before
/// it. Its page has the title alone, and its text follows in the columns.
pub(super) fn owes(styles: &Styles, list: &[Item]) -> bool {
    let waits = |i: &&Item| {
        matches!(
            i.content,
            Content::Control(
                Control::Part(_) | Control::Skip(_) | Control::Number(_) | Control::Break { manual: true, .. }
            )
        )
    };
    styles.settings["parts"]["breakAfter"]["enabled"] != false
        && match list.iter().rev().find(|i| !waits(i)) {
            Some(item) => matches!(item.content, Content::Control(Control::EndPart)),
            None => styles.start.after_part,
        }
}

/// Where a part ends in the text so far. The titles at its end belong to what
/// follows them, unless a break parts them.
pub(super) fn end(styles: &Styles, list: &[Item]) -> usize {
    if styles.settings["parts"]["breakAfter"]["enabled"] != false {
        return list.len();
    }
    let titles = |i: &&Item| matches!(i.role, Role::Heading(_)) && i.style.keep_next;
    let at = list.len() - list.iter().rev().take_while(titles).count();
    // A part with nothing but titles keeps them.
    let alone = at.checked_sub(1).is_none_or(|i| matches!(list[i].content, Content::Control(Control::Part(_))));
    if alone { list.len() } else { at }
}

pub(crate) fn hidden(styles: &Styles, b: &Block) -> bool {
    styles.settings["parts"]["page"] == false
        || b.attrs
            .get("page")
            .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "no" | "0" | "off"))
}

pub(crate) fn palette(mut s: &str) -> BTreeMap<Arc<str>, Arc<str>> {
    let separator = |c: char| c.is_whitespace() || c == ',' || c == ';';
    let mut colors = BTreeMap::new();
    while !s.is_empty() {
        s = s.trim_start_matches(separator);
        let id = s.split_once(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '_' | '-')).map_or(s, |(k, _)| k);
        let rest = s[id.len()..].trim_start();
        if !id.is_empty()
            && let Some(value) = rest.strip_prefix(['=', ':'])
        {
            let value = value.trim_start();
            let color = value.strip_prefix('#').unwrap_or(value);
            let hex = color.split(separator).next().unwrap_or_default();
            if matches!(hex.len(), 3 | 6 | 8) && hex.bytes().all(|c| c.is_ascii_hexdigit()) {
                colors.insert(Arc::from(id), format!("#{}", hex.to_ascii_lowercase()).into());
                s = &color[hex.len()..];
                continue;
            }
        }
        // A bad pair cannot swallow a following valid one.
        s = s.split_once(separator).map_or("", |(_, tail)| tail);
    }
    colors
}

fn read(plan: &Plan<'_>, block: BlockId, opening: Option<usize>) -> Result<Arc<Part>> {
    let chapter = &plan.chapters[block.chapter];
    let b = chapter.block(block.index).ok_or(Error::InvalidPosition)?;
    let source = &plan.doc.chapter(block.chapter).ok_or(Error::InvalidPosition)?.source;
    let range = chapter.range(block.index).ok_or(Error::InvalidPosition)?;
    let attrs = crate::composed::attributes(source, range, b)?;
    let attr = |name: &str| b.attrs.get(name).map_or("", String::as_str);
    let raw = attr("title");
    let title = raw.trim();
    let title_range = if let Some(span) = attrs.get("title") {
        let skipped = if title.is_empty() { 0 } else { raw.len() - raw.trim_start().len() };
        let start = span.start.utf16 - range.start.utf16 + raw[..skipped].utf16_len();
        start..start + title.utf16_len()
    } else {
        0..b.length.utf16
    };
    Ok(Arc::new(Part {
        block,
        opening,
        title: title.into(),
        title_range,
        number: attr("number").trim().into(),
        palette: palette(attr("palette")),
        style: Some(attr("style").trim()).filter(|s| !s.is_empty()).map(Arc::from),
    }))
}

/// The part that is open where the book starts.
fn inherited(plan: &Plan<'_>) -> Option<Arc<Part>> {
    let part = plan.styles.start.part.as_ref()?;
    Some(Arc::new(Part {
        block: BlockId::ELSEWHERE,
        opening: None,
        title: part.title.clone(),
        title_range: 0..0,
        number: part.number.clone(),
        palette: part.palette.clone(),
        style: part.style.clone(),
    }))
}

#[derive(Default)]
pub(super) struct Marks {
    current: Option<Arc<Part>>,
    // The following block can share an existing sheet. Making a
    // separate flow run here would change the column balancing.
    pending: BTreeMap<BlockId, BlockId>,
}

impl Marks {
    pub fn new(plan: &Plan<'_>) -> Self {
        let mut marks = Self { current: inherited(plan), ..Self::default() };
        for (&start, &index) in &plan.outline.parts {
            if let Some(b) = plan.chapters[start.chapter].block(start.index)
                && hidden(plan.styles, b)
            {
                marks.pending.insert(BlockId { index, ..start }, start);
            }
        }
        marks
    }

    pub fn apply(&mut self, plan: &Plan<'_>, page: &mut Page, opener: Option<(usize, BlockId)>) -> Result<()> {
        if let Some((index, id)) = opener {
            while self.pending.first_key_value().is_some_and(|(&end, _)| end < id) {
                self.pending.pop_first();
            }
            if self.current.as_deref().is_none_or(|p| p.block != id) {
                self.current = Some(read(plan, id, Some(index))?);
            }
        } else if !self.pending.is_empty()
            && let Some(last) =
                page.fragments.iter().filter(|f| !matches!(f.role, crate::vdt::Role::Note(_))).map(|f| f.block).max()
        {
            let mut active = None;
            while self.pending.first_key_value().is_some_and(|(&end, _)| end < last) {
                active = self.pending.pop_first();
            }
            if let Some((_, id)) = active {
                self.current = Some(read(plan, id, None)?);
            }
        }
        page.part = self.current.clone();
        Ok(())
    }
}
