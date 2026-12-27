//! The TeX of each element of presentation MathML. A row whose ends are
//! fences around something tall gets fences that grow.
use super::Note;
use super::read::{Element, collapse};
use super::symbols::{self, alphanumeric, in_variant, sign};
use super::tex::{Row, argument, color, delimiter, em, gap, is_atom, is_command, is_group, join, single, words};
use crate::markup::edges::{space, trim, trim_start};

/// What an element takes from those around it.
#[derive(Clone, Copy, Default)]
pub(super) struct Within<'a> {
    pub variant: Option<&'a str>,
    /// The table that is all of a displayed formula, whose rows can have
    /// numbers.
    pub table: Option<&'a Element<'a>>,
}

#[derive(Default)]
pub(super) struct Writer {
    pub notes: Vec<Note>,
}

/// Elements of content MathML, which say what a formula means and not how it
/// looks.
fn content(name: &str) -> bool {
    matches!(
        name,
        "apply"
            | "ci"
            | "cn"
            | "csymbol"
            | "cs"
            | "bind"
            | "bvar"
            | "cerror"
            | "cbytes"
            | "share"
            | "lambda"
            | "piecewise"
            | "piece"
            | "otherwise"
            | "condition"
            | "domainofapplication"
            | "lowlimit"
            | "uplimit"
            | "degree"
            | "logbase"
            | "interval"
            | "set"
            | "list"
            | "vector"
            | "matrix"
            | "matrixrow"
            | "declare"
            | "reln"
            | "fn"
    )
}

pub(super) fn annotation(e: &Element<'_>) -> bool {
    matches!(e.name(), "annotation" | "annotation-xml")
}

impl Writer {
    fn note(&mut self, name: &str, content: bool) {
        if !self.notes.iter().any(|n| n.content == content && n.name == name) {
            self.notes.push(Note { name: name.into(), content });
        }
    }

