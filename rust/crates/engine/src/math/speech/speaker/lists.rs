//! Several nodes in a row, with words before each and between them.
use super::super::rules::Part;
use super::super::xml::At;
use super::{Speaker, Take, Words};

impl Speaker<'_> {
    pub(super) fn list(&mut self, part: &'static Part, nodes: Vec<At>, at: At) -> Vec<Words> {
        if nodes.is_empty() {
            return vec![];
        }
        let separator = self.string(&part.separator, at);
        let context = self.string(&part.context, at);
        let parent = self.xml.items[nodes[0]].parent.and_then(|p| self.xml.items[p].parent);
        let mut signs = parent.map_or(vec![], |p| self.xml.group(p, "content").to_vec()).into_iter();
        let mut count = 0;
        let mut list = vec![];
        for (place, node) in nodes.iter().enumerate() {
            let mut said = self.node(*node);
            let Some(first) = said.first_mut() else { continue };
            count += 1;
            let before = match part.before_each {
                Some("CTFnodeCounter") => {
                    let mut fields = context.split('-');
                    let mut field = || fields.next().unwrap_or("");
                    let (name, after, start) = (field(), field(), field());
                    format!("{}{name} {}{after}", if count == 1 { start } else { "" }, count.min(nodes.len()))
                }
                Some("CTFordinalCounter") => {
                    format!("{} {context}", self.language.numbers.numeral(count as f64, self.agreement()))
                }
                Some("CTFwordCounter") => {
                    format!("{} {context}", self.language.numbers.part(count as f64, false, self.agreement()))
                }
                _ => context.clone(),
            };
            first.context.insert_str(0, &before);
            list.append(&mut said);
            if place + 1 == nodes.len() {
                break;
            }
            match part.between {
                Some("CTFcontentIterator") => {
                    if !separator.is_empty() {
                        list.push(self.words(&separator, Take::Translated))
                    }
                    if let Some(sign) = signs.next() {
                        list.extend(self.node(sign))
                    }
                }
                Some("CTFpauseSeparator") => list.push(Words { apart: true, ..self.words("", Take::Plain) }),
                Some("CTFunitMultipliers") => {
                    let times = self.unit_at(nodes[count - 1], true) && self.unit_at(nodes[count], false);
                    let times = if times { self.language.setting("times") } else { "" };
                    list.push(self.words(times, Take::Plain))
                }
                _ => list.push(self.words(&separator, Take::Translated)),
            }
        }
        list
    }
    /// Whether a unit stands at one end of a node.
    fn unit_at(&self, at: At, right: bool) -> bool {
        let mut next = Some(at);
        while let Some(at) = next {
            if self.role(at) == "unit" {
                return true;
            }
            let kids = self.xml.group(at, "children");
            let scripted = matches!(self.xml.items[at].name, "superscript" | "subscript" | "overscore" | "underscore");
            next = if right && !scripted { kids.last() } else { kids.first() }.copied()
        }
        false
    }
    /// Every letter of a text as a node of its own.
    pub(super) fn apart(&mut self, at: At, number: bool) -> Vec<At> {
        let said = self.xml.text(at).into_owned();
        said.chars().map(|c| self.xml.letter(c, number)).collect()
    }
}
