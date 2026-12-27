//! Definitions inside a formula. They end with the formula.
use super::{
    data::{self, Entry},
    environments::trimmed,
    mathtools::control_name,
    parser::{P, User, UserEnv, bad, owned, word},
};
use crate::Result;

impl P<'_> {
    pub fn definitions(&mut self, e: Entry) -> Result<()> {
        match e.func {
            "NewCommand" => {
                let cs = self.new_name()?;
                let n = self.count()?.unwrap_or(0);
                let default = self.brackets()?;
                let body = self.argument()?;
                self.define(&cs, User::Macro(body, n, default))
            }
            "NewEnvironment" => {
                let env = trimmed(&self.argument()?);
                let count = self.count()?.unwrap_or(0);
                let default = self.brackets()?;
                let (begin, end) = (self.argument()?, self.argument()?);
                self.st.environments.insert(env, UserEnv { begin, end, count, default });
            }
            "MacroDef" => {
                let cs = self.command_name()?;
                let (n, parts) = self.template()?;
                let body = self.argument()?;
                let user = if parts.is_empty() { User::Macro(body, n, None) } else { User::Template(body, n, parts) };
                self.define(&cs, user)
            }
            "Let" => self.alias()?,
            "MacroWithTemplate" => {
                let parts = e.args().skip(2).map(owned).collect();
                self.templated(e.text(0), e.number(1) as usize, parts)?
            }
            "NewExtArrow" => {
                let cs = self.argument()?;
                let (space, code) = (self.argument()?, self.argument()?);
                let name = cs.strip_prefix('\\').filter(|s| control_name(s)).ok_or_else(|| bad("command name"))?;
                let pair =
                    space.split_once(',').and_then(|(a, b)| Some((a.parse::<u16>().ok()?, b.parse::<u16>().ok()?)));
                let (l, r) = pair.ok_or_else(|| bad("space around an arrow"))?;
                let hex = code.strip_prefix("0x").or_else(|| code.strip_prefix("0X"));
                let code = hex.map_or_else(|| code.parse().ok(), |h| u32::from_str_radix(h, 16).ok());
                let code = code.ok_or_else(|| bad("character code"))?;
                self.define(name, User::Arrow(code, l.into(), r.into()))
            }
            _ => {
                return Err(bad("proof trees"));
            }
        }
        Ok(())
    }
    pub fn define(&mut self, name: &str, user: User) {
        self.st.commands.insert(name.to_owned(), user);
    }
    pub fn user(&mut self, user: User) -> Result<()> {
        match user {
            User::Alias(e, symbol) => self.call(e, &symbol),
            User::Macro(body, n, default) => self.rewrite(&body, n, default.as_deref()),
            User::Template(body, n, parts) => self.templated(&body, n, parts),
            User::Arrow(code, l, r) => self.arrow(code, l, r),
            User::Paired(p) => self.paired(&p),
        }
    }
    /// A command after \let or \def.
    fn command_name(&mut self) -> Result<String> {
        if self.next() != Some('\\') {
            return Err(bad("command name"));
        }
        self.i += 1;
        Ok(self.cs())
    }
    /// The name of a new command, with or without braces.
    pub fn new_name(&mut self) -> Result<String> {
        let cs = trimmed(&self.argument()?);
        let name = cs.strip_prefix('\\').unwrap_or(&cs);
        if control_name(name) { Ok(name.to_owned()) } else { Err(bad("command name")) }
    }
    pub fn count(&mut self) -> Result<Option<usize>> {
        let Some(s) = self.brackets()?.filter(|s| !s.is_empty()) else { return Ok(None) };
        let n = s.trim().parse().ok().filter(|n| *n < 10);
        n.map(Some).ok_or_else(|| bad("number of parameters"))
    }
    /// Text around the parameters of a definition, up to its body.
    fn template(&mut self) -> Result<(usize, Vec<Option<String>>)> {
        let mut parts: Vec<Option<String>> = vec![];
        let mut n = 0;
        self.next();
        let mut from = self.i;
        while let Some(c) = self.next() {
            if matches!(c, '#' | '{') && from < self.i {
                parts.resize(n, None);
                parts.push(Some(self.s[from..self.i].to_owned()))
            }
            match c {
                '#' => {
                    self.i += 1;
                    let next = self.peek().and_then(|c| c.to_digit(10));
                    n += 1;
                    if next != Some(n as u32) {
                        return Err(bad("parameters out of order"));
                    }
                    from = self.i + 1;
                }
                '{' => return Ok((n, parts)),
                _ => {}
            }
            self.i += c.len_utf8();
        }
        Err(bad("definition without a body"))
    }
    fn templated(&mut self, body: &str, n: usize, parts: Vec<Option<String>>) -> Result<()> {
        if n == 0 {
            return self.expand(body);
        }
        self.next();
        let part = |i: usize| parts.get(i).cloned().flatten();
        if let Some(p) = part(0).filter(|p| !p.is_empty())
            && !self.matches(&p)
        {
            return Err(bad("command used with another form"));
        }
        let mut args = vec![];
        for i in 0..n {
            args.push(match part(i + 1) {
                Some(p) => self.parameter(&p)?,
                None => self.argument()?,
            })
        }
        self.filled(&args, body)
    }
    fn matches(&mut self, part: &str) -> bool {
        let Some(after) = self.rest().strip_prefix(part) else { return false };
        let name = part.rfind('\\').is_some_and(|i| i + 1 < part.len() && word(&part[i + 1..]) == part.len() - i - 1);
        if name && after.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return false;
        }
        self.i += part.len();
        true
    }
    fn parameter(&mut self, part: &str) -> Result<String> {
        let start = self.i;
        // One group stands for its content.
        let mut group = false;
        while let Some(c) = self.peek() {
            let at = self.i;
            if c == '{' {
                group = at == start;
                self.argument()?;
            } else if self.matches(part) {
                let text = &self.s[start..at];
                return Ok(if group { text[1..text.len() - 1].to_owned() } else { text.to_owned() });
            } else {
                group = false;
                self.i += 1;
                if c == '\\' {
                    let n = word(self.rest());
                    self.i += n.max(self.peek().map_or(0, char::len_utf8))
                } else {
                    self.i += c.len_utf8() - 1
                }
            }
        }
        Err(bad("missing end of an argument"))
    }
    fn alias(&mut self) -> Result<()> {
        let cs = self.command_name()?;
        self.eat('=');
        let Some(c) = self.next() else { return Err(bad("missing argument")) };
        if c == '\\' {
            let name = self.command_name()?;
            if let Some(d) = self.delimiter_char(&format!("\\{name}")) {
                self.st.delimiters.insert(format!("\\{cs}"), d);
            } else if let Some(user) = self.st.commands.get(&name).cloned() {
                self.define(&cs, user)
            } else if let Some(e) = data::command(&name) {
                self.define(&cs, User::Alias(e, name))
            }
            return Ok(());
        }
        self.i += c.len_utf8();
        match self.delimiter_char(&c.to_string()) {
            Some(d) => {
                self.st.delimiters.insert(format!("\\{cs}"), d);
            }
            None => self.define(&cs, User::Macro(c.into(), 0, None)),
        }
        Ok(())
    }
}
