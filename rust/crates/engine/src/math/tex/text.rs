//! Text boxes. Their commands are fewer, and spaces count.
use super::{
    data,
    items::{Elem, Kind},
    parser::{Env, P, bad},
    tree::{Id, Val},
};
use crate::Result;

const SHARED: [&str; 3] = ["mathsize", "mathcolor", "mathvariant"];

impl P<'_> {
    /// One text box as a node, in a face and at a script level.
    pub fn internal(&mut self, s: &str, level: Option<f64>, face: Option<&'static str>) -> Result<Id> {
        self.text_box(s, Env { variant: face, ..Env::default() }, level)
    }
    fn buffer(&mut self, c: impl AsRef<str>) {
        if let Some(t) = &mut self.text {
            t.buffer.push_str(c.as_ref())
        }
    }
    pub fn save_text(&mut self) {
        let Some(t) = &mut self.text else { return };
        let text = std::mem::take(&mut t.buffer);
        if text.is_empty() {
            return;
        }
        let mut shown = String::new();
        if text.starts_with(char::is_whitespace) {
            shown.push('\u{a0}')
        }
        shown.push_str(text.trim());
        if text.ends_with(char::is_whitespace) && !text.trim().is_empty() {
            shown.push('\u{a0}')
        }
        let face = self.env().variant;
        let n = self.st.tree.token("mtext", shown);
        if let Some(f) = face {
            self.st.tree.attr(n, "mathvariant", f)
        }
        self.add(n)
    }
    // Tokens take the size, the colour and the face around them.
    fn add(&mut self, n: Id) {
        if super::tree::token(self.st.tree.kind(n)) {
            self.dress(n, 3)
        }
        if let Some(t) = &mut self.text {
            t.nodes.push(n)
        }
    }
    fn dress(&mut self, n: Id, count: usize) {
        let env = self.env();
        let values: [Option<Val>; 3] =
            [env.size.map(Val::from), env.ink.clone().map(Val::from), env.variant.map(Val::from)];
        for (key, v) in SHARED.into_iter().zip(values).take(count) {
            if let Some(v) = v.filter(Val::on)
                && self.st.tree.explicit(n, key).is_none()
            {
                self.st.tree.attr(n, key, v)
            }
        }
    }
    pub fn push_text(&mut self, item: Elem) -> Result<()> {
        self.save_text();
        if let Kind::Mml = item.kind {
            for n in item.nodes {
                self.add(n)
            }
        }
        Ok(())
    }
    pub fn text_character(&mut self, c: char) -> Result<()> {
        match c {
            '\\' => {
                let name = self.cs();
                return self.text_command(&name);
            }
            '$' => return self.text_math(false),
            '%' => self.i += self.rest().find('\n').map_or(self.rest().len(), |n| n + 1),
            '^' | '_' => return Err(bad("script outside mathematics")),
            '&' | '#' => return Err(bad("character in the wrong place")),
            '~' | '\u{a0}' => self.buffer("\u{a0}"),
            ' ' | '\t' | '\r' | '\n' => {
                self.buffer(" ");
                self.next();
            }
            '{' => {
                let env = self.env().clone();
                if let Some(t) = &mut self.text {
                    t.envs.push(env)
                }
            }
            '}' => {
                self.save_text();
                let env = self.text.as_mut().and_then(|t| t.envs.pop());
                *self.env_mut() = env.ok_or_else(|| bad("extra closing brace"))?;
            }
            '`' | '\'' => {
                let two = self.peek() == Some(c);
                self.i += usize::from(two);
                self.buffer(match (c, two) {
                    ('`', false) => "‘",
                    ('`', true) => "“",
                    (_, false) => "’",
                    _ => "”",
                })
            }
            _ => self.buffer(c.encode_utf8(&mut [0; 4])),
        }
        Ok(())
    }
    fn text_math(&mut self, bracket: bool) -> Result<()> {
        self.save_text();
        let start = self.i;
        let mut depth = 0;
        loop {
            let c = self.next().ok_or_else(|| bad("mathematics without an end"))?;
            let at = self.i;
            self.i += c.len_utf8();
            let ends = match c {
                '\\' => self.cs() == ")" && bracket,
                '$' => !bracket,
                '{' => {
                    depth += 1;
                    false
                }
                '}' if depth == 0 => return Err(bad("extra closing brace")),
                '}' => {
                    depth -= 1;
                    false
                }
                _ => false,
            };
            if ends && depth == 0 {
                let tex = self.s[start..at].to_owned();
                let mut n = self.sub(tex)?;
                if self.st.tree.kind(n) != "TeXAtom" {
                    n = self.st.tree.node("TeXAtom", &[n])
                }
                let env = self.env();
                if env.size.is_some() || env.ink.is_some() {
                    n = self.st.tree.node("mstyle", &[n]);
                    self.dress(n, 2)
                }
                if let Some(t) = &mut self.text {
                    t.nodes.push(n)
                }
                return Ok(());
            }
        }
    }
    fn text_command(&mut self, name: &str) -> Result<()> {
        if self.st.commands.contains_key(name) {
            return self.command(name);
        }
        let Some(e) = data::in_text(name) else {
            return match data::command(name) {
                None => self.undefined(name),
                // Brackets and arrows that can grow are the same signs here.
                Some(e) if matches!(e.func, "Macro" | "md") => self.call(e, name),
                Some(e) if e.func == "textInsert" => {
                    self.buffer(e.text(0));
                    Ok(())
                }
                _ => Err(bad("mathematics in text")),
            };
        };
        match e.func {
            "Math" => return self.text_math(true),
            "SelfQuote" => self.buffer(name),
            "Insert" => self.buffer(e.text(0)),
            "Accent" => {
                let base = self.parse_argument()?;
                let mark = self.token("mo", e.text(0), &[]);
                self.dress(mark, 3);
                let n = self.make("mover", &[base, mark], &[]);
                self.push_node(n)?
            }
            "Emph" => {
                let env = self.env().clone();
                let face = if env.variant == Some("-tex-mathit") { "normal" } else { "-tex-mathit" };
                let arg = self.argument()?;
                let n = self.text_box(&arg, Env { variant: Some(face), ..env }, None)?;
                self.push_node(n)?
            }
            "SetFont" => {
                self.save_text();
                self.env_mut().variant = Some(e.text(0))
            }
            "SetSize" => {
                self.save_text();
                self.env_mut().size = Some(e.number(0))
            }
            "CheckAutoload" => {
                let e = data::command(name).ok_or_else(|| bad("command in text"))?;
                return self.call(e, name);
            }
            _ => return self.call(e, name),
        }
        Ok(())
    }
}
