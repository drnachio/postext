//! Commands of mathtools: boxes without width, delimiters in pairs and
//! relations built from colons.
use super::{
    commands::em,
    data::Entry,
    environments::trimmed,
    keys,
    parser::{P, User, bad, join, substitute, word},
    tables::{Array, Style},
    tree::{Id, ORD, REL, Val},
    units,
};
use crate::Result;

/// Delimiters declared as a pair, with what goes around the argument.
#[derive(Clone, Debug)]
pub(super) struct Paired {
    pub open: String,
    pub close: String,
    pub body: String,
    pub count: usize,
    pub pre: String,
    pub post: String,
}
const STYLES: [(&str, bool, f64); 4] = [
    ("\\displaystyle", true, 0.),
    ("\\textstyle", false, 0.),
    ("\\scriptstyle", false, 1.),
    ("\\scriptscriptstyle", false, 2.),
];

impl P<'_> {
    pub fn mathtools(&mut self, e: Entry, name: &str) -> Result<()> {
        match e.func {
            "MathLap" | "Cramped" => {
                let style = self.brackets()?.unwrap_or_default();
                let mut body = self.parse_argument()?;
                let lap = e.func == "MathLap";
                if lap {
                    body = self.lap(body, e.text(0))
                }
                let n = self.make("mstyle", &[body], &[("data-cramped", (!lap || e.on(1)).into())]);
                if let Some((_, display, level)) = STYLES.into_iter().find(|s| s.0 == style.trim()) {
                    self.st.tree.attr(n, "displaystyle", display);
                    self.st.tree.attr(n, "scriptlevel", level);
                }
                if lap { self.atom(n, None)? } else { self.push_node(n)? }
            }
            "MtLap" => {
                let arg = self.argument()?;
                let body = self.internal(&arg, Some(0.), None)?;
                let n = self.lap(body, e.text(0));
                self.push_node(n)?
            }
            "MathMakeBox" => {
                let width = self.brackets()?.filter(|s| !s.is_empty());
                let place = self.brackets()?;
                let body = self.parse_argument()?;
                let n = self.make("mpadded", &[body], &[]);
                if let Some(w) = width {
                    self.st.tree.attr(n, "width", w)
                }
                match place.as_deref() {
                    None | Some("c") => self.st.tree.attr(n, "data-align", "center"),
                    Some("r") => self.st.tree.attr(n, "data-align", "right"),
                    _ => {}
                }
                self.push_node(n)?
            }
            "MathMBox" => {
                let body = self.parse_argument()?;
                let n = self.st.tree.node("mrow", &[body]);
                self.push_node(n)?
            }
            "UnderOverBracket" => self.bracket(name.starts_with('o'))?,
            "Aboxed" => {
                self.in_table(|p, _, a| {
                    aligned(a)?;
                    if a.row.len() % 2 == 1 {
                        a.row.push(p.st.tree.node("mtd", &[]))
                    }
                    Ok(())
                })?;
                let arg = self.argument()?;
                let rest = std::mem::replace(&mut self.s, arg + "&&");
                let after = std::mem::take(&mut self.i);
                let (left, right) = (self.up_to("&")?, self.up_to("&")?);
                self.s = rest;
                self.i = after;
                let body = "\\rlap{\\boxed{#1{}#2}}\\kern.267em\\phantom{#1}&\\phantom{{}#2}\\kern.267em";
                self.filled(&[left, right], body)?
            }
            "ArrowBetweenLines" => {
                let star = self.star();
                let symbol = self.brackets()?.unwrap_or_else(|| "\\Updownarrow".into());
                self.in_table(|p, nodes, a| {
                    aligned(a)?;
                    if !nodes.is_empty() || !a.row.is_empty() {
                        return Err(bad("arrow between lines inside a row"));
                    }
                    if star {
                        p.end_entry(nodes, a)?;
                        p.end_entry(nodes, a)?;
                    }
                    Ok(())
                })?;
                let n = self.sub(if star { format!("\\quad{symbol}") } else { format!("{symbol}\\quad") })?;
                self.push_node(n)?;
                self.in_table(|p, nodes, a| {
                    p.end_entry(nodes, a)?;
                    p.end_row(a)
                })?
            }
            "VDotsWithin" => self.dots_within()?,
            "ShortVDotsWithin" => {
                let star = self.star();
                self.flush_above()?;
                if !star {
                    self.in_table(|p, n, a| p.end_entry(n, a))?
                }
                self.dots_within()?;
                if star {
                    self.in_table(|p, n, a| p.end_entry(n, a))?
                }
                self.flush_below()?
            }
            "FlushSpaceAbove" => self.flush_above()?,
            "FlushSpaceBelow" => self.flush_below()?,
            "DeclarePairedDelimiter" | "DeclarePairedDelimiterX" | "DeclarePairedDelimiterXPP" => {
                let cs = self.new_name()?;
                let count = if e.func == "DeclarePairedDelimiter" { 1 } else { self.count()?.unwrap_or(1) };
                let full = e.func.ends_with("XPP");
                let pre = if full { self.argument()? } else { String::new() };
                let (open, close) = (self.argument()?, self.argument()?);
                let post = if full { self.argument()? } else { String::new() };
                let body = if e.func.ends_with('r') { "#1".into() } else { self.argument()? };
                self.define(&cs, User::Paired(Paired { open, close, body, count, pre, post }))
            }
            "CenterColon" => self.colon(e.on(0), e.on(1), e.on(2))?,
            "Relation" => match e.arg(1).filter(|_| self.st.settings.unicode) {
                Some(c) => {
                    let n = self.token("mo", c, &[("texClass", f64::from(REL).into())]);
                    self.push_node(n)?
                }
                None => {
                    let tex = e.text(0).replace(':', "\\MTThinColon").replace('-', "\\mathrel{-}");
                    self.expand(&format!("\\mathrel{{{tex}}}"))?
                }
            },
            "NArrow" => {
                let (c, raise) = (e.text(0), e.text(1));
                let shown = self.token("mtext", c, &[]);
                let hidden = self.token("mtext", c, &[]);
                let set = [("height", ".2em".into()), ("depth", 0_f64.into()), ("width", ".4em".into())];
                let space = self.make("mspace", &[], &set);
                let set = [
                    ("notation", "updiagonalstrike".into()),
                    ("data-thickness", ".05em".into()),
                    ("data-padding", 0_f64.into()),
                ];
                let strike = self.make("menclose", &[space], &set);
                let half = || [("width", Val::Number(0.)), ("lspace", "-.5width".into())];
                let strike = self.make("mpadded", &[strike], &half());
                self.st.tree.attr(strike, "voffset", raise);
                let hidden = self.st.tree.node("mphantom", &[hidden]);
                let pad = self.make("mpadded", &[strike, hidden], &half());
                let n = self.st.tree.node("TeXAtom", &[shown, pad]);
                self.st.tree.class(n, REL);
                self.push_node(n)?
            }
            "SplitFrac" => {
                let (a, b) = (self.parse_argument()?, self.parse_argument()?);
                let level = || ("scriptlevel", Val::Number(0.));
                let side = |p: &mut Self, body: Id, first: bool| {
                    let mi = p.token("mi", "", &[]);
                    let gap = p.make("mspace", &[], &[("width", "1em".into())]);
                    p.make("mstyle", &if first { [body, mi, gap] } else { [gap, mi, body] }, &[level()])
                };
                let (a, b) = (side(self, a, true), side(self, b, false));
                let set =
                    [("linethickness", 0_f64.into()), ("numalign", "left".into()), ("denomalign", "right".into())];
                let n = self.make("mfrac", &[a, b], &set);
                let n = self.make("mstyle", &[n], &[("displaystyle", e.on(0).into()), level()]);
                self.push_node(n)?
            }
            "XMathStrut" => {
                let down = self.brackets()?;
                let up = signed(&self.argument()?)?;
                let down = down.filter(|s| !s.is_empty()).map_or_else(|| Ok(up.clone()), |d| signed(&d))?;
                let mark = self.token("mo", "(", &[("stretchy", false.into())]);
                let hidden = self.st.tree.node("mphantom", &[mark]);
                let set = [
                    ("width", 0_f64.into()),
                    ("height", format!("{up}height").into()),
                    ("depth", format!("{down}depth").into()),
                ];
                let n = self.make("mpadded", &[hidden], &set);
                self.atom(n, Some(ORD))?
            }
            "Prescript" => {
                let part = |p: &mut Self, i: usize| -> Result<Id> {
                    let mut arg = trimmed(&p.argument()?);
                    if arg.is_empty() {
                        return Ok(p.st.tree.node("none", &[]));
                    }
                    let form = &p.st.settings.scripts[i];
                    if !form.is_empty() {
                        arg = format!("{form}{{{arg}}}")
                    }
                    p.sub(arg)
                };
                let (sup, sub, base) = (part(self, 0)?, part(self, 1)?, part(self, 2)?);
                if self.st.tree.kind(sup) == "none" && self.st.tree.kind(sub) == "none" {
                    return self.push_node(base);
                }
                let n = self.st.tree.node("mmultiscripts", &[base]);
                self.st.tree.nodes[n].kids.resize(3, None);
                let mark = self.st.tree.node("mprescripts", &[]);
                for k in [mark, sub, sup] {
                    self.st.tree.append(n, k)
                }
                self.st.tree.nodes[n].mark.prescript = true;
                self.push_node(n)?
            }
            "NewTagForm" => {
                let id = self.argument()?.trim().to_owned();
                let format = self.brackets()?.unwrap_or_default();
                let form = [self.argument()?, self.argument()?, format];
                let forms = &mut self.st.tags.forms;
                if id.is_empty() || !e.on(0) && forms.contains_key(&id) {
                    return Err(bad("name of a label form"));
                }
                forms.insert(id, form);
            }
            "UseTagForm" => {
                let id = self.argument()?.trim().to_owned();
                let tags = &mut self.st.tags;
                tags.form = tags.forms.get(&id).cloned();
                if !id.is_empty() && tags.form.is_none() {
                    return Err(bad("unknown label form"));
                }
            }
            "SetOptions" => self.options()?,
            _ => return self.definitions(e),
        }
        Ok(())
    }

    fn lap(&mut self, body: Id, side: &str) -> Id {
        let n = self.make("mpadded", &[body], &[("width", 0_f64.into())]);
        if side != "r" {
            self.st.tree.attr(n, "lspace", if side == "l" { "-1width" } else { "-.5width" })
        }
        n
    }
    fn bracket(&mut self, over: bool) -> Result<()> {
        let line = self.brackets()?.unwrap_or_else(|| ".1em".into());
        let height = self.brackets()?.unwrap_or_else(|| ".2em".into());
        let arg = self.argument()?;
        let line = units::dimension(&line).map_or(0.1, |_| units::to_em(&line));
        let base = self.sub(arg.as_str())?;
        let copy = self.sub(arg)?;
        let hidden = self.st.tree.node("mphantom", &[copy]);
        let open = if over { "bottom" } else { "top" };
        let set = [
            ("style", format!("border: {} solid; border-{open}: none", em(line)).into()),
            ("height", height.into()),
            ("depth", 0_f64.into()),
        ];
        let mark = self.make("mpadded", &[hidden], &set);
        let n = self.under_over(base, mark, over, true);
        if let Some(inner) = self.st.tree.kid(n, 0).and_then(|r| self.st.tree.kid(r, 0)) {
            self.st.tree.attr(inner, if over { "accent" } else { "accentunder" }, true)
        }
        self.push_node(n)
    }
    fn dots_within(&mut self) -> Result<()> {
        let flush = self.table().is_some_and(|a| a.flush == Some(a.table.len()));
        let arg = format!("\\mmlToken{{mi}}{{}}{}\\mmlToken{{mi}}{{}}", self.argument()?);
        let base = self.sub(arg)?;
        let dots = self.make("mo", &[], &[]);
        self.st.tree.nodes[dots].text = "⋮".into();
        let dots = self.make("mpadded", &[dots], &[("width", 0_f64.into()), ("lspace", "-.5width".into())]);
        if flush {
            self.st.tree.attr(dots, "height", "-.6em");
            self.st.tree.attr(dots, "voffset", "-.18em");
        }
        let hidden = self.st.tree.node("mphantom", &[base]);
        let n = self.make("mpadded", &[dots, hidden], &[("lspace", ".5width".into())]);
        self.push_node(n)
    }
    fn flush_above(&mut self) -> Result<()> {
        let less = format!("-{}", self.st.settings.above);
        self.in_table(|_, _, a| {
            aligned(a)?;
            a.flush = Some(a.table.len());
            a.row_spacing(&less);
            Ok(())
        })
    }
    fn flush_below(&mut self) -> Result<()> {
        let less = format!("-{}", self.st.settings.below);
        self.in_table(|p, nodes, a| {
            aligned(a)?;
            if !nodes.is_empty() {
                p.end_entry(nodes, a)?
            }
            p.end_row(a)?;
            a.row_spacing(&less);
            Ok(())
        })
    }
    pub fn paired(&mut self, d: &Paired) -> Result<()> {
        let star = self.star();
        let size = if star { None } else { self.brackets()? }.unwrap_or_default();
        let (left, right, mid) = if star {
            ("\\left".to_owned(), "\\right".to_owned(), "\\middle".to_owned())
        } else if size.is_empty() {
            Default::default()
        } else {
            (format!("{size}l"), format!("{size}r"), size)
        };
        let mut args = vec![];
        for _ in 0..d.count {
            args.push(self.argument()?)
        }
        let fill = |s: &str| if args.is_empty() { Ok(s.to_owned()) } else { substitute(&args, s) };
        let (pre, body, post) = (fill(&d.pre)?, fill(&d.body)?, fill(&d.post)?);
        let body = body.replace("\\delimsize", &mid);
        let mut text = String::new();
        for part in [&pre, &left, &d.open, &body, &right, &d.close, &post] {
            text = join(&text, part)?
        }
        self.expand(&text)
    }
    pub fn colon(&mut self, center: bool, force: bool, thin: bool) -> Result<()> {
        let mut n = self.token("mo", ":", &[]);
        let s = &self.st.settings;
        if center && (s.center || force) {
            let mut set: Vec<(&'static str, Val)> = vec![
                ("voffset", s.raise.clone().into()),
                ("height", format!("+{}", s.raise).into()),
                ("depth", format!("-{}", s.raise).into()),
            ];
            if thin {
                set.push(("width", s.narrow.clone().into()));
                set.push(("lspace", s.shift.clone().into()));
            }
            n = self.make("mpadded", &[n], &set)
        }
        self.push_node(n)
    }
    fn options(&mut self) -> Result<()> {
        let arg = self.argument()?;
        for (k, v) in keys::list(&arg).ok_or_else(|| bad("option list"))? {
            let on = !v.is_empty() && v != "false";
            let s = &mut self.st.settings;
            let slot = match k.as_str() {
                "multlinegap" => &mut s.gap,
                "multlined-pos" => &mut s.place,
                "firstline-afterskip" => &mut s.first,
                "lastline-preskip" => &mut s.last,
                "smallmatrix-align" => &mut s.small,
                "shortvdotsadjustabove" => &mut s.above,
                "shortvdotsadjustbelow" => &mut s.below,
                "centercolon-offset" => &mut s.raise,
                "thincolon-dx" => &mut s.shift,
                "thincolon-dw" => &mut s.narrow,
                "prescript-sup-format" => &mut s.scripts[0],
                "prescript-sub-format" => &mut s.scripts[1],
                "prescript-arg-format" => &mut s.scripts[2],
                "centercolon" => {
                    s.center = on;
                    continue;
                }
                "use-unicode" => {
                    s.unicode = on;
                    continue;
                }
                "pairedDelimiters" => continue,
                _ => return Err(bad("unknown option")),
            };
            *slot = v
        }
        Ok(())
    }
}
fn aligned(a: &Array) -> Result<()> {
    if a.style == Style::Aligned { Ok(()) } else { Err(bad("command outside aligned equations")) }
}
fn signed(s: &str) -> Result<String> {
    let s = s.trim();
    let digits = s.trim_start_matches(['+', '-']);
    let plain = digits.bytes().all(|b| b.is_ascii_digit() || b == b'.') && digits.parse::<f64>().is_ok();
    if !plain || s.len() > digits.len() + 1 {
        return Err(bad("argument that is not a number"));
    }
    Ok(if s.len() > digits.len() { s.to_owned() } else { format!("+{s}") })
}
/// A name of letters, or one character.
pub(super) fn control_name(s: &str) -> bool {
    let n = s.chars().count();
    n == 1 || n > 1 && word(s) == s.len()
}
