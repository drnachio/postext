//! Match disconnected continuations, then interpret reversible break
//! labels on frames previously emitted by the Postext writer.
use super::super::{
    format::{CharacterFormat, StyleResolver},
    spreads::Item,
    story::{Direction, Orientation},
};
use super::*;
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    sync::Arc,
};
const BREAK: Inline = Inline::Special { character: Special::ForcedLineBreak, code: None };
pub(super) fn label(item: &Item) -> Option<(bool, &[u8])> {
    let p = item
        .props
        .properties
        .get("Label")?
        .named("KeyValuePair")
        .find(|kv| kv.attr("Key") == Some("postext:thread"))?;
    let (mode, codes) = p.attr("Value")?.split_once(':')?;
    (matches!(mode, "k" | "r") && codes.bytes().all(|c| b"snhbpc".contains(&c)))
        .then_some((mode == "k", codes.as_bytes()))
}
fn tail_settings(first: &mut Paragraph, last: &Paragraph) {
    let attrs = &mut Arc::make_mut(&mut first.props).attrs;
    for name in ["Justification", "SpaceAfter"] {
        if let Some(v) = last.props.attrs.get(name) {
            attrs.insert(name.into(), v.clone());
        } else {
            attrs.shift_remove(name);
        }
    }
    first.break_after.clone_from(&last.break_after);
}
fn glue(p: &mut Paragraph, at: Option<(usize, usize)>, code: u8) {
    if code == b'b' {
        if let Some(r) = p.runs.last_mut() {
            r.content.push(BREAK);
        }
        return;
    }
    let Some((r, i)) = at else { return };
    let Inline::Text { text } = &mut p.runs[r].content[i] else { return };
    if code == b's' && !text.ends_with(char::is_whitespace) {
        text.push(' ');
    }
    if code == b'h' && text.ends_with(['-', '‐', '\u{ad}']) {
        text.pop();
    }
}
fn rejoined(paras: &[Paragraph], kept: bool, codes: &[u8]) -> Option<Vec<Paragraph>> {
    let mut breaks = paras.len().checked_sub(1)?;
    if kept {
        breaks += paras
            .iter()
            .flat_map(|p| &p.runs)
            .flat_map(|r| &r.content)
            .filter(|i| matches!(i, Inline::Special { character: Special::ForcedLineBreak, .. }))
            .count();
    }
    if breaks != codes.len() {
        return None;
    }
    let mut codes = codes.iter().copied();
    let mut out = Vec::new();
    let mut current: Option<Paragraph> = None;
    let mut last_text = None;
    for (j, p) in paras.iter().enumerate() {
        if let Some(prior) = current.as_mut() {
            tail_settings(prior, p);
        }
        let dst = current.get_or_insert_with(|| Paragraph {
            props: p.props.clone(),
            paragraph_style: p.paragraph_style.clone(),
            break_after: p.break_after.clone(),
            endnote_range: p.endnote_range.clone(),
            runs: Vec::new(),
        });
        for r in &p.runs {
            let mut props = r.props.clone();
            if kept {
                let b = Arc::make_mut(&mut props);
                b.attrs.shift_remove("NoBreak");
                b.attrs.shift_remove("Tracking");
                b.properties.shift_remove("Leading");
            }
            let at = dst.runs.len();
            dst.runs.push(Run {
                props,
                character_style: r.character_style.clone(),
                content: Vec::with_capacity(r.content.len()),
                link_source: r.link_source.clone(),
                cross_reference: r.cross_reference.clone(),
                conditions: r.conditions.clone(),
                change: r.change,
                tags: r.tags.clone(),
                hidden: r.hidden,
            });
            for i in &r.content {
                if kept && matches!(i, Inline::Special { character: Special::ForcedLineBreak, .. }) {
                    glue(dst, last_text, codes.next()?);
                } else {
                    let data = &mut dst.runs[at].content;
                    if matches!(i, Inline::Text { .. }) {
                        last_text = Some((at, data.len()));
                    }
                    data.push(i.clone());
                }
            }
        }
        if j + 1 == paras.len() {
            break;
        }
        match codes.next()? {
            code @ (b'p' | b'c') => {
                dst.break_after = (code == b'c').then(|| "NextColumn".to_owned());
                out.push(current.take()?);
                last_text = None;
            }
            code => glue(dst, last_text, code),
        }
    }
    out.push(current?);
    Some(out)
}
pub(super) fn rejoin<'a>(
    order: &ReadingOrder<'a>,
    stories: &mut [Thread<'a>],
    nested: &mut HashMap<&'a str, Vec<Paragraph>>,
    rep: &mut Reporter,
    cancel: &CancellationToken,
) -> Result<()> {
    let mut seen = HashSet::new();
    for t in stories {
        let mut pending = t.anchored.clone();
        while let Some(a) = pending.pop() {
            checkpoint(cancel)?;
            if !seen.insert(a.story) {
                continue;
            }
            if let Some(e) = order.get(a.story) {
                pending.extend_from_slice(&e.anchored);
                if let Some((kept, codes)) = label(a.item)
                    && let Some(ps) = rejoined(&e.story.paragraphs, kept, codes)
                {
                    nested.insert(a.story, ps);
                }
            }
        }
        let Some((kept, codes)) = t.frames.first().and_then(|f| label(f.item)) else {
            continue;
        };
        if let Some(ps) = rejoined(&t.paragraphs, kept, codes) {
            t.paragraphs = Cow::Owned(ps);
        } else if t.frames.len() >= 2 {
            rep.add("threadEdited",Severity::Info,"The running text of a book exported from Postext was edited in InDesign: its lines are read as InDesign holds them",Some(&t.story.id));
        }
    }
    Ok(())
}

