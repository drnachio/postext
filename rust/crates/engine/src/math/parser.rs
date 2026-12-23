use super::{Fence, Node, symbols};
use crate::{Error, Result};

pub(super) fn bad(reason: &str) -> Error {
    Error::Unsupported(format!("TeX {reason}"))
}
pub(super) struct Reader<'a> {
    pub rest: &'a str,
    pub(super) labels: Vec<String>,
    unknown: Vec<String>,
    recover: bool,
    display: bool,
    remaining: usize,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Stop {
    End,
    Brace,
    Index,
    Right,
    Cell,
}
pub(super) fn parse(text: &str, display: bool, recover: bool) -> Result<(Node, Vec<String>, Vec<String>)> {
    let mut r = Reader { rest: text, labels: vec![], remaining: 16_384, unknown: vec![], recover, display };
    let mut children = r.row(Stop::End, 0)?;
    if children.is_empty() {
        return Err(bad("empty expression"));
    }
    if !r.labels.is_empty() {
        if display {
            if !matches!(children.first(),Some(n)if n.name=="mtable") {
                let mut row = Node::group("mtr", vec![Node::group("mtd", children)]);
                row.tagged = true;
                children = vec![Node::group("mtable", vec![row]).attr("displaystyle", "true")];
            }
        } else {
            r.labels.clear()
        }
    }
    Ok((Node::row(children), r.labels, r.unknown))
}
fn text_group(s: &str) -> String {
    let mut value = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.starts_with(char::is_whitespace) {
        value.insert(0, '\u{a0}')
    }
    if s.ends_with(char::is_whitespace) && !s.trim().is_empty() {
        value.push('\u{a0}')
    }
    value
}
// Proof endings use a math fragment in a text label. Keep unmatched
// delimiters, escaped dollars and unrelated label text untouched.
fn visible_label(raw: &str) -> String {
    if !raw.contains('$') {
        return raw.to_owned();
    }
    let mut result = String::new();
    let mut rest = raw;
    while let Some((before, after)) = rest.split_once('$') {
        let Some((math, suffix)) = after.split_once('$') else { return raw.to_owned() };
        if before.ends_with('\\') {
            return raw.to_owned();
        }
        let Some(sign) = math.trim().strip_prefix('\\').and_then(symbols::proof_symbol) else {
            return raw.to_owned();
        };
        result.push_str(&text_group(before));
        result.push_str(sign);
        rest = suffix;
    }
    result.push_str(&text_group(rest));
    result
}

