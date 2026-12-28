//! The letters of a field as `text-case` asks for them. The signs of
//! `mark` are transparent, and what they keep stays as it was written.
use super::mark;

/// Words that title case leaves as they are, except at either end.
fn minor(word: &str) -> bool {
    #[rustfmt::skip]
    const WORDS: &[&str] = &[
        "a", "about", "above", "across", "afore", "after", "against", "al", "along", "alongside", "amid", "amidst",
        "among", "amongst", "an", "and", "anenst", "apropos", "apud", "around", "as", "aside", "astride", "at",
        "athwart", "atop", "barring", "before", "behind", "below", "beneath", "beside", "besides", "between",
        "beyond", "but", "by", "c", "ca", "circa", "d'", "de", "despite", "down", "during", "et", "except", "for",
        "forenenst", "from", "given", "in", "inside", "into", "lest", "like", "modulo", "near", "next", "nor",
        "notwithstanding", "of", "off", "on", "onto", "or", "out", "over", "per", "plus", "pro", "qua", "sans",
        "since", "so", "than", "the", "through", "throughout", "thruout", "till", "to", "toward", "towards",
        "under", "underneath", "until", "unto", "up", "upon", "v", "v.", "van", "versus", "via", "vis-à-vis", "von",
        "vs", "vs.", "with", "within", "without", "yet",
    ];
    WORDS.binary_search(&word).is_ok()
}

fn step(depth: usize, c: char) -> usize {
    match mark::keeps(c) {
        Some(true) => depth + 1,
        Some(false) => depth.saturating_sub(1),
        None => depth,
    }
}
/// Every character with whether it keeps its case.
fn letters(t: &str) -> impl Iterator<Item = (char, bool)> {
    let mut depth = 0usize;
    t.chars().map(move |c| {
        depth = step(depth, c);
        (c, depth > 0)
    })
}
fn raise(t: &str, at: usize, lang: &str) -> String {
    let mut out = String::with_capacity(t.len() + 2);
    for (i, c) in t.char_indices() {
        if i == at { raised(&mut out, c, lang) } else { out.push(c) }
    }
    out
}
/// The place of the letter that opens a text, if it can be raised. A text
/// that opens with a number or with a sign, "12 men", "#tag" or "…and", has
/// none.
fn opening(t: &str) -> Option<usize> {
    let mut before = None;
    for ((i, c), (_, kept)) in t.char_indices().zip(letters(t)) {
        if c.is_alphabetic() {
            let digit = before.is_some_and(char::is_numeric);
            // One letter alone in Greek, "σ." or "ω-3".
            let alone = !t[i + c.len_utf8()..].starts_with(char::is_alphabetic);
            let short = matches!(c as u32, 0x0370..=0x03ff) && alone;
            return (c.is_lowercase() && !kept && !digit && !short).then_some(i);
        }
        if matches!(c, '#' | '@' | '…' | '‘') || c.is_whitespace() && before.is_some() {
            return None;
        }
        if !mark::is(c) && !c.is_whitespace() {
            before = Some(c);
        }
    }
    None
}
/// The words of a label. Those after a full stop begin again, also without
/// a space.
pub(super) fn label(t: &str, lang: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for piece in t.split_inclusive('.') {
        out += &title(piece, false, lang);
    }
    out
}
pub(super) fn first(t: &str, lang: &str) -> String {
    match opening(t) {
        // A name of its own has capitals inside, "iPhone".
        Some(at) if !t[at..].split(|c: char| !c.is_alphabetic()).next().unwrap_or("").contains(char::is_uppercase) => {
            raise(t, at, lang)
        }
        _ => t.into(),
    }
}
/// Capitals as the language writes them. Greek leaves out the accents of a
/// word set in capitals, and a vowel that one kept apart takes a diaeresis.
pub(super) fn upper(t: &str, lang: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut apart = false;
    let mut all = letters(t).peekable();
    let mut alone = true;
    while let Some((c, kept)) = all.next() {
        if kept {
            out.push(c);
        } else if lang == "el" {
            let last = !all.peek().is_some_and(|(c, _)| c.is_alphabetic());
            match c {
                // The word "or" keeps its accent.
                'ή' | 'Ή' if alone && last => out.push('Ή'),
                'ι' if apart => out.push('Ϊ'),
                'υ' if apart => out.push('Ϋ'),
                'ΐ' => out.push('Ϊ'),
                'ΰ' => out.push('Ϋ'),
                _ => out.extend(c.to_uppercase().map(toneless)),
            }
            apart = matches!(c, 'ά' | 'έ' | 'ή' | 'ό' | 'Ά' | 'Έ' | 'Ή' | 'Ό');
        } else {
            raised(&mut out, c, lang);
        }
        alone = !c.is_alphabetic();
    }
    out
}
fn toneless(c: char) -> char {
    match c {
        'Ά' => 'Α',
        'Έ' => 'Ε',
        'Ή' => 'Η',
        'Ί' => 'Ι',
        'Ό' => 'Ο',
        'Ύ' => 'Υ',
        'Ώ' => 'Ω',
        _ => c,
    }
}
fn raised(out: &mut String, c: char, lang: &str) {
    if c == 'i' && matches!(lang, "tr" | "az") { out.push('İ') } else { out.extend(c.to_uppercase()) }
}
pub(super) fn lower(t: &str, lang: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for (c, kept) in letters(t) {
        match (c, lang) {
            _ if kept => out.push(c),
            ('I', "tr" | "az") => out.push('ı'),
            ('İ', "tr" | "az") => out.push('i'),
            _ => out.extend(c.to_lowercase()),
        }
    }
    out
}
pub(super) fn sentence(t: &str, lang: &str) -> String {
    let start = t.len() - t.trim_start_matches(|c: char| !c.is_alphanumeric()).len();
    let end = t[start..].find(char::is_whitespace).map_or(t.len(), |i| start + i);
    let (head, tail) = t.split_at(end);
    let open = head.matches(mark::KEEP).count() > head.matches(mark::KEEP_END).count();
    let mut out = opening(head).map_or_else(|| head.into(), |at| raise(head, at, lang));
    if !open {
        out += &lower(tail, lang);
    } else if let Some((kept, rest)) = tail.split_once(mark::KEEP_END) {
        out += kept;
        out.push(mark::KEEP_END);
        out += &lower(rest, lang);
    }
    out
}