pub(super) fn dominant(p: &Paragraph) -> Option<&Run> {
    if p.runs.len() <= 1 {
        return p.runs.first();
    }
    let mut groups = Vec::<(&Run, usize)>::new();
    for r in &p.runs {
        let n = r
            .content
            .iter()
            .map(|i| match i {
                Inline::Text { text } => text.trim().encode_utf16().count(),
                _ => 0,
            })
            .sum::<usize>();
        if let Some((_, sum)) = groups.iter_mut().find(|(other, _)| {
            other.character_style == r.character_style
                && (Arc::ptr_eq(&other.props, &r.props) || other.props == r.props)
        }) {
            *sum += n;
        } else {
            groups.push((r, n));
        }
    }
    groups.into_iter().rev().max_by_key(|(_, n)| *n).map(|(r, _)| r)
}
pub(super) fn typography(resolver: &mut StyleResolver<'_>, p: &Paragraph) -> CharacterFormat {
    match dominant(p) {
        Some(r) => resolver.run(p, r).character_format(),
        None => resolver.paragraph(p).character_format(),
    }
}
fn has_text(p: &Paragraph) -> bool {
    p.runs.iter().flat_map(|r| &r.content).any(|i| matches!(i,Inline::Text{text}if !text.trim().is_empty()))
}
fn matches_face(a: &CharacterFormat, b: &CharacterFormat) -> bool {
    a.font_family == b.font_family
        && a.point_size == b.point_size
        && (a.leading - b.leading).abs() < 0.01
        && a.font_style == b.font_style
}
fn combined(a: &mut Paragraph, b: &Paragraph) {
    tail_settings(a, b);
    a.endnote_range = None;
    let mut br = Run { content: vec![BREAK], ..Default::default() };
    if let Some(r) = a.runs.last() {
        br.props = r.props.clone();
        br.character_style.clone_from(&r.character_style);
    }
    a.runs.push(br);
    a.runs.extend_from_slice(&b.runs);
}

