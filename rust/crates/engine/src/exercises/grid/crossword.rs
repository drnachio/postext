use super::*;
use std::collections::BTreeMap;

type Coord = (i32, i32);
#[derive(Clone, Copy)]
struct Placement {
    index: usize,
    at: Coord,
    across: bool,
}
impl Placement {
    fn point(self, k: i32) -> Coord {
        let (y, x) = self.at;
        if self.across { (y, x + k) } else { (y + k, x) }
    }
}
struct Cell<'a> {
    letter: &'a str,
    across: bool,
    down: bool,
}
#[derive(Default)]
struct Puzzle<'a> {
    map: BTreeMap<Coord, Cell<'a>>,
    order: Vec<Coord>,
    placed: Vec<Placement>,
    /// Words without a place, in the order in which they were tried.
    rest: Vec<usize>,
    top: i32,
    left: i32,
    bottom: i32,
    right: i32,
}
impl<'a> Puzzle<'a> {
    fn size(&self) -> (usize, usize) {
        ((self.bottom - self.top + 1) as usize, (self.right - self.left + 1) as usize)
    }
    fn put(&mut self, p: Placement, entries: &'a [Entry]) {
        for (i, g) in entries[p.index].letters.iter().enumerate() {
            let at = p.point(i as i32);
            let cell = self.map.entry(at).or_insert_with(|| {
                self.order.push(at);
                Cell { letter: g, across: false, down: false }
            });
            cell.across |= p.across;
            cell.down |= !p.across;
            self.top = self.top.min(at.0);
            self.bottom = self.bottom.max(at.0);
            self.left = self.left.min(at.1);
            self.right = self.right.max(at.1);
        }
        self.placed.push(p);
    }
    fn crossings(&self, p: Placement, word: &[String]) -> usize {
        if self.map.contains_key(&p.point(-1)) || self.map.contains_key(&p.point(word.len() as i32)) {
            return 0;
        }
        let mut crossings = 0;
        for (i, g) in word.iter().enumerate() {
            let at = p.point(i as i32);
            if let Some(c) = self.map.get(&at) {
                if c.letter != g || if p.across { c.across } else { c.down } {
                    return 0;
                }
                crossings += 1;
            } else {
                let side = Placement { at, across: !p.across, ..p };
                if self.map.contains_key(&side.point(-1)) || self.map.contains_key(&side.point(1)) {
                    return 0;
                }
            }
        }
        crossings
    }
    fn arrange(
        entries: &'a [Entry],
        order: &[usize],
        random: &mut Random,
        cancel: &CancellationToken,
        budget: &mut usize,
    ) -> Result<Self> {
        let mut puzzle = Self::default();
        puzzle.put(Placement { index: order[0], at: (0, 0), across: true }, entries);
        let mut rest = order[1..].to_vec();
        for _ in 0..2 {
            let mut left = vec![];
            for index in rest {
                cancel.check()?;
                let word = &entries[index].letters;
                let mut best = None;
                let mut high = (0, 0);
                for p in &puzzle.placed {
                    let placed = &entries[p.index].letters;
                    for (i, first) in placed.iter().enumerate() {
                        *budget = budget.checked_sub(word.len()).ok_or(Error::Limit("crossword search work"))?;
                        for (j, other) in word.iter().enumerate() {
                            if first != other {
                                continue;
                            }
                            let mut candidate = Placement { at: p.point(i as i32), across: !p.across, index };
                            candidate.at = candidate.point(-(j as i32));
                            let count = puzzle.crossings(candidate, word);
                            if count > 0 {
                                let score = (count, random.next());
                                if score > high {
                                    best = Some(candidate);
                                    high = score;
                                }
                            }
                        }
                    }
                }
                if let Some(p) = best {
                    puzzle.put(p, entries);
                } else {
                    left.push(index);
                }
            }
            rest = left;
        }
        puzzle.rest = rest;
        Ok(puzzle)
    }
}

pub(super) fn build(
    ex: &mut Exercise,
    entries: &[Entry],
    s: &Settings<'_>,
    over: &mut Overrides,
    area: usize,
    cancel: &CancellationToken,
) -> Result<()> {
    let mut random = Random::new(s.seed, ex.ordinal, "crossword", None);
    let mut order: Vec<_> = (0..entries.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(entries[i].letters.len()));
    let mut budget = 25_000_000;
    let mut best = Puzzle::arrange(entries, &order, &mut random, cancel, &mut budget)?;
    let score = |p: &Puzzle<'_>| {
        let (h, w) = p.size();
        (entries.len() - p.placed.len(), h * w)
    };
    for _ in 0..24 {
        if best.placed.len() == entries.len() {
            break;
        }
        let mut attempt = vec![order[0]];
        attempt.extend(random.order(entries.len() - 1, false).into_iter().map(|k| order[k + 1]));
        let p = Puzzle::arrange(entries, &attempt, &mut random, cancel, &mut budget)?;
        if score(&p) < score(&best) {
            best = p;
        }
    }
    let (h, w) = best.size();
    let mut grid = Grid::new(ex.kind, area, h, w, s)?;
    let mut numbers: BTreeMap<_, _> = best.placed.iter().map(|p| (p.at, 0)).collect();
    for (i, value) in numbers.values_mut().enumerate() {
        *value = i + 1;
    }
    for &at in &best.order {
        let row = (at.0 - best.top) as usize;
        let col = (at.1 - best.left) as usize;
        let val = best.map[&at].letter;
        let mut slot = Slot::new(SlotKind::Cell, format!("c{row}_{col}"));
        slot.accept.push(val.into());
        slot.area = Some(area);
        slot.cell = Some([row, col]);
        let label = numbers.get(&at).map_or_else(String::new, |&n| s.num(n));
        grid.cells[row * w + col] = if s.teacher { val.into() } else { label };
        ex.slots.push(slot);
    }
    let l = words(s.locale);
    let mut key = vec![];
    for (across, loc) in [(true, "across"), (false, "down")] {
        let mut selected: Vec<_> = best.placed.iter().filter(|p| p.across == across).collect();
        selected.sort_by_key(|p| numbers[&p.at]);
        if selected.is_empty() {
            continue;
        }
        let label = l[loc].as_str().unwrap_or(loc);
        let mut items = vec![];
        for p in selected {
            let entry = &entries[p.index];
            let n = s.num(numbers[&p.at]);
            let cell = [(p.at.0 - best.top) as usize, (p.at.1 - best.left) as usize];
            grid.clues.push(super::super::Clue { across, number: n.clone(), block: entry.id, cell });
            items.push(format!("{n} {}", entry.name));
            over.entry(entry.id).or_default().replacement = Some(format!("{label} {n}. {}", entry.clue));
        }
        key.push(format!("{label}: {}", items.join(s.comma())));
    }
    for entry in entries {
        let change = over.entry(entry.id).or_default();
        if change.replacement.is_none() {
            change.hidden = true;
        }
    }
    grid.unplaced = best.rest.iter().map(|&i| entries[i].name.clone()).collect();
    ex.key = key.join("\n");
    ex.grids.push(grid);
    Ok(())
}
