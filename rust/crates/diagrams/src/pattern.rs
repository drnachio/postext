//! The patterns that the diagram languages are read with. They are the ones
//! of the reference parsers, letter for letter, so a line is read the same
//! way in both. A small backtracking matcher covers what they use: classes,
//! groups, lazy repeats, lookahead and references back to a group.
use crate::text::is_space;

#[derive(Clone, Debug)]
enum Set {
    Range(char, char),
    Digit(bool),
    Word(bool),
    Space(bool),
}

#[derive(Clone, Debug)]
enum Node {
    Char(char),
    Any,
    Set(Vec<Set>, bool),
    Start,
    End,
    Edge(bool),
    Group(Box<Node>, Option<usize>),
    Back(usize),
    Look(Box<Node>, bool),
    Many { node: Box<Node>, least: usize, most: usize, lazy: bool },
    Row(Vec<Node>),
    Either(Vec<Node>),
}

#[derive(Debug)]
enum Op {
    Char(char),
    Any,
    Set(Vec<Set>, bool),
    Start,
    End,
    Edge(bool),
    Save(usize),
    Forget(usize, usize),
    Back(usize),
    /// The rest of the look is the program up to its `Done`.
    Look(bool, usize),
    Split(usize, usize),
    Jump(usize),
    Moved(usize),
    Done,
}

/// A compiled pattern.
#[derive(Debug)]
pub(crate) struct Pattern {
    ops: Vec<Op>,
    slots: usize,
    groups: usize,
    fold: bool,
    lines: bool,
}

/// What a pattern found: the whole at 0, then its groups.
#[derive(Clone, Debug)]
pub(crate) struct Found<'t> {
    text: &'t str,
    slots: Vec<Option<usize>>,
}

impl<'t> Found<'t> {
    pub fn get(&self, group: usize) -> Option<&'t str> {
        Some(&self.text[self.slots[group * 2]?..self.slots[group * 2 + 1]?])
    }
    /// The words of a group, empty when it took no part.
    pub fn at(&self, group: usize) -> &'t str {
        self.get(group).unwrap_or_default()
    }
    pub fn start(&self) -> usize {
        self.slots[0].unwrap_or_default()
    }
    pub fn end(&self) -> usize {
        self.slots[1].unwrap_or_default()
    }
}

struct Reader<'a> {
    text: std::iter::Peekable<std::str::Chars<'a>>,
    groups: usize,
}

impl Reader<'_> {
    fn eat(&mut self, c: char) -> bool {
        self.text.next_if_eq(&c).is_some()
    }
    fn number(&mut self) -> Option<usize> {
        let mut n = None;
        while let Some(d) = self.text.peek().and_then(|c| c.to_digit(10)) {
            n = Some(n.unwrap_or(0) * 10 + d as usize);
            self.text.next();
        }
        n
    }
    fn either(&mut self) -> Node {
        let mut ways = vec![self.row()];
        while self.eat('|') {
            ways.push(self.row());
        }
        if ways.len() == 1 { ways.remove(0) } else { Node::Either(ways) }
    }
    fn row(&mut self) -> Node {
        let mut row = Vec::new();
        while self.text.peek().is_some_and(|c| !matches!(c, '|' | ')')) {
            let node = self.atom();
            row.push(self.repeated(node));
        }
        Node::Row(row)
    }
    fn repeated(&mut self, node: Node) -> Node {
        let (least, most) = match self.text.peek() {
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            Some('?') => (0, 1),
            Some('{') => {
                let before = self.text.clone();
                self.text.next();
                let least = self.number();
                let most = if self.eat(',') { Some(self.number().unwrap_or(usize::MAX)) } else { least };
                match (least, most) {
                    (Some(least), Some(most)) if self.text.peek() == Some(&'}') => (least, most),
                    _ => {
                        self.text = before;
                        return node;
                    }
                }
            }
            _ => return node,
        };
        self.text.next();
        let lazy = self.eat('?');
        Node::Many { node: Box::new(node), least, most, lazy }
    }
    fn escaped(&mut self) -> Result<Set, char> {
        let c = self.text.next().expect("an escaped sign");
        Err(match c {
            'd' | 'D' => return Ok(Set::Digit(c == 'd')),
            'w' | 'W' => return Ok(Set::Word(c == 'w')),
            's' | 'S' => return Ok(Set::Space(c == 's')),
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'u' => {
                let hex: String = (0..4).filter_map(|_| self.text.next()).collect();
                u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).expect("a code point")
            }
            c => c,
        })
    }
    fn atom(&mut self) -> Node {
        match self.text.next().expect("a sign") {
            '.' => Node::Any,
            '^' => Node::Start,
            '$' => Node::End,
            '(' => {
                let mut own = None;
                let mut look = None;
                if self.eat('?') {
                    match self.text.next() {
                        Some(':') => {}
                        Some('=') => look = Some(true),
                        Some('!') => look = Some(false),
                        c => panic!("unknown group {c:?}"),
                    }
                } else {
                    self.groups += 1;
                    own = Some(self.groups);
                }
                let node = Box::new(self.either());
                assert!(self.eat(')'), "an open group");
                look.map_or(Node::Group(node.clone(), own), |wanted| Node::Look(node, wanted))
            }
            '[' => {
                let not = self.eat('^');
                let mut sets = Vec::new();
                loop {
                    let first = match self.text.next().expect("an open class") {
                        ']' => break,
                        '\\' => self.escaped(),
                        c => Err(c),
                    };
                    let first = match first {
                        Ok(set) => {
                            sets.push(set);
                            continue;
                        }
                        Err(c) => c,
                    };
                    let mut ahead = self.text.clone();
                    let last = if ahead.next() == Some('-') && ahead.next().is_some_and(|c| c != ']') {
                        self.text.next();
                        match self.text.next().unwrap() {
                            '\\' => self.escaped().expect_err("a range"),
                            c => c,
                        }
                    } else {
                        first
                    };
                    sets.push(Set::Range(first, last));
                }
                Node::Set(sets, not)
            }
            '\\' => match self.text.peek() {
                Some('b' | 'B') => Node::Edge(self.text.next() == Some('b')),
                Some('1'..='9') => Node::Back(self.number().unwrap()),
                _ => self.escaped().map_or_else(Node::Char, |s| Node::Set(vec![s], false)),
            },
            c => Node::Char(c),
        }
    }
}

