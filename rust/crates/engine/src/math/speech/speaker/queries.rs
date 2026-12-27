//! Questions of the rules that XPath does not ask.
use super::super::xml::At;
use super::Speaker;

impl Speaker<'_> {
    pub(super) fn role(&self, at: At) -> String {
        self.xml.attribute(at, "role").unwrap_or_default().into_owned()
    }
    fn is(&self, at: At, name: &str) -> bool {
        self.xml.items[at].name == name
    }
    pub(super) fn query(&self, name: &str, at: At) -> bool {
        match name {
            "CQFresetNesting" => true,
            "CQFvulgarFractionSmall" => self.small_fraction(at),
            "CQFisSmallRoot" => self.small_root(at),
            "CQFdetIsSimple" => {
                self.is(at, "matrix")
                    && self.role(at) == "determinant"
                    && self.cells(at).all(|c| {
                        self.is(c, "number")
                            || self.is(c, "identifier")
                                && matches!(&*self.role(c), "latinletter" | "greekletter" | "otherletter")
                    })
            }
            "CQFcellsSimple" if self.is(at, "matrix") => self.cells(at).all(|c| self.simple_cell(c)),
            "CQFcellsSimple" => {
                let mut lines = self.xml.group(at, "children").iter().filter(|l| self.is(**l, "line"));
                lines.all(|l| self.xml.group(*l, "children").iter().all(|c| self.simple_cell(*c)))
            }
            "CQFsimpleArguments" | "CQFfencedArguments" => {
                let Some(around) = self.xml.items[at].parent.and_then(|p| self.xml.items[p].parent) else {
                    return false;
                };
                let sides = self.xml.group(around, "children");
                let place = self.xml.items[at].place;
                let (left, right) = (sides.get(place).copied(), sides.get(place + 1).copied());
                if name == "CQFfencedArguments" {
                    return [left, right].into_iter().flatten().any(|s| self.fenced(s));
                }
                left.is_some_and(|l| self.simple_factor(l))
                    && right.is_some_and(|r| {
                        self.simple_factor(r) || self.is(r, "root") || self.is(r, "sqrt") || self.power(r)
                    })
            }
            _ => false,
        }
    }
    fn cells(&self, at: At) -> impl Iterator<Item = At> {
        let kids = |at| self.xml.group(at, "children").iter().copied();
        let rows = kids(at).filter(|row| self.is(*row, "row"));
        let cells = rows.flat_map(kids).filter(|cell| self.is(*cell, "cell"));
        cells.flat_map(kids).collect::<Vec<_>>().into_iter()
    }
    fn whole(&self, at: At) -> bool {
        self.is(at, "number") && self.role(at) == "integer"
    }
    fn simple_cell(&self, at: At) -> bool {
        let notes = self.xml.attribute(at, "annotation").unwrap_or_default();
        if notes.split(';').any(|n| n == "clearspeak:simple") {
            return true;
        }
        let [base, index, ..] = *self.xml.group(at, "children") else { return false };
        self.is(at, "subscript")
            && self.is(base, "identifier")
            && (self.whole(index)
                || self.is(index, "infixop")
                    && self.role(index) == "implicit"
                    && self.xml.group(index, "children").iter().all(|k| self.whole(*k) || self.is(*k, "identifier")))
    }
    fn fenced(&self, at: At) -> bool {
        self.is(at, "fenced") || self.role(at) == "leftright" || self.is(at, "matrix") || self.is(at, "vector")
    }
    fn simple_factor(&self, at: At) -> bool {
        matches!(self.xml.items[at].name, "number" | "identifier" | "function" | "appl" | "fraction")
    }
    /// A square or a cube of a letter or a number.
    fn power(&self, at: At) -> bool {
        let [base, index, ..] = *self.xml.group(at, "children") else { return false };
        self.is(at, "superscript")
            && (self.is(base, "number") || self.is(base, "identifier"))
            && matches!(&*self.xml.text(index), "2" | "3")
    }
    fn small_root(&self, at: At) -> bool {
        let count = self.language.roots();
        let Some(index) = self.xml.group(at, "children").first().filter(|_| count > 0) else { return false };
        let index = self.xml.text(*index);
        let value = index.parse::<f64>().unwrap_or(0.);
        index.bytes().all(|b| b.is_ascii_digit()) && value > 1. && value <= count as f64 + 1.
    }
}