    pub fn element<'a>(&mut self, e: &'a Element<'a>, at: Within<'a>) -> String {
        let tex = self.plain(e, at);
        let named = e.attr("mathcolor").or_else(|| e.attr("color"));
        match named.and_then(color).filter(|_| !tex.is_empty()) {
            Some(color) => format!("\\textcolor{color}{{{tex}}}"),
            None => tex,
        }
    }

    /// The element at a place, or nothing where there is none.
    fn nth<'a>(&mut self, e: &'a Element<'a>, index: usize, at: Within<'a>) -> String {
        e.child(index).map(|e| self.element(e, at)).unwrap_or_default()
    }

    fn plain<'a>(&mut self, e: &'a Element<'a>, at: Within<'a>) -> String {
        match e.name() {
            "math" | "mrow" | "mpadded" | "merror" | "mtd" => self.row(e, at),
            "mi" => identifier(e, at.variant),
            "mn" => number(e, at.variant),
            "mo" => operator(e),
            "mtext" => text(e),
            "ms" => {
                let quote = |name| e.attr(name).unwrap_or("\"");
                format!("\\text{{{}}}", words(&format!("{}{}{}", quote("lquote"), e.raw(), quote("rquote"))))
            }
            "mspace" => skip(e),
            // A picture in the place of a letter. There is nothing to set.
            "mglyph" => {
                self.note("mglyph", false);
                String::new()
            }
            "none" | "mprescripts" | "annotation" | "annotation-xml" | "maligngroup" | "malignmark" => String::new(),
            "msub" => self.scripts(e, at, Some(1), None),
            "msup" => self.scripts(e, at, None, Some(1)),
            "msubsup" => self.scripts(e, at, Some(1), Some(2)),
            "munder" => self.limits(e, at, e.child(1), None),
            "mover" => self.limits(e, at, None, e.child(1)),
            "munderover" => self.limits(e, at, e.child(1), e.child(2)),
            "mfrac" => {
                let (over, under) = (self.nth(e, 0, at), self.nth(e, 1, at));
                if e.attr("bevelled") == Some("true") {
                    format!("{}/{}", argument(&over), argument(&under))
                } else if barless(e) {
                    format!("\\genfrac{{}}{{}}{{0pt}}{{}}{{{over}}}{{{under}}}")
                } else {
                    format!("\\frac{{{over}}}{{{under}}}")
                }
            }
            "msqrt" => format!("\\sqrt{{{}}}", self.row(e, at)),
            "mroot" => {
                let index = match self.nth(e, 1, at) {
                    s if s.is_empty() => s,
                    s if s.contains(']') => format!("[{{{s}}}]"),
                    s => format!("[{s}]"),
                };
                format!("\\sqrt{index}{{{}}}", self.nth(e, 0, at))
            }
            "mstyle" => {
                let variant = e.set("mathvariant").or(at.variant);
                let inner = self.row(e, Within { variant, ..at });
                match e.attr("displaystyle") {
                    Some("true") => format!("{{\\displaystyle {inner}}}"),
                    Some("false") => format!("{{\\textstyle {inner}}}"),
                    _ => inner,
                }
            }
            "mphantom" => format!("\\phantom{{{}}}", self.row(e, at)),
            "menclose" => enclosed(e, &self.row(e, at)),
            "mfenced" => self.fenced(e, at),
            "mtable" => self.table(e, at, None),
            "mmultiscripts" => self.multiscripts(e, at),
            "maction" => {
                let shown = selection(e.attr("selection").unwrap_or("1"));
                e.child(shown - 1).or_else(|| e.child(0)).map(|e| self.element(e, at)).unwrap_or_default()
            }
            "semantics" => self.semantics(e, at),
            // Sums in columns and long divisions lose their form.
            "msline" => {
                self.note("msline", false);
                String::new()
            }
            name if content(name) => {
                self.note(name, true);
                format!("\\textcolor{{red}}{{\\text{{{}}}}}", words(name))
            }
            name => {
                self.note(name, false);
                self.row(e, at)
            }
        }
    }

    /// The pieces of a row. Fences make a matrix of a table, `{` alone gives
    /// the cases of a function, and `(` around a fraction without a bar a
    /// binomial.
    pub(super) fn row<'a>(&mut self, e: &'a Element<'a>, at: Within<'a>) -> String {
        let items: Vec<_> = e.elements().filter(|e| !unseen(e)).collect();
        if let [first, .., last] = items[..]
            && let Some(open) = fence(first)
            && let Some(expected) = symbols::closing(&open)
        {
            let close = fence(last).filter(|c| c == expected || open == "[" && c == "[");
            let middle = &items[1..items.len() - usize::from(close.is_some())];
            if let [only] = middle {
                match (only.name(), close.as_deref()) {
                    ("mtable", Some(close)) => {
                        if let Some(kind) = symbols::matrix(&open, close) {
                            return self.table(only, at, Some(kind));
                        }
                    }
                    ("mtable", None) if open == "{" => return self.table(only, at, Some("cases")),
                    ("mfrac", Some(_)) if open == "(" && barless(only) => {
                        return format!("\\binom{{{}}}{{{}}}", self.nth(only, 0, at), self.nth(only, 1, at));
                    }
                    _ => (),
                }
            }
            if let Some(close) = close.filter(|_| !middle.is_empty() && grows(first, last, middle)) {
                let inner = join(middle.iter().map(|e| self.element(e, at)));
                return format!("\\left{} {inner} \\right{}", delimiter(&open), delimiter(&close));
            }
        }
        join(items.into_iter().map(|e| self.element(e, at)))
    }

    /// Scripts beside a base. A superscript of primes alone is written as
    /// primes.
    fn scripts<'a>(&mut self, e: &'a Element<'a>, at: Within<'a>, under: Option<usize>, over: Option<usize>) -> String {
        let base = self.nth(e, 0, at);
        let mut out = argument(&base);
        let primes = over.and_then(|n| e.child(n)).map_or(0, primes);
        out += &"'".repeat(primes);
        if let Some(n) = under {
            out += "_";
            out += &argument(&self.nth(e, n, at));
        }
        if let Some(n) = over.filter(|_| primes == 0) {
            out += "^";
            out += &argument(&self.nth(e, n, at));
        }
        out
    }

    /// What stands under and over a base: an accent, a brace, the words of an
    /// arrow, the limits of an operator, or signs one on another.
    fn limits<'a>(
        &mut self,
        e: &'a Element<'a>,
        at: Within<'a>,
        under: Option<&'a Element<'a>>,
        over: Option<&'a Element<'a>>,
    ) -> String {
        let base = self.nth(e, 0, at);
        let above = over.and_then(accent).and_then(|t| symbols::over(&t));
        let below = under.and_then(accent).and_then(|t| symbols::under(&t));
        let first = e.child(0).filter(|e| e.name() == "mo").map(Element::token);
        if let Some(arrow) = first.and_then(|t| symbols::arrow(&t)).filter(|_| above.is_none()) {
            let under = under.map(|e| format!("[{}]", self.element(e, at))).unwrap_or_default();
            return format!("{arrow}{under}{{{}}}", over.map(|e| self.element(e, at)).unwrap_or_default());
        }
        let limited = symbols::takes_limits(&base);
        let mut out = base.clone();
        if let Some(accent) = above {
            let letter = is_atom(&base)
                && !["\\frac", "\\left"].iter().any(|s| base.starts_with(s))
                && (single(&base).is_some() || is_command(&base));
            out = format!("{}{{{out}}}", accent[usize::from(!letter)]);
        }
        let mut rest = over.is_some() && above.is_none();
        if let Some(accent) = below.filter(|_| !rest) {
            out = format!("{accent}{{{out}}}");
        }
        rest |= under.is_some() && below.is_none();
        if !rest {
            return out;
        }
        let over = over.filter(|_| above.is_none()).map(|e| self.element(e, at));
        let under = under.filter(|_| below.is_none()).map(|e| self.element(e, at));
        let named = base.starts_with("\\operatorname{");
        if limited || named || out.starts_with("\\overbrace{") || out.starts_with("\\underbrace{") {
            if let Some(tail) = out.strip_prefix("\\operatorname{") {
                out = format!("\\operatorname*{{{tail}");
            }
            if (limited || out.starts_with("\\operatorname*")) && !is_atom(&out) {
                out = format!("{{{out}}}");
            }
            for (mark, script) in [('_', under), ('^', over)] {
                if let Some(script) = script {
                    out.push(mark);
                    out += &argument(&script);
                }
            }
            return out;
        }
        if let Some(over) = over {
            out = format!("\\overset{{{over}}}{{{out}}}");
        }
        if let Some(under) = under {
            out = format!("\\underset{{{under}}}{{{out}}}");
        }
        out
    }

    /// Children between fences, with their separators.
    fn fenced<'a>(&mut self, e: &'a Element<'a>, at: Within<'a>) -> String {
        let (open, close) = (e.attr("open").unwrap_or("("), e.attr("close").unwrap_or(")"));
        if let Some(kind) = symbols::matrix(open, close)
            && let Some(only) = e.child(0).filter(|only| only.name() == "mtable" && e.child(1).is_none())
        {
            return self.table(only, at, Some(kind));
        }
        let separators: Vec<_> = e.attr("separators").unwrap_or(",").chars().filter(|c| !space(*c)).collect();
        let mut inner = Row::default();
        for (i, child) in e.elements().enumerate() {
            if let Some(c) = i.checked_sub(1).and_then(|n| separators.get(n).or(separators.last())) {
                inner.push(sign(c.encode_utf8(&mut [0; 4])));
            }
            inner.push(&self.element(child, at));
        }
        let inner = inner.finish();
        if e.elements().any(tall) {
            return format!("\\left{} {inner} \\right{}", delimiter(open), delimiter(close));
        }
        join([sign(open), &inner, sign(close)])
    }

    /// The TeX that comes with a formula, if there is any. After content
    /// MathML, its presentation.
    fn semantics<'a>(&mut self, e: &'a Element<'a>, at: Within<'a>) -> String {
        if let Some(tex) = annotated(e) {
            return tex;
        }
        let Some(first) = e.child(0) else { return String::new() };
        let shows = |e: &&'a Element<'a>| {
            let encoding = e.attr("encoding").unwrap_or_default().to_ascii_lowercase();
            e.name() == "annotation-xml" && encoding.contains("presentation")
        };
        match e.elements().find(shows).filter(|_| content(first.name())) {
            Some(shown) => self.row(shown, at),
            None => self.element(first, at),
        }
    }
}

