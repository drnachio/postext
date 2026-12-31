//! A word bank may interleave authored words and generated copies from the
//! questions. Keep authored offsets on the axes of the entire exercise, so
//! shuffling, repeated labels and multiple bank directives remain reversible.
use super::*;
use std::collections::BTreeMap;

#[derive(Default)]
struct Sources {
    ranges: Vec<Range<usize>>,
    // Empty chips stay after the preceding authored word in every order.
    empty: BTreeMap<usize, Vec<usize>>,
    typed: Vec<usize>,
}
impl Sources {
    fn read(&mut self, words: &mut Vec<String>, text: &Text, base: usize) {
        let mut start = 0;
        let mut keep = true;
        if !text.value.trim().is_empty() {
            for raw in text.value.split('|') {
                let word = raw.trim();
                let end = start + raw.utf16_len();
                keep = !word.is_empty();
                if keep {
                    let first = end - raw.trim_start().utf16_len();
                    let range = text.original_range(first..first + word.utf16_len()).unwrap_or_default();
                    self.ranges.push(base + range.start..base + range.end);
                    words.push(word.to_owned());
                } else {
                    let at = text
                        .original(start)
                        .or_else(|| text.original(start.checked_sub(1)?).map(|p| p + 1))
                        .unwrap_or_default();
                    self.empty.entry(words.len()).or_default().push(base + at + usize::from(raw.starts_with(' ')));
                }
                start = end + 1;
            }
        }
        if keep {
            let end = text.value.trim_end_matches(' ').utf16_len();
            self.typed.extend((end..text.units()).filter_map(|u| text.original(u).map(|p| base + p)));
        }
    }
}

