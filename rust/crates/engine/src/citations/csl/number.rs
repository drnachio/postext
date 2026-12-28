//! Volumes, pages, places in a work and the other numbers of a reference:
//! which of them are numbers, how many they name and how a range is set.
use super::{Processor, format_numeral};

/// Words before a number that name another kind of number, as a reference
/// manager writes them in the number itself.
const LABELS: &[(&str, &str)] = &[
    ("art.", "article"),
    ("bk.", "book"),
    ("ch.", "chapter"),
    ("col.", "column"),
    ("fig.", "figure"),
    ("fol.", "folio"),
    ("l.", "line"),
    ("n.", "note"),
    ("no.", "issue"),
    ("op.", "opus"),
    ("p.", "page"),
    ("para.", "paragraph"),
    ("pp.", "page"),
    ("pt.", "part"),
    ("sec.", "section"),
    ("supp.", "supplement"),
    ("sv.", "sub-verbo"),
    ("vol.", "volume"),
];

/// Whether a variable holds a number, whatever it was given.
pub(super) fn holds(variable: &str) -> bool {
    matches!(
        variable,
        "chapter-number"
            | "collection-number"
            | "edition"
            | "issue"
            | "locator"
            | "number"
            | "number-of-pages"
            | "number-of-volumes"
            | "page"
            | "page-first"
            | "part-number"
            | "printing-number"
            | "supplement-number"
            | "version"
            | "volume"
    )
}

/// The word that opens a number, and the number.
fn named(raw: &str) -> Option<(&'static str, &str)> {
    let (word, rest) = raw.split_once(' ')?;
    let (_, name) = LABELS.iter().find(|(short, _)| *short == word)?;
    Some((name, rest.trim_start()))
}
#[derive(Clone, Copy, PartialEq)]
enum Join {
    Range(char),
    Other(&'static str),
}
struct Piece<'a> {
    text: &'a str,
    /// What it counts, where it says so itself: "fig. 3" among pages.
    label: Option<&'static str>,
    /// What follows it.
    join: Option<Join>,
}
impl<'a> Piece<'a> {
    fn new(text: &'a str, join: Option<Join>, labelled: bool) -> Self {
        let mut out = Self { text: text.trim(), label: None, join };
        if labelled
            && let Some((name, rest)) = named(out.text)
            && (Self { text: rest, label: None, join: None }).numeric()
        {
            out.label = Some(name);
            out.text = rest;
        }
        out
    }
    /// The letters before the digits, the digits and the letters after them.
    fn split(&self) -> Option<(&str, &str, &str)> {
        let t = self.text;
        let digits = t.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        let tail = digits.trim_start_matches(|c: char| c.is_ascii_digit());
        (digits.len() > tail.len() && tail.bytes().all(|c| c.is_ascii_alphabetic()))
            .then(|| (&t[..t.len() - digits.len()], &digits[..digits.len() - tail.len()], tail))
    }
    fn roman(&self) -> bool {
        self.text.starts_with(['i', 'v', 'x']) && self.text.bytes().all(|c| b"ivxlcdm".contains(&c))
    }
    /// A page such as "8n1564": its last digits, and all before them.
    fn page(&self) -> Option<(&'a str, &'a str, &'a str)> {
        let at = self.text.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let plain =
            self.text.starts_with(|c: char| c.is_ascii_digit()) && self.text.bytes().all(|c| c.is_ascii_alphanumeric());
        (plain && at < self.text.len()).then(|| (&self.text[..at], &self.text[at..], ""))
    }
    /// A number of either kind that a range can go from or to: "12", "S3",
    /// "xii" or "XII".
    fn bounds(&self) -> bool {
        let numeral = |set: &[u8]| !self.text.is_empty() && self.text.bytes().all(|c| set.contains(&c));
        self.split().is_some() || numeral(b"ivxlcm") || numeral(b"IVXLCM")
    }
    fn numeric(&self) -> bool {
        let digits = |t: &str| !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit());
        let word = |t: &str| t.trim_end_matches('.').bytes().all(|c| c.is_ascii_lowercase());
        if self.split().is_some() || self.roman() {
            return true;
        }
        if let Some((a, b)) = self.text.split_once('/') {
            return digits(a) && digits(b);
        }
        // Two numbers with a word between them, "3 et 5" or "4 supp. 2".
        let words = self.text.split_whitespace().collect::<Vec<_>>();
        words.len() > 2
            && digits(words[0])
            && digits(words[words.len() - 1])
            && words[1..words.len() - 1].iter().all(|w| word(w))
    }
}

