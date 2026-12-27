//! \begin and \end, and what each environment opens.
use super::{
    data::{self, Entry},
    items::{Elem, Kind, Mode, Opening},
    parser::{P, UserEnv, bad, owned, substitute, trim},
    tables::{Array, Style, alignment, place},
    tree::{Id, ORD, Tree, Val},
    units,
};
use crate::Result;

fn opening(name: &str, end: bool, mode: Mode) -> Opening {
    Opening { name: name.into(), end, mode, left: None, right: None, spread: String::new() }
}
impl P<'_> {
    pub fn begin_end(&mut self, end: bool) -> Result<()> {
        let name = self.argument()?;
        if name.contains('\\') {
            return Err(bad("environment name"));
        }
        if let Some(user) = self.st.environments.get(&name).cloned() {
            return self.user_environment(&name, user, end);
        }
        let e = data::environment(&name).ok_or_else(|| bad("unknown environment"))?;
        let mode = match e.func {
            "!Empheq" => Mode::Empheq,
            "!NumCases" => Mode::Cases,
            _ => Mode::Plain,
        };
        if end && !e.on(0) {
            return self.push(Elem::end(&name));
        }
        if end {
            return match e.func {
                "SpreadLines" => self.end_spread(&name),
                "!Empheq" => self.end_empheq(&name),
                _ => self.end_cases(&name),
            };
        }
        let mut begin = opening(&name, e.on(0), mode);
        match e.func {
            "SpreadLines" => {
                begin.spread = self.dimension()?;
                self.push_begin(begin)
            }
            "!Empheq" => self.begin_empheq(begin),
            "!NumCases" => {
                begin.left = Some(self.argument()?);
                self.push_begin(begin)?;
                self.equation()?;
                let mut a = self.aligned(&name, true, "ll", None);
                a.set("displaystyle", false);
                a.set("rowspacing", ".2em");
                a.number_cases = true;
                self.push(Elem::new(Kind::Array(Box::new(a))))
            }
            "Equation" => {
                self.push_begin(begin)?;
                self.equation()?;
                self.st.tags.start("equation", true);
                self.push(Elem::new(Kind::Equation))
            }
            "BussProoftree" => {
                self.push_begin(begin)?;
                self.push(Elem::new(Kind::Proof(Box::default())))
            }
            _ => {
                let a = self.environment(&name, e, begin)?;
                self.push(Elem::new(Kind::Array(Box::new(a))))
            }
        }
    }
    fn push_begin(&mut self, b: Opening) -> Result<()> {
        self.push(Elem::new(Kind::Begin(Box::new(b))))
    }
    // One equation structure does not hold another.
    fn equation(&mut self) -> Result<()> {
        if std::mem::replace(&mut self.global.equation, true) {
            return Err(bad("equation inside an equation"));
        }
        Ok(())
    }
    fn aligned(&mut self, name: &str, taggable: bool, columns: &str, gap: Option<&str>) -> Array {
        self.st.tags.start(name, taggable);
        let mut a = Array { style: Style::Aligned, ..Array::default() };
        a.set("displaystyle", true);
        a.set("columnalign", alignment(columns));
        a.set("columnspacing", gap.filter(|s| !s.is_empty()).unwrap_or("1em").to_owned());
        a.set("rowspacing", "3pt");
        a.set("side", "right");
        a.set("minlabelspacing", "0.8em");
        a
    }
    fn environment(&mut self, name: &str, e: Entry, begin: Opening) -> Result<Array> {
        // What can follow the name is read before the group opens.
        let a = match e.func {
            "Array" => {
                let columns = match e.arg(3).filter(|s| !s.is_empty()) {
                    Some(s) => s.to_owned(),
                    None => self.argument()?,
                };
                let sides = [e.arg(1), e.arg(2)];
                self.array(sides, &columns, [e.arg(4), e.arg(5), e.arg(6)], e.on(7))
            }
            "AlignedArray" => {
                let at = self.brackets()?;
                let columns = self.argument()?;
                let mut a = self.array([None; 2], &columns, [None; 3], false);
                place(&mut a, at.as_deref());
                a
            }
            "MtMatrix" => {
                let columns = self.brackets()?.unwrap_or_else(|| "c".into());
                self.array([e.arg(1), e.arg(2)], &columns, [None; 3], false)
            }
            "MtSmallMatrix" => {
                let columns = match e.arg(3) {
                    Some(s) => s.to_owned(),
                    None => self.brackets()?.unwrap_or_else(|| self.st.settings.small.clone()),
                };
                self.array([e.arg(1), e.arg(2)], &columns, [Some("0.333em"), Some(".2em"), Some("S")], true)
            }
            "Cases" => {
                let mut a = Array { cases_env: Some(name.into()), ..Array::default() };
                a.set("rowspacing", ".2em");
                a.set("columnspacing", "1em");
                a.set("columnalign", "left");
                if e.arg(3) == Some("D") {
                    a.set("displaystyle", true)
                }
                a.open = owned(e.arg(1)).filter(|s| !s.is_empty());
                a.close = owned(e.arg(2)).filter(|s| !s.is_empty());
                a
            }
            "EqnArray" | "AmsEqnArray" => {
                let ams = e.func == "AmsEqnArray";
                let at = if ams { self.brackets()? } else { None };
                self.push_begin(begin)?;
                if e.on(2) {
                    self.equation()?
                }
                let mut a = self.aligned(name, e.on(2), e.text(3), e.arg(4));
                if ams {
                    place(&mut a, at.as_deref())
                }
                return Ok(a);
            }
            "AlignAt" => {
                let taggable = e.on(2);
                let at = if taggable { None } else { self.brackets()? };
                let n = self.pairs()?;
                self.push_begin(begin)?;
                if taggable {
                    self.equation()?
                }
                let gap = vec!["0em 0em"; n].join(" ");
                let mut a = self.aligned(name, taggable, &"rl".repeat(n), Some(&gap));
                place(&mut a, at.as_deref());
                return Ok(a);
            }
            "Multline" => {
                self.push_begin(begin)?;
                self.equation()?;
                self.st.tags.start("multline", true);
                let mut a = Array { style: Style::Multline, ..Array::default() };
                let set: [(&'static str, Val); 9] = [
                    ("displaystyle", true.into()),
                    ("rowspacing", ".5em".into()),
                    ("columnspacing", "100%".into()),
                    ("width", "100%".into()),
                    ("side", "right".into()),
                    ("minlabelspacing", "0.8em".into()),
                    ("framespacing", "1em 0".into()),
                    ("frame", "".into()),
                    ("data-width-includes-label", true.into()),
                ];
                a.def = set.into();
                return Ok(a);
            }
            "MtMultlined" => {
                let mut at = self.brackets()?.unwrap_or_else(|| self.st.settings.place.clone());
                let mut width = if at.is_empty() { String::new() } else { self.brackets()?.unwrap_or_default() };
                if !at.is_empty() && !matches!(at.as_str(), "c" | "b" | "t") {
                    std::mem::swap(&mut at, &mut width)
                }
                self.push_begin(begin)?;
                self.st.tags.start("multline", true);
                let mut a = Array { style: Style::Multlined, ..Array::default() };
                let width = if width.is_empty() { "auto".into() } else { width };
                let set: [(&'static str, Val); 4] = [
                    ("displaystyle", true.into()),
                    ("rowspacing", ".5em".into()),
                    ("width", width.into()),
                    ("columnwidth", "100%".into()),
                ];
                a.def = set.into();
                place(&mut a, Some(if at.is_empty() { "c" } else { &at }));
                return Ok(a);
            }
            "FlalignArray" | "XalignAt" => {
                let at = e.func == "XalignAt";
                let n = if at { self.pairs()? } else { 0 };
                let padded = e.on(2);
                let (center, columns, width) = match (at, padded) {
                    (true, true) => (false, "crl", "fit auto auto"),
                    (true, false) => (false, "rlc", "auto auto fit"),
                    _ => (e.on(3), e.text(4), e.text(5)),
                };
                self.push_begin(begin)?;
                self.equation()?;
                self.st.tags.start(name, e.on(1));
                let style = Style::Full { padded, center };
                let mut a = Array { style, pairs: 2 * n, loose_label: at, ..Array::default() };
                let set: [(&'static str, Val); 9] = [
                    ("width", "100%".into()),
                    ("displaystyle", true.into()),
                    ("columnalign", alignment(columns).into()),
                    ("columnspacing", "0em".into()),
                    ("columnwidth", width.into()),
                    ("rowspacing", "3pt".into()),
                    ("side", "right".into()),
                    ("minlabelspacing", if at { "0" } else { "0.8em" }.into()),
                    ("data-width-includes-label", true.into()),
                ];
                a.def = set.into();
                return Ok(a);
            }
            "CD" => {
                self.push_begin(begin)?;
                let env = self.env();
                let size = |s: &Option<String>, d: &str| s.clone().unwrap_or_else(|| d.into());
                let arrow = [size(&env.arrow_width, "2.75em"), size(&env.arrow_height, "1.75em")];
                let mut a = Array { arrow, ..Array::default() };
                a.set("columnalign", "center");
                a.set("columnspacing", "5pt");
                a.set("rowspacing", "5pt");
                a.set("displaystyle", true);
                return Ok(a);
            }
            _ => return Err(bad("unknown environment")),
        };
        self.push_begin(begin)?;
        Ok(a)
    }
    fn pairs(&mut self) -> Result<usize> {
        let n = self.argument()?;
        let n = if n.is_empty() { None } else { n.parse().ok().filter(|n| *n <= 256) };
        n.ok_or_else(|| bad("number of columns"))
    }
    fn array(&mut self, sides: [Option<&str>; 2], columns: &str, look: [Option<&str>; 3], ragged: bool) -> Array {
        let mut a = Array { ragged, ..Array::default() };
        let [gap, row, style] = look.map(|s| s.filter(|s| !s.is_empty()));
        a.set("columnalign", alignment(columns));
        a.set("columnspacing", gap.unwrap_or("1em").to_owned());
        a.set("rowspacing", row.unwrap_or("4pt").to_owned());
        // One rule between two columns, the last one written.
        let mut lines = vec![' '];
        for c in columns.chars() {
            match c {
                'c' | 'l' | 'r' => lines.push(' '),
                '|' | ':' => {
                    if let Some(l) = lines.last_mut() {
                        *l = c
                    }
                }
                _ => {}
            }
        }
        if lines.iter().any(|l| *l != ' ') {
            let last = lines.len() - 1;
            if lines[0] != ' ' {
                a.frame.push("left");
                a.dashed = lines[0] == ':';
            }
            if lines[last] != ' ' {
                a.frame.push("right")
            }
            let inner = lines.get(1..last).unwrap_or(&[]).iter().map(|l| match l {
                '|' => "solid",
                ':' => "dashed",
                _ => "none",
            });
            a.set("columnlines", inner.collect::<Vec<_>>().join(" "));
        }
        let [open, close] = sides.map(|s| s.filter(|s| !s.is_empty()).and_then(|s| self.delimiter_char(s)));
        (a.open, a.close) = (open, close);
        let style = style.unwrap_or("");
        if style.ends_with('\'') {
            a.set("data-cramped", true)
        }
        if style.starts_with('D') {
            a.set("displaystyle", true)
        } else if !style.is_empty() {
            a.set("displaystyle", false)
        }
        if style.starts_with('S') {
            a.set("scriptlevel", 1.)
        }
        a
    }
    /// The tables of plain TeX, with their rows between braces.
    pub fn matrix(&mut self, e: Entry) -> Result<()> {
        match self.next() {
            None => return Err(bad("missing argument")),
            Some('{') => self.i += 1,
            Some(c) => {
                self.s = format!("{c}}}{}", &self.s[self.i + c.len_utf8()..]);
                self.i = 0;
            }
        }
        let part = |i: usize| e.arg(i).filter(|s| !s.is_empty()).map(str::to_owned);
        let mut a = Array { closes: true, cases: e.on(6), numbered: e.on(7), ..Array::default() };
        a.set("rowspacing", part(4).unwrap_or_else(|| "4pt".into()));
        a.set("columnspacing", part(3).unwrap_or_else(|| "1em".into()));
        if let Some(side) = e.arg(7) {
            a.set("side", side)
        }
        (a.open, a.close) = (part(0), part(1));
        if e.arg(5) == Some("D") {
            a.set("displaystyle", true)
        }
        if let Some(s) = e.arg(2) {
            a.set("columnalign", s)
        }
        self.push(Elem::new(Kind::Array(Box::new(a))))
    }

    fn user_environment(&mut self, name: &str, user: UserEnv, end: bool) -> Result<()> {
        if end {
            let rest = self.rest().to_owned();
            self.s = user.end;
            self.i = 0;
            self.read()?;
            self.s = rest;
            self.i = 0;
            return self.push(Elem::end(name));
        }
        self.rewrite(&user.begin, user.count, user.default.as_deref())?;
        if user.count > 0 {
            substitute(&[], &user.end)?;
        }
        self.push(Elem::new(Kind::BeginUser(name.into())))
    }
    fn end_spread(&mut self, name: &str) -> Result<()> {
        let e = self.stack.pop().ok_or_else(|| bad("end of an environment"))?;
        let Kind::Begin(b) = &e.kind else { return Err(bad("environment with another end")) };
        if b.name != name {
            return Err(bad("environment with another end"));
        }
        let extra = units::to_em(&b.spread);
        let body = e.row(&mut self.st.tree, true);
        let t = &mut self.st.tree;
        let all = if t.inferred(body) { t.kids(body) } else { vec![body] };
        for n in all.into_iter() {
            let t = &mut self.st.tree;
            if t.kind(n) != "mtable" {
                continue;
            }
            let rows = t.explicit(n, "rowspacing").map_or_else(|| "1.0ex".into(), |v| v.to_string());
            let rows: Vec<_> = rows.split(' ').map(|s| units::em((units::to_em(s) + extra).max(0.))).collect();
            t.attr(n, "rowspacing", rows.join(" "))
        }
        self.push_node(body)
    }

    fn begin_empheq(&mut self, mut begin: Opening) -> Result<()> {
        if self.global.equation {
            return Err(bad("equation inside an equation"));
        }
        let options = self.brackets()?.unwrap_or_default();
        let arg = self.argument()?;
        let (env, n) = arg.split_once('=').map_or((arg.as_str(), None), |(a, b)| (a, Some(b)));
        let plain = env.strip_suffix('*').unwrap_or(env);
        if !matches!(plain, "equation" | "align" | "gather" | "flalign" | "alignat" | "multline") {
            return Err(bad("unknown environment"));
        }
        for (k, v) in super::keys::list(&options).ok_or_else(|| bad("option list"))? {
            match k.as_str() {
                "left" => begin.left = Some(v),
                "right" => begin.right = Some(v),
                _ => return Err(bad("unknown option")),
            }
        }
        self.global.empheq = env.to_owned();
        let count = n.map(|n| format!("{{{n}}}")).unwrap_or_default();
        self.s = format!("\\begin{{{env}}}{count}{}", self.rest());
        self.i = 0;
        self.push_begin(begin)
    }
    fn beside(&mut self) -> Option<(Option<Id>, Option<String>, Option<String>)> {
        let e = self.top();
        let Kind::Begin(b) = &e.kind else { return None };
        Some((e.nodes.first().copied(), b.left.clone(), b.right.clone()))
    }
    fn end_empheq(&mut self, name: &str) -> Result<()> {
        let env = std::mem::take(&mut self.global.empheq);
        self.push(Elem::end(&env))?;
        let (table, left, right) = self.beside().ok_or_else(|| bad("environment with another end"))?;
        if left.is_some() || right.is_some() {
            let table = table.filter(|t| self.st.tree.kind(*t) == "mtable");
            let table = table.ok_or_else(|| bad("delimiter beside one equation"))?;
            let copy = self.st.tree.copy(table);
            if let Some(s) = left {
                self.left_of(table, copy, &s)?
            }
            if let Some(s) = right {
                self.right_of(table, copy, &s)?
            }
        }
        self.push(Elem::end(name))
    }
    fn end_cases(&mut self, name: &str) -> Result<()> {
        self.push(Elem::end(name))?;
        let (table, left, _) = self.beside().ok_or_else(|| bad("environment with another end"))?;
        let table = table.filter(|t| self.st.tree.kind(*t) == "mtable").ok_or_else(|| bad("cases without rows"))?;
        let copy = self.st.tree.copy(table);
        self.left_of(table, copy, &format!("{}\\empheqlbrace\\,", left.unwrap_or_default()))?;
        self.push(Elem::end(name))
    }
    // The mark beside a table is centred on all of its rows. It stands in
    // the first one, next to a hidden copy.
    fn spanning(&mut self, cell: Id, tex: &str, table: Id) -> Result<()> {
        let all = self.st.tree.copy(table);
        let block = self.sub(tex)?;
        let zero = || Val::Number(0.);
        let set = [("height", zero()), ("depth", zero()), ("voffset", "-1height".into())];
        let block = self.make("mpadded", &[block], &set);
        let hide = |p: &mut Self, t: Id| {
            let pad = p.make("mpadded", &[t], &[("width", zero())]);
            p.make("mphantom", &[pad], &[])
        };
        let hidden = hide(self, all);
        self.st.tree.append(block, hidden);
        let first = self.st.tree.copy(table);
        self.st.tree.nodes[first].kids.truncate(1);
        self.st.tree.attr(first, "align", "baseline 1");
        let first = hide(self, first);
        let set = [("height", zero()), ("depth", zero()), ("voffset", "height".into())];
        let pad = self.make("mpadded", &[block, first], &set);
        self.st.tree.append(cell, pad);
        Ok(())
    }
    fn left_of(&mut self, table: Id, copy: Id, tex: &str) -> Result<()> {
        let t = &mut self.st.tree;
        before(t, table, "columnalign", "right ");
        before(t, table, "columnspacing", "0em ");
        let mut first = None;
        for row in t.kids(table).into_iter().rev() {
            let cell = t.node("mtd", &[]);
            t.nodes[cell].parent = Some(row);
            let at = usize::from(t.kind(row) == "mlabeledtr");
            t.nodes[row].kids.insert(at, Some(cell));
            first = Some(cell);
        }
        match first {
            Some(cell) => self.spanning(cell, tex, copy),
            None => Ok(()),
        }
    }
    fn right_of(&mut self, table: Id, copy: Id, tex: &str) -> Result<()> {
        let t = &mut self.st.tree;
        if t.nodes[table].kids.is_empty() {
            let row = t.node("mtr", &[]);
            t.append(table, row)
        }
        let width = |t: &Tree, r: Id| t.nodes[r].kids.len() - usize::from(t.kind(r) == "mlabeledtr");
        let rows = t.kids(table);
        let m = rows.iter().map(|r| width(t, *r)).max().unwrap_or(0);
        while t.nodes[rows[0]].kids.len() < m {
            let c = t.node("mtd", &[]);
            t.append(rows[0], c)
        }
        let cell = t.node("mtd", &[]);
        t.append(rows[0], cell);
        self.spanning(cell, tex, copy)?;
        let t = &mut self.st.tree;
        for (key, keep, last) in [("columnalign", m, " left"), ("columnspacing", m.saturating_sub(1), " 0em")] {
            let old = t.explicit(table, key).map(|v| v.to_string()).unwrap_or_default();
            let kept: Vec<_> = old.split(' ').take(keep).collect();
            t.attr(table, key, kept.join(" ") + last)
        }
        Ok(())
    }

    /// An arrow or an empty place of a commutative diagram.
    pub fn arrow_cell(&mut self) -> Result<()> {
        let Some(c) = self.peek().filter(|c| "><VA.|=".contains(*c)) else { return self.other('@') };
        self.i += 1;
        let ready = matches!(&self.top().kind, Kind::Array(a) if a.style == Style::Plain);
        if !ready || !self.top().nodes.is_empty() {
            self.diagram_cell()?
        }
        let a = self.table().ok_or_else(|| bad("arrow outside a diagram"))?;
        let between = a.table.len() % 2 == 1;
        let [wide, high] = a.arrow.clone();
        if (a.row.len() + usize::from(!between)) % 2 == 1 {
            self.diagram_cell()?
        }
        let on = || Val::Flag(true);
        let across = [("minsize", Val::from(wide.clone())), ("stretchy", on())];
        let zero = || Val::Number(0.);
        let down =
            [("minsize", high.into()), ("stretchy", on()), ("symmetric", on()), ("lspace", zero()), ("rspace", zero())];
        let n = match c {
            '.' => None,
            '|' => Some(self.token("mo", "∥", &down)),
            '=' => Some(self.token("mo", "=", &across)),
            _ => {
                let end = c.to_string();
                let (mut a, b) = (self.up_to(&end)?, self.up_to(&end)?);
                Some(if matches!(c, '>' | '<') {
                    let mo = self.token("mo", if c == '>' { "→" } else { "←" }, &across);
                    if a.is_empty() {
                        a = format!("\\kern {wide}")
                    }
                    let pad = [("width", "+.67em".into()), ("lspace", ".33em".into())];
                    let over = self.sub(a)?;
                    let over = self.make("mpadded", &[over], &pad);
                    self.st.tree.attr(over, "voffset", ".1em");
                    let n = self.st.tree.node("munderover", &[mo]);
                    self.st.tree.set_kid(n, 2, Some(over));
                    if !b.is_empty() {
                        let under = self.sub(b)?;
                        let under = self.make("mpadded", &[under], &pad);
                        self.st.tree.set_kid(n, 1, Some(under))
                    }
                    n
                } else {
                    let mo = self.token("mo", if c == 'V' { "↓" } else { "↑" }, &down);
                    if a.is_empty() && b.is_empty() {
                        mo
                    } else {
                        let row = self.st.tree.node("mrow", &[]);
                        self.st.tree.nodes[mo].class = Some(ORD);
                        for (side, text) in [("llap", a), ("", String::new()), ("rlap", b)] {
                            let part = if side.is_empty() {
                                mo
                            } else if text.is_empty() {
                                continue;
                            } else {
                                self.sub(format!("\\scriptstyle\\{side}{{{text}}}"))?
                            };
                            self.st.tree.append(row, part)
                        }
                        row
                    }
                })
            }
        };
        if let Some(n) = n {
            self.push_node(n)?
        }
        self.diagram_cell()
    }
    fn diagram_cell(&mut self) -> Result<()> {
        if self.table().is_none_or(|a| a.table.len() % 2 == 0 && a.row.is_empty()) {
            let n = self.make("mpadded", &[], &[("height", "8.5pt".into()), ("depth", "2pt".into())]);
            self.push_node(n)?
        }
        self.push(Elem::new(Kind::Entry))
    }
}
fn before(t: &mut Tree, id: Id, key: &'static str, text: &str) {
    let old = t.explicit(id, key).map(|v| v.to_string()).unwrap_or_default();
    t.attr(id, key, format!("{text}{old}"))
}
/// Text of an argument without the spaces around it.
pub(super) fn trimmed(s: &str) -> String {
    trim(s).to_owned()
}
