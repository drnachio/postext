//! Commands of the AMS packages and of the smaller extensions.
use super::{
    commands::character,
    data::Entry,
    items::{Bars, Elem, Kind},
    keys,
    parser::{Env, Join, P, bad, substitute, trim, word},
    tables::Style,
    tree::{Id, OP, REL, Val},
    units,
};
use crate::Result;

type Attrs = Vec<(&'static str, Val)>;

impl P<'_> {
    pub fn packages(&mut self, e: Entry, name: &str) -> Result<()> {
        match e.func {
            "Genfrac" => self.genfrac(e)?,
            "CFrac" => {
                let side = self.brackets()?.unwrap_or_default();
                let side = match side.trim() {
                    "" => None,
                    "l" => Some("left"),
                    "r" => Some("right"),
                    _ => return Err(bad("alignment of a fraction")),
                };
                let (a, b) = (self.argument()?, self.argument()?);
                let a = self.sub(format!("\\strut\\textstyle{{{a}}}"))?;
                let b = self.sub(format!("\\strut\\textstyle{{{b}}}"))?;
                let n = self.make("mfrac", &[a, b], &[]);
                if let Some(s) = side {
                    self.st.tree.attr(n, "numalign", s);
                    self.st.tree.attr(n, "denomalign", s);
                }
                self.push_node(n)?
            }
            "xArrow" => self.arrow(e.number(0) as u32, e.number(1), e.number(2))?,
            "MultiIntegral" => {
                let mut text = e.text(0).to_owned();
                if self.next() == Some('\\') && self.rest()[1..].starts_with("limits") && word(&self.rest()[1..]) == 6 {
                    let (back, thin) = if name == "idotsint" { (2, 2) } else { (3, 3) };
                    text = format!("{}\\mathop{{{}{text}}}", "\\!".repeat(back), "\\,".repeat(thin));
                }
                self.expand(&(text + " "))?
            }
            "HandleDeclareOp" => {
                let star = if self.star() { "*" } else { "" };
                let cs = super::environments::trimmed(&self.argument()?);
                let op = self.argument()?;
                let body = format!("\\operatorname{star}{{{op}}}");
                self.define(cs.trim_start_matches('\\'), super::parser::User::Macro(body, 0, None))
            }
            "HandleOperatorName" => self.operator_name()?,
            "SideSet" => self.side_set()?,
            "HandleShove" => self.shove(e.text(0) == "left")?,
            "Toggle" => {
                let mut all = vec![];
                loop {
                    let arg = self.argument()?;
                    if arg == "\\endtoggle" {
                        break;
                    }
                    all.push(self.sub(arg)?)
                }
                let n = self.make("maction", &all, &[("actiontype", "toggle".into())]);
                self.push_node(n)?
            }
            "Mathtip" => {
                let (a, b) = (self.parse_argument()?, self.parse_argument()?);
                let n = self.make("maction", &[a, b], &[("actiontype", "tooltip".into())]);
                self.push_node(n)?
            }
            "BBox" => self.bbox()?,
            "Boldsymbol" => {
                let old = std::mem::replace(&mut self.env_mut().bold, true);
                let n = self.parse_argument()?;
                self.env_mut().bold = old;
                self.push_node(n)?
            }
            "Braket" => {
                let next = self.next().ok_or_else(|| bad("missing argument"))?;
                let single = next != '{';
                if !single {
                    self.i += 1
                }
                let most = if e.arg(3) == Some("1") { 1 } else { usize::MAX };
                let (open, close, stretchy) = (e.text(0), e.text(1), e.on(2));
                self.push(Elem::new(Kind::Braket(Bars { most, count: 0, open, close, stretchy, single })))?
            }
            "Cancel" | "Enclose" => {
                let own = (e.func == "Enclose").then(|| self.argument()).transpose()?.map(|s| s.replace(',', " "));
                let mut set = self.enclosing()?;
                let body = self.parse_argument()?;
                set.push(("notation", own.map_or_else(|| e.text(0).into(), Val::from)));
                let n = self.make("menclose", &[body], &set);
                self.push_node(n)?
            }
            "CancelTo" => {
                let mut set = self.enclosing()?;
                let value = self.parse_argument()?;
                let body = self.parse_argument()?;
                set.push(("notation", "updiagonalstrike updiagonalarrow northeastarrow".into()));
                let pad = [("depth", "-.1em".into()), ("height", "+.1em".into()), ("voffset", ".1em".into())];
                let value = self.make("mpadded", &[value], &pad);
                let body = self.make("menclose", &[body], &set);
                let n = self.make("msup", &[body, value], &[]);
                self.push_node(n)?
            }
            "CenterOver" => {
                let arg = format!("{{{}}}", self.argument()?);
                let over = self.parse_argument()?;
                let base = self.sub(arg.as_str())?;
                let shown = self.sub(arg)?;
                let half = || [("width", Val::Number(0.)), ("lspace", "-.5width".into())];
                let over = self.make("mpadded", &[over], &half());
                let hidden = self.make("mphantom", &[base], &[]);
                let pad = self.make("mpadded", &[over, hidden], &half());
                let n = self.st.tree.node("TeXAtom", &[shown, pad]);
                self.st.centers.push(base);
                self.push_node(n)?
            }
            "Color" => {
                let color = self.color()?;
                self.env_mut().color = Some(color.clone());
                if self.text.is_some() {
                    self.save_text();
                    self.env_mut().ink = Some(color);
                    return Ok(());
                }
                self.push(Elem::new(Kind::Style(vec![("mathcolor", color.into())])))?
            }
            "TextColor" => {
                let color = self.color()?;
                let old = self.env_mut().color.replace(color.clone());
                let body = self.parse_argument()?;
                self.env_mut().color = old;
                let n = self.make("mstyle", &[body], &[("mathcolor", color.into())]);
                self.push_node(n)?
            }
            "DefineColor" => {
                let (name, model, def) = (self.argument()?, self.argument()?, self.argument()?);
                let color = super::color::value(&model, &def)?;
                self.st.colors.insert(name, color);
            }
            "ColorBox" | "FColorBox" => {
                let frame = if e.func == "FColorBox" { Some(self.argument()?) } else { None };
                let back = self.argument()?;
                let arg = self.argument()?;
                let body = self.internal(&arg, None, None)?;
                let mut set: Attrs = vec![("mathbackground", self.named_color(&back).into())];
                if let Some(f) = frame {
                    set.push(("style", format!("border: 2px solid {}", self.named_color(&f)).into()))
                }
                set.extend([
                    ("width", "+10px".into()),
                    ("height", "+5px".into()),
                    ("depth", "+5px".into()),
                    ("lspace", "5px".into()),
                ]);
                let n = self.make("mpadded", &[body], &set);
                self.push_node(n)?
            }
            "TableColor" => {
                let color = self.color()?;
                let kind = e.text(0);
                let started = !self.top().nodes.is_empty();
                let a = self.table().filter(|a| a.style == Style::Plain);
                let a = a.ok_or_else(|| bad("cell colour outside a table"))?;
                match kind {
                    "col" => {
                        if !a.table.is_empty() {
                            return Err(bad("column colour below the first row"));
                        }
                        let n = a.row.len();
                        a.columns.resize(a.columns.len().max(n + 1), String::new());
                        a.columns[n] = color;
                        if self.brackets()?.is_some_and(|s| !s.is_empty()) {
                            self.brackets()?;
                        }
                    }
                    "row" if started || !a.row.is_empty() => return Err(bad("row colour inside a row")),
                    "row" => a.color[1] = color,
                    _ => a.color[0] = color,
                }
            }
            "Href" | "Class" | "Style" | "Id" => {
                let value = self.argument()?;
                let mut n = self.parse_argument()?;
                if self.st.tree.inferred(n) {
                    n = match self.st.tree.kids(n).as_slice() {
                        [one] => *one,
                        all => self.st.tree.node("mrow", all),
                    }
                }
                let (key, join) = match e.func {
                    "Href" => ("href", None),
                    "Class" => ("class", Some(" ")),
                    "Style" => ("style", Some(if value.ends_with(';') { " " } else { "; " })),
                    _ => ("id", None),
                };
                let old = self.st.tree.explicit(n, key).map(|v| v.to_string());
                let value = match (join, old) {
                    (Some(" "), Some(old)) => format!("{old} {value}"),
                    (Some(_), Some(old)) => format!("{old} {value};"),
                    _ => value,
                };
                self.st.tree.attr(n, key, value);
                self.push_node(n)?
            }
            "Verb" => {
                let quote = self.next().ok_or_else(|| bad("missing argument"))?;
                self.i += quote.len_utf8();
                let end = self.rest().find(quote).ok_or_else(|| bad("missing end of verbatim text"))?;
                let text = self.rest()[..end].replace(' ', "\u{a0}");
                self.i += end + quote.len_utf8();
                let n = self.token("mtext", text, &[("mathvariant", "monospace".into())]);
                self.push_node(n)?
            }
            "Unicode" => self.unicode()?,
            "textInsert" => {
                let face = e.arg(1).map(|f| ("mathvariant", Val::from(f.to_owned())));
                let n = self.token("mtext", e.text(0), face.as_slice());
                self.push_node(n)?
            }
            "minCDarrowwidth" => self.env_mut().arrow_width = Some(self.dimension()?),
            "minCDarrowheight" => self.env_mut().arrow_height = Some(self.dimension()?),
            "EmpheqMO" => {
                let n = self.token("mo", e.text(0), &[]);
                self.push_node(n)?
            }
            "EmpheqDelim" => {
                let d = self.delimiter(false)?;
                let n = self.token("mo", d, &[("stretchy", true.into()), ("symmetric", true.into())]);
                self.push_node(n)?
            }
            "Machine" => {
                let arg = self.argument()?;
                let tex = super::chem::to_tex(&arg, e.text(0) == "pu")?;
                self.expand(&tex)?
            }
            f if f.starts_with("Buss") => return self.proof_command(e, name),
            _ => return self.mathtools(e, name),
        }
        Ok(())
    }

    fn genfrac(&mut self, e: Entry) -> Result<()> {
        let side = |p: &mut Self, i: usize| match e.arg(i) {
            Some(s) => Ok(Some(s.to_owned())),
            None => p.delimiter_argument(),
        };
        let (left, right) = (side(self, 0)?, side(self, 1)?);
        let thick = e.arg(2).map_or_else(|| self.argument(), |s| Ok(s.to_owned()))?;
        let style = match e.arg(3) {
            Some(s) => s.to_owned(),
            None => trim(&self.argument()?).to_owned(),
        };
        let (a, b) = (self.parse_argument()?, self.parse_argument()?);
        let mut n = self.make("mfrac", &[a, b], &[]);
        if !thick.is_empty() {
            self.st.tree.attr(n, "linethickness", thick)
        }
        let full = |s: &Option<String>| s.as_ref().is_some_and(|s| !s.is_empty());
        if full(&left) || full(&right) {
            self.st.tree.nodes[n].mark.delimited = true;
            n = self.fixed_fence(left.as_deref(), n, right.as_deref())?
        }
        if !style.is_empty() {
            let digits = style.bytes().take_while(u8::is_ascii_digit).count();
            let level: f64 = style[..digits].parse().ok().filter(|n| *n < 4.).ok_or_else(|| bad("fraction style"))?;
            let set = [("displaystyle", (level == 0.).into()), ("scriptlevel", (level - 1.).max(0.).into())];
            n = self.make("mstyle", &[n], &set)
        }
        self.push_node(n)
    }
    pub fn arrow(&mut self, code: u32, l: f64, r: f64) -> Result<()> {
        let under = self.brackets()?.filter(|s| !s.is_empty());
        let label = self.parse_argument()?;
        let mark = character(&format!("{code:x}"))?;
        let mo = self.token("mo", mark, &[("stretchy", true.into()), ("texClass", f64::from(REL).into())]);
        let mo = self.make("mstyle", &[mo], &[("scriptlevel", 0_f64.into())]);
        let n = self.st.tree.node("munderover", &[mo]);
        let part =
            |p: &mut Self, body: Id, strut: (&'static str, &'static str), shift: [(&'static str, &'static str); 2]| {
                let strut = p.make("mspace", &[], &[(strut.0, strut.1.into())]);
                let pad = [
                    ("width", format!("+{}", units::em((l + r) / 18.)).into()),
                    ("lspace", units::em(l / 18.).into()),
                    (shift[0].0, shift[0].1.into()),
                    (shift[1].0, shift[1].1.into()),
                ];
                p.make("mpadded", &[body, strut], &pad)
            };
        let over = part(self, label, ("depth", ".25em"), [("voffset", "-.2em"), ("height", "-.2em")]);
        self.st.tree.set_kid(n, 2, Some(over));
        if let Some(s) = under {
            let body = self.sub(s)?;
            let under = part(self, body, ("height", ".75em"), [("voffset", ".15em"), ("depth", "-.15em")]);
            self.st.tree.set_kid(n, 1, Some(under));
        }
        self.st.tree.nodes[n].mark.scripts_ok = true;
        self.push_node(n)
    }
    fn operator_name(&mut self) -> Result<()> {
        let star = self.star();
        let op = trim(&self.argument()?).to_owned();
        let env = Env { font: Some("normal"), join: Some(Join::Operator), letters: true, ..self.env().clone() };
        let mut n = self.with(op, env)?;
        if self.st.tree.kind(n) != "mi" {
            n = self.st.tree.node("TeXAtom", &[n])
        }
        let t = &mut self.st.tree;
        t.nodes[n].mark.moves = Some(star);
        t.movable(n, true);
        t.class(n, OP);
        if !star && self.next() == Some('\\') && self.rest()[1..].starts_with("limits") && word(&self.rest()[1..]) == 6
        {
            self.i += 7
        }
        self.push_node(n)
    }
    // Scripts of an empty base, and what follows them.
    fn split_side(&mut self, id: Id) -> (Option<Id>, Option<Id>) {
        let t = &mut self.st.tree;
        let bare = |n: Id| t.kid(n, 0).is_some_and(|b| t.kind(b) == "mi" && t.nodes[b].text.is_empty());
        if t.inferred(id) && t.nodes[id].kids.is_empty() {
            return (None, None);
        }
        if t.is(id, "msubsup") && bare(id) {
            return (Some(id), None);
        }
        match t.kid(id, 0) {
            Some(first) if t.inferred(id) && bare(first) => {
                t.nodes[id].kids.remove(0);
                (Some(first), Some(id))
            }
            _ => (None, Some(id)),
        }
    }
    fn side_set(&mut self) -> Result<()> {
        let left = self.parse_argument()?;
        let (before, first) = self.split_side(left);
        let right = self.parse_argument()?;
        let (after, last) = self.split_side(right);
        let base = self.parse_argument()?;
        let mut all = base;
        if let Some(pre) = before {
            if first.is_some() {
                let copy = self.st.tree.copy(base);
                let pad = self.make("mpadded", &[copy], &[("width", 0_f64.into())]);
                let hidden = self.st.tree.node("mphantom", &[pad]);
                self.st.tree.set_kid(pre, 0, Some(hidden));
            } else {
                all = self.st.tree.node("mmultiscripts", &[base]);
                let pair = |p: &mut Self, from: Id| {
                    for i in 1..=2 {
                        let k = p.st.tree.kid(from, i);
                        let k = k.unwrap_or_else(|| p.st.tree.node("none", &[]));
                        p.st.tree.append(all, k)
                    }
                };
                if let Some(post) = after {
                    pair(self, post)
                }
                let mark = self.st.tree.node("mprescripts", &[]);
                self.st.tree.append(all, mark);
                pair(self, pre);
                self.st.tree.nodes[all].mark.left = true;
            }
        }
        if let Some(post) = after
            && all == base
        {
            self.st.tree.set_kid(post, 0, Some(base));
            all = post
        }
        let on = || Val::Flag(true);
        let set = [("texClass", f64::from(OP).into()), ("movesupsub", on()), ("movablelimits", on())];
        let row = self.make("TeXAtom", &[], &set);
        let head = first.and(before);
        for n in [head, first, Some(all), last].into_iter().flatten() {
            self.st.tree.append(row, n)
        }
        self.push_node(row)
    }
    fn shove(&mut self, left: bool) -> Result<()> {
        let started = !self.top().nodes.is_empty();
        let a = self.table().filter(|a| matches!(a.style, Style::Multline | Style::Multlined));
        let a = a.filter(|_| !started).ok_or_else(|| bad("shift of a line in the wrong place"))?;
        a.shove = Some(if left { "left" } else { "right" });
        let gap = self.brackets()?.filter(|s| !s.is_empty());
        let mut n = self.parse_argument()?;
        if let Some(w) = gap {
            let space = self.make("mspace", &[], &[("width", w.into())]);
            n = self.st.tree.node("mrow", &if left { [space, n] } else { [n, space] })
        }
        self.push_node(n)
    }
    fn enclosing(&mut self) -> Result<Attrs> {
        let given = self.brackets()?.unwrap_or_default();
        let list = keys::list(&given).ok_or_else(|| bad("option list"))?;
        let known = list.into_iter().filter_map(|(k, v)| keys::enclose(&k).map(|k| (k, v)));
        Ok(known
            .map(|(k, v)| {
                let v = match v.as_str() {
                    "true" => true.into(),
                    "false" => false.into(),
                    _ => v.into(),
                };
                (k, v)
            })
            .collect())
    }
    fn bbox(&mut self) -> Result<()> {
        let given = self.brackets()?.unwrap_or_default();
        let mut n = self.parse_argument()?;
        let (mut pad, mut back, mut style) = (None, None, None);
        for part in given.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let digits = part.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(part.len());
            let size = part[..digits].parse::<f64>().is_ok()
                && ["pt", "em", "ex", "mu", "px", "in", "cm", "mm"].contains(&&part[digits..]);
            let hex = part
                .strip_prefix('#')
                .is_some_and(|h| matches!(h.len(), 3 | 6) && h.bytes().all(|b| b.is_ascii_hexdigit()));
            let slot = if size {
                &mut pad
            } else if hex || part.bytes().all(|b| b.is_ascii_alphanumeric()) {
                &mut back
            } else if part
                .split_once(':')
                .is_some_and(|(k, _)| !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-'))
            {
                &mut style
            } else {
                return Err(bad("box property"));
            };
            if slot.replace((part, digits)).is_some() {
                return Err(bad("box property given twice"));
            }
        }
        if let Some((s, digits)) = pad {
            let whole = s.bytes().take_while(u8::is_ascii_digit).count();
            let twice = s[..whole].parse::<f64>().map_or_else(|_| "NaN".into(), |n| (2. * n).to_string());
            let set = [
                ("height", format!("+{s}").into()),
                ("depth", format!("+{s}").into()),
                ("lspace", s.to_owned().into()),
                ("width", format!("+{twice}{}", &s[digits..]).into()),
            ];
            n = self.make("mpadded", &[n], &set)
        }
        if back.is_some() || style.is_some() {
            let mut set: Attrs = vec![];
            for (key, v) in [("mathbackground", back), ("style", style)] {
                if let Some((v, _)) = v {
                    set.push((key, v.to_owned().into()))
                }
            }
            n = self.make("mstyle", &[n], &set)
        }
        self.push_node(n)
    }
    fn color(&mut self) -> Result<String> {
        let model = self.brackets()?.unwrap_or_default();
        let def = self.argument()?;
        if matches!(model.as_str(), "" | "named") {
            Ok(self.named_color(&def))
        } else {
            super::color::value(&model, &def)
        }
    }
    fn named_color(&self, name: &str) -> String {
        let own = self.st.colors.get(name).cloned();
        own.or_else(|| super::color::named(name).map(|c| format!("#{c:06X}"))).unwrap_or_else(|| name.to_owned())
    }
    fn unicode(&mut self) -> Result<()> {
        let mut font = self.brackets()?;
        let size = font.as_deref().map(|s| s.replace(' ', ""));
        let pair = size.as_deref().and_then(|s| s.split_once(','));
        if pair.is_some_and(|(a, b)| a.parse::<f64>().is_ok() && b.parse::<f64>().is_ok()) {
            font = self.brackets()?
        }
        let arg = self.argument()?;
        let n = trim(&arg);
        let hex = n.strip_prefix("0x").or_else(|| n.strip_prefix('x'));
        let code = hex.map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok());
        let c = code.and_then(char::from_u32).ok_or_else(|| bad("character code"))?;
        let mut set: Attrs = vec![];
        match (font, self.env().font.filter(|f| !f.is_empty())) {
            (Some(f), v) => {
                set.push(("fontfamily", f.into()));
                if v.is_some_and(|v| v.contains("bold")) {
                    set.push(("fontweight", "bold".into()))
                }
                if v.is_some_and(|v| v.contains("italic") || v.contains("-mathit")) {
                    set.push(("fontstyle", "italic".into()))
                }
            }
            (None, Some(v)) => set.push(("mathvariant", v.into())),
            _ => {}
        }
        let n = self.token("mtext", c, &set);
        self.push_node(n)
    }
    /// A group that only a class tells apart from its content.
    /// Fill a definition and read it in place of the command.
    pub fn filled(&mut self, args: &[String], body: &str) -> Result<()> {
        let text = substitute(args, body)?;
        self.expand(&text)
    }
}