/// A number as it was written, read once.
pub(super) struct Number<'a> {
    raw: &'a str,
    pieces: Vec<Piece<'a>>,
    /// What the number says of itself, which is not always its variable.
    pub label: Option<&'static str>,
    pub numeric: bool,
    pub plural: bool,
}
impl<'a> Number<'a> {
    pub fn read(variable: &str, raw: &'a str) -> Self {
        let mut raw = raw.trim();
        let mut label = None;
        if let Some((name, rest)) = named(raw) {
            let own = match variable {
                "volume" | "issue" => name == variable,
                "number" | "page" | "locator" => true,
                _ => false,
            };
            if own {
                label = Some(if variable == "number" && name == "issue" { "number" } else { name });
                raw = rest;
            }
        }
        let mut pieces = vec![];
        let mut start = 0;
        let mut at = 0;
        while let Some(c) = raw[at..].chars().next() {
            let after = &raw[at + c.len_utf8()..];
            if c == '\\' && after.starts_with('-') {
                // A hyphen that belongs to the number.
                at += 2;
                continue;
            }
            let join = match c {
                ',' if after.starts_with(" and ") => Some(Join::Other(", and ")),
                ',' if after.starts_with(char::is_whitespace) => Some(Join::Other(", ")),
                ';' if after.starts_with(char::is_whitespace) => Some(Join::Other("; ")),
                '&' => Some(Join::Other(" & ")),
                // The dash of LaTeX.
                '-' if at > start && after.starts_with('-') => Some(Join::Other("--")),
                '-' | '–' if at > start => Some(Join::Range(c)),
                _ if c == 'a' && raw[..at].ends_with(' ') && after.starts_with("nd ") => Some(Join::Other(" and ")),
                _ => None,
            };
            let Some(join) = join else {
                at += c.len_utf8();
                continue;
            };
            pieces.push(Piece::new(&raw[start..at], Some(join), variable == "locator" && !pieces.is_empty()));
            let word = match join {
                Join::Other(" and ") => 3,
                Join::Other(", and ") => 5,
                Join::Other("--") => 2,
                _ => c.len_utf8(),
            };
            let rest = raw[at + word..].trim_start();
            at = raw.len() - rest.len();
            start = at;
        }
        if start < raw.len() {
            pieces.push(Piece::new(&raw[start..], None, variable == "locator" && !pieces.is_empty()));
        }
        let letter = |p: &Piece<'_>| p.text.len() == 1 && p.text.as_bytes()[0].is_ascii_alphabetic();
        let numeric = pieces.first().is_some_and(Piece::numeric) && pieces.iter().all(|p| p.numeric() || letter(p));
        let digits = |p: &Piece<'_>| {
            p.text.split(' ').next().is_some_and(|t| !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit()))
        };
        let plural = match variable {
            "number-of-pages" | "number-of-volumes" => numeric && raw != "1",
            // The pages that count are those before another kind of place.
            "locator" if pieces.len() > 1 => {
                (numeric || digits(&pieces[0]) && digits(&pieces[1]) || pieces[0].page().is_some())
                    && pieces[1].label.is_none_or(|l| Some(l) == label.or(Some("page")))
            }
            "page" if pieces.len() > 1 && pieces[0].page().is_some() => true,
            // Capital numerals alone say nothing of how many there are.
            _ if pieces.len() > 1 && pieces.iter().all(Piece::bounds) => pieces[0].numeric(),
            _ => numeric && (pieces.len() > 1 || pieces[0].join.is_some()),
        };
        Self { raw, pieces, label, numeric, plural }
    }

    /// The number as the style prints it. `kind` is what a place counts and
    /// `form` applies to the digits.
    pub fn print(&self, p: &Processor, variable: &str, kind: &str, form: Option<&str>) -> String {
        let tailed = |p: &Piece<'_>| p.split().is_some_and(|p| !p.2.is_empty());
        let written = match variable {
            // An edition is text until the style asks for its number.
            "edition" => form.is_none(),
            "version" => true,
            "chapter-number" | "number-of-volumes" => self.pieces.iter().any(tailed),
            _ => false,
        };
        let paged = matches!(variable, "page" | "locator");
        if written || !self.numeric && !paged && !self.pieces.iter().all(Piece::bounds) {
            return self.raw.replace("\\-", "-");
        }
        let dash = match p.term("page-range-delimiter", "", false) {
            "" => "–",
            dash => dash,
        };
        // A dash that its author wrote stays, except between pages.
        let dash = |sign| match (variable, sign) {
            ("page", _) => dash,
            (_, '–') => "–",
            _ => dash,
        };
        let mode = p.style.root.get("page-range-format");
        let mut out = String::new();
        let mut before: Option<&Piece<'_>> = None;
        for piece in &self.pieces {
            let mut text = piece.text.replace("\\-", "-");
            if let Some(name) = piece.label.filter(|name| *name != kind) {
                out += p.term(name, "short", false);
                out.push(' ');
            }
            if let Some(prev) = before
                && let Some(Join::Range(sign)) = prev.join
            {
                let same = match (prev.split(), piece.split()) {
                    (Some(a), Some(b)) => {
                        if a.0 == b.0
                            && a.2.is_empty()
                            && b.2.is_empty()
                            && (variable == "page" || sign == '-' && kind == "page")
                        {
                            text = short(mode, a, b);
                        }
                        a.0 == b.0
                    }
                    (Some((lead, _, tail)), None) | (None, Some((lead, _, tail))) => {
                        lead.is_empty() && tail.is_empty() && prev.bounds() && piece.bounds()
                    }
                    (None, None) => match (prev.page(), piece.page()) {
                        // Only the short forms leave out what both have.
                        (Some(a), Some(b)) if a.0 == b.0 && mode != "expanded" => {
                            if !mode.is_empty() {
                                text = short(mode, ("", a.1, ""), b);
                            }
                            true
                        }
                        _ => prev.bounds() && piece.bounds(),
                    },
                };
                if same {
                    out += dash(sign);
                } else {
                    out.push(sign);
                }
            }
            let digits = piece.text.bytes().all(|c| c.is_ascii_digit());
            match (form, piece.text.parse::<usize>()) {
                (Some("roman"), Ok(n)) if digits && (1..1_000_000).contains(&n) => {
                    out += &format_numeral(n as i64, "roman")
                }
                (Some("ordinal" | "long-ordinal"), Ok(n)) if digits => {
                    out += &p.ordinal(n, form == Some("long-ordinal"), variable)
                }
                _ => out += &text,
            }
            match piece.join {
                Some(Join::Other(sign)) => out += sign,
                Some(Join::Range(sign)) if std::ptr::eq(piece, &self.pieces[self.pieces.len() - 1]) => out.push(sign),
                _ => (),
            }
            before = Some(piece);
        }
        out
    }

    /// The first page of a range.
    pub fn first(&self) -> &'a str {
        let end = self
            .raw
            .char_indices()
            .find(|(i, c)| matches!(c, ',' | '–' | '&') || *c == '-' && !self.raw[..*i].ends_with('\\'));
        self.raw[..end.map_or(self.raw.len(), |(i, _)| i)].trim()
    }
}

/// The end of a range of pages after its start (CSL 1.0.2, appendix V).
fn short(mode: &str, (prefix, a, _): (&str, &str, &str), (_, b, _): (&str, &str, &str)) -> String {
    let full = match mode {
        "" => b.to_owned(),
        _ if a.len() > b.len() => format!("{}{b}", &a[..a.len() - b.len()]),
        _ => b.to_owned(),
    };
    let same = a.bytes().zip(full.bytes()).take_while(|(l, r)| l == r).count();
    let keep = match mode {
        "minimal" => 1,
        "minimal-two" => 2,
        "chicago" | "chicago-15" | "chicago-16" if a.len() > 2 && !a.ends_with("00") => {
            if a.as_bytes()[a.len() - 2] == b'0' { 1 } else { 2 }
        }
        _ => return format!("{prefix}{full}"),
    };
    let prefix = "";
    if a == full || a.len() != full.len() || a.len() <= keep && mode == "minimal-two" {
        return format!("{prefix}{full}");
    }
    full[same.min(full.len().saturating_sub(keep))..].to_owned()
}