fn groups(node: &Node, out: &mut Option<(usize, usize)>) {
    match node {
        Node::Group(n, own) => {
            if let Some(i) = own {
                *out = Some(out.map_or((*i, *i), |(a, b)| (a.min(*i), b.max(*i))));
            }
            groups(n, out);
        }
        Node::Look(n, _) | Node::Many { node: n, .. } => groups(n, out),
        Node::Row(all) | Node::Either(all) => all.iter().for_each(|n| groups(n, out)),
        _ => {}
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn folded(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

enum Job {
    Try(usize, usize),
    Restore(usize, Option<usize>),
}

impl Pattern {
    /// `flags` are those of the reference: `i` and `m`. The others change
    /// nothing here.
    pub fn new(source: &str, flags: &str) -> Self {
        let mut reader = Reader { text: source.chars().peekable(), groups: 0 };
        let node = reader.either();
        assert!(reader.text.next().is_none(), "an unopened group in {source}");
        let groups = reader.groups + 1;
        let mut out =
            Self { ops: vec![], slots: groups * 2, groups, fold: flags.contains('i'), lines: flags.contains('m') };
        out.compile(&node);
        out.ops.push(Op::Done);
        out
    }

    fn compile(&mut self, node: &Node) {
        match node {
            Node::Char(c) => self.ops.push(Op::Char(if self.fold { folded(*c) } else { *c })),
            Node::Any => self.ops.push(Op::Any),
            Node::Set(sets, not) => self.ops.push(Op::Set(sets.clone(), *not)),
            Node::Start => self.ops.push(Op::Start),
            Node::End => self.ops.push(Op::End),
            Node::Edge(at) => self.ops.push(Op::Edge(*at)),
            Node::Back(i) => self.ops.push(Op::Back(*i)),
            Node::Group(n, own) => {
                if let Some(i) = own {
                    self.ops.push(Op::Save(i * 2));
                }
                self.compile(n);
                if let Some(i) = own {
                    self.ops.push(Op::Save(i * 2 + 1));
                }
            }
            Node::Look(n, wanted) => {
                let at = self.ops.len();
                self.ops.push(Op::Done);
                self.compile(n);
                self.ops.push(Op::Done);
                self.ops[at] = Op::Look(*wanted, self.ops.len());
            }
            Node::Row(all) => all.iter().for_each(|n| self.compile(n)),
            Node::Either(all) => {
                let mut ends = Vec::new();
                for (i, n) in all.iter().enumerate() {
                    if i + 1 == all.len() {
                        self.compile(n);
                        break;
                    }
                    let split = self.ops.len();
                    self.ops.push(Op::Done);
                    self.compile(n);
                    ends.push(self.ops.len());
                    self.ops.push(Op::Done);
                    self.ops[split] = Op::Split(split + 1, self.ops.len());
                }
                for end in ends {
                    self.ops[end] = Op::Jump(self.ops.len());
                }
            }
            Node::Many { node, least, most, lazy } => {
                let mut inner = None;
                groups(node, &mut inner);
                let forget = inner.map(|(a, b)| (a * 2, b * 2 + 2));
                let once = |p: &mut Self| {
                    if let Some((a, b)) = forget {
                        p.ops.push(Op::Forget(a, b));
                    }
                    p.compile(node);
                };
                (0..*least).for_each(|_| once(self));
                let ways = |a, b| if *lazy { Op::Split(b, a) } else { Op::Split(a, b) };
                if *most == usize::MAX {
                    let mark = self.slots;
                    self.slots += 1;
                    let split = self.ops.len();
                    self.ops.push(Op::Done);
                    self.ops.push(Op::Save(mark));
                    once(self);
                    self.ops.push(Op::Moved(mark));
                    self.ops.push(Op::Jump(split));
                    self.ops[split] = ways(split + 1, self.ops.len());
                } else {
                    let mut splits = Vec::new();
                    for _ in *least..*most {
                        splits.push(self.ops.len());
                        self.ops.push(Op::Done);
                        once(self);
                    }
                    for split in splits {
                        self.ops[split] = ways(split + 1, self.ops.len());
                    }
                }
            }
        }
    }

    fn holds(&self, sets: &[Set], c: char) -> bool {
        sets.iter().any(|s| match s {
            Set::Range(a, b) => {
                (*a..=*b).contains(&c)
                    || self.fold && {
                        let (l, u) = (folded(c), c.to_uppercase().next().unwrap_or(c));
                        (*a..=*b).contains(&l) || (*a..=*b).contains(&u)
                    }
            }
            Set::Digit(yes) => c.is_ascii_digit() == *yes,
            Set::Word(yes) => is_word(c) == *yes,
            Set::Space(yes) => is_space(c) == *yes,
        })
    }

    fn run(&self, text: &str, pc: usize, pos: usize, slots: &mut [Option<usize>]) -> Option<usize> {
        let mut jobs = vec![Job::Try(pc, pos)];
        while let Some(job) = jobs.pop() {
            let (mut pc, mut pos) = match job {
                Job::Try(pc, pos) => (pc, pos),
                Job::Restore(slot, old) => {
                    slots[slot] = old;
                    continue;
                }
            };
            loop {
                let next = || text[pos..].chars().next();
                let before = || text[..pos].chars().next_back();
                let taken = match &self.ops[pc] {
                    Op::Done => return Some(pos),
                    Op::Char(want) => next().filter(|c| c == want || self.fold && folded(*c) == *want),
                    Op::Any => next().filter(|c| !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')),
                    Op::Set(sets, not) => next().filter(|c| self.holds(sets, *c) != *not),
                    op => {
                        let mut to = pc + 1;
                        let passes = match op {
                            Op::Start => pos == 0 || self.lines && before() == Some('\n'),
                            Op::End => pos == text.len() || self.lines && next() == Some('\n'),
                            Op::Edge(at) => (before().is_some_and(is_word) != next().is_some_and(is_word)) == *at,
                            Op::Save(slot) => {
                                jobs.push(Job::Restore(*slot, slots[*slot]));
                                slots[*slot] = Some(pos);
                                true
                            }
                            Op::Forget(a, b) => {
                                for (i, slot) in slots[*a..*b].iter_mut().enumerate() {
                                    if let Some(old) = slot.take() {
                                        jobs.push(Job::Restore(a + i, Some(old)));
                                    }
                                }
                                true
                            }
                            Op::Back(i) => {
                                let said = slots[i * 2].zip(slots[i * 2 + 1]).map_or("", |(a, b)| &text[a..b]);
                                let same = text[pos..].starts_with(said);
                                if same {
                                    pos += said.len();
                                }
                                same
                            }
                            Op::Look(wanted, after) => {
                                let mut own = slots.to_vec();
                                let met = self.run(text, pc + 1, pos, &mut own).is_some();
                                if met && *wanted {
                                    for (slot, value) in own.into_iter().enumerate() {
                                        if slots[slot] != value {
                                            jobs.push(Job::Restore(slot, slots[slot]));
                                            slots[slot] = value;
                                        }
                                    }
                                }
                                to = *after;
                                met == *wanted
                            }
                            Op::Split(a, b) => {
                                jobs.push(Job::Try(*b, pos));
                                to = *a;
                                true
                            }
                            Op::Jump(a) => {
                                to = *a;
                                true
                            }
                            Op::Moved(mark) => slots[*mark] != Some(pos),
                            _ => unreachable!("a sign"),
                        };
                        if !passes {
                            break;
                        }
                        pc = to;
                        continue;
                    }
                };
                let Some(c) = taken else { break };
                pos += c.len_utf8();
                pc += 1;
            }
        }
        None
    }

    /// The first match that starts at byte `from` or later.
    pub fn find_at<'t>(&self, text: &'t str, from: usize) -> Option<Found<'t>> {
        let starts = text.get(from..)?.char_indices().map(|(i, _)| from + i).chain([text.len()]);
        let single = !self.lines && matches!(self.ops[0], Op::Start);
        let mut slots = vec![None; self.slots];
        for start in starts {
            if single && start > 0 {
                return None;
            }
            slots.fill(None);
            if let Some(end) = self.run(text, 0, start, &mut slots) {
                slots[0] = Some(start);
                slots[1] = Some(end);
                slots.truncate(self.groups * 2);
                return Some(Found { text, slots });
            }
        }
        None
    }
    /// The first match, as `exec` gives it.
    pub fn find<'t>(&self, text: &'t str) -> Option<Found<'t>> {
        self.find_at(text, 0)
    }
    pub fn test(&self, text: &str) -> bool {
        self.find(text).is_some()
    }
    /// Every match, one after another, as `matchAll` gives them.
    pub fn all<'t>(&self, text: &'t str) -> Vec<Found<'t>> {
        let mut out = Vec::new();
        let mut from = 0;
        while let Some(found) = self.find_at(text, from) {
            from = found.end();
            if found.end() == found.start() {
                from += text[from..].chars().next().map_or(1, char::len_utf8);
            }
            out.push(found);
        }
        out
    }
    /// Every match written anew.
    pub fn replace(&self, text: &str, mut with: impl FnMut(&Found<'_>) -> String) -> String {
        let mut out = String::with_capacity(text.len());
        let mut last = 0;
        for found in self.all(text) {
            out.push_str(&text[last..found.start()]);
            out.push_str(&with(&found));
            last = found.end();
        }
        out + &text[last..]
    }
    /// The first match written anew, as a pattern without `g` does.
    pub fn replace_first(&self, text: &str, with: &str) -> String {
        match self.find(text) {
            Some(f) => format!("{}{with}{}", &text[..f.start()], &text[f.end()..]),
            None => text.to_owned(),
        }
    }
    /// The text between matches. A pattern with groups is not split on.
    pub fn split<'t>(&self, text: &'t str) -> Vec<&'t str> {
        let mut out = Vec::new();
        let mut last = 0;
        if text.is_empty() {
            return if self.test(text) { out } else { vec![text] };
        }
        for found in self.all(text) {
            let empty = found.end() == found.start();
            if empty && (found.start() == last || found.start() == text.len()) {
                continue;
            }
            out.push(&text[last..found.start()]);
            last = found.end();
        }
        out.push(&text[last..]);
        out
    }
}