/// The TeX written beside a formula.
pub(super) fn annotated(e: &Element<'_>) -> Option<String> {
    e.elements().filter(|e| e.name() == "annotation").find_map(|e| {
        let encoding = trim(e.attr("encoding").unwrap_or_default()).to_lowercase();
        if !matches!(
            &*encoding,
            "application/x-tex"
                | "tex"
                | "latex"
                | "application/x-latex"
                | "text/x-latex"
                | "text/latex"
                | "application/tex"
        ) {
            return None;
        }
        let own = e.own_text();
        let mut tex = trim(&own);
        // Wikipedia puts every formula in the style of a displayed one. The
        // place of the formula says that here.
        if let Some(rest) = tex.strip_prefix("{\\displaystyle").filter(|s| s.starts_with(space) && is_group(tex)) {
            tex = trim(rest.strip_suffix('}').unwrap_or(rest));
        }
        (!tex.is_empty()).then(|| tex.to_owned())
    })
}

/// The characters of a token as TeX.
fn signs(token: &str) -> String {
    let mut out = Row::default();
    for c in token.chars().filter(|c| !symbols::invisible(*c)) {
        match alphanumeric(c) {
            Some((letter, variant)) => out.push(&in_variant(Some(variant), letter.encode_utf8(&mut [0; 4]))),
            None => out.push(sign(c.encode_utf8(&mut [0; 4]))),
        }
    }
    out.finish()
}

