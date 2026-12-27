//! A PDF file in memory, read only as far as its first page needs.
//!
//! The table of the file is believed if every offset leads to its object.
//! Otherwise the file is read from start to end for its objects, as other
//! readers do. Cycles end at a value that is still being read, and all the
//! work comes out of one budget.
use super::{
    filters,
    object::{Dict, Lexer, Object, Stream, Token, space},
};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet, HashMap},
    rc::Rc,
    sync::Arc,
};

/// Bytes that the streams of one file may give, or that a search may pass.
const BUDGET: usize = if cfg!(test) { 32 << 20 } else { 512 << 20 };
/// Entries of the table of one file.
const OBJECTS: usize = 1_000_000;
/// What a byte of an object costs. Its values take more room than its text.
const PRICE: usize = 8;
/// Objects that need another one to be read.
const NESTED: usize = 16;

/// Why a page cannot be placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fault {
    Encrypted,
    Unreadable(&'static str),
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Encrypted => "it is encrypted",
            Self::Unreadable(reason) => reason,
        })
    }
}

#[derive(Clone, Copy, Debug)]
enum Entry {
    Free,
    At(usize),
    /// A place in a stream of objects.
    In(u32, usize),
}
/// The objects of a stream: their numbers and where each starts.
struct Packed {
    data: Vec<u8>,
    list: Vec<(u32, usize)>,
}

pub(super) struct Source<'a> {
    data: &'a [u8],
    entries: BTreeMap<u32, Entry>,
    trailer: Dict,
    cache: RefCell<HashMap<u32, Object>>,
    packed: RefCell<HashMap<u32, Option<Rc<Packed>>>>,
    loading: RefCell<Vec<u32>>,
    left: Cell<usize>,
}

/// The page to place.
pub(super) struct Leaf {
    pub dict: Arc<Dict>,
    /// With what the page inherits.
    pub resources: Object,
    /// The part that a reader shows, as left, bottom, right and top.
    pub area: [f64; 4],
    /// Quarter turns clockwise.
    pub turns: u8,
}

