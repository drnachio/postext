//! Source-preserving divider drags and structural panel edits.
use super::split::{Axis, MIN_PERCENT, Size, Split, SplitItem, SplitList, boundaries, tenth};
use crate::{Error, Offset, Result};
use std::fmt::{self, Write};

const STAR: Size = Size::Auto { implicit: false };
const ROUNDING: f64 = 0.06;
type Pair = [f64; 2];

fn number(out: &mut fmt::Formatter<'_>, n: f64) -> fmt::Result {
    let n = tenth(n);
    if n == 0. {
        out.write_str("0")
    } else if n >= 1e21 {
        out.write_str(&format!("{n:e}").replace('e', "e+"))
    } else {
        write!(out, "{n}")
    }
}

impl fmt::Display for Size {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Size::Auto { implicit } => out.write_str(if implicit { "" } else { "*" }),
            Size::Fixed { start, end, percent } => {
                let suffix = if percent { "%" } else { "" };
                number(out, start)?;
                out.write_str(suffix)?;
                if let Some(b) = end
                    && tenth(b) != tenth(start)
                {
                    out.write_char('~')?;
                    number(out, b)?;
                    out.write_str(suffix)?;
                }
                Ok(())
            }
        }
    }
}

impl fmt::Display for SplitList {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, item) in self.items.iter().enumerate() {
            if i > 0 {
                out.write_str(if self.axis == Some(Axis::Columns) { " | " } else { " / " })?;
            }
            let implicit = matches!(item.size, Size::Auto { implicit: true });
            if let Some(list) = &item.children {
                if !implicit {
                    write!(out, "{} ", item.size)?;
                }
                write!(out, "[{list}]")?;
            } else if implicit {
                out.write_char('*')?;
            } else {
                write!(out, "{}", item.size)?;
            }
        }
        Ok(())
    }
}

fn starts(lines: &[Pair], i: usize) -> Pair {
    if i == 0 { [0.; 2] } else { lines[i - 1] }
}
fn interval(lines: &[Pair], i: usize) -> Pair {
    let lo = starts(lines, i);
    let hi = lines.get(i).copied().unwrap_or([100.; 2]);
    [hi[0] - lo[0], hi[1] - lo[1]]
}

fn fixed([a, b]: Pair, like: Size) -> Size {
    Size::Fixed {
        start: tenth(a.max(0.)),
        end: ((tenth(b) - tenth(a)).abs() > 1e-9).then(|| tenth(b.max(0.))),
        percent: matches!(like, Size::Fixed { percent: true, .. }),
    }
}

fn agrees(lines: &[Pair], actual: &[Pair]) -> bool {
    lines.len() == actual.len()
        && lines.iter().flatten().zip(actual.iter().flatten()).all(|(a, b)| (a - b).abs() < ROUNDING)
}

fn drag(lines: &mut [Pair], i: usize, at: f64, end: Option<f64>) {
    let lo = starts(lines, i).map(|p| p + MIN_PERCENT);
    let hi = lines.get(i + 1).copied().unwrap_or([100.; 2]).map(|p| p - MIN_PERCENT);
    let [a, b] = if let Some(e) = end {
        [at.min(hi[0]).max(lo[0]), e.min(hi[1]).max(lo[1])]
    } else {
        let [a, b] = lines[i];
        let delta = (at - a).min((hi[0] - a).min(hi[1] - b)).max((lo[0] - a).max(lo[1] - b));
        [a + delta, b + delta]
    };
    lines[i] = [tenth(a), tenth(b)];
}

/// Move the zero-based divider within a list, preserving other source
/// tokens. The first percentage specifies the start. With no end, keep
/// the current slant. Invalid paths or divider indices leave the text
/// unchanged. Non-finite authoring coordinates return an error.
pub fn move_divider(source: &str, path: &[usize], boundary: usize, start: f64, end: Option<f64>) -> Result<String> {
    if !start.is_finite() || end.is_some_and(|x| !x.is_finite()) {
        return Err(Error::Configuration("comic divider position".into()));
    }
    let split = Split::parse(source)?;
    let Some(list) = split.tree.list(path) else { return Ok(source.to_owned()) };
    let mut lines = list.lines();
    if boundary >= lines.len() {
        return Ok(source.to_owned());
    }
    drag(&mut lines, boundary, start, end);
    let revised = |i: usize| fixed(interval(&lines, i), list.items[i].size);
    // Keep auto sizes whenever the intended positions still resolve.
    // Try the fixed neighbours first, then one star, then both.
    let mut required = 0;
    for side in 0..2 {
        if matches!(list.items[boundary + side].size, Size::Fixed { .. }) {
            required |= 1 << side;
        }
    }
    let replace = |mask: u8, i: usize| i >= boundary && i <= boundary + 1 && (mask & (1 << (i - boundary))) != 0;
    let mask = (0u8..4).find(|&mask| {
        if mask & required != required {
            return false;
        }
        let actual = boundaries(
            list.items.iter().enumerate().map(|(i, item)| if replace(mask, i) { revised(i) } else { item.size }),
        );
        agrees(&lines, &actual)
    });
    let mut out = String::with_capacity(source.len());
    let mut copied = 0;
    for (i, item) in list.items.iter().enumerate() {
        if mask.is_some_and(|m| !replace(m, i)) {
            continue;
        }
        out.push_str(&source[copied..item.token.start.utf8]);
        write!(out, "{}", revised(i)).expect("String writer");
        copied = item.token.end.utf8;
        if matches!(item.size, Size::Auto { implicit: true }) && source[copied..].starts_with('[') {
            out.push(' ');
        }
    }
    out.push_str(&source[copied..]);
    Ok(out)
}