impl Sheet<'_> {
    /// Words under a search grid form one plain paragraph. An unchanged
    /// entry reads from its own list item. A separator or a spelling the
    /// grid normalised belongs to the exercise, even beside a repeated word.
    pub(super) fn search_words(&self, out: &mut Vec<Part>, items: &[usize], ordinals: &mut usize) {
        let start = self.ex.start.index;
        let origin = self.chapter.range(start).unwrap().start;
        let mut words = String::new();
        let mut places = Vec::new();
        let mut editing = false;
        for &index in items {
            let item = self.block(index);
            editing |= item.text.editing;
            let mut word = visible_text(item);
            if let Some(end) = word.find([':', '：']) {
                word.truncate(end);
            }
            word.retain(|c| !c.is_whitespace() && !matches!(c, '-' | '‐'));
            if word.is_empty() {
                continue;
            }
            if !words.is_empty() {
                words.push('\u{2003}');
                places.push(0);
            }
            words.push_str(&word);
            let count = word.utf16_len();
            let text = &item.text;
            if text.value.trim() == word {
                let base = self.chapter.range(index).unwrap().start.utf16 - origin.utf16;
                let from = text.units() - text.value.trim_start().utf16_len();
                places.extend((from..from + count).map(|i| base + text.original(i).unwrap()));
            } else {
                places.resize(places.len() + count, 0);
            }
        }
        let mut text = Text::plain(&words, 0);
        text.set_map(places.into_iter());
        text.editing = editing;
        self.paragraphs(out, "row", vec![(start, text, Some(next(ordinals)))]);
        if let Some(end) = items.last().and_then(|&i| self.chapter.range(i))
            && let Some(Part::Text(printed)) = out.last_mut()
        {
            printed.bank_length =
                Some(crate::Offset { utf8: end.end.utf8 - origin.utf8, utf16: end.end.utf16 - origin.utf16 });
        }
    }

    pub(super) fn word_bank(&self, out: &mut Vec<Part>, ordinals: &mut usize) {
        let mut words: Vec<String> = if self.ex.kind == Kind::Sort {
            self.body
                .iter()
                .filter(|&&i| level(self.block(i)).is_some())
                .filter_map(|&i| {
                    let text = visible_text(self.block(i));
                    let (_, items) = text.split_once([':', '：'])?;
                    let list = items.split([',', ';', '、', '，', '；', '،', '؛']);
                    Some(list.map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect::<Vec<_>>())
                })
                .flatten()
                .collect()
        } else {
            self.gaps
                .iter()
                .enumerate()
                .filter(|(n, g)| !g.choice && !(self.example && *n == 0))
                .map(|(_, g)| plain(&g.values[g.right[0] - 1]))
                .filter(|w| !w.is_empty())
                .collect()
        };
        let origin = self
            .banks
            .first()
            .filter(|&&i| self.block(i).text.editing)
            .and_then(|_| self.chapter.range(self.ex.start.index))
            .map(|r| r.start);
        let mut sources = Sources::default();
        if let Some(origin) = origin {
            if self.ex.kind != Kind::Sort {
                for (n, gap) in self.gaps.iter().enumerate() {
                    if gap.choice || (self.example && n == 0) || plain(&gap.values[gap.right[0] - 1]).is_empty() {
                        continue;
                    }
                    // A copy of the answer in the question points to the gap.
                    // It is not a second editable copy of its text.
                    let start = self.chapter.range(gap.block).unwrap().start.utf16 - origin.utf16 + gap.at;
                    sources.ranges.push(start..start);
                }
            } else {
                sources.ranges.resize(words.len(), 0..0);
            }
            for &i in &self.banks {
                let base = self.chapter.range(i).unwrap().start.utf16 - origin.utf16;
                sources.read(&mut words, &self.block(i).text, base);
            }
        } else {
            for &i in &self.banks {
                let text = &self.block(i).text.value;
                words.extend(text.split('|').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned));
            }
        }
        if words.is_empty() && sources.empty.is_empty() {
            return;
        }
        let bank = &self.set.style["bank"];
        let order: Vec<_> = match bank["order"].as_str() {
            Some("written") => (0..words.len()).collect(),
            Some("alpha") => alphabetical(&words, self.set.locale),
            _ => Random::new(self.set.seed, self.ex.ordinal, "bank", None).order(words.len(), true),
        };
        let mut line = if origin.is_some() { Strip::default() } else { Strip::detached() };
        let mut add = |word: &str, slot: Option<String>, range: Range<usize>| {
            if !line.is_empty() {
                line.say(bank["separator"].as_str().unwrap_or("\u{2003}"), 0, false);
            }
            line.chip(word, &self.chip("word", slot), &Marks::default(), range);
        };
        for &at in sources.empty.get(&0).into_iter().flatten() {
            add("", None, at..at);
        }
        for (position, &k) in order.iter().enumerate() {
            let slot = (self.ex.kind == Kind::Sort).then(|| format!("s{}", position + 1));
            add(&words[k], slot, sources.ranges.get(k).cloned().unwrap_or_default());
            for &at in sources.empty.get(&(k + 1)).into_iter().flatten() {
                add("", None, at..at);
            }
        }
        if line.is_empty() {
            return;
        }
        for at in sources.typed {
            line.say(" ", at, false);
        }
        let mut text = line.finish();
        text.editing = origin.is_some();
        let at = self.banks.first().or(self.lead.last()).copied().unwrap_or(self.ex.start.index);
        let close = self.open(out, self.id(at), &bank["box"], "bank", &[]);
        let id = if origin.is_some() { self.ex.start.index } else { at };
        self.paragraphs(out, "text", vec![(id, text, Some(next(ordinals)))]);
        if let Some(start) = origin
            && let Some(end) = self.banks.last().and_then(|&i| self.chapter.range(i))
            && let Some(Part::Text(printed)) = out.last_mut()
        {
            printed.bank_length =
                Some(crate::Offset { utf8: end.end.utf8 - start.utf8, utf16: end.end.utf16 - start.utf16 });
        }
        out.push(close);
    }
}