impl<'a> Reader<'a> {
    fn take(&mut self) -> Result<char> {
        let c = self.rest.chars().next().ok_or_else(|| bad("unexpected end"))?;
        self.rest = &self.rest[c.len_utf8()..];
        Ok(c)
    }
    pub fn skip(&mut self) {
        loop {
            self.rest = self.rest.trim_start();
            if !self.rest.starts_with('%') {
                break;
            }
            self.rest = self.rest.split_once('\n').map_or("", |(_, s)| s);
        }
    }
    pub fn eat(&mut self, s: &str) -> bool {
        if let Some(t) = self.rest.strip_prefix(s) {
            self.rest = t;
            true
        } else {
            false
        }
    }
    fn at_command(&self, s: &str) -> bool {
        self.rest.strip_prefix(s).is_some_and(|t| !t.starts_with(|c: char| c.is_ascii_alphabetic()))
    }
    fn command_name(&mut self) -> Result<&'a str> {
        let text = self.rest;
        let n = text.bytes().take_while(u8::is_ascii_alphabetic).count();
        if n > 0 {
            self.rest = &text[n..];
            Ok(&text[..n])
        } else {
            let c = self.take()?;
            Ok(&text[..c.len_utf8()])
        }
    }
    pub fn raw(&mut self) -> Result<&'a str> {
        self.skip();
        if !self.eat("{") {
            return Err(bad("expected braced argument"));
        }
        let input = self.rest;
        let mut depth = 1;
        let mut escaped = false;
        for (i, c) in input.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            match c {
                '\\' => escaped = true,
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        self.rest = &input[i + 1..];
                        return Ok(&input[..i]);
                    }
                }
                _ => (),
            }
        }
        Err(bad("unclosed argument"))
    }
    fn charge(&mut self, depth: usize) -> Result<()> {
        if depth > 40 || self.remaining == 0 {
            return Err(Error::Limit("formula complexity"));
        }
        self.remaining -= 1;
        Ok(())
    }
    pub fn row(&mut self, stop: Stop, depth: usize) -> Result<Vec<Node>> {
        self.charge(depth)?;
        let mut out = Vec::new();
        loop {
            self.skip();
            if self.rest.is_empty() {
                if stop == Stop::End {
                    break;
                }
                return Err(bad("unclosed group"));
            }
            if (stop == Stop::Brace && self.eat("}")) || (stop == Stop::Index && self.eat("]")) {
                break;
            }
            if stop == Stop::Right && self.at_command("\\right") {
                self.eat("\\right");
                break;
            }
            if stop == Stop::Cell
                && (self.rest.starts_with('&') || self.rest.starts_with("\\\\") || self.at_command("\\end"))
            {
                break;
            }
            if stop == Stop::Right && self.at_command("\\middle") {
                self.eat("\\middle");
                self.charge(depth)?;
                let sep = self.delimiter()?;
                out.push(Node::row(vec![]));
                out.push(super::tables::fence(sep).delimiter(Fence::Middle));
                out.push(Node::row(vec![]));
                continue;
            }
            if self.at_command("\\label") {
                self.eat("\\label");
                self.raw()?;
                continue;
            }
            if self.at_command("\\tag") {
                self.eat("\\tag");
                let star = self.eat("*");
                let label = visible_label(self.raw()?);
                self.labels.push(if star { label } else { format!("({label})") });
                continue;
            }
            if self.at_command("\\notag") {
                self.eat("\\notag");
                continue;
            }
            if self.at_command("\\small") {
                self.eat("\\small");
                out.push(Node::group("mstyle", self.row(stop, depth + 1)?).attr("mathsize", "0.85em"));
                break;
            }
            let atom = self.atom(true, depth)?;
            let func = atom.name == "mi"
                && symbols::function(&atom.text)
                && !matches!(atom.text.as_str(), "tg" | "ctg" | "arctg");
            let atom = self.scripts(atom, depth)?;
            if atom.name == "mo"
                && atom.text == "∣"
                && let Some(last) = out.last_mut()
                && last.name == "mo"
                && last.text == "∣"
            {
                last.text.push('∣');
            } else {
                out.push(atom);
            }
            if func
                && !self.rest.is_empty()
                && !self.rest.starts_with(['}', ']', ')', ',', '=', '+', '-', '&'])
                && !self.at_command("\\right")
                && !self.at_command("\\end")
            {
                out.push(Node::token("mo", "⁡"));
            }
        }
        Ok(out)
    }
    fn atom(&mut self, number: bool, depth: usize) -> Result<Node> {
        self.charge(depth)?;
        let before = self.rest;
        let c = self.take()?;
        match c {
            '{' => Ok(Node::row(self.row(Stop::Brace, depth + 1)?)),
            '}' | '&' | '#' | '$' | '_' | '^' => Err(bad("unexpected delimiter")),
            '~' => Ok(Node::token("mtext", "\u{a0}")),
            '\\' => {
                let cmd = self.command_name()?;
                if let Some(sign) = symbols::proof_symbol(cmd) {
                    return Ok(Node::token("mi", sign));
                }
                if let Some(c) = symbols::symbol(cmd) {
                    return Ok(symbols::simple(c));
                }
                self.command(cmd, depth + 1)
            }
            c if number && (c.is_ascii_digit() || c == '.' && self.rest.starts_with(|x: char| x.is_ascii_digit())) => {
                let mut dot = c == '.';
                while let Some(&next) = self.rest.as_bytes().first() {
                    if next == b'.' && !dot {
                        dot = true
                    } else if !next.is_ascii_digit() {
                        break;
                    }
                    self.rest = &self.rest[1..];
                }
                let mut value = before[..before.len() - self.rest.len()].to_owned();
                if !dot {
                    while let Some(tail) = self.rest.strip_prefix("{,}")
                        && let Some(n) = tail.get(..3)
                        && n.bytes().all(|b| b.is_ascii_digit())
                    {
                        value.push(',');
                        value.push_str(n);
                        self.rest = &tail[3..];
                        if self.eat(".") {
                            value.push('.');
                            while self.rest.starts_with(|c: char| c.is_ascii_digit()) {
                                value.push(self.take()?)
                            }
                            break;
                        }
                    }
                }
                Ok(Node::token("mn", value))
            }
            c if c.is_control() => Err(bad("invalid control character")),
            _ => Ok(symbols::simple(c)),
        }
    }
    fn scripts(&mut self, mut base: Node, depth: usize) -> Result<Node> {
        let mut below = None;
        let mut above = None;
        let mut limits = symbols::limits(&base)
            || base.name == "mrow"
                && base
                    .children
                    .first()
                    .is_some_and(|n| n.children.last().is_some_and(|a| matches!(a.text.as_str(), "⏟" | "⏞")));
        loop {
            self.skip();
            if (self.at_command("\\limits") || self.at_command("\\nolimits")) && base.movable_limits() {
                base.attrs.retain(|(k, _)| *k != "movablelimits");
                base = base.attr("movablelimits", "false");
            }
            if self.at_command("\\limits") {
                self.eat("\\limits");
                limits = true;
                continue;
            }
            if self.at_command("\\nolimits") {
                self.eat("\\nolimits");
                limits = false;
                continue;
            }
            let slot = if self.eat("_") {
                &mut below
            } else if self.eat("^") {
                &mut above
            } else if self.eat("'") {
                if above.is_some() {
                    return Err(bad("duplicate superscript"));
                }
                let mut primes = String::from("′");
                while self.eat("'") {
                    primes.push('′')
                }
                above = Some(Node::token("mo", primes));
                continue;
            } else {
                break;
            };
            if slot.is_some() {
                return Err(bad("duplicate script"));
            }
            self.skip();
            let display = std::mem::replace(&mut self.display, false);
            *slot = Some(self.atom(false, depth + 1)?);
            self.display = display;
        }
        let name = match (limits, below.is_some(), above.is_some()) {
            (_, false, false) => return Ok(base),
            (false, true, false) => "msub",
            (false, false, true) => "msup",
            (false, true, true) => "msubsup",
            (true, true, false) => "munder",
            (true, false, true) => "mover",
            (true, true, true) => "munderover",
        };
        let mut children = vec![base];
        children.extend(below);
        children.extend(above);
        Ok(Node::group(name, children))
    }
    fn argument_nodes(&mut self, depth: usize) -> Result<Vec<Node>> {
        self.skip();
        if self.eat("{") { self.row(Stop::Brace, depth) } else { Ok(vec![self.atom(false, depth)?]) }
    }
    fn argument(&mut self, depth: usize) -> Result<Node> {
        self.argument_nodes(depth).map(Node::one)
    }
    fn delimiter(&mut self) -> Result<char> {
        self.skip();
        let c = self.take()?;
        if c == '\\' { symbols::symbol(self.command_name()?).ok_or_else(|| bad("delimiter")) } else { Ok(c) }
    }
    fn command(&mut self, cmd: &str, depth: usize) -> Result<Node> {
        self.charge(depth)?;
        match cmd {
            "frac" | "dfrac" | "tfrac" | "binom" => {
                let display = std::mem::replace(&mut self.display, false);
                let mut frac = Node::group("mfrac", vec![self.argument(depth)?, self.argument(depth)?]);
                self.display = display;
                if cmd == "binom" {
                    frac = frac.attr("linethickness", "0");
                    let size = if display { "2.047em" } else { "1.2em" };
                    Ok(Node::row(vec![symbols::large('(', size), frac, symbols::large(')', size)]))
                } else if cmd == "frac" {
                    Ok(frac)
                } else {
                    Ok(Node::group("mstyle", vec![frac])
                        .attr("displaystyle", if cmd == "tfrac" { "false" } else { "true" })
                        .attr("scriptlevel", "0"))
                }
            }
            "sqrt" => {
                self.skip();
                if self.eat("[") {
                    let index = Node::one(self.row(Stop::Index, depth)?);
                    Ok(Node::group("mroot", vec![self.argument(depth)?, index]))
                } else {
                    Ok(Node::group("msqrt", self.argument_nodes(depth)?))
                }
            }
            "left" => {
                let first = self.delimiter()?;
                let mut nodes = self.row(Stop::Right, depth)?;
                let last = self.delimiter()?;
                nodes.insert(0, super::tables::fence(first).delimiter(Fence::Left));
                nodes.push(super::tables::fence(last).delimiter(Fence::Right));
                Ok(Node::row(nodes))
            }
            "begin" => self.table(depth),
            "ce" => super::chemistry::molecule(self.raw()?),
            // The name is mathematics in the upright face. The starred form
            // sets its limits as those of a maximum.
            "operatorname" => {
                let star = self.eat("*");
                let mark = |mut n: Node| {
                    n.operator = true;
                    n
                };
                let rest = self.rest;
                let s = self.raw()?;
                Ok(if s.contains(['\\', '{', '}', '$', '^', '_']) {
                    self.rest = rest;
                    mark(Node::row(styled(self.argument_nodes(depth)?, "normal")))
                } else if star {
                    Node::token("mo", text_group(s)).attr("movablelimits", "true")
                } else {
                    let name = mark(Node::token("mi", text_group(s)));
                    if s.trim().chars().count() == 1 { name.attr("mathvariant", "normal") } else { name }
                })
            }
            "text" | "textrm" | "textnormal" | "mbox" | "textit" | "textbf" => {
                let s = self.raw()?.replace("\\%", "%").replace("\\&", "&").replace("\\#", "#");
                let s = s.as_str();
                if s.contains('$') && cmd == "text" {
                    let mut children = Vec::new();
                    let mut inside = false;
                    for part in s.split('$') {
                        if inside {
                            // Keep the remaining node budget and depth when
                            // math resumes inside a text run.
                            let mut inner = Reader {
                                rest: part,
                                labels: vec![],
                                remaining: self.remaining,
                                unknown: std::mem::take(&mut self.unknown),
                                recover: self.recover,
                                display: false,
                            };
                            children.push(Node::row(inner.row(Stop::End, depth)?));
                            self.remaining = inner.remaining;
                            self.unknown = inner.unknown;
                        } else if !part.is_empty() {
                            if part.contains(['\\', '{', '}']) {
                                return Err(bad("nested text command"));
                            }
                            self.charge(depth)?;
                            children.push(Node::token("mtext", text_group(part)));
                        }
                        inside = !inside;
                    }
                    if !inside {
                        return Err(bad("unbalanced inline math"));
                    }
                    return Ok(Node::row(children));
                }
                if s.contains(['\\', '{', '}', '$']) {
                    return Err(bad("nested text markup"));
                }
                let token = Node::token("mtext", text_group(s));
                Ok(match cmd {
                    "textbf" => token.attr("mathvariant", "bold"),
                    "textit" => token.attr("mathvariant", "italic"),
                    _ => token,
                })
            }
            "mathrm" | "mathit" | "mathbf" | "mathbb" | "mathcal" | "mathsf" | "mathfrak" | "mathtt" | "mathscr" => {
                let variant = match cmd {
                    "mathrm" => "normal",
                    "mathit" => "-tex-mathit",
                    "mathbf" => "bold",
                    "mathbb" => "double-struck",
                    "mathcal" => "-tex-calligraphic",
                    "mathsf" => "sans-serif",
                    "mathfrak" => "fraktur",
                    "mathscr" => "script",
                    _ => "monospace",
                };
                Ok(Node::row(styled(self.argument_nodes(depth)?, variant)))
            }
            "vec" | "hat" | "bar" | "dot" | "ddot" | "tilde" | "widehat" | "widetilde" | "breve" | "check"
            | "overline" | "underline" | "overbrace" | "underbrace" => {
                let base = self.argument(depth)?;
                let symbol = match cmd {
                    "vec" => "→",
                    "hat" | "widehat" => "^",
                    "bar" => "¯",
                    "dot" => "˙",
                    "ddot" => "¨",
                    "tilde" | "widetilde" => "~",
                    "breve" => "˘",
                    "check" => "ˇ",
                    "overbrace" => "⏞",
                    "underbrace" => "⏟",
                    _ => "―",
                };
                let mut mark = Node::token("mo", symbol);
                if matches!(cmd, "hat" | "vec" | "bar" | "tilde" | "check") {
                    mark = mark.attr("stretchy", "false")
                }
                if matches!(cmd, "overline" | "underline") {
                    mark = mark.attr("accent", "true")
                }
                let over = Node::group(if cmd.starts_with("under") { "munder" } else { "mover" }, vec![base, mark]);
                if matches!(cmd, "overline" | "underline") { Ok(over) } else { Ok(Node::row(vec![over])) }
            }
            "overset" | "underset" => {
                let top = self.argument(depth)?;
                let base = self.argument(depth)?;
                Ok(Node::group(if cmd == "overset" { "mover" } else { "munder" }, vec![base, top]))
            }
            "cancel" | "bcancel" | "xcancel" | "boxed" => {
                let notation = match cmd {
                    "cancel" => "updiagonalstrike",
                    "bcancel" => "downdiagonalstrike",
                    "xcancel" => "updiagonalstrike downdiagonalstrike",
                    _ => "box",
                };
                Ok(Node::group("menclose", self.argument_nodes(depth)?).attr("notation", notation))
            }
            "big" | "bigl" | "bigr" | "Big" | "Bigl" | "Bigr" | "bigg" | "biggl" | "biggr" | "Bigg" | "Biggl"
            | "Biggr" => {
                let width = if cmd.starts_with("Bigg") {
                    "2.470em"
                } else if cmd.starts_with("bigg") {
                    "2.047em"
                } else if cmd.starts_with("Big") {
                    "1.623em"
                } else {
                    "1.2em"
                };
                let mut atom = symbols::large(self.delimiter()?, width);
                atom.children[0].fence = if cmd.ends_with('l') {
                    Fence::Open
                } else if cmd.ends_with('r') {
                    Fence::Close
                } else {
                    Fence::None
                };
                Ok(atom)
            }
            "lim" | "max" | "min" | "sup" | "inf" | "det" | "gcd" => {
                Ok(Node::token("mo", cmd).attr("movablelimits", "true"))
            }
            s if symbols::function(s) => Ok(Node::token("mi", s)),
            "," | ":" | ";" | "!" | "quad" | "qquad" | "enspace" | "thinspace" => Ok(symbols::space(match cmd {
                "," | "thinspace" => "0.167em",
                ":" => "0.222em",
                ";" => "0.278em",
                "!" => "-0.167em",
                "quad" => "1em",
                "qquad" => "2em",
                _ => "0.5em",
            })),
            " " => Ok(Node::token("mtext", "\u{a0}")),
            "unicode" => {
                let s = self.raw()?;
                let cp = if let Some(hex) = s.strip_prefix('x').or_else(|| s.strip_prefix("0x")) {
                    u32::from_str_radix(hex, 16)
                } else {
                    s.parse()
                };
                let c = cp
                    .ok()
                    .and_then(char::from_u32)
                    .filter(|c| !c.is_control())
                    .ok_or_else(|| bad("invalid unicode point"))?;
                Ok(Node::token("mtext", c))
            }
            _ if self.recover && cmd.chars().all(|c| c.is_ascii_alphabetic()) => {
                let name = format!("\\{cmd}");
                if !self.unknown.contains(&name) {
                    if self.unknown.len() >= 256 {
                        return Err(Error::Limit("formula macros"));
                    }
                    self.unknown.push(name.clone());
                }
                Ok(Node::token("mtext", name).attr("mathcolor", "red"))
            }
            _ => Err(bad(&format!("command \\{cmd}"))),
        }
    }
}
fn styled(nodes: Vec<Node>, variant: &'static str) -> Vec<Node> {
    let mut merged: Vec<Node> = Vec::new();
    for mut node in nodes {
        if node.name == "mi"
            && let Some(n) = merged.last_mut()
            && n.name == "mi"
        {
            n.text.push_str(&node.text);
            continue;
        }
        if matches!(node.name, "msup" | "msub" | "msubsup") && !node.children.is_empty() {
            if node.children[0].name == "mi" && merged.last().is_some_and(|n| n.name == "mi") {
                let mut first = merged.pop().unwrap();
                first.text.push_str(&node.children[0].text);
                node.children[0] = first;
            }
            for c in &mut node.children {
                if c.name == "mi" && !(variant == "normal" && c.text.chars().count() > 1) {
                    c.attrs = vec![("mathvariant", variant.to_owned())]
                }
            }
        }
        merged.push(node);
    }
    for node in &mut merged {
        if node.name == "mi" && !(variant == "normal" && node.text.chars().count() > 1) {
            node.attrs = vec![("mathvariant", variant.into())]
        }
    }
    merged
}
