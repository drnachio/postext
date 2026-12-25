use super::*;
pub(super) fn build(
    ex: &mut Exercise,
    entries: &[Entry],
    start: &Block,
    s: &Settings<'_>,
    area: usize,
    cancel: &CancellationToken,
) -> Result<()> {
    let mut random = Random::new(s.seed, ex.ordinal, "wordsearch", None);
    let mut order: Vec<_> = (0..entries.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(entries[i].letters.len()));
    let longest = entries[order[0]].letters.len();
    let pool: Vec<_> = entries.iter().flat_map(|e| &e.letters).collect();
    let requested = attr(start, "size").parse::<usize>().unwrap_or_default();
    let mut n = if requested > 0 {
        requested.max(longest)
    } else {
        8.max(longest + 1).max((pool.len() as f64 * 2.2).sqrt().ceil() as usize)
    };
    let directions = start.attrs.get("directions").map_or("across down diagonal", String::as_str);
    let mut dirs: Vec<(isize, isize)> = vec![];
    for name in directions.split(|c: char| c.is_whitespace() || c == ',') {
        match name {
            "across" => dirs.push((0, 1)),
            "down" => dirs.push((1, 0)),
            "diagonal" => dirs.extend([(1, 1), (-1, 1)]),
            "backwards" => dirs.extend([(0, -1), (-1, 0), (-1, -1), (1, -1)]),
            _ => (),
        }
    }
    if dirs.is_empty() {
        dirs.extend([(0, 1), (1, 0)]);
    }
    let mut grid;
    let mut tries = 0;
    loop {
        grid = Grid::new(ex.kind, area, n, n, s)?;
        ex.slots.clear();
        for &k in &order {
            cancel.check()?;
            let entry = &entries[k];
            let w = &entry.letters;
            let mut inserted = false;
            for _ in 0..400 {
                let (dy, dx) = dirs[random.index(dirs.len())];
                let r = random.index(n);
                let c = random.index(n);
                let pos = |j: usize| (r as isize + dy * j as isize, c as isize + dx * j as isize);
                let (y, x) = pos(w.len() - 1);
                if x < 0 || y < 0 || x >= n as isize || y >= n as isize {
                    continue;
                }
                let at = |j: usize| {
                    let (y, x) = pos(j);
                    y as usize * n + x as usize
                };
                if w.iter().enumerate().any(|(i, g)| !grid.cells[at(i)].is_empty() && &grid.cells[at(i)] != g) {
                    continue;
                }
                for (i, g) in w.iter().enumerate() {
                    grid.cells[at(i)].clone_from(g);
                }
                let mut slot = Slot::new(SlotKind::Word, format!("w{}", k + 1));
                slot.accept = vec![format!("{r},{c}-{y},{x}"), format!("{y},{x}-{r},{c}")];
                slot.area = Some(area);
                slot.place(entry.id, None, slot.key.clone(), entry.name.clone());
                ex.slots.push(slot);
                inserted = true;
                break;
            }
            // The last attempt keeps every word that fits.
            if !inserted && tries < 5 {
                break;
            }
        }
        tries += 1;
        if ex.slots.len() == entries.len() || tries >= 6 {
            break;
        }
        n += 1;
    }
    if ex.slots.len() != entries.len() {
        let used: std::collections::BTreeSet<_> =
            ex.slots.iter().filter_map(|s| s.places.first().map(|p| p.block)).collect();
        grid.unplaced = entries.iter().filter(|e| !used.contains(&e.id)).map(|e| e.name.clone()).collect();
    }
    for cell in &mut grid.cells {
        if cell.is_empty() {
            cell.clone_from(pool[random.index(pool.len())]);
        }
    }
    ex.key = entries.iter().map(|e| e.name.as_str()).collect::<Vec<_>>().join("\n");
    ex.grids.push(grid);
    Ok(())
}
