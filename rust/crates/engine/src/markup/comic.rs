//! Keep the script on the same conditional, substitution and index projection
//! as prose. Ranges stay local so moving a block does not visit its panels.
use super::{At, Cursor, Options, Parser, delta, extended, rewrite::Projection, rows};
use crate::utf16::Utf16 as _;
use crate::{
    Error, Offset, Result, Source,
    comics::{Properties, Script, SplitList},
};
use std::{ops::Range, sync::Arc};

/// The Markdown of a text panel, with its positions in the whole input. A
/// comic ends at its first bare `:::`, so that no container can close in it.
/// Its fence lines are blank, as in 1.x.
pub(super) fn panel(outer: &Cursor<'_>, range: Range<usize>, config: &serde_json::Value) -> Result<Vec<At>> {
    let from = outer.at(range.start as u32)?;
    let raw = outer.slice(range.start as u32, range.end as u32)?;
    // Where the input has more bytes than the white space, in UTF-16 units.
    let mut lost = vec![];
    let mut blocks = read(outer, &blank(raw, &mut lost, false), config)?;
    let across = |at: &Offset, b: &super::Block, p: usize| at.utf16 < p && at.utf16 + b.length.utf16 >= p;
    if lost.iter().any(|&(p, _)| blocks.iter().any(|(at, b)| across(at, b, p))) {
        // Within a listing the line has to keep its bytes too.
        lost.clear();
        blocks = read(outer, &blank(raw, &mut lost, true), config)?;
    }
    for (at, _) in &mut blocks {
        at.utf8 += lost.iter().take_while(|(p, _)| *p <= at.utf16).map(|(_, n)| n).sum::<usize>();
        *at = from + *at;
    }
    Ok(blocks)
}

/// White space in the place of each fence line, of the same length in UTF-16
/// and, with `bytes`, also in UTF-8.
fn blank(raw: &str, lost: &mut Vec<(usize, usize)>, bytes: bool) -> String {
    let mut text = String::with_capacity(raw.len());
    let mut units = 0;
    for line in raw.split_inclusive('\n') {
        units += line.utf16_len();
        if !line.trim_start().starts_with(":::") {
            text.push_str(line);
            continue;
        }
        let before = text.len();
        for c in line.chars() {
            text.push_str(match (c, c.len_utf8()) {
                ('\n', _) => "\n",
                (_, 2) if bytes => "\u{a0}",
                (_, 3) if bytes => "\u{2003}",
                (_, 4) if bytes => "\u{a0}\u{a0}",
                (_, 4) => "  ",
                _ => " ",
            });
        }
        if text.len() - before < line.len() {
            lost.push((units, line.len() + before - text.len()));
        }
    }
    text
}

fn read(outer: &Cursor<'_>, text: &str, config: &serde_json::Value) -> Result<Vec<At>> {
    let mut parser = Parser::new();
    let mut options = Options::new(config);
    let mut extra = extended::Extra::default();
    let Parser { scanner, arena, units, .. } = &mut parser;
    if options.has(postext_parse::arena::OPT_GFM) && text.contains("]:") {
        options.links = super::gfm::definitions(outer.text);
    }
    if !scanner.parse(text, options.flags, arena)
        && !scanner.parse_extended(text, options.flags, arena, |lines, i| extra.consume(text, lines, i, &options))
    {
        return Err(Error::Unsupported("unresolved Markdown in a text panel".into()));
    }
    let cursor = Cursor::new(text, units);
    let mut blocks = rows(&cursor, &mut options, arena, &mut extra, |_, _| Ok(()))?;
    extra.finish(&cursor, &mut blocks);
    Ok(blocks)
}

/// A script, and the Markdown of its text panels in the projected input.
type Read = (Script, Vec<Range<usize>>);

impl Projection<'_> {
    pub(super) fn comic(&self, source: &Source, front: Offset, at: Offset, len: Offset) -> Result<Option<Read>> {
        let raw = self.text.get(at.utf8..at.utf8 + len.utf8).ok_or(Error::InvalidPosition)?;
        let Some(mut page) = Script::parse(raw)? else { return Ok(None) };
        let texts = page.panels.iter().filter_map(|p| p.text.clone()).filter(|r| !r.is_empty());
        let texts = texts.map(|r| at.utf16 + r.start..at.utf16 + r.end).collect();
        if !self.changed() {
            return Ok(Some((page, texts)));
        }
        let origin = self.original(at.utf16);
        let unit = |n: usize| self.original(at.utf16 + n).saturating_sub(origin);
        let pos = |n: usize| source.at_utf16(front.utf16 + origin + n);
        let range = |r: &mut Range<usize>| *r = unit(r.start)..unit(r.end);
        page.length = delta(pos(0)?, pos(unit(page.length.utf16))?);
        if let Some(r) = page.properties.sources.get("split") {
            let start = unit(r.start);
            let base = pos(start)?;
            let restore = |v: Offset| -> Result<Offset> { Ok(delta(base, pos(unit(r.start + v.utf16))?)) };
            let restore = |v: &mut Range<Offset>| -> Result<()> {
                *v = restore(v.start)?..restore(v.end)?;
                Ok(())
            };
            split(&mut page.split.tree, &restore)?;
            for issue in &mut page.split.issues {
                restore(&mut issue.source)?;
            }
        }
        let props = |p: &mut Properties| {
            if let Some(r) = &mut p.range {
                range(r);
            }
            p.sources.values_mut().for_each(range);
        };
        props(&mut page.properties);
        page.stray.iter_mut().for_each(range);
        for panel in &mut page.panels {
            props(&mut panel.properties);
            range(&mut panel.source);
            range(&mut panel.header);
            if let Some(r) = &mut panel.text {
                range(r);
            }
            for item in &mut panel.items {
                props(&mut item.properties);
                range(&mut item.label);
                let from = item.content.start;
                range(&mut item.content);
                let map = |i: usize| unit(from + i).saturating_sub(item.content.start);
                let old = item.text.clone();
                item.text.set_map((0..old.units()).map(|i| map(old.original(i).unwrap())));
                if old.jumps.iter().any(|j| j.escaped || j.reading) {
                    for j in Arc::make_mut(&mut item.text.jumps) {
                        if let Ok(index) = old.jumps.binary_search_by_key(&j.display, |j| j.display) {
                            j.reading = old.jumps[index].reading;
                            j.escaped = old.jumps[index].escaped;
                        }
                    }
                }
                if old.spans.iter().any(|s| s.replacement.is_some()) {
                    for s in Arc::make_mut(&mut item.text.spans) {
                        if let Some(r) = &mut s.replacement {
                            *r = map(r.start)..map(r.end);
                        }
                    }
                }
            }
        }
        Ok(Some((page, texts)))
    }
}
fn split(list: &mut SplitList, range: &impl Fn(&mut Range<Offset>) -> Result<()>) -> Result<()> {
    range(&mut list.source)?;
    for item in &mut list.items {
        range(&mut item.token)?;
        range(&mut item.source)?;
        if let Some(children) = &mut item.children {
            split(children, range)?;
        }
    }
    Ok(())
}
