//! One `<math>` element as a tree. A tag that closes another one, or that is
//! never closed, leaves it unread: the text shows it as written.
use super::symbols::decode;
use crate::markup::edges::space;
use std::borrow::Cow;

/// Elements within elements. A formula written by a program has some tens.
const DEPTH: usize = 200;

pub(super) enum Child<'a> {
    Text(Cow<'a, str>),
    Element(Element<'a>),
}

#[derive(Default)]
pub(super) struct Element<'a> {
    /// As written, with its prefix.
    name: &'a str,
    attrs: Vec<(&'a str, Cow<'a, str>)>,
    pub children: Vec<Child<'a>>,
}

/// A name without its prefix.
fn local(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, name)| name)
}

impl<'a> Element<'a> {
    pub fn name(&self) -> &'a str {
        local(self.name)
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        // The last of two equal names counts, and the exact name before others.
        let own = self.attrs.iter().rfind(|(key, _)| *key == name);
        let own = own.or_else(|| {
            let (key, _) = self.attrs.iter().find(|(key, _)| local(key) == name)?;
            self.attrs.iter().rfind(|(k, _)| k == key)
        });
        own.map(|(_, value)| &**value)
    }
    /// The value of an attribute that is not empty.
    pub fn set(&self, name: &str) -> Option<&str> {
        self.attr(name).filter(|value| !value.is_empty())
    }
    pub fn elements(&self) -> impl Iterator<Item = &Element<'a>> {
        self.children.iter().filter_map(|c| if let Child::Element(e) = c { Some(e) } else { None })
    }
    pub fn child(&self, index: usize) -> Option<&Element<'a>> {
        self.elements().nth(index)
    }
    /// The text of a token, without the space at its ends.
    pub fn token(&self) -> String {
        self.collapsed(false)
    }
    /// The same with what an element for a picture holds.
    pub fn raw(&self) -> String {
        self.collapsed(true)
    }
    /// The text of the element itself.
    pub fn own_text(&self) -> String {
        self.children.iter().filter_map(|c| if let Child::Text(text) = c { Some(&**text) } else { None }).collect()
    }
    /// The same with the text of its elements, each without its outer space.
    pub fn loose_text(&self) -> String {
        let text = |c: &Child<'_>| match c {
            Child::Text(text) => text.to_string(),
            Child::Element(e) => e.raw(),
        };
        self.children.iter().map(text).collect()
    }
    fn collapsed(&self, pictures: bool) -> String {
        let mut out = String::new();
        for child in &self.children {
            match child {
                Child::Text(text) => out += text,
                Child::Element(e) if !pictures && e.name() == "mglyph" => (),
                Child::Element(e) => out += &e.collapsed(pictures),
            }
        }
        collapse(&out)
    }
}

/// White space of XML, one space inside and none at the ends. A space that
/// does not break is text.
pub(super) fn collapse(text: &str) -> String {
    text.split([' ', '\t', '\n', '\r']).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
}

