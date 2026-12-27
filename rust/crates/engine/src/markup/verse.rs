//! The lines of a poem: hemistichs in pairs, or stanzas of lines.
use super::{At, Attributes, BlockKind, Inline, Marks, Options, edges, extended::at, inline, text::Builder};
use postext_parse::utf16::LineSpan;
use serde_json::json;

/// Where two backslashes with a space on each side part two hemistichs.
fn middle(line: &str) -> Option<usize> {
    let spaced = |c: Option<char>| c.is_some_and(edges::space);
    let parts = |i: &usize| spaced(line[..*i].chars().next_back()) && spaced(line[i + 2..].chars().next());
    line.char_indices().map(|(i, _)| i).filter(|&i| line[i..].starts_with("\\\\")).find(parts)
}

/// The words of a line in the pieces that its caesuras part, and whether each
/// piece is one: two spaces or more.
fn caesuras(line: &str) -> Vec<(usize, usize, bool)> {
    let mut pieces = vec![];
    let mut at = 0;
    while let Some(gap) = line[at..].find("  ").map(|n| at + n) {
        let end = line.len() - line[gap..].trim_start_matches(' ').len();
        pieces.extend([(at, gap, false), (gap, end, true)]);
        at = end;
    }
    pieces.push((at, line.len(), false));
    pieces.retain(|(from, to, _)| from < to);
    pieces
}

/// How one written line of a poem opens and ends.
struct Row {
    line: usize,
    /// Leading spaces: a tab counts four and an ideographic space two.
    indent: usize,
    stepped: bool,
    /// A line of the stanza without text, written as a lone backslash.
    empty: bool,
    from: usize,
    /// Byte of the backslash that ends the line, if one does.
    to: Option<usize>,
}
impl Row {
    fn whole(line: usize) -> Self {
        Self { line, indent: 0, stepped: false, empty: false, from: 0, to: None }
    }
    fn read(raw: &str, line: usize) -> Option<Self> {
        let mut row = Self::whole(line);
        for c in raw.chars() {
            row.indent += match c {
                ' ' => 1,
                '\t' => 4,
                '\u{3000}' => 2,
                _ => break,
            };
            row.from += c.len_utf8();
        }
        let rest = &raw[row.from..];
        if rest.starts_with("\\+") {
            row.from += 1;
        } else if rest.starts_with("+ ") || rest.starts_with("+\t") {
            row.stepped = true;
            row.from += rest.len() - rest[1..].trim_start_matches([' ', '\t']).len();
        }
        let text = edges::trim_end(&raw[row.from..]);
        let ended = text.ends_with('\\') && !text.ends_with("\\\\");
        row.empty = text.is_empty() || (ended && edges::trim(&text[..text.len() - 1]).is_empty());
        row.to = ended.then(|| row.from + text.len() - 1);
        (!row.empty || ended).then_some(row)
    }
}

pub(super) fn verse(
    src: &str,
    lines: &[LineSpan],
    i: usize,
    end: usize,
    attrs: Attributes,
    opts: &Options<'_>,
) -> Vec<At> {
    let start = i + 1;
    let layout = attrs.get("layout").map(|s| edges::trim(s).to_lowercase());
    let layout = layout.as_deref();
    let spaces = attrs.get("keepSpaces").is_some_and(|v| edges::trim(v).to_lowercase() != "false");
    let paired = layout == Some("bayt")
        || (layout != Some("lines")
            && (start..end).any(|k| {
                let s = lines[k].slice(src);
                s.contains("||") || middle(s).is_some()
            }));
    let mut groups = Vec::<Vec<usize>>::new();
    let mut new = true;
    for (k, line) in lines.iter().enumerate().take(end).skip(start) {
        if edges::trim(line.slice(src)).is_empty() {
            new |= !paired;
            continue;
        }
        if new {
            groups.push(Vec::new());
            new = false;
        }
        groups.last_mut().unwrap().push(k);
    }
    // A line may turn out to print nothing, so the stanzas are counted last.
    let rows =
        |group: &[usize]| -> Vec<Row> { group.iter().filter_map(|&k| Row::read(lines[k].slice(src), k)).collect() };
    let groups: Vec<Vec<Row>> = if paired {
        groups.iter().map(|g| g.iter().map(|&k| Row::whole(k)).collect()).collect()
    } else {
        groups.iter().map(|g| rows(g)).filter(|g| !g.is_empty()).collect()
    };
    let count = groups.len();
    groups
        .into_iter()
        .enumerate()
        .map(|(index, group)| {
            let a = if index == 0 { i } else { group[0].line };
            // A poem without its closing fence ends with its last line.
            let closed = index + 1 == count && end < lines.len();
            let j = if closed { end + 1 } else { group.last().unwrap().line + 1 };
            let mut entry = at(lines, a, j, BlockKind::Paragraph);
            let mut result = Builder::default();
            let mut closed = None;
            for (n, row) in group.iter().enumerate() {
                let l = lines[row.line];
                let line = l.slice(src);
                let base = (l.u16_start - lines[a].u16_start) as usize;
                if n > 0 {
                    result.plain("\n", closed.take().unwrap_or(base - 1));
                }
                let cut = paired.then(|| line.find("||").or_else(|| middle(line))).flatten();
                let words = |from: usize, value: &str, out: &mut Builder| {
                    let offset = (l.u16_at(src, from) - lines[a].u16_start) as usize;
                    inline::append_words(out, value, offset, opts);
                };
                let emit = |from: usize, to: usize, out: &mut Builder| {
                    let value = edges::trim_start(&line[from..to]);
                    words(to - value.len(), edges::trim_end(value), out);
                };
                if let Some(cut) = cut {
                    emit(0, cut, &mut result);
                    result.plain("\t", (l.u16_at(src, cut) - lines[a].u16_start) as usize);
                    emit(cut + 2, line.len(), &mut result);
                } else if spaces && !paired {
                    let to = row.to.unwrap_or(line.len());
                    let kept = edges::trim_end(&line[row.from..to]);
                    let start = result.position();
                    for (from, to, gap) in caesuras(kept) {
                        if !gap && result.position() > start {
                            // An ideographic space beside a caesura is kept too.
                            let piece = kept[from..to].trim_start_matches('\t');
                            words(row.from + to - piece.len(), piece.trim_end_matches('\t'), &mut result);
                        } else if !gap {
                            let piece = edges::trim_start(&kept[from..to]);
                            words(row.from + to - piece.len(), piece.trim_end_matches('\t'), &mut result);
                        } else if result.position() > start {
                            let at = (l.u16_at(src, row.from + from) - lines[a].u16_start) as usize;
                            let role = Inline::Mark("fixed-gap".into());
                            result.push(&kept[from..to], at, &Marks::default(), role, &Attributes::new(), None);
                        }
                    }
                    closed = row.to.map(|at| (l.u16_at(src, at) - lines[a].u16_start) as usize);
                } else {
                    emit(row.from, row.to.unwrap_or(line.len()), &mut result);
                    closed = row.to.map(|at| (l.u16_at(src, at) - lines[a].u16_start) as usize);
                }
            }
            entry.1.text = result.finish();
            entry.1.attrs = attrs.clone();
            entry.1.verse = true;
            let mut model = json!({"paired":paired,"stanza":index,"last":index+1==count});
            if !paired {
                model["auto"] = (layout != Some("lines")).into();
                model["lines"] = group.iter().map(|r| json!([r.indent, r.stepped, r.empty])).collect();
            }
            entry.1.model = Some(model.into());
            entry
        })
        .collect()
}
