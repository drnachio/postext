//! Labels of equations. Formulas are numbered by the book, so a row has a
//! label only when its source gives one.
use super::{
    parser::{Env, P, bad},
    tree::{Id, Val},
};
use crate::Result;
use std::collections::HashMap;

#[derive(Clone, Default)]
struct Info {
    env: String,
    taggable: bool,
    tag: Option<String>,
    shown: String,
    silent: bool,
    label: String,
}
/// Text before and after a label, and the command that sets it.
pub(super) type Form = [String; 3];
#[derive(Default)]
pub(super) struct Tags {
    now: Info,
    stack: Vec<Info>,
    labels: HashMap<String, (String, String)>,
    known: HashMap<String, (String, String)>,
    /// A reference was read before its label. Read the formula again.
    pub again: bool,
    second: bool,
    pub forms: HashMap<String, Form>,
    pub form: Option<Form>,
}
impl Tags {
    /// The labels found so far, for a second reading.
    pub fn second(self) -> Self {
        let mut known = self.known;
        known.extend(self.labels);
        Self { known, second: true, ..Self::default() }
    }
    pub fn start(&mut self, env: &str, taggable: bool) {
        let info = Info { env: env.into(), taggable, ..Info::default() };
        self.stack.push(std::mem::replace(&mut self.now, info));
    }
    pub fn end(&mut self) {
        self.now = self.stack.pop().unwrap_or_default()
    }
    pub fn clear(&mut self) {
        self.now.tag = None;
        self.now.label.clear();
        self.now.silent = false;
    }
    fn shown(&self, tag: &str) -> String {
        match &self.form {
            Some([l, r, f]) if f.is_empty() => format!("{l}{tag}{r}"),
            Some([l, r, f]) => format!("{l}{f}{{{tag}}}{r}"),
            None => format!("({tag})"),
        }
    }
    pub fn silence(&mut self) {
        self.now.tag = Some(String::new());
        self.now.shown.clear();
        self.now.silent = true;
    }
}
impl P<'_> {
    pub fn set_tag(&mut self) -> Result<()> {
        let now = &self.st.tags.now;
        if !now.taggable && !now.env.is_empty() {
            return Err(bad("label in this environment"));
        }
        if now.tag.as_ref().is_some_and(|t| !t.is_empty()) {
            return Err(bad("two labels"));
        }
        let star = self.star();
        let tag = super::parser::trim(&self.argument()?).to_owned();
        let shown = if star { tag.clone() } else { self.st.tags.shown(&tag) };
        let now = &mut self.st.tags.now;
        (now.tag, now.shown, now.silent) = (Some(tag), shown, false);
        Ok(())
    }
    pub fn set_label(&mut self) -> Result<()> {
        let label = self.argument()?;
        let tags = &mut self.st.tags;
        if label.is_empty() || tags.second {
            return Ok(());
        }
        if !tags.now.label.is_empty() {
            return Err(bad("two reference names"));
        }
        if tags.labels.insert(label.clone(), ("???".into(), String::new())).is_some() {
            return Err(bad("repeated reference name"));
        }
        tags.now.label = label;
        Ok(())
    }
    pub fn reference(&mut self, brackets: bool) -> Result<()> {
        let label = self.argument()?;
        let tags = &mut self.st.tags;
        let found = tags.known.get(&label).or_else(|| tags.labels.get(&label)).cloned();
        if found.is_none() && !tags.second {
            tags.again = true
        }
        let (mut tag, id) = found.unwrap_or_else(|| ("???".into(), String::new()));
        if brackets {
            tag = tags.shown(&tag)
        }
        let body = self.internal(&tag, None, None)?;
        let mut href = String::from("#");
        for b in id.bytes() {
            if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
                href.push(b.into())
            } else {
                href.push_str(&format!("%{b:02X}"))
            }
        }
        let n = self.make("mrow", &[body], &[("href", href.into()), ("class", "MathJax_ref".into())]);
        self.push_node(n)
    }
    /// The label cell of the row that ends here.
    pub fn tag(&mut self) -> Result<Option<Id>> {
        let now = &self.st.tags.now;
        let given = now.tag.as_ref().is_some_and(|t| !t.is_empty());
        if given && now.taggable && !now.silent { self.make_tag().map(Some) } else { Ok(None) }
    }
    fn make_tag(&mut self) -> Result<Id> {
        let tags = &mut self.st.tags;
        let tag = tags.now.tag.clone().unwrap_or_default();
        if !tags.now.label.is_empty() {
            let id = format!("mjx-eqn:{}", tags.now.label.replace(char::is_whitespace, "_"));
            tags.labels.insert(tags.now.label.clone(), (tag, id));
        }
        let text = format!("\\text{{{}}}", tags.now.shown);
        let body = self.with(text, Env::default())?;
        Ok(self.make("mtd", &[body], &[]))
    }
    /// The label of a formula outside every environment.
    pub fn final_tag(&mut self, id: Id) -> Result<Id> {
        let now = &self.st.tags.now;
        if !now.env.is_empty() || now.tag.is_none() {
            return Ok(id);
        }
        let tag = self.make_tag()?;
        Ok(self.tagged(id, tag))
    }
    pub fn tagged(&mut self, id: Id, tag: Id) -> Id {
        let cell = self.make("mtd", &[id], &[]);
        let row = self.make("mlabeledtr", &[tag, cell], &[]);
        let attrs: [(_, Val); 3] =
            [("side", "right".into()), ("minlabelspacing", "0.8em".into()), ("displaystyle", true.into())];
        self.make("mtable", &[row], &attrs)
    }
}
