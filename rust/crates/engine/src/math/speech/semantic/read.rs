//! From the elements of MathML to nodes of the tree.
use super::{Id, Meaning, Mml, Tree, UNKNOWN, text};
use std::borrow::Cow;
use std::collections::HashMap;

/// Deeper formulas are named by their TeX.
const DEEPEST: usize = 200;

/// Name of a sign in one font.
pub(super) fn key(symbol: &str, font: &str) -> String {
    let named = symbol.split('\n').count() == 1
        && symbol.char_indices().any(|(at, c)| c == ':' && at > 0 && at + 1 < symbol.len());
    if named || font.is_empty() { symbol.to_owned() } else { format!("{symbol}:{font}") }
}
pub(super) fn number_sets<'a>() -> HashMap<String, Meaning<'a>> {
    let set = Meaning { kind: "identifier", role: "numbersetletter", font: "double-struck" };
    "CHNPQRZℂℍℕℙℚℝℤ".chars().map(|c| (key(&c.to_string(), set.font), set)).collect()
}
fn font<'a>(node: Mml<'a, 'a>) -> Option<&'a str> {
    let name = node.attribute("mathvariant").filter(|n| !n.is_empty())?;
    Some(match name {
        "-tex-caligraphic" | "-tex-calligraphic" => "caligraphic",
        "-tex-caligraphic-bold" | "-tex-calligraphic-bold" => "caligraphic-bold",
        "-tex-oldstyle" => "oldstyle",
        "-tex-oldstyle-bold" => "oldstyle-bold",
        "-tex-mathit" => "italic",
        name => name,
    })
}
pub(super) fn tag<'a>(node: Mml<'a, 'a>) -> &'a str {
    node.tag_name().name()
}
pub(super) fn content<'a>(node: Mml<'a, 'a>) -> Cow<'a, str> {
    let mut parts = node.descendants().filter(Mml::is_text).filter_map(|t| t.text());
    let first = parts.next().unwrap_or("");
    match parts.next() {
        None => Cow::Borrowed(first),
        Some(second) => Cow::Owned(first.to_owned() + second + &parts.collect::<String>()),
    }
}
pub(super) fn bare(tag: &str) -> bool {
    matches!(tag, "math" | "mrow" | "mpadded" | "maction" | "none" | "mstyle" | "semantics")
}
fn purge<'a>(nodes: Vec<Mml<'a, 'a>>) -> Vec<Mml<'a, 'a>> {
    let ignored = |t| {
        matches!(
            t,
            "merror" | "mphantom" | "maligngroup" | "malignmark" | "mprescripts" | "annotation" | "annotation-xml"
        )
    };
    nodes.into_iter().filter(|n| n.is_element() && !ignored(tag(*n)) && !(bare(tag(*n)) && !n.has_children())).collect()
}
/// Whether a rule of a fraction has no thickness.
fn no_length(length: &str) -> bool {
    if length.starts_with("negative") && length.ends_with("mathspace") {
        return true;
    }
    let digits = |c: char| c.is_ascii_digit() || c == '.';
    let Some(from) = length.find(digits) else { return false };
    let rest = &length[from..];
    text::parse_float(&rest[..rest.find(|c| !digits(c)).unwrap_or(rest.len())]) == 0.
}

