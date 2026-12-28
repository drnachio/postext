use super::{
    Cite, Processor, Rich, Vertical,
    mark::{BOUND, UNBOUND},
};
use crate::citations::east;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

fn wide(s: &str) -> String {
    let mut out = String::new();
    let mut after = false;
    for c in s.chars() {
        let t = match c {
            '(' => '（',
            ')' => '）',
            ',' => '，',
            ';' => '；',
            ':' => '：',
            _ => c,
        };
        if "（），；：".contains(t) {
            out.truncate(out.trim_end_matches([' ', '\u{a0}']).len());
            after = true;
        } else if after && matches!(c, ' ' | '\u{a0}') {
            continue;
        } else {
            after = false;
        }
        out.push(t);
    }
    out
}

fn nbsp(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut previous = 0;
    for (i, _) in s.match_indices(". ") {
        if !s[i + 2..].starts_with(|c: char| c.is_ascii_digit() || "IVXLCivxlc".contains(c)) {
            continue;
        }
        let head = &s[..i];
        let before = head.trim_end_matches(char::is_alphabetic);
        if !before.is_empty() && !before.ends_with(|c: char| c.is_whitespace() || c == '(') {
            continue;
        }
        if !(1..=6).contains(&head[before.len()..].chars().count()) {
            continue;
        }
        out += &s[previous..i + 1];
        out.push('\u{a0}');
        previous = i + 2;
    }
    out += &s[previous..];
    out
}
/// The letters or the figure of a raised character.
fn raised(c: char) -> Option<&'static str> {
    #[rustfmt::skip]
    const LETTERS: &[(char, &str)] = &[
        ('ª', "a"), ('²', "2"), ('³', "3"), ('¹', "1"), ('º', "o"), ('ʰ', "h"), ('ʲ', "j"), ('ʳ', "r"), ('ʷ', "w"), ('ʸ', "y"),
        ('ˡ', "l"), ('ˢ', "s"), ('ˣ', "x"), ('ᴬ', "A"), ('ᴮ', "B"), ('ᴰ', "D"), ('ᴱ', "E"), ('ᴳ', "G"), ('ᴴ', "H"), ('ᴵ', "I"),
        ('ᴶ', "J"), ('ᴷ', "K"), ('ᴸ', "L"), ('ᴹ', "M"), ('ᴺ', "N"), ('ᴼ', "O"), ('ᴾ', "P"), ('ᴿ', "R"), ('ᵀ', "T"), ('ᵁ', "U"),
        ('ᵂ', "W"), ('ᵃ', "a"), ('ᵇ', "b"), ('ᵈ', "d"), ('ᵉ', "e"), ('ᵍ', "g"), ('ᵏ', "k"), ('ᵐ', "m"), ('ᵒ', "o"), ('ᵖ', "p"),
        ('ᵗ', "t"), ('ᵘ', "u"), ('ᵛ', "v"), ('ᵝ', "β"), ('ᵞ', "γ"), ('ᵟ', "δ"), ('ᵠ', "φ"), ('ᵡ', "χ"), ('⁰', "0"), ('ⁱ', "i"),
        ('⁴', "4"), ('⁵', "5"), ('⁶', "6"), ('⁷', "7"), ('⁸', "8"), ('⁹', "9"), ('⁺', "+"), ('⁻', "−"), ('⁼', "="), ('⁽', "("),
        ('⁾', ")"), ('ⁿ', "n"), ('℠', "SM"), ('™', "TM"),
    ];
    if c < 'ª' {
        return None;
    }
    LETTERS.binary_search_by_key(&c, |(c, _)| *c).ok().map(|i| LETTERS[i].1)
}
pub(super) fn clean(p: &Processor, v: &mut Rich, bib: bool) {
    let et_al = p.term("et-al", "", false);
    let bind = et_al.replace(' ', "\u{a0}");
    let zh = !bib && p.tag.starts_with("zh") && !p.is_note() && !p.is_numeric();
    v.resolve(p);
    v.trim();
    for r in &mut v.0 {
        if r.href.is_some() {
            continue;
        }
        let mut text = std::mem::take(&mut r.text);
        if !bib && text.contains(". ") {
            text = nbsp(&text);
        }
        if text.contains(UNBOUND) {
            text.retain(|c| c != UNBOUND);
        }
        if zh {
            text = wide(&text);
        }
        if bib && text.contains(char::is_whitespace) {
            let mut space = false;
            text.retain(|c| {
                let omit = space && c.is_whitespace();
                space = c.is_whitespace();
                !omit
            });
            text = text.replace(char::is_whitespace, " ");
        }
        if bind != et_al && text.contains(et_al) {
            text = text.replace(et_al, &bind);
        }
        if text.contains(BOUND) {
            text = text.replace(BOUND, "\u{a0}");
        }
        r.text = text;
    }
    v.0.retain(|v| !v.text.is_empty());
    let superchars = |c: char| raised(c).is_some();
    if v.runs().iter().any(|r| r.href.is_none() && r.text.contains(superchars)) {
        let mut converted = Rich::default();
        for r in std::mem::take(&mut v.0) {
            if r.href.is_some() || !r.text.contains(superchars) {
                converted.0.push(r);
                continue;
            }
            let mut start = 0;
            for (i, c) in r.text.match_indices(superchars) {
                if i > start {
                    converted.0.push(super::Run { text: r.text[start..i].into(), format: r.format, href: None });
                }
                let mut format = r.format;
                format.vertical = Vertical::Superscript;
                converted.0.push(super::Run { text: c.chars().filter_map(raised).collect(), format, href: None });
                start = i + c.len();
            }
            if start < r.text.len() {
                converted.0.push(super::Run { text: r.text[start..].into(), format: r.format, href: None });
            }
        }
        *v = converted;
    }
}
pub(super) fn locator(p: &Processor, html: &mut Rich, cite: &Cite) {
    if html.is_empty() || cite.locator.is_empty() {
        return;
    }
    let chinese = p.tag.starts_with("zh") || p.style.chinese;
    let word = match cite.label() {
        "page" if !chinese => "p.",
        "chapter" => "chap.",
        "section" => "sec.",
        "figure" => "fig.",
        "volume" => "vol.",
        "note" => "n.",
        "line" => "l.",
        "paragraph" => "para.",
        "column" => "col.",
        "verse" => "v.",
        _ => "",
    };
    let loc = if word.is_empty() { cite.locator.clone() } else { format!("{word}\u{a0}{}", cite.locator) };
    if html.0.last().is_some_and(|r| r.format.vertical == Vertical::Superscript) {
        let mut v = Rich::text(if chinese { loc } else { format!("({loc})") });
        if let Some(first) = v.0.first_mut() {
            first.format.vertical = Vertical::Superscript;
        }
        html.push(v);
    } else if let Some(c @ (']' | ')')) = html.last() {
        html.pop();
        html.literal(&format!(", {loc}{c}"));
    } else {
        html.append(Rich::text(loc), " ");
    }
}
pub(super) fn affixes(p: &Processor, cite: &Cite, v: &mut Rich, composite: bool) {
    if !cite.prefix.is_empty() {
        let mut prefix = cite.prefix_runs().quoted(p);
        let mut apart = cite.prefix.chars().nth(1).is_some() || !cite.prefix.starts_with(['"', '’', '”', '»']);
        apart &= prefix.last().is_some_and(parts);
        while prefix.last().is_some_and(char::is_whitespace) {
            prefix.pop();
            apart = true;
        }
        if apart {
            prefix.literal(" ");
        }
        prefix.push(std::mem::take(v));
        *v = prefix;
    }
    if !composite {
        // 1.x sets a figure and a tag against the citation: "20011".
        suffix(p, cite, v, |c| c.is_alphanumeric() && !east(c) || matches!(c, '&' | '(' | '['));
    }
}
/// Whether words that the author wrote before a citation and that end so are
/// apart from it. Opening signs, dashes and East Asian text are not.
fn parts(c: char) -> bool {
    c.is_alphanumeric() && !east(c) || "!\"&'),.:;?]»’”×÷".contains(c)
}
/// The same for the words after a citation with its author in the text.
pub(super) fn apart(c: char) -> bool {
    !c.is_whitespace() && c.general_category_group() != GeneralCategoryGroup::Punctuation
}
/// Set the words after a citation, with a space before those that `parts`.
pub(super) fn suffix(p: &Processor, cite: &Cite, v: &mut Rich, parts: impl Fn(char) -> bool) {
    if !cite.suffix.is_empty() {
        let words = cite.suffix_runs().quoted(p);
        if words.first().is_some_and(parts) {
            v.literal(" ");
        }
        // The author's words stay outside the quotation that they follow.
        if v.closes() { v.join(words) } else { v.push(words) }
    }
}