/// Every word with a capital, but for the `minor` ones unless `all`.
pub(super) fn title(t: &str, all: bool, lang: &str) -> String {
    let mut out = String::with_capacity(t.len() + 2);
    let cut = |c: char| c.is_whitespace() || matches!(c, '-' | '–' | '—' | '/');
    let words = t.split_inclusive(cut).collect::<Vec<_>>();
    let last = words.iter().rposition(|w| w.contains(|c: char| c.is_alphanumeric() || "©®".contains(c)));
    let mut first = true;
    // Whether only words and spaces came before this one.
    let mut opening = true;
    let mut depth = 0usize;
    for (i, word) in words.into_iter().enumerate() {
        let kept = depth > 0 || word.contains(|c| mark::keeps(c) == Some(true));
        depth = word.chars().fold(depth, step);
        let bare = mark::stripped(word.trim_end_matches(cut));
        let core = bare.trim_matches(|c: char| !c.is_alphanumeric());
        if core.is_empty() {
            opening &= matches!(&*bare, "" | "&");
            out += word;
            first |= bare.ends_with([':', '!', '?']);
            continue;
        }
        let stop = bare.split_once(core).is_some_and(|(_, tail)| tail.starts_with('.'));
        let small = |w: &str| minor(w) || stop && minor(&format!("{w}."));
        // A letter alone is not a word, nor is its abbreviation or what an
        // apostrophe joins to it: "x", "u.s.", "d’un".
        let head = word.split(|c: char| !c.is_alphanumeric()).find(|s| !s.is_empty()).unwrap_or("");
        let letter = head.chars().nth(1).is_none() && !bare.contains('+');
        // A sign that belongs to the word: "#tag", "<html>".
        let plain_lead = |c: char| "([\"“'’.,;:!?–—‑".contains(c);
        let signed = bare.split_once(core).is_some_and(|(lead, _)| !lead.chars().all(plain_lead));
        // The first compound of a title counts as its own title.
        let whole = core == bare && core.chars().all(char::is_alphanumeric) && !word.contains(mark::is);
        let compound = opening && whole && word.ends_with('-');
        let plain = !core.contains(char::is_uppercase) && !core.starts_with(char::is_numeric);
        let greek = |c: char| matches!(c as u32, 0x0370..=0x03ff);
        let taken = !signed && all
            || !signed && first && !(letter && core.starts_with(greek))
            || !signed && compound && !(letter && core.starts_with(greek))
            || !letter && !signed && (last == Some(i) || !small(core));
        opening &= whole && word.ends_with(' ');
        match word.char_indices().find(|(_, c)| c.is_alphabetic()) {
            Some((at, _)) if taken && plain && !kept => out += &raise(word, at, lang),
            _ => out += word,
        }
        let end = bare.trim_end_matches(['"', '”', '’', '»', ')']);
        first = end.ends_with([':', '!', '?']);
    }
    out
}
