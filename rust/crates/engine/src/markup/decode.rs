//! Interpret the existing arena once into stable native semantic objects.
use super::{
    At, Attributes, Block, BlockKind, Cursor, Inline, ListKind, Marks, Options, Text, delta, edges, inline,
    text::Builder,
};
use crate::{Error, Result};
use postext_parse::arena::*;
use serde_json::json;

pub(super) const DIRECTIVES: [&str; 15] = [
    "pagebreak",
    "numbering",
    "columnbreak",
    "space",
    "toc",
    "index",
    "bibliography",
    "references",
    "verse",
    "page",
    "strip",
    "figure",
    "solutions",
    "terms",
    "glossary",
];
const CONTAINERS: [&str; 13] = [
    "callout",
    "paragraphs",
    "part",
    "columns",
    "paper",
    "diecut",
    "frame",
    "abstract",
    "acknowledgments",
    "acknowledgements",
    "data-availability",
    "conflict",
    "supplementary",
];

fn pool(arena: &ChapterArena, off: u32, count: u32) -> Result<&str> {
    let a = off as usize;
    let bytes = arena.strings_u8.get(a..a + count as usize).ok_or(Error::InvalidPosition)?;
    std::str::from_utf8(bytes).map_err(|_| Error::InvalidPosition)
}

fn spans(cursor: &Cursor<'_>, arena: &ChapterArena, row: &[u32]) -> Result<Text> {
    let mut builder = Builder::default();
    let mut unit = row[10] as usize;
    for s in arena.spans_u32.as_chunks::<SPAN_STRIDE>().0.iter().skip(row[6] as usize).take(row[7] as usize) {
        let flags = s[0];
        let text = if flags & SFLAG_SEP_TAB != 0 {
            "\t"
        } else if flags & SFLAG_SEP_NL != 0 {
            "\n"
        } else if flags & SFLAG_TEXT_IN_POOL != 0 {
            pool(arena, s[1], s[2])?
        } else {
            cursor.slice(s[1], s[2])?
        };
        let role = if flags & SFLAG_RUBY != 0 {
            let rt =
                if flags & SFLAG_RUBY_RT_IN_POOL != 0 { pool(arena, s[3], s[4])? } else { cursor.slice(s[3], s[4])? };
            Inline::Ruby(rt.into(), flags & SFLAG_RUBY_GROUP != 0)
        } else {
            Inline::Text
        };
        let marks = Marks { bold: flags & SFLAG_BOLD != 0, italic: flags & SFLAG_ITALIC != 0, ..Default::default() };
        let at = arena.smap_u32.get(unit).copied().unwrap_or(row[2]).saturating_sub(row[2]);
        builder.push(text, at as usize, &marks, role, &Attributes::new(), None);
        unit += postext_parse::utf16::utf16_len(text.as_bytes()) as usize;
    }
    let mut result = builder.finish();
    let map = arena.smap_u32.get(row[10] as usize..unit).ok_or(Error::InvalidPosition)?;
    result.set_map(map.iter().map(|pos| pos.saturating_sub(row[2]) as usize));
    Ok(result)
}

pub(super) fn block(cursor: &Cursor<'_>, options: &Options<'_>, arena: &ChapterArena, row: &[u32]) -> Result<At> {
    let (kind, flags, a, b, ta, tb, meta) = (row[0], row[1], row[2], row[3], row[4], row[5], row[11]);
    let (start, end) = (cursor.at(a)?, cursor.at(b)?);
    let kind = match kind {
        BLK_PARAGRAPH | BLK_VERSE_BAYT => BlockKind::Paragraph,
        BLK_HEADING => BlockKind::Heading(meta as u8),
        BLK_BLOCKQUOTE => BlockKind::Quote,
        BLK_LIST_ITEM => {
            let marker = match (flags >> BFLAG_LIST_KIND_SHIFT) & 3 {
                1 => ListKind::Ordered,
                2 => ListKind::Task(flags & BFLAG_TASK_CHECKED != 0),
                _ => ListKind::Bullet,
            };
            BlockKind::ListItem(
                marker,
                ((flags >> BFLAG_LIST_DEPTH_SHIFT) & 7) as u8,
                (flags & BFLAG_HAS_START_NUMBER != 0).then_some(meta),
            )
        }
        BLK_RESOURCE => BlockKind::Resource(cursor.slice(ta, tb)?.into()),
        // The scanner may see other characters in the lines of a formula.
        BLK_MATH_DISPLAY if flags & BFLAG_TEXT_IN_POOL != 0 => {
            let lines = cursor.slice(a, b)?.split('\n').skip(1).map(|l| l.strip_suffix('\r').unwrap_or(l));
            let formula = lines.filter(|l| edges::trim(l) != "$$").collect::<Vec<_>>().join("\n");
            BlockKind::Math(formula.into())
        }
        BLK_MATH_DISPLAY => BlockKind::Math(cursor.slice(ta, tb)?.into()),
        BLK_DIRECTIVE => BlockKind::Directive(DIRECTIVES[meta as usize].into()),
        BLK_CONTAINER_START => BlockKind::Begin(CONTAINERS[(meta >> 24) as usize].into()),
        BLK_CONTAINER_END => BlockKind::End(CONTAINERS[(meta >> 24) as usize].into()),
        _ => return Err(Error::Unsupported(format!("arena block {kind}"))),
    };
    let mut item = Block::new(kind, delta(start, end));
    item.verse = row[0] == BLK_VERSE_BAYT;
    if item.verse {
        item.model = Some(json!({"paired":true,"stanza":0,"last":true}).into());
    }
    item.continues = flags & BFLAG_CONTINUES_PARA != 0;
    for attr in arena.attrs_u32.as_chunks::<ATTR_STRIDE>().0.iter().skip(row[8] as usize).take(row[9] as usize) {
        let flags = attr[6];
        let key = if flags & AFLAG_IS_ID_SHORTHAND != 0 { "id" } else { cursor.slice(attr[0], attr[1])? };
        let value = if flags & AFLAG_FLAG != 0 { "" } else { cursor.slice(attr[2], attr[3])? };
        if flags & AFLAG_IS_FN_DEF != 0 {
            item.footnote = Some(value.into());
        } else {
            item.attrs.insert(key.to_owned(), value.to_owned());
        }
    }
    if flags & BFLAG_GFM_BREAK != 0 {
        item.model = Some(json!({"construct":"break"}).into());
    }
    // The kernel does not say that the base of a reading is raised or lowered.
    let rows = arena.spans_u32.as_chunks::<SPAN_STRIDE>().0.iter();
    let read = rows.skip(row[6] as usize).take(row[7] as usize).any(|s| s[0] & SFLAG_RUBY != 0)
        && cursor.slice(a, b)?.contains(['^', '~', '+']);
    if flags & BFLAG_TS_INLINE != 0 || read {
        let quote = matches!(item.kind, BlockKind::Quote);
        let (raw, offset) = if quote || flags & BFLAG_MULTILINE != 0 {
            (cursor.slice(a, b)?, 0)
        } else {
            (cursor.slice(ta, tb)?, ta.saturating_sub(a) as usize)
        };
        inline::read(&mut item, raw, offset, options);
        if let Some(at) = options.dollar.take() {
            options.unclosed.borrow_mut().push((a as usize + at, b as usize));
        }
    } else if flags & BFLAG_PLAIN_IDENTITY != 0 {
        item.text = Text::plain(cursor.slice(ta, tb)?, ta.saturating_sub(a) as usize);
    } else if row[7] > 0 {
        item.text = spans(cursor, arena, row)?;
    }
    Ok((start, item))
}
