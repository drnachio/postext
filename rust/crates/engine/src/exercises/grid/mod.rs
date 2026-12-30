//! Bound dimensions before allocating or entering a placement search.
mod arithmetic;
mod crossword;
mod decimal;
mod search;
use super::{
    Exercise, Grid, Kind, Slot, SlotKind,
    build::{Body, Overrides, attr, pair, visible_text},
    random::Random,
    settings::{Settings, words},
};
use crate::utf16::Utf16 as _;
use crate::{Block, BlockId, CancellationToken, Error, Result};
use unicode_segmentation::UnicodeSegmentation;

struct Entry {
    id: BlockId,
    name: String,
    clue: String,
    letters: Vec<String>,
}
impl Grid {
    fn new(kind: Kind, area: usize, rows: usize, columns: usize, s: &Settings<'_>) -> Result<Self> {
        if rows.saturating_mul(columns) > 1_000_000 {
            return Err(Error::Limit("exercise grid cells"));
        }
        let size = s.pt(&s.style["grid"]["cell"], s.size * 1.6).min(s.width / columns.max(1) as f64);
        Ok(Self {
            kind,
            area,
            rows,
            columns,
            cell_pt: size,
            origin_pt: [0., 0.],
            rows_pt: vec![],
            dots_pt: None,
            rtl: s.rtl(),
            cells: vec![String::new(); rows * columns],
            width_pt: if kind == Kind::Match { s.width } else { columns as f64 * size },
            unplaced: vec![],
            clues: vec![],
            rules: vec![],
            arcs: vec![],
            operations: vec![],
            pairs: vec![],
        })
    }
}
pub(super) fn make(
    ex: &mut Exercise,
    lists: &Body<'_>,
    start: &Block,
    s: &Settings<'_>,
    over: &mut Overrides,
    area: usize,
    cancel: &CancellationToken,
) -> Result<()> {
    if lists.is_empty() {
        return Ok(());
    }
    if ex.kind == Kind::Match {
        return matching(ex, lists, start, s, over, area);
    }
    if ex.kind == Kind::Arithmetic {
        return arithmetic::build(ex, lists, s, over, area, cancel);
    }
    let mut entries = vec![];
    for &(id, b) in lists {
        cancel.check()?;
        if !ex.reads(b, s)? {
            continue;
        }
        let text = visible_text(b);
        let (word, clue) = text.split_once([':', '：']).unwrap_or((&text, ""));
        let name: String = word.chars().filter(|c| !c.is_whitespace() && !matches!(c, '-' | '‐')).collect();
        if name.is_empty() {
            continue;
        }
        let upper = if s.style["grid"]["uppercase"] != false { name.to_uppercase() } else { name.clone() };
        let letters: Vec<_> = upper.graphemes(true).map(str::to_owned).collect();
        if letters.len() > 512 || entries.len() >= 1024 {
            return Err(Error::Limit("exercise grid words"));
        }
        entries.push(Entry { id, name, clue: clue.trim().into(), letters });
    }
    if entries.is_empty() {
        return Ok(());
    }
    match ex.kind {
        Kind::Crossword => crossword::build(ex, &entries, s, over, area, cancel),
        Kind::WordSearch => {
            if start.attrs.contains_key("hidden") {
                for e in &entries {
                    over.entry(e.id).or_default().hidden = true;
                }
            }
            search::build(ex, &entries, start, s, area, cancel)
        }
        _ => unreachable!(),
    }
}

/// Whether a text is an operation of two numbers.
pub(super) fn operation(text: &str, s: &Settings<'_>) -> Result<bool> {
    Ok(decimal::Operation::parse(text, s)?.is_some())
}

fn matching(
    ex: &mut Exercise,
    lists: &Body<'_>,
    start: &Block,
    s: &Settings<'_>,
    over: &mut Overrides,
    area: usize,
) -> Result<()> {
    let pairs: Vec<_> = lists
        .iter()
        .filter_map(|&(id, b)| {
            pair(&b.text.value)?;
            let text = visible_text(b);
            let (a, b) = pair(&text)?;
            Some((id, a.to_owned(), b.to_owned()))
        })
        .collect();
    let left: Vec<_> = pairs.iter().enumerate().filter(|(_, (_, a, _))| !a.is_empty()).collect();
    let order: Vec<_> = if attr(start, "shuffle") == "false" {
        (0..pairs.len()).collect()
    } else {
        Random::new(s.seed, ex.ordinal, "match", None).order(pairs.len(), true)
    };
    let mut pos = vec![0; order.len()];
    for (i, &j) in order.iter().enumerate() {
        pos[j] = i;
    }
    let dots = s.style["match"]["look"] != "letters";
    let mut keys = vec![];
    let mut grid = Grid::new(ex.kind, area, pairs.len(), 2, s)?;
    grid.cell_pt = 0.;
    let gap = (s.width * 0.3).min(s.pt(&s.style["match"]["gap"], s.size * 4.));
    let col = (s.width - gap) / 2.;
    let dot = s.pt(&s.style["match"]["dotSize"], s.size * 0.35) / 2.;
    let lx = col - dot * 1.5;
    grid.origin_pt[0] = lx;
    grid.dots_pt = Some([lx, col + gap + dot * 1.5]);
    grid.rtl = false;
    let per_line = (col / (s.size * 0.5)).floor().max(8.) as usize;
    let room = ((col - dot * 4.) / (s.size * 0.5)).floor().max(1.) as usize;
    // Without a registered body font the original host uses half an em
    // per character in its extra cell-width check.
    let wrapped = |t: &str| t.split('\n').map(|l| l.utf16_len().div_ceil(room).max(1)).sum::<usize>();
    let lines = |text: &str| text.split('\n').map(|l| l.utf16_len().div_ceil(per_line).max(1)).sum::<usize>();
    let mut y = 0.;
    for (j, &k) in order.iter().enumerate() {
        let id = pairs[j].0;
        let right = &pairs[k].2;
        grid.pairs.push([left.get(j).map(|(_, (id, ..))| *id), Some(pairs[k].0)]);
        let mut text = String::new();
        if let Some(&(i, (_, a, b))) = left.get(j) {
            let mut slot = Slot::new(SlotKind::Pair, format!("p{}", j + 1));
            let label = s.label(pos[i], true);
            slot.correct.push(pos[i] + 1);
            let name = if label.is_empty() { s.num(pos[i] + 1) } else { label };
            if !dots {
                slot.accept.push(name.clone());
            }
            slot.place(id, None, slot.key.clone(), a.clone());
            keys.push(if dots { format!("{a} – {b}") } else { format!("{} {name}", s.num(j + 1)) });
            text = a.clone();
            ex.slots.push(slot);
        }
        let count = lines(&text).max(lines(right)).min(3).max(wrapped(&text)).max(wrapped(right));
        let h = count as f64 * s.line + s.size * 0.45;
        grid.rows_pt.push(y + h / 2.);
        y += h;
        grid.cells[2 * j] = text.clone();
        grid.cells[2 * j + 1] = right.clone();
        let change = over.entry(id).or_default();
        change.replacement = Some(format!("{text}   {} {right}", if dots { "•".into() } else { s.label(j, false) }));
    }
    ex.key = keys.join("\n");
    if dots {
        ex.grids.push(grid);
    }
    Ok(())
}