enum Tag<'a> {
    Open(&'a str, Vec<(&'a str, &'a str)>, bool),
    Close(&'a str),
}

/// The tag that opens `s`, and its length.
fn tag(s: &str) -> Option<(Tag<'_>, usize)> {
    let name = |c: char| space(c) || matches!(c, '<' | '>');
    let skip = |s: &str| s.len() - s.trim_start_matches(space).len();
    if let Some(rest) = s.strip_prefix("</") {
        let end = rest.find(name).filter(|n| *n > 0)?;
        let tail = end + skip(&rest[end..]);
        return rest[tail..].starts_with('>').then_some((Tag::Close(&rest[..end]), tail + 3));
    }
    let end = s[1..].find(|c| name(c) || matches!(c, '/' | '!' | '?')).filter(|n| *n > 0)? + 1;
    let mut attrs = vec![];
    let mut at = end;
    loop {
        let start = at + skip(&s[at..]);
        let rest = &s[start..];
        let closed = rest.starts_with("/>");
        if closed || rest.starts_with('>') {
            return Some((Tag::Open(&s[1..end], attrs, closed), start + 1 + usize::from(closed)));
        }
        let key = rest.find(|c| name(c) || matches!(c, '=' | '/')).filter(|n| *n > 0 && start > at)?;
        let equals = key + skip(&rest[key..]);
        let value = equals + 1 + skip(rest[equals..].strip_prefix('=')?);
        let quote = rest[value..].chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let length = rest[value + 1..].find([quote, '<'])?;
        let stop = value + 1 + length;
        if !rest[stop..].starts_with(quote) {
            return None;
        }
        attrs.push((&rest[..key], &rest[value + 1..stop]));
        at = start + stop + 1;
    }
}

/// Marks that were not found from one place are not after it either.
#[derive(Default)]
struct Absent([bool; 4]);

impl Absent {
    /// Where the mark that begins after `from` ends.
    fn past(&mut self, xml: &str, mark: usize, from: usize) -> Option<usize> {
        let text = ["-->", "]]>", ">", "?>"][mark];
        if self.0[mark] {
            return None;
        }
        let end = xml.get(from..).and_then(|s| s.find(text)).map(|n| from + n + text.len());
        self.0[mark] = end.is_none();
        end
    }
}

/// Read `xml`, whose entities of MathML are characters by now. An error says
/// what is wrong in the words of 1.x.
pub(super) fn tree(xml: &str) -> Result<Element<'_>, String> {
    let mut stack = vec![Element::default()];
    let mut absent = Absent::default();
    let (mut last, mut at) = (0, 0);
    while let Some(i) = xml[at..].find('<').map(|n| at + n) {
        let rest = &xml[i..];
        let mut data = None;
        let mut found = None;
        let end = if rest.starts_with("<!") {
            let comment = if rest.starts_with("<!--") { absent.past(xml, 0, i + 4) } else { None };
            comment.or_else(|| {
                let end = if rest.starts_with("<![CDATA[") { absent.past(xml, 1, i + 9) } else { None };
                data = end.map(|end| &xml[i + 9..end - 3]);
                end.or_else(|| absent.past(xml, 2, i + 2))
            })
        } else if rest.starts_with("<?") {
            absent.past(xml, 3, i + 2)
        } else {
            tag(rest).map(|(tag, length)| {
                found = Some(tag);
                i + length
            })
        };
        let Some(end) = end else {
            at = i + 1;
            continue;
        };
        let depth = stack.len();
        let top = stack.last_mut().expect("the document stays open");
        if last < i {
            top.children.push(Child::Text(decode(&xml[last..i])));
        }
        (last, at) = (end, end);
        match found {
            Some(Tag::Close(name)) => {
                if depth < 2 {
                    return Err(format!("</{name}> closes nothing"));
                }
                if top.name != name {
                    return Err(format!("</{name}> closes <{}>", top.name));
                }
                let done = stack.pop().expect("an element is open");
                stack[depth - 2].children.push(Child::Element(done));
            }
            Some(Tag::Open(name, attrs, closed)) => {
                let attrs = attrs.into_iter().map(|(key, value)| (key, decode(value))).collect();
                let element = Element { name, attrs, children: vec![] };
                if closed {
                    top.children.push(Child::Element(element));
                } else if depth > DEPTH {
                    return Err(format!("<{name}> is nested too deep"));
                } else {
                    stack.push(element);
                }
            }
            None => top.children.extend(data.map(|text| Child::Text(text.into()))),
        }
    }
    if let Some(open) = stack.get(1..).and_then(<[_]>::last) {
        return Err(format!("<{}> is never closed", open.name));
    }
    let root = stack.pop().into_iter().flat_map(|e| e.children);
    let first = root.into_iter().find_map(|c| if let Child::Element(e) = c { Some(e) } else { None });
    first.filter(|e| e.name() == "math").ok_or_else(|| "no <math> element".into())
}