impl<'a> Tree<'a> {
    pub fn parse(&mut self, mml: Mml<'a, 'a>) -> Id {
        if self.depth >= DEEPEST || !mml.is_element() || self.fault {
            return self.missing();
        }
        self.depth += 1;
        let id = self.element(mml);
        self.depth -= 1;
        self.attributes(id, mml);
        if !matches!(tag(mml), "math" | "mrow" | "mpadded" | "mstyle" | "semantics" | "maction") {
            self.nodes[id].source = Some(mml)
        }
        id
    }
    pub fn parse_all(&mut self, nodes: &[Mml<'a, 'a>]) -> Vec<Id> {
        nodes.iter().map(|n| self.parse(*n)).collect()
    }
    fn element(&mut self, mml: Mml<'a, 'a>) -> Id {
        let kids: Vec<_> = mml.children().collect();
        match tag(mml) {
            "semantics" => match kids.first() {
                Some(first) => self.parse(*first),
                None => self.empty(),
            },
            "math" | "mrow" | "mpadded" | "mstyle" => self.rows(mml, kids),
            "mfrac" => {
                let [upper, ..] = kids[..] else { return self.empty() };
                let above = self.parse(upper);
                let below = match kids.get(1) {
                    Some(lower) => self.parse(*lower),
                    None => self.empty(),
                };
                let bevelled = mml.attribute("bevelled") == Some("true");
                let none = mml.attribute("linethickness").is_some_and(no_length);
                self.fraction_like(above, below, none, bevelled)
            }
            "msub" | "msup" | "msubsup" | "mover" | "munder" | "munderover" => {
                let kids = self.parse_all(&kids);
                self.limits(tag(mml), kids)
            }
            "mroot" if kids.len() > 1 => {
                let index = self.parse(kids[1]);
                let base = self.parse(kids[0]);
                self.branch("root", vec![index, base], vec![])
            }
            "mroot" | "msqrt" => {
                let kids = self.parse_all(&purge(kids));
                let inside = self.row(kids);
                self.branch("sqrt", vec![inside], vec![])
            }
            "mtable" => {
                if mml.attribute("semantics").is_some_and(|s| s.contains("bspr_")) {
                    return self.proof(mml);
                }
                let rows = self.parse_all(&kids);
                let id = self.branch("table", rows, vec![]);
                self.nodes[id].source = Some(mml);
                self.lines_of(id)
            }
            "mtr" | "mlabeledtr" => {
                let mut label = vec![];
                let mut cells = &kids[..];
                if tag(mml) == "mlabeledtr" && !kids.is_empty() {
                    let id = self.parse(kids[0]);
                    self.role(id, "label");
                    if let Some(first) = self.kids(id).first().copied().filter(|c| self.is(*c, "text")) {
                        self.role(first, "label")
                    }
                    label.push(id);
                    cells = &kids[1..]
                }
                let cells = self.parse_all(cells);
                let id = self.branch("row", cells, label);
                self.role(id, "table");
                id
            }
            "mtd" => {
                let mut kids = self.parse_all(&purge(kids));
                if !kids.is_empty() && !(kids.len() == 1 && self.is(kids[0], "empty")) {
                    kids = vec![self.row(kids)]
                }
                let id = self.branch("cell", kids, vec![]);
                self.role(id, "table");
                id
            }
            "ms" | "mtext" | "annotation-xml" => {
                let id = self.leaf_of(mml);
                let said = content(mml);
                if !said.is_empty() {
                    self.fill(id, said, true);
                    self.text(id, tag(mml))
                }
                id
            }
            "mspace" => self.space(mml),
            "mi" => {
                let id = self.leaf_of(mml);
                self.identifier(id, font(mml), mml.attribute("class") == Some("MathML-Unit"));
                id
            }
            "mn" => {
                let id = self.leaf_of(mml);
                if matches!(self.nodes[id].kind, UNKNOWN | "identifier") {
                    self.nodes[id].kind = "number"
                }
                self.number_role(id);
                self.settle_font(id);
                id
            }
            "mo" => {
                let id = self.leaf_of(mml);
                if self.is(id, UNKNOWN) {
                    self.nodes[id].kind = "operator"
                }
                self.long_operator(id);
                id
            }
            "mfenced" => self.fenced(mml, kids),
            "menclose" => {
                let kids = self.parse_all(&purge(kids));
                let inside = self.row(kids);
                let id = self.branch("enclose", vec![inside], vec![]);
                self.role(id, mml.attribute("notation").filter(|n| !n.is_empty()).unwrap_or(UNKNOWN));
                id
            }
            "mmultiscripts" => self.multiscripts(kids),
            "annotation" | "none" => self.empty(),
            "maction" => {
                let at = mml.attribute("selection").map_or(0., |s| text::parse_int(s) - 1.);
                match kids.get(at as usize).filter(|_| at >= 0.) {
                    Some(chosen) => {
                        let id = self.parse(*chosen);
                        self.nodes[id].source = Some(*chosen);
                        id
                    }
                    None => self.missing(),
                }
            }
            name => {
                let id = self.of_source(mml);
                self.nodes[id].text = content(mml);
                self.role(id, name);
                id
            }
        }
    }
    fn attributes(&mut self, id: Id, mml: Mml<'a, 'a>) {
        let all: Vec<_> = mml.attributes().collect();
        let node = &mut self.nodes[id];
        for a in all.iter().rev() {
            let (name, whole) = match a.name() {
                n if n.starts_with("ext") => (n, true),
                "aria-label" | "exact-speech" | "alt" => ("ext-speech", true),
                "href" => ("href", true),
                _ => continue,
            };
            node.whole |= whole;
            node.outer.retain(|(n, _)| *n != name);
            node.outer.push((name, a.value()))
        }
    }
    fn rows(&mut self, mml: Mml<'a, 'a>, kids: Vec<Mml<'a, 'a>>) -> Id {
        if mml.attribute("semantics").is_some_and(|s| s.contains("bspr_")) {
            return self.proof(mml);
        }
        let named = self.named_by_letters(mml, &kids);
        let kids = purge(kids);
        if let [one] = kids[..] {
            let id = self.parse(one);
            let n = &mut self.nodes[id];
            if n.kind == "empty" && n.source.is_none() {
                n.source = Some(mml)
            }
            return id;
        }
        if let Some(id) = named {
            return id;
        }
        let kids = self.parse_all(&kids);
        self.row(kids)
    }
    /// Letters in a row that spell the name of a function.
    fn named_by_letters(&mut self, mml: Mml<'a, 'a>, kids: &[Mml<'a, 'a>]) -> Option<Id> {
        if kids.len() < 2 || purge(kids.to_vec()).len() == 1 {
            return None;
        }
        let mut name = String::new();
        for kid in kids {
            let said = content(*kid);
            let said = text::trim(&said);
            if tag(*kid) != "mi" || self.words.of(said).role != "latinletter" {
                return None;
            }
            name += said
        }
        if self.words.of(&name).kind == UNKNOWN {
            return None;
        }
        let id = self.leaf(Cow::Owned(name), font(mml));
        self.nodes[id].source = Some(mml);
        Some(id)
    }
    fn leaf_of(&mut self, mml: Mml<'a, 'a>) -> Id {
        let mut kids = mml.children();
        if let (Some(only), None) = (kids.next(), kids.next())
            && !only.is_text()
        {
            let id = self.of_source(mml);
            self.role(id, tag(only));
            self.attributes(id, only);
            return id;
        }
        self.leaf(content(mml), font(mml))
    }
    fn space(&mut self, mml: Mml<'a, 'a>) -> Id {
        let width = mml.attribute("width").unwrap_or("");
        let number = width.trim_end_matches(|c: char| c.is_ascii_lowercase());
        let least = match &width[number.len()..] {
            "cm" => 0.4,
            "pc" | "em" => 0.5,
            "ex" => 1.,
            "in" => 0.15,
            "pt" | "mm" => 5.,
            _ => return self.empty(),
        };
        let measure = text::parse_float(number);
        if measure.is_nan() || measure < least {
            return self.empty();
        }
        let id = self.of_source(mml);
        self.text(id, "mspace");
        id
    }
    fn fenced(&mut self, mml: Mml<'a, 'a>, kids: Vec<Mml<'a, 'a>>) -> Id {
        let mut kids = self.parse_all(&purge(kids));
        let set = |name, usual| match mml.attribute(name) {
            None => Some(usual),
            Some(value) => Some(value).filter(|v| !text::trim(v).is_empty()),
        };
        let (open, close) = (set("open", "("), set("close", ")"));
        if let Some(marks) = set("separators", ",")
            && !kids.is_empty()
        {
            let marks: Vec<char> = marks.chars().filter(|c| !text::space(*c)).collect();
            let mut list = vec![kids[0]];
            for (at, kid) in kids[1..].iter().enumerate() {
                list.push(self.sign(marks[at.min(marks.len() - 1)].to_string()));
                list.push(*kid)
            }
            kids = list
        }
        let id = match (open, close) {
            (Some(open), Some(close)) => {
                let (open, close) = (self.sign(open), self.sign(close));
                self.fence_off(open, close, kids)
            }
            _ => {
                if let Some(open) = open {
                    kids.insert(0, self.sign(open))
                }
                if let Some(close) = close {
                    kids.push(self.sign(close))
                }
                self.row(kids)
            }
        };
        self.grids_in_row(vec![id])[0]
    }
    fn multiscripts(&mut self, kids: Vec<Mml<'a, 'a>>) -> Id {
        let [first, rest @ ..] = &kids[..] else { return self.empty() };
        let base = self.parse(*first);
        if rest.is_empty() {
            return base;
        }
        // Lower and upper scripts, first those after the base.
        let mut scripts: [Vec<Mml<'a, 'a>>; 4] = Default::default();
        let (mut side, mut count) = (0, 0);
        for kid in rest {
            if tag(*kid) == "mprescripts" {
                (side, count) = (2, 0);
                continue;
            }
            scripts[side + count % 2].push(*kid);
            count += 1
        }
        let [lower, upper, before_lower, before_upper] = scripts;
        if purge(before_lower.clone()).is_empty() && purge(before_upper.clone()).is_empty() {
            let (lower, upper) = (self.parse_all(&lower), self.parse_all(&upper));
            return self.scripts_after(base, lower, upper);
        }
        let all = [before_lower, before_upper, lower, upper].map(|list| self.parse_all(&list));
        self.tensor(base, all)
    }
    /// What a text is: a note, a string, a space or words.
    fn text(&mut self, id: Id, tag: &str) {
        self.settle_font(id);
        let said = &self.nodes[id].text;
        let role = match tag {
            "annotation-xml" => "annotation",
            "ms" => "string",
            _ if tag == "mspace" || said.chars().all(text::space) => "space",
            _ if said.contains(text::space) => "text",
            _ => UNKNOWN,
        };
        self.nodes[id].kind = "text";
        self.role(id, role)
    }
    pub fn identifier(&mut self, id: Id, font: Option<&'a str>, unit: bool) {
        let n = &mut self.nodes[id];
        if unit {
            (n.kind, n.role) = ("identifier", "unit")
        } else if font.is_none()
            && text::length(&n.text) == 1
            && matches!(n.role, "integer" | "latinletter" | "greekletter")
            && n.font == "normal"
        {
            n.font = "italic";
            return self.named_function(id);
        }
        if n.kind == UNKNOWN {
            n.kind = "identifier"
        }
        self.settle_font(id);
        self.named_function(id)
    }
    fn named_function(&mut self, id: Id) {
        let n = &mut self.nodes[id];
        if self.clear && n.role != "unit" && matches!(&*n.text, "f" | "g" | "h" | "F" | "G" | "H") {
            n.role = "simple function"
        }
    }
    fn meanings(&self, id: Id) -> Vec<Meaning<'a>> {
        self.nodes[id].text.chars().map(|c| self.words.of(c.encode_utf8(&mut [0; 4]))).collect()
    }
    /// What all the letters have in common, and nothing when they differ.
    fn common<T: Copy + PartialEq>(unknown: T, all: impl Iterator<Item = T>) -> Option<T> {
        let mut one = unknown;
        for next in all {
            if next == unknown || next == one {
                continue;
            }
            if one != unknown {
                return None;
            }
            one = next
        }
        Some(one)
    }
    pub fn settle_font(&mut self, id: Id) {
        if self.nodes[id].font != UNKNOWN {
            return;
        }
        if let Some(font) = Self::common(UNKNOWN, self.meanings(id).iter().map(|m| m.font)) {
            self.nodes[id].font = font
        }
    }
    fn long_operator(&mut self, id: Id) {
        if self.nodes[id].role != UNKNOWN || text::length(&self.nodes[id].text) <= 1 {
            return;
        }
        let all = self.meanings(id);
        if let Some(role) = Self::common(UNKNOWN, all.iter().map(|m| m.role)) {
            self.nodes[id].role = role
        }
        if let Some(kind) = Self::common(UNKNOWN, all.iter().map(|m| m.kind)) {
            self.nodes[id].kind = kind
        }
    }
    pub fn number_role(&mut self, id: Id) {
        if self.nodes[id].role != UNKNOWN {
            return;
        }
        let said = &self.nodes[id].text;
        let signs: Vec<char> = said.chars().filter(|c| !text::space(*c)).collect();
        let all: Vec<_> = signs.iter().map(|c| self.words.of(c.encode_utf8(&mut [0; 4]))).collect();
        let digit = |m: &Meaning| m.kind == "number" && m.role == "integer";
        let mark = |m: &Meaning| m.kind == "punctuation";
        let role = if all.iter().all(|m| digit(m) || mark(m) && m.role == "comma") {
            if signs.first() == Some(&'0') {
                self.note(id, "general", "basenumber")
            }
            "integer"
        } else if all.iter().all(|m| digit(m) || mark(m)) {
            "float"
        } else {
            "othernumber"
        };
        self.role(id, role)
    }
}
