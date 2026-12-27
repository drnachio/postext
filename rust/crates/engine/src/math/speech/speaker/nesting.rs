//! How deep a fraction, a root or a script stands in others of its kind.
use super::super::xml::At;
use super::Speaker;

const BARRIERS: [&str; 15] = [
    "cases",
    "cell",
    "integral",
    "line",
    "matrix",
    "multiline",
    "overscore",
    "root",
    "row",
    "sqrt",
    "subscript",
    "superscript",
    "table",
    "underscore",
    "vector",
];

impl Speaker<'_> {
    /// Levels of these nodes inside a node, which is the first of them.
    pub(super) fn levels(&self, at: At, kinds: &[&str]) -> usize {
        if !kinds.contains(&self.xml.items[at].name) || self.stops(at, kinds) {
            return 0;
        }
        self.level(at, kinds, 0)
    }
    fn stops(&self, at: At, kinds: &[&str]) -> bool {
        let second = |role| self.xml.group(at, "children").get(1).is_some_and(|k| self.role(*k) == role);
        match (kinds[0], self.xml.items[at].name) {
            ("fraction", _) => self.small_fraction(at),
            ("underscore", "underscore") => second("underaccent"),
            ("overscore", "overscore") => second("overaccent"),
            _ => false,
        }
    }
    fn level(&self, at: At, kinds: &[&str], level: usize) -> usize {
        let name = self.xml.items[at].name;
        let own = kinds.contains(&name);
        if !own && BARRIERS.contains(&name) || self.stops(at, kinds) {
            return level;
        }
        let level = level + usize::from(own);
        self.xml.items[at].kids.iter().map(|k| self.level(*k, kinds, level)).max().unwrap_or(level)
    }
    /// The two numbers of a fraction of whole numbers.
    pub(super) fn halves(&self, at: At) -> Option<[At; 2]> {
        let [above, below, ..] = *self.xml.group(at, "children") else { return None };
        let whole = |at: At| self.xml.items[at].name == "number" && self.role(at) == "integer";
        (self.xml.items[at].kids.len() == 1 && whole(above) && whole(below)).then_some([above, below])
    }
    pub(super) fn values(&self, at: At) -> Option<[f64; 2]> {
        let value = |at: At| super::text::trim(&self.xml.text(at)).parse::<f64>().ok();
        let [above, below] = self.halves(at)?;
        Some([value(above)?, value(below)?])
    }
    /// Fractions said with an ordinal: two thirds.
    pub(super) fn small_fraction(&self, at: At) -> bool {
        let (above, below) = match self.language.name {
            "es" | "ca" => return false,
            _ if self.language.clear => (20., 11.),
            _ => (10., 100.),
        };
        self.values(at).is_some_and(|[a, b]| a > 0. && a < above && b > 0. && b < below)
    }
}