fn identifier(e: &Element<'_>, inherited: Option<&str>) -> String {
    let token = e.token();
    let variant = e.attr("mathvariant").or(inherited);
    if token.is_empty() {
        return token;
    }
    if symbols::function(&token) {
        return if variant == Some("bold") { format!("\\boldsymbol{{\\{token}}}") } else { format!("\\{token}") };
    }
    if let Some(c) = single(&token) {
        if let Some((letter, variant)) = alphanumeric(c) {
            return in_variant(Some(variant), letter.encode_utf8(&mut [0; 4]));
        }
        let body = sign(&token);
        // Greek capitals and signs are upright already, and letters slant.
        let letter = single(body).is_some_and(|c| c.is_ascii_alphabetic());
        return match variant {
            Some("normal") if !letter => body.into(),
            Some("italic") => body.into(),
            _ => in_variant(variant, body),
        };
    }
    // A name of several letters is upright.
    if token.starts_with(|c: char| c.is_ascii_alphabetic()) && token.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return in_variant(variant.or(Some("normal")), &token);
    }
    in_variant(variant, &signs(&token))
}

fn number(e: &Element<'_>, inherited: Option<&str>) -> String {
    let tex = signs(&e.token());
    let mut body = String::with_capacity(tex.len());
    for (i, c) in tex.char_indices() {
        // A comma between digits is no punctuation, which TeX spaces.
        if c == ',' && tex[i + 1..].starts_with(|c: char| c.is_ascii_digit()) {
            body += "{,}";
        } else {
            body.push(c);
        }
    }
    match e.attr("mathvariant").or(inherited) {
        Some(variant) if variant != "normal" => in_variant(Some(variant), &body),
        _ => body,
    }
}

fn operator(e: &Element<'_>) -> String {
    let token = e.token();
    if symbols::function(&token) {
        return format!("\\{token}");
    }
    if token == "mod" {
        return "\\bmod".into();
    }
    if token.len() > 1 && token.bytes().all(|c| c.is_ascii_alphabetic()) {
        return format!("\\operatorname{{{token}}}");
    }
    signs(&token)
}

/// Words. The space at their ends parts them from the formula, so it stays.
fn text(e: &Element<'_>) -> String {
    let raw = e.loose_text();
    let body = collapse(&raw);
    if body.chars().all(space) {
        return if raw.is_empty() { String::new() } else { "\\ ".into() };
    }
    let blank = |edge: bool| if edge { " " } else { "" };
    format!("\\text{{{}{}{}}}", blank(raw.starts_with(space)), words(&body), blank(raw.ends_with(space)))
}

