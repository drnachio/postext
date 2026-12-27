//! Commands of plain TeX and LaTeX, by the method the table names.
use super::{
    data::Entry,
    items::{Elem, Kind, Over},
    parser::{Env, Join, P, bad, substitute, word},
    tree::{Id, OP, REL, Val},
    units,
};
use crate::Result;

/// Height plus depth of the largest bracket of the font, over .85.
const LARGEST: f64 = 1.2 / 0.85;

/// A length in em the way the reference writes it.
pub(super) fn em(n: f64) -> String {
    if n.abs() < 0.001 { "0".into() } else { units::em(n) }
}
/// Attributes written after a symbol, key=value.
fn attrs(e: &Entry, from: usize) -> Vec<(&'static str, Val)> {
    let pairs = e.args().skip(from).flatten().filter_map(|a| a.split_once('='));
    pairs
        .map(|(k, v)| {
            let value = match v {
                "true" => true.into(),
                "false" => false.into(),
                _ => v.parse::<f64>().map_or_else(|_| v.into(), Val::from),
            };
            (k, value)
        })
        .collect()
}
pub(super) fn number(n: i8) -> Val {
    f64::from(n).into()
}

impl P<'_> {
    pub fn call(&mut self, e: Entry, name: &str) -> Result<()> {
        match e.func {
            "mi" | "mo" | "m7" | "md" | "mn" | "mu" => return self.symbol(e),
            "Accent" => return self.accent(e.text(0), e.on(1)),
            "MathFont" => {
                let arg = self.argument()?;
                let font = Some(e.text(0));
                let env = Env { font, join: Some(Join::Letters), no_auto: true, ..self.env().clone() };
                let id = self.with(arg, env)?;
                self.atom(id, None)?
            }
            "SetFont" => self.env_mut().font = Some(e.text(0)),
            "SetStyle" => {
                let level = e.number(2);
                self.style(vec![("displaystyle", e.on(1).into()), ("scriptlevel", level.into())])?
            }
            "SetSize" => self.style(vec![("mathsize", em(e.number(0)).into())])?,
            "Spacer" => {
                let gap = self.make("mspace", &[], &[("width", em(e.number(0)).into())]);
                let n = self.make("mstyle", &[gap], &[("scriptlevel", 0_f64.into())]);
                self.push_node(n)?
            }
            "LeftRight" => {
                let d = self.delimiter(false)?;
                let color = self.env().color.clone();
                self.push(Elem::new(match name {
                    "left" => Kind::Left(d),
                    "middle" => Kind::Middle(d, color),
                    _ => Kind::Right(d, color),
                }))?
            }
            "NamedFn" => return self.named(e.arg(0).unwrap_or(name)),
            "NamedOp" => {
                let text = e.arg(0).unwrap_or(name).replace("&thinsp;", "\u{2006}");
                let on = || Val::Flag(true);
                let set = [
                    ("movablelimits", on()),
                    ("movesupsub", on()),
                    ("form", "prefix".into()),
                    ("texClass", number(OP)),
                ];
                let n = self.token("mo", text, &set);
                self.push_node(n)?
            }
            "Limits" => self.limits(e.on(0))?,
            "Over" => {
                let mut over = Over::default();
                let (open, close) = (e.arg(0), e.arg(1));
                let paired = open.or(close).is_some();
                if paired {
                    (over.open, over.close) = (open.map(str::to_owned), close.map(str::to_owned));
                } else if name.ends_with("withdelims") {
                    over.open = Some(self.delimiter(false)?);
                    over.close = Some(self.delimiter(false)?);
                }
                if name.starts_with("above") {
                    over.thickness = Some(self.dimension()?.into())
                } else if name.starts_with("atop") || paired {
                    over.thickness = Some(0_f64.into())
                }
                self.push(Elem::new(Kind::Over(Box::new(over))))?
            }
            "Frac" => {
                let (a, b) = (self.parse_argument()?, self.parse_argument()?);
                let n = self.make("mfrac", &[a, b], &[]);
                self.push_node(n)?
            }
            "Sqrt" => self.root_of()?,
            "Root" => {
                let index = self.up_to("\\of")?;
                let body = self.parse_argument()?;
                self.rooted(body, index)?
            }
            "MoveRoot" => self.move_root(name)?,
            "UnderOver" => {
                let mark = character(e.text(0))?;
                let mo = self.token("mo", mark, &[("stretchy", true.into()), ("accent", true.into())]);
                let base = self.parse_argument()?;
                let n = self.under_over(base, mo, name.starts_with('o'), e.on(1));
                self.push_node(n)?
            }
            "Overset" | "Underset" | "Overunderset" => self.set_over(e.func)?,
            "TeXAtom" => self.classed(e.number(0) as i8)?,
            "MmlToken" => self.mml_token()?,
            "Strut" => {
                let row = self.make("mrow", &[], &[]);
                let set = [("height", "8.6pt".into()), ("depth", "3pt".into()), ("width", 0_f64.into())];
                let n = self.make("mpadded", &[row], &set);
                self.push_node(n)?
            }
            "Phantom" => {
                let body = self.parse_argument()?;
                let mut n = self.make("mphantom", &[body], &[]);
                let (v, h) = (e.on(0), e.on(1));
                if v || h {
                    n = self.make("mpadded", &[n], &[]);
                    let zero = [(h, "height"), (h, "depth"), (v, "width")];
                    for (_, k) in zero.into_iter().filter(|z| z.0) {
                        self.st.tree.attr(n, k, 0.)
                    }
                }
                self.atom(n, None)?
            }
            "Smash" => {
                let which = self.brackets()?.unwrap_or_default();
                let body = self.parse_argument()?;
                let n = self.make("mpadded", &[body], &[]);
                for (k, other) in [("height", "b"), ("depth", "t")] {
                    if which.trim() != other {
                        self.st.tree.attr(n, k, 0.)
                    }
                }
                self.atom(n, None)?
            }
            "Lap" => {
                let body = self.parse_argument()?;
                let n = self.make("mpadded", &[body], &[("width", 0_f64.into())]);
                if name == "llap" {
                    self.st.tree.attr(n, "lspace", "-1width")
                }
                self.atom(n, None)?
            }
            "RaiseLower" => {
                let d = self.dimension()?;
                let (size, minus) = d.strip_prefix('-').map_or((d.as_str(), false), |s| (s, true));
                let up = (name == "raise") != minus;
                let (a, b) = if up { ('+', '-') } else { ('-', '+') };
                self.push(Elem::new(Kind::Raise(format!("{a}{size}"), format!("{b}{size}"))))?
            }
            "MoveLeftRight" => {
                let d = self.dimension()?;
                let back = d.strip_prefix('-').map_or_else(|| format!("-{d}"), str::to_owned);
                let (a, b) = if name == "moveleft" { (back, d) } else { (d, back) };
                let gap = |p: &mut Self, w: String| p.make("mspace", &[], &[("width", w.into())]);
                let (a, b) = (gap(self, a), gap(self, b));
                self.push(Elem::new(Kind::Shift(a, b)))?
            }
            "Hskip" => {
                let w = self.dimension()?;
                let n = self.make("mspace", &[], &[("width", w.into())]);
                self.push_node(n)?
            }
            "Nonscript" => self.push(Elem::new(Kind::Nonscript))?,
            "Rule" | "rule" => self.rule(e.func == "rule", e.arg(0) == Some("blank"))?,
            "MakeBig" => {
                // Cut after three decimals, but only when there are more.
                let mut size = (e.number(1) * LARGEST).to_string();
                size.truncate(size.find('.').map_or(size.len(), |p| p + 4));
                let d = self.delimiter(true)?;
                let on = || Val::Flag(true);
                let size = Val::from(format!("{size}em"));
                let set = [
                    ("minsize", size.clone()),
                    ("maxsize", size),
                    ("fence", on()),
                    ("stretchy", on()),
                    ("symmetric", on()),
                ];
                let n = self.token("mo", d, &set);
                self.atom(n, Some(e.number(0) as i8))?
            }
            "BuildRel" => {
                let top = self.up_to("\\over")?;
                let top = self.sub(top)?;
                let base = self.parse_argument()?;
                let n = self.stacked(base, None, Some(top));
                self.atom(n, Some(REL))?
            }
            "HBox" => {
                let arg = self.argument()?;
                let level = e.arg(0).filter(|s| !s.is_empty()).map(|_| e.number(0));
                let n = self.internal(&arg, level, e.arg(1))?;
                self.push_node(n)?
            }
            "FBox" => {
                let arg = self.argument()?;
                let body = self.internal(&arg, None, None)?;
                let n = self.make("menclose", &[body], &[("notation", "box".into())]);
                self.push_node(n)?
            }
            "FrameBox" => {
                let width = self.brackets()?.filter(|s| !s.is_empty());
                let place = self.brackets()?;
                let arg = self.argument()?;
                let mut body = self.internal(&arg, None, None)?;
                if let Some(w) = width {
                    let side = match place.as_deref() {
                        Some("l") => "left",
                        Some("r") => "right",
                        _ => "center",
                    };
                    body = self.make("mpadded", &[body], &[("width", w.into()), ("data-align", side.into())])
                }
                let n = self.make("menclose", &[body], &[("notation", "box".into())]);
                self.atom(n, Some(super::tree::ORD))?
            }
            "Not" => self.push(Elem::new(Kind::Not))?,
            "Dots" => {
                let still = [("stretchy", false.into())];
                let (low, mid) = (self.token("mo", "…", &still), self.token("mo", "⋯", &still));
                self.push(Elem::new(Kind::Dots(low, mid)))?
            }
            "Matrix" => self.matrix(e)?,
            "Cr" => self.push(Elem::new(Kind::Row(false)))?,
            "CrLaTeX" => self.row_break(e.on(0))?,
            "HLine" => self.line(e.arg(0))?,
            "HFill" => self.fill()?,
            "BeginEnd" => self.begin_end(name == "end")?,
            "HandleNoTag" => self.st.tags.silence(),
            "HandleLabel" => self.set_label()?,
            "HandleRef" => self.reference(e.on(0))?,
            "HandleTag" => self.set_tag()?,
            "Macro" => self.rewrite(e.text(0), e.number(1) as usize, e.arg(2))?,
            "MathChoice" => {
                let mut all = vec![];
                for _ in 0..4 {
                    all.push(self.parse_argument()?)
                }
                let n = self.make("MathChoice", &all, &[]);
                self.push_node(n)?
            }
            "Tilde" => {
                let n = self.token("mtext", "\u{a0}", &[]);
                self.push_node(n)?
            }
            "Bar" => self.bar(false)?,
            _ => return self.packages(e, name),
        }
        Ok(())
    }

    fn symbol(&mut self, e: Entry) -> Result<()> {
        let text = e.text(0);
        let set = attrs(&e, 1);
        let bare = set.is_empty();
        let (kind, still) = match e.func {
            "mo" => ("mo", true),
            "md" => ("mo", false),
            _ => ("mi", false),
        };
        let id = self.token(kind, text, &[]);
        if e.func == "md" {
            self.st.tree.attr(id, "fence", false);
            self.st.tree.attr(id, "stretchy", false);
        }
        for (k, v) in set {
            self.st.tree.assign(id, k, v)
        }
        let t = &mut self.st.tree;
        match e.func {
            "mo" => {
                t.attr(id, "stretchy", !still);
                t.nodes[id].mark.stretch = true;
            }
            "mi" if bare => t.attr(id, "mathvariant", "italic"),
            "m7" => {
                let font = self.font();
                if bare || font.is_some() {
                    self.st.tree.attr(id, "mathvariant", font.unwrap_or_else(|| "normal".into()))
                }
            }
            "mn" => t.attr(id, "mathvariant", "normal"),
            "mu" => {
                t.attr(id, "mathvariant", "normal");
                t.attr(id, "class", "MathML-Unit");
            }
            _ => {}
        }
        self.push_node(id)
    }
    fn style(&mut self, set: Vec<(&'static str, Val)>) -> Result<()> {
        self.push(Elem::new(Kind::Style(set)))
    }
    /// Push a group with a class of its own.
    pub fn atom(&mut self, body: Id, class: Option<i8>) -> Result<()> {
        let n = self.st.tree.node("TeXAtom", &[body]);
        if let Some(c) = class {
            self.st.tree.class(n, c)
        }
        self.push_node(n)
    }
    /// A base with something under it and over it. Rows inside keep their
    /// place, they are not opened.
    pub fn stacked(&mut self, base: Id, under: Option<Id>, over: Option<Id>) -> Id {
        let t = &mut self.st.tree;
        let n = t.node("munderover", &[]);
        t.set_kid(n, 0, Some(base));
        t.set_kid(n, 1, under);
        t.set_kid(n, 2, over);
        n
    }
    pub fn accent(&mut self, code: &str, stretchy: bool) -> Result<()> {
        let mark = character(code)?;
        let base = self.parse_argument()?;
        let mo = self.token("mo", mark, &[]);
        if let Some(f) = self.font() {
            self.st.tree.attr(mo, "mathvariant", f)
        }
        self.st.tree.attr(mo, "accent", true);
        self.st.tree.nodes[mo].mark.accent = true;
        self.st.tree.attr(mo, "stretchy", stretchy);
        let core = self.st.tree.core(base).unwrap_or(base);
        if self.st.tree.kind(core) == "mo" || self.st.tree.nodes[core].mark.movable == Some(true) {
            self.st.tree.movable(core, false)
        }
        let n = self.stacked(base, None, Some(mo));
        self.atom(n, None)
    }
    /// A base with limits keeps them, once something goes above or below.
    pub fn fix_limits(&mut self, base: Id) {
        let t = &mut self.st.tree;
        let known = t.operator(base).is_some_and(|o| o.1 & super::classes::MOVABLE != 0);
        if known || t.nodes[base].mark.movable == Some(true) {
            t.movable(base, false)
        }
    }
    pub fn under_over(&mut self, mut base: Id, script: Id, over: bool, stack: bool) -> Id {
        self.fix_limits(base);
        let t = &mut self.st.tree;
        if t.is(base, "munderover")
            && let Some(core) = t.core(base)
        {
            t.attr(core, "lspace", 0.);
            t.attr(core, "rspace", 0.);
            let mo = t.node("mo", &[]);
            t.attr(mo, "rspace", 0.);
            base = t.node("mrow", &[mo, base]);
        }
        let mut n = t.node("munderover", &[base]);
        t.set_kid(n, if over { 2 } else { 1 }, Some(script));
        if stack {
            n = t.node("TeXAtom", &[n]);
            t.class(n, OP);
            t.nodes[n].mark.moves = Some(true);
        }
        t.nodes[n].mark.scripts_ok = true;
        n
    }
    fn set_over(&mut self, func: &str) -> Result<()> {
        let over = if func != "Underset" { Some(self.parse_argument()?) } else { None };
        let under = if func != "Overset" { Some(self.parse_argument()?) } else { None };
        let base = self.parse_argument()?;
        self.fix_limits(base);
        for mark in [over, under].into_iter().flatten() {
            if self.st.tree.kind(mark) == "mo" {
                self.st.tree.attr(mark, "accent", false)
            }
        }
        let no = || Val::Flag(false);
        let n = match (over, under) {
            (Some(o), None) => self.make("mover", &[base, o], &[]),
            (None, Some(u)) => self.make("munder", &[base, u], &[("accentunder", no())]),
            (o, u) => {
                let all = [base, u.unwrap_or(base), o.unwrap_or(base)];
                self.make("munderover", &all, &[("accent", no()), ("accentunder", no())])
            }
        };
        self.push_node(n)
    }
    fn limits(&mut self, on: bool) -> Result<()> {
        let none = || bad("limits without an operator");
        let mut op = *self.top().nodes.last().ok_or_else(none)?;
        let t = &mut self.st.tree;
        let core = t.core_or_self(op);
        if t.class_of(core) != Some(OP) && t.nodes[op].mark.moves.is_none() {
            return Err(none());
        }
        let (over, sub) = (t.is(op, "munderover"), t.is(op, "msubsup"));
        if over && !on || sub && on {
            let n = t.node(if on { "munderover" } else { "msubsup" }, &[]);
            for (i, k) in t.nodes[op].kids.clone().into_iter().enumerate() {
                // A script alone stays in its place.
                let at = if i == 1 && matches!(t.kind(op), "msup" | "mover") { 2 } else { i };
                t.set_kid(n, at, k)
            }
            op = n;
            if let Some(last) = self.top().nodes.last_mut() {
                *last = n
            }
        }
        let t = &mut self.st.tree;
        t.nodes[op].mark.moves = Some(on);
        let core = t.core_or_self(op);
        t.movable(core, false);
        if t.explicit(op, "movablelimits").is_some_and(Val::on) || t.nodes[op].mark.movable == Some(true) {
            t.movable(op, false)
        }
        Ok(())
    }
    fn root_of(&mut self) -> Result<()> {
        let index = self.brackets()?.filter(|s| !s.is_empty());
        let mut arg = self.argument()?;
        if arg == "\\frac" {
            let (a, b) = (self.argument()?, self.argument()?);
            arg = format!("\\frac{{{a}}}{{{b}}}");
        }
        let body = self.sub(arg)?;
        match index {
            Some(n) => self.rooted(body, n),
            None => {
                let n = self.make("msqrt", &[body], &[]);
                self.push_node(n)
            }
        }
    }
    fn rooted(&mut self, body: Id, index: String) -> Result<()> {
        let (mut index, moved) = self.index(index)?;
        let mut set: Vec<(&'static str, Val)> = vec![];
        if let Some(w) = moved.left_root {
            set.push(("width", w.into()))
        }
        if let Some(h) = moved.up_root {
            set.push(("voffset", h.clone().into()));
            set.push(("height", h.into()));
        }
        if !set.is_empty() {
            index = self.make("mpadded", &[index], &set)
        }
        let n = self.make("mroot", &[body, index], &[]);
        self.push_node(n)
    }
    fn move_root(&mut self, name: &str) -> Result<()> {
        if !self.env().root {
            return Err(bad("root shift outside a root"));
        }
        let arg = self.argument()?;
        let digits = arg.find(|c: char| c.is_ascii_digit()).ok_or_else(|| bad("root shift without a number"))?;
        let minus = arg.trim_start().starts_with('-');
        let end = arg[digits..].bytes().take_while(u8::is_ascii_digit).count();
        let n: f64 = arg[digits..digits + end].parse().unwrap_or(0.);
        let v = format!("{}{}em", if minus { '-' } else { '+' }, n / 15.);
        let slot = if name == "uproot" { &mut self.global.up_root } else { &mut self.global.left_root };
        if slot.replace(v).is_some() { Err(bad("two shifts of a root")) } else { Ok(()) }
    }
    fn classed(&mut self, class: i8) -> Result<()> {
        if class != OP {
            let body = self.parse_argument()?;
            return self.atom(body, Some(class));
        }
        let arg = self.argument()?;
        let on = || Val::Flag(true);
        let set = [("texClass", number(OP)), ("movesupsub", on()), ("movablelimits", on())];
        let plain = arg.trim_start().strip_prefix("\\rm").filter(|r| {
            let t = r.trim_start();
            t.len() < r.len() && !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b' ')
        });
        let n = match plain {
            Some(text) => {
                let n = self.token("mi", text.trim_start(), &set);
                self.st.tree.attr(n, "mathvariant", "normal");
                n
            }
            None => {
                let body = self.sub(arg.as_str())?;
                self.make("TeXAtom", &[body], &set)
            }
        };
        self.function(n)
    }
    fn rule(&mut self, raised: bool, blank: bool) -> Result<()> {
        let up = if raised { self.brackets()?.filter(|s| !s.is_empty()) } else { None };
        let (w, h) = (self.dimension()?, self.dimension()?);
        let mut set = vec![("width", Val::from(w)), ("height", h.into())];
        if !raised {
            set.push(("depth", self.dimension()?.into()))
        }
        if !blank {
            let color = self.env().color.clone().filter(|c| !c.is_empty()).unwrap_or_else(|| "black".into());
            set.push(("mathbackground", color.into()))
        }
        let mut n = self.make("mspace", &[], &set);
        if let Some(v) = up {
            n = self.make("mpadded", &[n], &[("voffset", v.clone().into())]);
            let t = &mut self.st.tree;
            if let Some(down) = v.strip_prefix('-') {
                t.attr(n, "depth", format!("+{down}"));
                t.attr(n, "height", v);
                // The height comes first.
                t.nodes[n].attrs.swap(1, 2);
            } else {
                t.attr(n, "height", format!("+{v}"))
            }
        }
        self.push_node(n)
    }
    /// A definition with its arguments, in place of the command.
    pub fn rewrite(&mut self, body: &str, count: usize, default: Option<&str>) -> Result<()> {
        if count == 0 {
            return self.expand(body);
        }
        let mut args = vec![];
        if let Some(d) = default {
            args.push(self.brackets()?.unwrap_or_else(|| d.to_owned()))
        }
        while args.len() < count {
            args.push(self.argument()?)
        }
        let text = substitute(&args, body)?;
        self.expand(&text)
    }
    fn mml_token(&mut self) -> Result<()> {
        let kind = self.argument()?;
        let given = self.brackets()?.unwrap_or_default();
        let text = self.argument()?;
        let kinds = ["mi", "mo", "mn", "mtext", "ms", "mspace"];
        let kind = kinds.into_iter().find(|k| *k == kind).ok_or_else(|| bad("element that is not a token"))?;
        let n = self.st.tree.token(kind, text);
        let mut rest = given.trim_start();
        while !rest.is_empty() {
            let none = || bad("element attribute");
            let name = &rest[..word(rest)];
            let value = rest[name.len()..].trim_start().strip_prefix('=').ok_or_else(none)?.trim_start();
            let (value, tail) = match value.chars().next() {
                Some(q @ ('\'' | '"')) if value[1..].contains(q) => value[1..].split_once(q).ok_or_else(none)?,
                _ => value.split_at(value.find([' ', ',']).unwrap_or(value.len())),
            };
            let key = super::keys::token(name).ok_or_else(none)?;
            if !value.is_empty() {
                let v = match value.to_ascii_lowercase().as_str() {
                    "true" => Val::Flag(true),
                    "false" => false.into(),
                    _ => value.to_owned().into(),
                };
                self.st.tree.assign(n, key, v);
                self.st.tree.nodes[n].mark.keep = true;
            }
            rest = tail.trim_start();
            rest = rest.strip_prefix(',').unwrap_or(rest).trim_start();
        }
        self.push_node(n)
    }
}
/// The character of a hexadecimal code.
pub(super) fn character(code: &str) -> Result<char> {
    u32::from_str_radix(code, 16).ok().and_then(char::from_u32).ok_or(bad("character code"))
}
