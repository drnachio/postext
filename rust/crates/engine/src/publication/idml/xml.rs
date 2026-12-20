//! XML used by IDML, including its qualified names and processing
//! instructions. No DTD resolution, external paths or network access.
use super::{CancellationToken, Code, Error, Limits, Package, Result, checkpoint};
use indexmap::IndexMap;
use quick_xml::{
    Reader,
    events::{BytesStart, Event},
};
use serde::Serialize;

/// An instruction in the prolog or text, including aid and ACE.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Instruction {
    /// Instruction target.
    pub pi: String,
    /// Trimmed payload.
    pub data: String,
}
/// Ordered XML content. Whitespace within IDML text fields is significant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Node {
    /// Child element.
    Element(Box<Element>),
    /// Processing instruction in the part.
    Instruction(Instruction),
    /// Text with XML character references decoded.
    Text(String),
}
/// A single IDML element. Property values retain their original subtrees.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Element {
    /// Name including any namespace prefix.
    pub name: String,
    /// Attributes in source order.
    pub attrs: IndexMap<String, String>,
    /// Children in logical order.
    pub children: Vec<Node>,
}

impl Element {
    /// Name after the namespace prefix.
    pub fn local(&self) -> &str {
        self.name.split_once(':').map_or(&self.name, |(_, n)| n)
    }
    /// Borrow an attribute as written.
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.get(key).map(String::as_str)
    }
    pub(super) fn nonempty(&self, key: &str) -> Option<&str> {
        self.attr(key).filter(|s| !s.is_empty())
    }
    pub(super) fn numeric_text(&self) -> Option<f64> {
        let value = self.text();
        let value = value.trim();
        if value.is_empty() { Some(0.) } else { value.parse::<f64>().ok().filter(|n| n.is_finite()) }
    }
    pub(super) fn list_numbers(&self) -> Option<Vec<f64>> {
        let values = self.named("ListItem").map(Self::numeric_text).collect::<Option<Vec<_>>>()?;
        (!values.is_empty()).then_some(values)
    }
    /// Read a finite numeric attribute.
    pub fn number(&self, key: &str) -> Option<f64> {
        self.attr(key)?.trim().parse::<f64>().ok().filter(|x| x.is_finite())
    }
    /// Read a whitespace-delimited sequence of finite numbers.
    pub fn numbers(&self, key: &str) -> Option<Vec<f64>> {
        self.attr(key)?.split_whitespace().map(|s| s.parse::<f64>().ok().filter(|x| x.is_finite())).collect()
    }
    /// Read an explicit true or false attribute.
    pub fn boolean(&self, key: &str) -> Option<bool> {
        self.attr(key)?.parse().ok()
    }
    /// Direct child elements in source order.
    pub fn elements(&self) -> impl DoubleEndedIterator<Item = &Self> {
        self.children.iter().filter_map(|n| match n {
            Node::Element(v) => Some(v.as_ref()),
            _ => None,
        })
    }
    // Transfer large attributes and properties to the editable model.
    pub(super) fn into_elements(self) -> impl Iterator<Item = Self> {
        self.children.into_iter().filter_map(|n| if let Node::Element(el) = n { Some(*el) } else { None })
    }
    /// First direct element with this local name.
    pub fn child(&self, key: &str) -> Option<&Self> {
        self.elements().find(|x| x.local() == key)
    }
    /// Direct children with this local name.
    pub fn named<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Self> {
        self.elements().filter(move |x| x.local() == key)
    }
    /// A named child in the element's Properties record.
    pub fn property(&self, key: &str) -> Option<&Self> {
        self.child("Properties")?.child(key)
    }
    /// Descendants in document order, excluding this element.
    pub fn descendants(&self) -> impl Iterator<Item = &Self> {
        let mut pending: Vec<_> = self.elements().rev().collect();
        std::iter::from_fn(move || {
            let next = pending.pop()?;
            pending.extend(next.elements().rev());
            Some(next)
        })
    }
    /// Concatenate text in order, ignoring processing instructions.
    pub fn text(&self) -> String {
        match self.children.as_slice() {
            [] => return String::new(),
            [Node::Text(s)] => return s.clone(),
            _ => {}
        }
        let mut out = String::new();
        let mut stack = vec![self.children.iter()];
        while let Some(it) = stack.last_mut() {
            match it.next() {
                Some(Node::Element(n)) => stack.push(n.children.iter()),
                Some(Node::Text(s)) => out.push_str(s),
                Some(Node::Instruction(_)) => {}
                None => {
                    stack.pop();
                }
            }
        }
        out
    }
}

/// Root and prolog of a decoded member.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Part {
    /// Instructions before the root, excluding the XML declaration.
    pub prolog: Vec<Instruction>,
    /// First element of the part.
    pub root: Element,
}

fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let value = if let Some(s) = name.strip_prefix("#x") {
                if s.len() > 6 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
                    return None;
                }
                u32::from_str_radix(s, 16).ok()?
            } else {
                let s = name.strip_prefix('#')?;
                if s.len() > 7 || !s.bytes().all(|c| c.is_ascii_digit()) {
                    return None;
                }
                s.parse().ok()?
            };
            char::from_u32(value).filter(|c| *c != '\0')
        }
    }
}
fn unescape(raw: &str) -> String {
    let Some((head, tail)) = raw.split_once('&') else { return raw.to_owned() };
    let mut out = String::with_capacity(raw.len());
    out.push_str(head);
    for chunk in tail.split('&') {
        if let Some(i) = chunk.bytes().take(9).position(|b| b == b';')
            && let Some(ch) = entity(&chunk[..i])
        {
            out.push(ch);
            out.push_str(&chunk[i + 1..])
        } else {
            out.push('&');
            out.push_str(chunk)
        }
    }
    out
}

