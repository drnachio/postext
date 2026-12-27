//! What the rules say to each other on the way down: whether a number is an
//! ordinal, whether the name of a font was said already.

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Said {
    Yes,
    Text(String),
}
type Changes = Vec<(&'static str, Option<Said>)>;

#[derive(Default)]
pub(super) struct Grammar {
    said: Vec<(&'static str, Said)>,
    before: Vec<Changes>,
    /// Said for one node only.
    once: Vec<&'static str>,
}

impl Grammar {
    pub fn is(&self, name: &str) -> bool {
        self.said.iter().any(|(n, _)| *n == name)
    }
    pub fn text(&self, name: &str) -> Option<&str> {
        self.said.iter().find(|(n, _)| *n == name).and_then(|(_, said)| match said {
            Said::Text(text) => Some(text.as_str()),
            Said::Yes => None,
        })
    }
    pub fn all(&self) -> &[(&'static str, Said)] {
        &self.said
    }
    pub fn set(&mut self, name: &'static str, said: Option<Said>) -> Option<Said> {
        let said = said.filter(|s| !matches!(s, Said::Text(text) if text.is_empty()));
        let at = self.said.iter().position(|(n, _)| *n == name);
        match (at, said) {
            (Some(at), Some(said)) => Some(std::mem::replace(&mut self.said[at].1, said)),
            (Some(at), None) => Some(self.said.remove(at).1),
            (None, Some(said)) => {
                self.said.push((name, said));
                None
            }
            (None, None) => None,
        }
    }
    pub fn push(&mut self, changes: Changes) {
        let mut before: Changes = vec![];
        let mut last: Changes = vec![];
        for (name, said) in changes {
            let (name, list) = match name.strip_prefix('?') {
                Some(name) => {
                    self.once.push(name);
                    (name, &mut last)
                }
                None => (name, &mut before),
            };
            let old = self.set(name, said);
            list.push((name, old))
        }
        before.extend(last);
        self.before.push(before)
    }
    pub fn push_once(&mut self) {
        let changes = std::mem::take(&mut self.once).into_iter().map(|name| (name, None)).collect();
        self.push(changes)
    }
    pub fn pop(&mut self) {
        for (name, said) in self.before.pop().unwrap_or_default() {
            self.set(name, said);
        }
    }
    /// As the nodes keep it.
    pub fn state(&self) -> String {
        let mut state = String::new();
        for (name, said) in &self.said {
            if !state.is_empty() {
                state.push(' ')
            }
            state += name;
            if let Said::Text(text) = said {
                state.push(':');
                state += text
            }
        }
        state
    }
}