fn skip(e: &Element<'_>) -> String {
    let Some(width) = e.set("width").filter(|_| e.attr("linebreak") != Some("newline")) else { return String::new() };
    em(width).map_or_else(|| format!("\\hspace{{{}}}", trim(width)), |n| gap(n).into())
}

fn enclosed(e: &Element<'_>, inner: &str) -> String {
    let notation = e.attr("notation").unwrap_or("longdiv");
    let names: Vec<_> = trim(notation).split(space).filter(|s| !s.is_empty()).collect();
    let has = |name| names.contains(&name);
    let command = match (has("updiagonalstrike"), has("downdiagonalstrike")) {
        (true, true) => "\\xcancel",
        (true, _) => "\\cancel",
        (_, true) => "\\bcancel",
        _ if has("box") || has("roundedbox") => "\\boxed",
        _ if has("radical") => "\\sqrt",
        _ if names == ["top"] => "\\overline",
        _ if names == ["bottom"] => "\\underline",
        _ => return format!("\\enclose{{{}}}{{{inner}}}", names.join(" ")),
    };
    format!("{command}{{{inner}}}")
}

/// The number of the child that an action shows, from one.
fn selection(value: &str) -> usize {
    let value = trim_start(value);
    let value = value.strip_prefix('+').unwrap_or(value);
    let digits = value.trim_start_matches(|c: char| c.is_ascii_digit());
    match &value[..value.len() - digits.len()] {
        "" => 1,
        digits => digits.parse().unwrap_or(usize::MAX).max(1),
    }
}

/// Whether a fraction draws no bar.
fn barless(e: &Element<'_>) -> bool {
    let value = trim_start(e.attr("linethickness").unwrap_or("1"));
    let value = value.strip_prefix(['+', '-']).unwrap_or(value);
    let end = value.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(value.len());
    // A second point ends the number.
    let end = value[..end].match_indices('.').nth(1).map_or(end, |(i, _)| i);
    value[..end].contains('0') && value[..end].bytes().all(|c| matches!(c, b'0' | b'.'))
}

/// Elements that a row leaves out.
fn unseen(e: &Element<'_>) -> bool {
    if e.name() != "mo" {
        return annotation(e);
    }
    let token = e.token();
    !token.is_empty() && token.chars().all(symbols::invisible)
}

/// The one character of an operator, which can be a fence.
fn fence(e: &Element<'_>) -> Option<String> {
    (e.name() == "mo").then(|| e.token()).filter(|t| single(t).is_some())
}

fn grows(first: &Element<'_>, last: &Element<'_>, middle: &[&Element<'_>]) -> bool {
    let said = [first.attr("stretchy"), last.attr("stretchy")];
    !said.contains(&Some("false"))
        && (said.contains(&Some("true"))
            || first.set("minsize").is_some()
            || first.set("maxsize").is_some()
            || middle.iter().any(|e| tall(e)))
}

/// Whether an element is higher than a line.
fn tall(e: &Element<'_>) -> bool {
    let large = |e: &Element<'_>| symbols::large(&e.token());
    match e.name() {
        "mfrac" => e.attr("bevelled") != Some("true"),
        "mtable" | "mroot" => true,
        "munderover" | "munder" | "mover" | "msubsup" => {
            e.child(0).is_some_and(|base| tall(base) || base.name() == "mo" && large(base))
        }
        "mo" => large(e),
        "msqrt" | "mrow" | "mstyle" | "mpadded" | "msub" | "msup" | "semantics" => e.elements().any(tall),
        _ => false,
    }
}

/// How many primes a superscript is, if it is nothing else.
fn primes(e: &Element<'_>) -> usize {
    if !matches!(e.name(), "mo" | "mi") {
        return 0;
    }
    let count = |c| match c {
        '\'' | '′' => Some(1),
        '″' => Some(2),
        '‴' => Some(3),
        _ => None,
    };
    e.token().chars().map(count).sum::<Option<usize>>().unwrap_or(0)
}

/// The operator that a script is, through rows of one element.
fn accent(e: &Element<'_>) -> Option<String> {
    let mut e = e;
    while e.name() == "mrow"
        && let Some(only) = e.child(0).filter(|_| e.child(1).is_none())
    {
        e = only;
    }
    (e.name() == "mo").then(|| e.token())
}