pub(super) struct Budget<'a> {
    pub limits: Limits,
    pub cancel: &'a CancellationToken,
    nodes: usize,
    pub remaining: usize,
}
impl<'a> Budget<'a> {
    pub fn new(limits: Limits, cancel: &'a CancellationToken) -> Self {
        Self { limits, cancel, nodes: limits.max_nodes, remaining: limits.max_total_bytes }
    }
    fn charge(&mut self) -> Result<()> {
        self.nodes = self.nodes.checked_sub(1).ok_or_else(|| Error::new(Code::TooLarge, "XML node budget exceeded"))?;
        Ok(())
    }
    fn element(&mut self, start: BytesStart<'_>) -> Result<Element> {
        self.charge()?;
        let mut element = Element { name: start.name().as_ref().to_owned(), ..Default::default() };
        for field in start.attributes().with_checks(false) {
            self.charge()?;
            let a = field.map_err(|_| Error::new(Code::Malformed, "invalid XML attribute"))?;
            element.attrs.insert(a.key.as_ref().to_owned(), unescape(&a.value));
        }
        Ok(element)
    }
    pub fn part(&mut self, pkg: &Package<'_>, name: &str) -> Result<Option<Part>> {
        let Some(text) = pkg.text_limited(name, self.cancel, self.limits.max_part_bytes, &mut self.remaining)? else {
            return Ok(None);
        };
        self.parse(&text).map(Some).map_err(|e| e.at(name))
    }
    fn parse(&mut self, text: &str) -> Result<Part> {
        checkpoint(self.cancel)?;
        if text.len() > self.limits.max_part_bytes {
            return Err(Error::new(Code::TooLarge, "XML part exceeds budget"));
        }
        let mut reader = Reader::from_str(text);
        // Keep the readable prefix of an interrupted story. An end tag
        // closes through the nearest corresponding open ancestor.
        let config = reader.config_mut();
        config.allow_unmatched_ends = true;
        config.check_end_names = false;
        config.allow_dangling_amp = true;
        let mut stack = vec![Element::default()];
        let mut prolog = Vec::new();
        let mut pending = String::new();
        let mut events = 0;
        loop {
            events += 1;
            if events % 256 == 0 {
                checkpoint(self.cancel)?
            }
            let event = reader.read_event().map_err(|e| Error::new(Code::Malformed, e.to_string()))?;
            match &event {
                Event::Text(t) => {
                    pending.push_str(t);
                    continue;
                }
                Event::GeneralRef(r) => {
                    if let Some(c) = entity(r) {
                        pending.push(c)
                    } else {
                        pending.push('&');
                        pending.push_str(r);
                        pending.push(';')
                    }
                    continue;
                }
                _ => {}
            }
            if !pending.is_empty() {
                let parent = stack.last_mut().unwrap();
                if matches!(parent.local(), "Content" | "Contents" | "Data" | "GrPr" | "MojikumiTable")
                    || !pending.trim().is_empty()
                {
                    self.charge()?;
                    parent.children.push(Node::Text(std::mem::take(&mut pending)));
                } else {
                    pending.clear()
                }
            }
            match event {
                Event::Start(s) => {
                    if stack.len() > self.limits.max_depth.min(256) {
                        return Err(Error::new(Code::Malformed, "XML nesting exceeds limit"));
                    }
                    stack.push(self.element(s)?)
                }
                Event::Empty(s) => stack.last_mut().unwrap().children.push(Node::Element(Box::new(self.element(s)?))),
                Event::End(e) => {
                    if let Some(i) = stack.iter().rposition(|v| v.name == e.name().as_ref()) {
                        close_to(&mut stack, i.max(1))
                    }
                }
                Event::PI(pi) => {
                    self.charge()?;
                    let op = Instruction { pi: pi.target().into(), data: pi.content().trim().into() };
                    if stack.len() == 1 {
                        prolog.push(op)
                    } else {
                        stack.last_mut().unwrap().children.push(Node::Instruction(op))
                    }
                }
                Event::CData(s) => {
                    self.charge()?;
                    stack.last_mut().unwrap().children.push(Node::Text(s.to_string()))
                }
                Event::Eof => break,
                Event::Decl(_) | Event::Comment(_) | Event::DocType(_) | Event::Text(_) | Event::GeneralRef(_) => {}
            }
        }
        close_to(&mut stack, 1);
        let root = stack
            .pop()
            .unwrap()
            .children
            .into_iter()
            .find_map(|v| if let Node::Element(el) = v { Some(*el) } else { None })
            .ok_or_else(|| Error::new(Code::Malformed, "missing XML root"))?;
        Ok(Part { root, prolog })
    }
}
fn close_to(stack: &mut Vec<Element>, length: usize) {
    while stack.len() > length {
        let value = stack.pop().unwrap();
        stack.last_mut().unwrap().children.push(Node::Element(Box::new(value)));
    }
}

impl Package<'_> {
    /// Read a particular XML part, verifying its bytes and preserving text
    /// instructions. For a single call the node budget applies to this part.
    pub fn xml(&self, name: &str, limits: Limits, cancel: &CancellationToken) -> Result<Option<Part>> {
        Budget::new(limits, cancel).part(self, name)
    }
}