fn links(doc: &Document, stories: &[Thread<'_>], cancel: &CancellationToken) -> Result<HashMap<usize, usize>> {
    use super::super::geometry::Bounds;
    let same_column = |a: Bounds, b: Bounds| a.right.min(b.right) - a.left.max(b.left) > 0.5 * a.width().min(b.width());
    let mut resolver = StyleResolver::new(&doc.resources.styles);
    let mut next = HashMap::new();
    let mut taken = HashSet::new();
    let mut pages = HashMap::<isize, Vec<(usize, Bounds)>>::new();
    let mut candidates = Vec::new();
    let mut first = HashMap::new();
    for (i, t) in stories.iter().enumerate() {
        if t.frames.is_empty()
            || t.story.direction != Direction::Ltr
            || t.story.orientation != Orientation::Horizontal
            || !t.frames.iter().all(|f| !f.text_path && f.bounds.is_some() && f.page_index >= 0)
        {
            continue;
        }
        let Some(p) = t.paragraphs.iter().find(|p| has_text(p)) else {
            continue;
        };
        first.insert(i, p);
        candidates.push(i);
        for f in &t.frames {
            pages.entry(f.page_index).or_default().push((i, f.bounds.unwrap()));
        }
    }
    for &i in &candidates {
        checkpoint(cancel)?;
        let t = &stories[i];
        let tail = t.frames.last().unwrap();
        let Some(last) = t
            .paragraphs
            .last()
            .filter(|p| has_text(p) && p.props.attrs.get("Justification").is_some_and(|s| s == "FullyJustified"))
        else {
            continue;
        };
        if tail.item.text_frame.as_ref().is_some_and(|f| f.next.is_some()) {
            continue;
        }
        let b = tail.bounds.unwrap();
        let page = tail.page_index;
        if pages[&page].iter().any(|&(j, r)| {
            j != i && first[&j].paragraph_style == last.paragraph_style && r.top >= b.bottom - 2. && same_column(r, b)
        }) {
            continue;
        }
        let face = typography(&mut resolver, last);
        let mut best = None;
        for &n in &[page, page.saturating_add(1)] {
            for &(j, _) in pages.get(&n).into_iter().flatten() {
                let head = stories[j].frames[0];
                if j == i
                    || taken.contains(&j)
                    || head.page_index != n
                    || first[&j].paragraph_style != last.paragraph_style
                    || head.item.text_frame.as_ref().is_some_and(|f| f.previous.is_some())
                {
                    continue;
                }
                let r = head.bounds.unwrap();
                if (n == page && r.left < b.right - 2.) || (r.width() - b.width()).abs() > 8. {
                    continue;
                }
                if !matches_face(&face, &typography(&mut resolver, first[&j])) {
                    continue;
                }
                let pos = (n, r.left, r.top, j);
                if best.is_none_or(|v| pos < v) {
                    best = Some(pos);
                }
            }
            if best.is_some() {
                break;
            }
        }
        let Some((n, _, _, j)) = best else { continue };
        let r = stories[j].frames[0].bounds.unwrap();
        if pages[&n].iter().any(|&(k, a)| {
            k != j
                && k != i
                && first[&k].paragraph_style == last.paragraph_style
                && a.top < r.top - 2.
                && same_column(a, r)
        }) {
            continue;
        }
        // Malformed zero-width or backward-pointing frames must not
        // remove an entire cycle or lead to an unbounded walk.
        let mut at = j;
        while let Some(&k) = next.get(&at) {
            at = k;
        }
        if at == i {
            continue;
        }
        next.insert(i, j);
        taken.insert(j);
    }
    Ok(next)
}
pub(super) fn continued<'a>(
    doc: &Document,
    stories: Vec<Thread<'a>>,
    rep: &mut Reporter,
    cancel: &CancellationToken,
) -> Result<Vec<Thread<'a>>> {
    let next = links(doc, &stories, cancel)?;
    if next.is_empty() {
        return Ok(stories);
    }
    let taken = next.values().copied().collect::<HashSet<_>>();
    let mut entries: Vec<_> = stories.into_iter().map(Some).collect();
    let mut out = Vec::with_capacity(entries.len() - taken.len());
    for i in 0..entries.len() {
        if taken.contains(&i) {
            continue;
        }
        let mut thread = entries[i].take().unwrap();
        let mut pos = i;
        while let Some(&j) = next.get(&pos) {
            checkpoint(cancel)?;
            let other = entries[j].take().unwrap();
            let from = other.paragraphs.iter().position(has_text).unwrap();
            let dest = thread.paragraphs.to_mut();
            let at = dest.len() - 1;
            let p = &mut dest[at];
            let example = sample(p);
            combined(p, &other.paragraphs[from]);
            dest.extend_from_slice(&other.paragraphs[from + 1..]);
            thread.frames.extend(other.frames);
            thread.sources.extend(other.sources);
            thread.anchored.extend(other.anchored.into_iter().map(|mut a| {
                a.paragraph = (a.paragraph + at).saturating_sub(from);
                a
            }));
            rep.add("continuedParagraphs",Severity::Info,"A paragraph the document cuts in two stories at a frame break (its first piece justified to the last line) is one paragraph again; its frames are chained, and the line that ended the first piece is justified as the lines about it",Some(&example));
            pos = j;
        }
        out.push(thread);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(s: &str) -> Paragraph {
        Paragraph {
            runs: vec![Run { content: vec![Inline::Text { text: s.into() }], ..Default::default() }],
            ..Default::default()
        }
    }
    #[test]
    fn rejoin_kept_lines_preserves_original_and_validates_every_boundary() {
        let mut one = line("Some-");
        one.runs[0].content.extend([BREAK, Inline::Text { text: "thing".into() }]);
        Arc::make_mut(&mut one.runs[0].props).attrs.insert("NoBreak".into(), "true".into());
        let src = vec![one, line("new"), line("chapter"), line("two")];
        assert!(rejoined(&src, true, b"sp").is_none());
        let result = rejoined(&src, true, b"hscb").unwrap();
        assert_eq!(super::super::super::story::plain_text(&result), "Something new\nchapter\ntwo");
        assert_eq!(result[0].break_after.as_deref(), Some("NextColumn"));
        assert!(!result[0].runs[0].props.attrs.contains_key("NoBreak"));
        assert!(src[0].runs[0].props.attrs.contains_key("NoBreak"));
        assert!(rejoined(&src, false, b"hscb").is_none());
    }
}
