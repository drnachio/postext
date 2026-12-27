//! Line ends between East Asian characters (CSS Text 3, 4.1.3).
//!
//! The lines of a paragraph are joined with a space. Chinese and Japanese are
//! written without spaces, so there the space goes. Korean keeps it.
use super::Builder;
use crate::markup::model::Jump;

const NOTE: char = '\u{e1a6}';

fn hangul(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x11ff | 0x3130..=0x318f | 0xa960..=0xa97f | 0xac00..=0xd7ff | 0xffa0..=0xffdc)
}

fn wide(c: char) -> bool {
    !hangul(c)
        && matches!(c as u32,
            0x2e80..=0x2fdf | 0x2ff0..=0x303e | 0x3041..=0x33ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xa000..=0xa4cf
            | 0xf900..=0xfaff | 0xfe10..=0xfe19 | 0xfe30..=0xfe6f | 0xff01..=0xffee | 0x16fe0..=0x18aff
            | 0x1b000..=0x1b16f | 0x1f200..=0x1f2ff | 0x20000..=0x3fffd)
}

/// Marks that Chinese text also sets between its characters.
fn shared(c: char) -> bool {
    "§°·×÷‐–—―‖‘’“”†‡•‥…‧‰′″※℃№Ⅰ←↑→↓■□▲△◆◇○◎●★☆⸺⸻".contains(c)
}

/// Whether the line end between `before` and `after` sets no space.
fn joins(before: &str, after: &str) -> bool {
    let before = before.trim_end_matches(NOTE);
    let (Some(a), Some(b)) = (before.chars().next_back(), after.chars().next()) else {
        return false;
    };
    if a == '\u{200b}' || b == '\u{200b}' || wide(a) && (wide(b) || shared(b)) || wide(b) && shared(a) {
        return true;
    }
    if !shared(a) || !shared(b) {
        return false;
    }
    // Between two marks the nearest characters beyond them decide.
    let past = |c: &char| !shared(*c) && *c != NOTE;
    let sides = [before.chars().rev().take(32).find(past), after.chars().take(32).find(past)];
    !sides.iter().flatten().any(|c| hangul(*c)) && sides.iter().flatten().any(|c| wide(*c))
}

impl Builder {
    /// Take out the spaces that stand for the line ends at `joints` of the
    /// text read, and return where they were.
    pub(in crate::markup) fn join_lines(&mut self, joints: &[usize]) -> Vec<usize> {
        let mut drop = vec![];
        if joints.is_empty() || !self.value.contains(|c: char| c == '\u{200b}' || c >= '\u{2e80}') {
            return drop;
        }
        let first = Jump { display: 0, original: self.first as u32, escaped: false, reading: false };
        let runs = std::iter::once(first).chain(std::mem::take(&mut self.jumps)).collect::<Vec<_>>();
        let mut run = 0;
        let mut display = 0;
        for (i, c) in self.value.char_indices() {
            while runs.get(run + 1).is_some_and(|r| r.display as usize <= display) {
                run += 1;
            }
            let at = runs[run].original as usize + display - runs[run].display as usize;
            if c == ' ' && joints.binary_search(&at).is_ok() && joins(&self.value[..i], &self.value[i + 1..]) {
                drop.push(display);
            }
            display += c.len_utf16();
        }
        let mut ends = runs.iter().skip(1).map(|r| r.display as usize).chain([self.units]);
        let mut value = String::with_capacity(self.value.len());
        let mut display = 0;
        for c in self.value.chars() {
            if drop.binary_search(&display).is_err() {
                value.push(c);
            }
            display += c.len_utf16();
        }
        self.value = value;
        let kept = |at: usize| at - drop.partition_point(|&d| d < at);
        let mut started = false;
        for r in &runs {
            let (mut from, end) = (r.display as usize, ends.next().unwrap_or_default());
            while from < end {
                let next = drop.partition_point(|&d| d < from);
                let to = drop.get(next).map_or(end, |&d| d.min(end));
                if from < to {
                    let head = from == r.display as usize;
                    let original = r.original + (from - r.display as usize) as u32;
                    if started {
                        self.jumps.push(Jump {
                            display: kept(from) as u32,
                            original,
                            escaped: head && r.escaped,
                            reading: head && r.reading,
                        });
                    } else {
                        self.first = original as usize;
                    }
                    started = true;
                }
                from = to + 1;
            }
        }
        for s in &mut self.spans {
            s.range = kept(s.range.start)..kept(s.range.end);
        }
        self.spans.retain(|s| !s.range.is_empty());
        self.units -= drop.len();
        drop
    }
}

#[cfg(test)]
mod tests {
    use super::joins;

    #[test]
    fn lines_of_chinese_and_japanese_join_without_a_space() {
        for (a, b) in [("他说", "然后"), ("！”", "佳蕙"), ("他说\u{e1a6}", "然后"), ("你好”", "“再见"), ("……", "他")]
        {
            assert!(joins(a, b), "{a} {b}");
        }
        for (a, b) in [("hello”", "“bye"), ("안녕", "잘"), ("안녕”", "“잘"), ("中文", "text"), ("a", "b"), ("”", "—")]
        {
            assert!(!joins(a, b), "{a} {b}");
        }
    }
}