/// A pattern compiled once: `re!(r"^a+$")`, `re!("^a", "i")`.
macro_rules! re {
    ($source:expr) => {
        $crate::pattern::re!($source, "")
    };
    ($source:expr, $flags:expr) => {{
        static PATTERN: std::sync::LazyLock<$crate::pattern::Pattern> =
            std::sync::LazyLock::new(|| $crate::pattern::Pattern::new($source, $flags));
        &*PATTERN
    }};
}
pub(crate) use re;

#[cfg(test)]
mod tests {
    #[test]
    fn follows_the_reference_rules() {
        let m = re!(r"^([<ox])?(?:(-{2,})|(={2,})|-(\.+)-|(~{3,}))([>ox](?=[\s|]|$)|>)?").find("--> B").unwrap();
        assert_eq!((m.at(0), m.get(1), m.at(2), m.get(3), m.at(6)), ("-->", None, "--", None, ">"));
        assert_eq!(re!(r"[,;](?![^(]*\))").split("a,b;rgb(1,2),c"), ["a", "b", "rgb(1,2)", "c"]);
        assert_eq!(re!(r"^(--|\.\.)(.*?)(\1)?$").find("--x--").unwrap().get(3), Some("--"));
        assert_eq!(re!(r"\s+").replace("a \u{feff} b", |_| " ".into()), "a b");
        assert_eq!(re!("(?:(a)|b)*").find("ab").unwrap().get(1), None);
        assert_eq!(re!("(a*)*").find("b").unwrap().at(0), "");
        assert_eq!(re!(r"\bmañ[A-Z]na\b", "i").find("x MAÑANA").unwrap().start(), 2);
        assert_eq!(re!(r"a{2,3}?").find("aaaa").unwrap().at(0), "aa");
        assert_eq!(re!("^b$", "m").all("b\nc\nb").len(), 2);
        assert_eq!(re!("").split("abc"), ["a", "b", "c"]);
    }
}