impl<'a> Source<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<(Self, Leaf), Fault> {
        let head = bytes.len().min(1024);
        let start = bytes[..head].windows(5).position(|w| w == b"%PDF-").ok_or(Fault::Unreadable("it is not a PDF"))?;
        let mut source = Self::empty(&bytes[start..]);
        if source.table().is_some() && source.sound() {
            match source.leaf() {
                Err(Fault::Unreadable(_)) => (),
                done => return done.map(|leaf| (source, leaf)),
            }
        }
        source = Self::empty(&bytes[start..]);
        source.search().ok_or(Fault::Unreadable("its objects cannot be read"))?;
        source.leaf().map(|leaf| (source, leaf))
    }
    fn empty(data: &'a [u8]) -> Self {
        Self {
            data,
            entries: BTreeMap::new(),
            trailer: Dict::new(),
            cache: RefCell::default(),
            packed: RefCell::default(),
            loading: RefCell::default(),
            left: Cell::new(BUDGET),
        }
    }
    pub fn left(&self) -> usize {
        self.left.get()
    }
    /// Once something costs too much, nothing is left for the rest.
    pub fn spend(&self, n: usize) -> Option<()> {
        let left = self.left.get().checked_sub(n);
        self.left.set(left.unwrap_or(0));
        left.map(|_| ())
    }
    fn parse(&self, lexer: &mut Lexer<'_>) -> Option<Object> {
        (self.left() > 0).then_some(())?;
        let from = lexer.at;
        let object = lexer.object();
        self.spend((lexer.at - from) * PRICE)?;
        object
    }
    pub fn raw(&self, s: &Stream) -> &'a [u8] {
        &self.data[s.at.clone()]
    }

    /// The tables of the file, the newest first.
    fn table(&mut self) -> Option<()> {
        let tail = self.data.len().saturating_sub(2048);
        let at = tail + self.data[tail..].windows(9).rposition(|w| w == b"startxref")?;
        let mut lexer = Lexer::new(self.data, at + 9);
        let mut next = vec![lexer.object()?.int()?];
        let mut seen = BTreeSet::new();
        while let Some(at) = next.pop() {
            let at = usize::try_from(at).ok().filter(|at| *at < self.data.len())?;
            if !seen.insert(at) || seen.len() > 4096 {
                continue;
            }
            let mut lexer = Lexer::new(self.data, at);
            let trailer = if self.data[at..].trim_ascii_start().starts_with(b"xref") {
                lexer.token();
                self.classic(&mut lexer)?
            } else {
                lexer.header()?;
                let Object::Stream(s) = self.body(&mut lexer, true)? else { return None };
                self.compact(&s)?;
                s.dict.clone()
            };
            let link = |key: &str| trailer.get(key.as_bytes()).and_then(Object::int);
            next.extend(link("Prev"));
            next.extend(link("XRefStm"));
            for (key, value) in trailer.iter() {
                self.trailer.entry(key.clone()).or_insert_with(|| value.clone());
            }
        }
        Some(())
    }
    fn enter(&mut self, id: u32, entry: Entry) -> Option<()> {
        self.spend(PRICE)?;
        // The second half of a hybrid file fills what the first calls free.
        let old = self.entries.entry(id).or_insert(entry);
        if matches!(old, Entry::Free) {
            *old = entry;
        }
        (self.entries.len() <= OBJECTS).then_some(())
    }
    fn classic(&mut self, lexer: &mut Lexer<'a>) -> Option<Arc<Dict>> {
        loop {
            let first = match lexer.token()? {
                Token::Word(b"trailer") => return lexer.object()?.dict().cloned(),
                Token::Value(first) => u32::try_from(first.int()?).ok()?,
                _ => return None,
            };
            let Token::Value(count) = lexer.token()? else { return None };
            for n in 0..u32::try_from(count.int()?).ok()? {
                let (Token::Value(at), Token::Value(_), Token::Word(kind)) =
                    (lexer.token()?, lexer.token()?, lexer.token()?)
                else {
                    return None;
                };
                let entry = if kind == b"n" { Entry::At(usize::try_from(at.int()?).ok()?) } else { Entry::Free };
                self.enter(first.checked_add(n)?, entry)?;
            }
        }
    }
    fn compact(&mut self, s: &Stream) -> Option<()> {
        let ints = |key: &str| {
            let list = s.dict.get(key.as_bytes())?.array()?;
            list.iter().map(|n| n.int().and_then(|n| usize::try_from(n).ok())).collect::<Option<Vec<_>>>()
        };
        let widths = ints("W")?;
        let &[a, b, c] = widths.as_slice() else { return None };
        if a > 8 || b > 8 || c > 8 || a + b + c == 0 {
            return None;
        }
        let data = filters::bytes(self, s)?;
        let mut rows = data.chunks_exact(a + b + c);
        let whole = || vec![0, s.dict.get(&b"Size"[..]).and_then(Object::int).unwrap_or(0).max(0) as usize];
        for range in ints("Index").unwrap_or_else(whole).as_chunks::<2>().0 {
            for n in 0..range[1] {
                let Some(row) = rows.next() else { return Some(()) };
                let int = |r: &[u8]| r.iter().fold(0u64, |v, b| v << 8 | u64::from(*b)) as usize;
                let (kind, two, three) = (int(&row[..a]), int(&row[a..a + b]), int(&row[a + b..]));
                let entry = match if a == 0 { 1 } else { kind } {
                    1 => Entry::At(two),
                    2 => Entry::In(u32::try_from(two).ok()?, three),
                    _ => Entry::Free,
                };
                self.enter(u32::try_from(range[0].checked_add(n)?).ok()?, entry)?;
            }
        }
        Some(())
    }
    /// Whether every offset leads to its object.
    fn sound(&self) -> bool {
        self.entries.iter().all(|(&id, entry)| match *entry {
            Entry::At(at) => at < self.data.len() && Lexer::new(self.data, at).header() == Some(id),
            _ => true,
        })
    }

    /// Find the objects without a table. The last one of a number counts.
    fn search(&mut self) -> Option<()> {
        let data = self.data;
        let mut trailers = vec![];
        let word = |at: usize, w: &[u8]| data[at..].starts_with(w);
        for at in 1..data.len() {
            if data[at] == b'o' && word(at, b"obj") && (space(data[at - 1]) || data[at - 1].is_ascii_digit()) {
                if let Some((id, start)) = self.heading(at) {
                    self.entries.insert(id, Entry::At(start));
                    if self.entries.len() > OBJECTS {
                        return None;
                    }
                }
            } else if data[at] == b't' && word(at, b"trailer") {
                trailers.push(at + 7);
            }
        }
        let mut root = None;
        // In the order of the file, where an update comes after what it
        // replaces.
        let place = |(&id, entry): (&u32, &Entry)| if let Entry::At(at) = entry { Some((*at, id)) } else { None };
        let mut order = self.entries.iter().filter_map(place).collect::<Vec<_>>();
        order.sort_unstable();
        for (at, id) in order {
            (self.left() > 0).then_some(())?;
            let mut lexer = Lexer::new(data, at);
            lexer.header();
            // Read apart, for the table has not all of its entries yet.
            let Some(object) = self.body(&mut lexer, false) else { continue };
            let kind = object.dict().and_then(|d| d.get(&b"Type"[..]));
            let is = |name| kind.is_some_and(|k| k.is(name));
            if is("Catalog") {
                root = Some(id);
            }
            let Object::Stream(s) = &object else { continue };
            if is("XRef") {
                self.trailer.extend(s.dict.iter().map(|(k, v)| (k.clone(), v.clone())));
            } else if is("ObjStm")
                && let Some(packed) = self.unpack(s)
            {
                for (n, &(inner, _)) in packed.list.iter().enumerate() {
                    if !matches!(self.entries.get(&inner), Some(Entry::At(own)) if *own > at) {
                        self.entries.insert(inner, Entry::In(id, n));
                    }
                }
                if self.entries.len() > OBJECTS {
                    return None;
                }
            }
        }
        for at in trailers.into_iter().rev().take(64).rev() {
            if let Some(Object::Dict(d)) = Lexer::new(data, at).object() {
                self.trailer.extend(d.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
        }
        // What was read on the way did not know every object.
        self.cache.borrow_mut().clear();
        self.packed.borrow_mut().clear();
        if self.trailer.get(&b"Root"[..]).is_none_or(|r| self.resolve(r).dict().is_none()) {
            let root = root.or_else(|| {
                let is = |o: Object| o.dict().and_then(|d| d.get(&b"Type"[..])).is_some_and(|k| k.is("Catalog"));
                self.entries.keys().copied().find(|&id| is(self.get(id)))
            })?;
            self.trailer.insert(b"Root".to_vec(), Object::Ref(root));
        }
        Some(())
    }
    /// The number of an object whose `obj` is here, and where it starts.
    fn heading(&self, at: usize) -> Option<(u32, usize)> {
        let back = |mut end: usize| {
            while end > 0 && space(self.data[end - 1]) {
                end -= 1;
            }
            let digits = self.data[..end].iter().rev().take(11).take_while(|b| b.is_ascii_digit()).count();
            (digits > 0).then_some((end - digits, end))
        };
        let (second, _) = back(at)?;
        let (first, end) = back(second)?;
        (end < second).then_some(())?;
        Some((std::str::from_utf8(&self.data[first..end]).ok()?.parse().ok()?, first))
    }

    /// The value of an object, after its number. Without `table`, a length
    /// that is another object is not asked for.
    fn body(&self, lexer: &mut Lexer<'a>, table: bool) -> Option<Object> {
        let object = self.parse(lexer)?;
        let Object::Dict(dict) = &object else { return Some(object) };
        let mut after = Lexer::new(lexer.data, lexer.at);
        after.blanks();
        if !self.data[after.at..].starts_with(b"stream") {
            return Some(object);
        }
        let mut start = after.at + 6;
        start += match self.data.get(start..) {
            Some([b'\r', b'\n', ..]) => 2,
            Some([b'\r' | b'\n', ..]) => 1,
            _ => 0,
        };
        let length = dict.get(&b"Length"[..]).filter(|n| table || matches!(n, Object::Int(_)));
        let length = length.and_then(|n| self.resolve(n).int()).and_then(|n| usize::try_from(n).ok());
        let ends = |end: &usize| {
            let rest = self.data.get(*end..);
            rest.is_some_and(|r| r[..r.len().min(16)].trim_ascii_start().starts_with(b"endstream"))
        };
        let end = match length.and_then(|n| start.checked_add(n)).filter(ends) {
            Some(end) => end,
            None => {
                let rest = &self.data[start..];
                let found = rest.windows(9).position(|w| w == b"endstream");
                self.spend(found.unwrap_or(rest.len()))?;
                // The line end before the word is not data.
                let part = &rest[..found?];
                let part = part.strip_suffix(b"\n").unwrap_or(part);
                start + part.strip_suffix(b"\r").unwrap_or(part).len()
            }
        };
        Some(Object::Stream(Arc::new(Stream { dict: dict.clone(), at: start..end })))
    }
    fn unpack(&self, s: &Stream) -> Option<Packed> {
        let field = |key: &str| usize::try_from(self.resolve(s.dict.get(key.as_bytes())?).int()?).ok();
        let (count, first) = (field("N")?, field("First")?);
        let data = filters::bytes(self, s)?;
        let mut lexer = Lexer::new(&data, 0);
        let mut list = vec![];
        for _ in 0..count.min(OBJECTS) {
            let (Some(Token::Value(id)), Some(Token::Value(at))) = (lexer.token(), lexer.token()) else { break };
            let at = usize::try_from(at.int()?).ok()?.checked_add(first)?;
            list.push((u32::try_from(id.int()?).ok()?, at));
        }
        Some(Packed { data, list })
    }
    fn read(&self, id: u32) -> Option<Object> {
        match *self.entries.get(&id)? {
            Entry::Free => None,
            Entry::At(at) => {
                let mut lexer = Lexer::new(self.data, at);
                (lexer.header()? == id).then_some(())?;
                self.body(&mut lexer, true)
            }
            Entry::In(holder, index) => {
                let known = self.packed.borrow().get(&holder).cloned();
                let packed = known.unwrap_or_else(|| {
                    let direct = matches!(self.entries.get(&holder), Some(Entry::At(_)));
                    let packed = match direct.then(|| self.get(holder)) {
                        Some(Object::Stream(s)) => self.unpack(&s).map(Rc::new),
                        _ => None,
                    };
                    self.packed.borrow_mut().insert(holder, packed.clone());
                    packed
                })?;
                let place = packed.list.get(index).filter(|p| p.0 == id);
                let &(_, at) = place.or_else(|| packed.list.iter().find(|p| p.0 == id))?;
                self.parse(&mut Lexer::new(&packed.data, at.min(packed.data.len())))
            }
        }
    }
    pub fn get(&self, id: u32) -> Object {
        if let Some(o) = self.cache.borrow().get(&id) {
            return o.clone();
        }
        {
            let mut loading = self.loading.borrow_mut();
            if loading.contains(&id) || loading.len() >= NESTED {
                return Object::Null;
            }
            loading.push(id);
        }
        let object = self.read(id).unwrap_or(Object::Null);
        self.loading.borrow_mut().pop();
        self.cache.borrow_mut().insert(id, object.clone());
        object
    }
    /// The value itself, however many references lead to it.
    pub fn resolve(&self, o: &Object) -> Object {
        let mut o = o.clone();
        for _ in 0..NESTED {
            let Object::Ref(id) = o else { return o };
            o = self.get(id);
        }
        Object::Null
    }
    pub fn entry(&self, d: &Dict, key: &str) -> Object {
        d.get(key.as_bytes()).map_or(Object::Null, |v| self.resolve(v))
    }
    pub fn catalog(&self) -> Object {
        self.entry(&self.trailer, "Root")
    }

    fn leaf(&self) -> Result<Leaf, Fault> {
        if self.trailer.contains_key(&b"Encrypt"[..]) {
            return Err(Fault::Encrypted);
        }
        let none = Fault::Unreadable("it has no page");
        let catalog = self.catalog();
        let root = catalog.dict().map(|c| self.entry(c, "Pages")).ok_or(none)?;
        let mut seen = BTreeSet::new();
        let mut path = vec![];
        self.first(&root, &mut path, &mut seen).ok_or(none)?;
        let page = path.last().expect("the page").clone();
        // The nearest one that says it.
        let inherited = |key: &str| path.iter().rev().map(|d| self.entry(d, key)).find(|o| !matches!(o, Object::Null));
        let area = |key: &str| {
            let list = inherited(key)?;
            let n = list.array()?.iter().map(|n| self.resolve(n).number()).collect::<Option<Vec<_>>>()?;
            let &[a, b, c, d] = n.as_slice() else { return None };
            let sane = n.iter().all(|n| n.abs() < 1e7);
            Some([a.min(c), b.min(d), a.max(c), b.max(d)]).filter(|r| sane && r[2] - r[0] > 1e-3 && r[3] - r[1] > 1e-3)
        };
        let mut shown = area("MediaBox").ok_or(Fault::Unreadable("its page has no size"))?;
        if let Some(crop) = area("CropBox") {
            let part = [shown[0].max(crop[0]), shown[1].max(crop[1]), shown[2].min(crop[2]), shown[3].min(crop[3])];
            if part[2] - part[0] > 1e-3 && part[3] - part[1] > 1e-3 {
                shown = part;
            }
        }
        let turn = inherited("Rotate").and_then(|o| o.int()).unwrap_or(0).rem_euclid(360);
        // The name keeps the resources one object, however often it is used.
        let mut named = path.iter().rev().filter_map(|d| d.get(&b"Resources"[..]));
        let named = named.find(|o| !matches!(self.resolve(o), Object::Null)).cloned();
        Ok(Leaf { dict: page, resources: named.unwrap_or(Object::Null), area: shown, turns: (turn / 90) as u8 })
    }
    /// The first leaf of the tree, with the nodes above it.
    fn first(&self, node: &Object, path: &mut Vec<Arc<Dict>>, seen: &mut BTreeSet<usize>) -> Option<()> {
        let dict = node.dict()?;
        if path.len() >= 64 || seen.len() > 100_000 || !seen.insert(Arc::as_ptr(dict) as usize) {
            return None;
        }
        path.push(dict.clone());
        let (kids, kind) = (self.entry(dict, "Kids"), self.entry(dict, "Type"));
        let Some(kids) = kids.array().filter(|_| !kind.is("Page")) else {
            if kind.is("Pages") || kind.is("Catalog") {
                path.pop();
                return None;
            }
            return Some(());
        };
        for kid in kids {
            if self.first(&self.resolve(kid), path, seen).is_some() {
                return Some(());
            }
        }
        path.pop();
        None
    }
}

#[cfg(test)]
#[path = "source_tests.rs"]
mod tests;
