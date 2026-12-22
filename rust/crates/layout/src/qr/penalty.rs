//! Score one bit plane without materialising row or column strings.

#[derive(Default, Clone, Copy)]
struct Line {
    window: u16,
    run: u8,
}

impl Line {
    fn push(&mut self, ink: u8, at: usize) -> usize {
        self.window = ((self.window << 1) | ink as u16) & 0x7ff;
        self.run = if self.window & 1 == (self.window >> 1) & 1 { self.run + 1 } else { 1 };
        let stripe = match self.run {
            5 => 3,
            6.. => 1,
            _ => 0,
        };
        let finder = at >= 10 && matches!(self.window, 0b10111010000 | 0b00001011101);
        stripe + 40 * usize::from(finder)
    }
}

pub(super) fn score(grid: &[u8], n: usize, mask: u8) -> usize {
    let mut columns = [Line::default(); 177];
    let mut dark = 0;
    let mut cost = 0;
    for (y, row) in grid.chunks_exact(n).enumerate() {
        let mut line = Line::default();
        for (x, &cell) in row.iter().enumerate() {
            let ink = (cell >> mask) & 1;
            dark += ink as usize;
            cost += line.push(ink, x) + columns[x].push(ink, y);
            if x > 0 && y > 0 {
                // Both adjacent vertical pairs must agree with this cell.
                let a = columns[x].window & 3;
                let b = columns[x - 1].window & 3;
                cost += 3 * usize::from(a == b && (a == 0 || a == 3));
            }
        }
    }
    let area = grid.len();
    let balance = (dark * 20).abs_diff(area * 10).div_ceil(area).saturating_sub(1);
    cost + 10 * balance
}
