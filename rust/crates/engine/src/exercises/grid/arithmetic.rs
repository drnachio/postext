use super::{decimal::Operation, *};

struct Boxed {
    width: usize,
    height: usize,
    cells: Vec<(usize, usize, char, Option<String>)>,
    /// Both ends of each rule, column before row.
    rules: Vec<[f64; 4]>,
    /// Column of a long division's bracket.
    bracket: Option<f64>,
}
fn len(s: &str) -> usize {
    s.chars().count()
}
fn parts(s: &str) -> (usize, usize) {
    s.split_once([',', '.', '٫']).map_or((len(s), 0), |(a, b)| (len(a), len(b)))
}
impl Boxed {
    fn new(width: usize, height: usize) -> Self {
        Self { width, height, cells: vec![], rules: vec![], bracket: None }
    }
    /// A rule over a row, between two columns.
    fn rule(&mut self, row: usize, from: f64, to: usize) {
        self.rules.push([from, row as f64, to as f64, row as f64]);
    }
    fn write(&mut self, row: usize, col: usize, text: &str, key: Option<&str>) {
        for (i, c) in text.chars().enumerate() {
            self.cells.push((row, col + i, c, key.map(|k| format!("{k}{i}"))));
        }
    }
    fn layout(op: &Operation, k: usize, s: &Settings<'_>) -> Self {
        let prefix = format!("a{k}_");
        let answer = Some(prefix.as_str());
        let mark = format!("a{k}_r");
        let (a, b, q, r) = (&op.a, &op.b, &op.result, &op.remainder);
        let sign = op.sign.to_string();
        if matches!(op.sign, '×' | '·') {
            let width = 1 + len(a)
                .max(len(b) + 1)
                .max(len(q))
                .max(op.partial.iter().map(|(p, shift)| len(p) + shift).max().unwrap_or(0));
            let mut out = Self::new(width, 3 + op.partial.len());
            out.write(0, width - len(a), a, None);
            out.write(1, 0, &sign, None);
            out.write(1, width - len(b), b, None);
            for (i, (part, shift)) in op.partial.iter().enumerate() {
                out.write(2 + i, width - shift - len(part), part, Some(&format!("a{k}_p{}_", i + 1)));
            }
            out.write(out.height - 1, width - len(q), q, answer);
            out.rule(2, 0., width);
            if !op.partial.is_empty() {
                out.rule(out.height - 1, 0., width);
            }
            return out;
        }
        if !matches!(op.sign, '÷' | ':') {
            let (ai, af) = parts(a);
            let (bi, bf) = parts(b);
            let (qi, qf) = parts(q);
            let f = af.max(bf).max(qf);
            let w = ai.max(bi + 1).max(qi) + 1;
            let mut out = Self::new(w + if f == 0 { 0 } else { f + 1 }, 3);
            out.write(0, w - ai, a, None);
            out.write(1, 0, &sign, None);
            out.write(1, w - bi, b, None);
            out.write(2, w - qi, q, answer);
            out.rule(2, 0., out.width);
            return out;
        }
        let opts = &s.style["arithmetic"];
        let division = opts["division"].as_str().unwrap_or(match s.lang() {
            "es" | "ca" | "it" | "fr" | "pt" => "potence",
            "de" => "inline",
            _ => "bracket",
        });
        let steps = q.chars().filter(|c| !",.٫0٠۰".contains(*c)).count();
        let short =
            opts["working"].as_str().map_or_else(|| matches!(s.lang(), "es" | "ca" | "it"), |v| v == "remainders");
        let working = (steps * if short { 1 } else { 2 }).max(1);
        let extra = if r.is_empty() { 0 } else { len(r) + 2 };
        match division {
            "potence" => {
                let mut out = Self::new(len(a) + len(b).max(len(q)) + 1, 1 + working);
                out.write(0, 0, a, None);
                out.write(0, len(a) + 1, b, None);
                out.write(1, len(a) + 1, q, answer);
                out.write(working, len(a).saturating_sub(len(r)), r, Some(&mark));
                let stem = len(a) as f64 + 0.5;
                out.rule(1, stem, out.width);
                out.rules.push([stem, 0., stem, 2.]);
                out
            }
            "inline" => {
                let line = format!("{a}{sign}{b}=");
                let end = len(&line) + len(q);
                let mut out = Self::new(end + extra, 1 + working);
                out.write(0, 0, &line, None);
                out.write(0, len(&line), q, answer);
                if extra != 0 {
                    out.write(0, end + 1, "R", None);
                    out.write(0, end + 2, r, Some(&mark));
                }
                out
            }
            _ => {
                let lead = len(b) + 1;
                let end = (lead + len(a)).max(len(q));
                let mut out = Self::new(end + extra, 2 + working);
                out.write(0, end - len(q), q, answer);
                if extra != 0 {
                    out.write(0, end + 1, "r", None);
                    out.write(0, end + 2, r, Some(&mark));
                }
                out.write(1, 0, b, None);
                out.write(1, lead, a, None);
                out.rule(1, lead as f64, end);
                out.bracket = Some(lead as f64);
                out
            }
        }
    }
}
pub(super) fn build(
    ex: &mut Exercise,
    lists: &Body<'_>,
    s: &Settings<'_>,
    over: &mut Overrides,
    area: usize,
    cancel: &CancellationToken,
) -> Result<()> {
    let cell = s.pt(&s.style["grid"]["cell"], s.size * 1.6) * 0.8;
    let room = ((s.width / cell + 2.).floor() as usize).max(1);
    let columns = s.style["arithmetic"]["columns"].as_u64().unwrap_or(4).clamp(1, 1_000_000) as usize;
    let mut keys = vec![];
    let mut items = vec![];
    let mut total = 0usize;
    for &(id, b) in lists {
        cancel.check()?;
        if !ex.reads(b, s)? {
            continue;
        }
        let Some(op) = Operation::parse(&visible_text(b), s)? else { continue };
        let ordinal = items.len() + 1;
        let mut key = format!("{} {} {} = {}", op.a, op.sign, op.b, op.result);
        if !op.remainder.is_empty() {
            key.push_str(&format!(" ({})", op.remainder));
        }
        let mut question = format!("{} {} {} = ", op.a, op.sign, op.b);
        question.push_str(if s.teacher { &op.result } else { "________" });
        over.entry(id).or_default().replacement = Some(question);
        keys.push(key);
        let layout = Boxed::layout(&op, ordinal, s);
        total = total.saturating_add(layout.cells.len());
        if total > 1_000_000 {
            return Err(Error::Limit("exercise arithmetic cells"));
        }
        items.push((id, layout));
    }
    if items.is_empty() {
        return Ok(());
    }
    let widest = items.iter().map(|(_, b)| b.width).max().unwrap() + 2;
    let n = columns.min(room / widest).max(1);
    let mut packed = vec![];
    let mut used = room;
    let mut count = 0;
    for (i, (_, b)) in items.iter().enumerate() {
        if used + b.width + 2 > room || count == columns {
            packed.push(i);
            used = 0;
            count = 0;
        }
        used += b.width + 2;
        count += 1;
    }
    let uniform = packed.len() >= items.len().div_ceil(n);
    let mut starts = if uniform { (0..items.len()).step_by(n).collect() } else { packed };
    starts.push(items.len());
    let mut offsets = vec![];
    let mut height = 0;
    let mut width = 0;
    for w in starts.windows(2) {
        let mut x = 0;
        let mut h = 0;
        for (_, b) in &items[w[0]..w[1]] {
            offsets.push((height, x));
            h = h.max(b.height);
            width = width.max(x + b.width);
            x += if uniform { widest } else { b.width + 2 };
        }
        height += h + 1;
    }
    let mut grid = Grid::new(ex.kind, area, height, width, s)?;
    grid.cell_pt = cell;
    grid.width_pt = cell * width as f64;
    for ((id, b), (top, left)) in items.into_iter().zip(offsets) {
        // Numbers read left to right on every page. Where the page mirrors
        // the drawing, each operation is mirrored in its own box first.
        let x = |c: f64| left as f64 + if grid.rtl { b.width as f64 - c } else { c };
        let rules: Vec<_> = b.rules.iter().map(|r| [x(r[0]), r[1] + top as f64, x(r[2]), r[3] + top as f64]).collect();
        let arc = b.bracket.map(|c| [x(c), (top + 1) as f64, if grid.rtl { -0.3 } else { 0.3 }]);
        grid.rules.extend(rules);
        grid.arcs.extend(arc);
        grid.operations.push([top, left, top + b.height, left + b.width]);
        for (r, c, text, name) in b.cells {
            if c >= b.width || r >= b.height {
                return Err(Error::Layout("invalid arithmetic cell".into()));
            }
            let row = r + top;
            let col = left + if grid.rtl { b.width - c - 1 } else { c };
            if name.is_none() || s.teacher {
                grid.cells[row * width + col] = text.to_string();
            }
            if let Some(key) = name {
                let mut slot = Slot::new(SlotKind::Cell, key);
                slot.accept.push(text.to_string());
                slot.cell = Some([row, col]);
                slot.area = Some(area);
                slot.place(id, None, slot.key.clone(), String::new());
                ex.slots.push(slot);
            }
        }
    }
    ex.key = keys.join("\n");
    ex.grids.push(grid);
    Ok(())
}