fn list_mut<'a>(mut list: &'a mut SplitList, path: &[usize]) -> Option<&'a mut SplitList> {
    for &i in path {
        list = list.items.get_mut(i)?.children.as_deref_mut()?;
    }
    Some(list)
}
fn empty(size: Size) -> SplitItem {
    SplitItem { size, source: Offset::ZERO..Offset::ZERO, token: Offset::ZERO..Offset::ZERO, children: None }
}
fn half(pair: Pair, like: Size) -> Size {
    fixed(pair.map(|x| x / 2.), like)
}

/// Divide a panel in two. The path includes the panel index. Preserve
/// the first panel's contents. Return the canonical split expression.
pub fn split_cell(source: &str, cell: &[usize], axis: Axis) -> Result<String> {
    let mut tree = Split::parse(source)?.tree;
    let Some((&index, path)) = cell.split_last() else { return Ok(source.to_owned()) };
    let parent = path.split_last().and_then(|(_, p)| tree.list(p)).and_then(|parent| parent.axis);
    let Some(list) = list_mut(&mut tree, path) else { return Ok(source.to_owned()) };
    let Some(item) = list.items.get(index) else { return Ok(source.to_owned()) };
    let along = list.axis.or_else(|| parent.map(Axis::cross));
    if along.is_none_or(|a| a == axis) {
        let size = item.size;
        let (first, second) = if let Some(values) = size.values()
            && index + 1 < list.items.len()
        {
            let part = half(values, size);
            (part, part)
        } else {
            let part = half(interval(&list.lines(), index), size);
            let shares = list.items.iter().filter(|v| matches!(v.size, Size::Auto { .. })).count();
            (part, if size.values().is_none() && shares > 1 { part } else { STAR })
        };
        list.items[index].size = first;
        list.items.insert(index + 1, empty(second));
        list.axis = Some(axis);
    } else {
        let item = &mut list.items[index];
        if let Some(kids) = item.children.as_mut().filter(|group| group.items.len() > 1) {
            let i = kids.items.len() - 1;
            kids.items[i].size = half(interval(&kids.lines(), i), kids.items[i].size);
            kids.items.push(empty(STAR));
        } else {
            if cell.len() > super::parse::MAX_NESTING {
                return Err(Error::Limit("comic split nesting"));
            }
            item.children = Some(Box::new(SplitList {
                axis: Some(axis),
                items: vec![empty(STAR), empty(STAR)],
                source: Offset::ZERO..Offset::ZERO,
            }));
            if matches!(item.size, Size::Auto { .. }) {
                item.size = STAR;
            }
        }
    }
    Ok(tree.to_string())
}

/// Remove a divider, keeping the first cell's children. Collapse
/// brackets that would otherwise leave a redundant single child.
pub fn merge_cells(source: &str, path: &[usize], boundary: usize) -> Result<String> {
    let mut tree = Split::parse(source)?.tree;
    let Some(list) = list_mut(&mut tree, path) else { return Ok(source.to_owned()) };
    let mut lines = list.lines();
    if boundary >= lines.len() {
        return Ok(source.to_owned());
    }
    let a = list.items[boundary].size;
    let b = list.items[boundary + 1].size;
    let x = interval(&lines, boundary);
    let y = interval(&lines, boundary + 1);
    let fixed = fixed([x[0] + y[0], x[1] + y[1]], if a.values().is_some() { a } else { b });
    lines.remove(boundary);
    list.items.remove(boundary + 1);
    list.items[boundary].size = STAR;
    if (a.values().is_some() && b.values().is_some()) || !agrees(&lines, &list.lines()) {
        list.items[boundary].size = fixed;
    }
    if list.items.len() == 1 {
        list.axis = None;
        if let Some((&owner, parent)) = path.split_last() {
            let kids = list.items[0].children.take().filter(|group| group.items.len() > 1);
            let parent = list_mut(&mut tree, parent).expect("validated parent");
            parent.items[owner].children = kids;
        }
    }
    Ok(tree.to_string())
}
