use super::evaluate::{Eval, Part};
use super::finish::UNBOUND;
use super::{Node, Processor, Rich, Value, list, present, s};
use crate::{Result, citations::east};

/// Whether a name stands for those left out ("and others"). A source may
/// give it as a family name alone.
pub(super) fn truncated(v: &Value) -> bool {
    let name = if v["literal"].is_null() && s(&v["given"]).is_empty() { &v["family"] } else { &v["literal"] };
    matches!(s(name).trim().trim_end_matches('.').to_ascii_lowercase().as_str(), "others" | "et al" | "and others")
}
fn join<'a>(parts: impl IntoIterator<Item = &'a str>, sep: &str) -> String {
    parts.into_iter().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(sep)
}
fn family(v: &Value) -> String {
    let f = s(&v["family"]);
    if f.is_empty() {
        return s(&v["literal"]).into();
    }
    join([s(&v["non-dropping-particle"]), f], " ")
}
pub(super) fn narrative(p: &Processor, data: &Value) -> String {
    let people = list(if present(&data["author"]) { &data["author"] } else { &data["editor"] });
    let Some(first) = people.first() else {
        return String::new();
    };
    let mut name = family(first);
    if people.len() < 2 {
        return name;
    }
    let cjk = name.contains(east);
    let japanese = p.tag.starts_with("ja");
    if people.len() == 2 && !truncated(&people[1]) {
        let and = p.term("and", "", false);
        if cjk {
            name += if japanese { and } else { "、" };
        } else {
            name += &format!(" {and} ");
        }
        name += &family(&people[1]);
    } else if cjk && !japanese {
        name.push('等');
    } else {
        if !cjk {
            name.push(' ');
        }
        name += p.term("et-al", "", false);
    }
    name
}
fn space_initials(given: &str) -> String {
    let mut out = String::new();
    let mut stop = false;
    for c in given.chars() {
        if stop && c.is_uppercase() {
            out.push(' ');
        }
        stop = c == '.';
        out.push(c);
    }
    out
}
fn initials(given: &str, with: &str, initialize: bool, hyphen: bool) -> String {
    let source = space_initials(given);
    let given = source.as_str();
    let mut out = String::new();
    for token in given.split_whitespace() {
        for (i, piece) in token.split('-').enumerate() {
            let Some(first) = piece.chars().next() else {
                continue;
            };
            if i > 0 && hyphen {
                out.truncate(out.trim_end().len());
                out.push('-');
            }
            if (first.is_lowercase() && piece.chars().count() > 1)
                || (!initialize && piece.trim_end_matches('.').chars().count() > 1)
            {
                if !out.is_empty() && !out.ends_with([' ', '-']) {
                    out.push(' ');
                }
                out += piece;
                out.push(' ');
            } else {
                out.extend(first.to_uppercase());
                out += with;
            }
        }
    }
    out.truncate(out.trim_end().len());
    out
}
fn serial(rule: &str, count: usize, inv: bool) -> bool {
    match rule {
        "always" => true,
        "never" => false,
        "after-inverted-name" => inv,
        _ => count > 2,
    }
}
impl<'a> Eval<'a> {
    fn name_value(&self, node: &Node, v: &Value, i: usize) -> Rich {
        let opt = |k: &str| node.attr(k).or_else(|| self.area.attr(k)).or_else(|| self.p.style.root.attr(k));
        if !s(&v["literal"]).is_empty() {
            let mut out = Rich::text(s(&v["literal"]));
            if let Some(family) = node.elements("name-part").find(|n| n.get("name") == "family") {
                self.decorate(&mut out, family);
            }
            return out;
        }
        let mut f = family(v);
        let given = s(&v["given"]);
        let cjk = f.contains(east) && !f.contains(|c: char| c.is_ascii_alphabetic());
        let particle = s(&v["dropping-particle"]);
        let sort = opt("name-as-sort-order");
        let inverted = self.sorting || matches!(sort, Some("all")) || i == 0 && sort == Some("first");
        let mut given = if cjk || self.sorting || opt("initialize-with").is_none() {
            space_initials(given)
        } else {
            initials(
                given,
                opt("initialize-with").unwrap_or(""),
                opt("initialize") != Some("false"),
                opt("initialize-with-hyphen") != Some("false"),
            )
        };
        let short = opt("form") == Some("short") && !self.sorting;
        if short {
            if self.initials && i == 0 && !cjk {
                given = initials(s(&v["given"]), ". ", true, true);
            } else {
                given.clear();
            }
        }
        if !short && !particle.is_empty() {
            if inverted {
                given = join([given.as_str(), particle], " ");
            } else {
                f = join([particle, f.as_str()], " ");
            }
        }
        let mut f = Rich::text(f);
        let mut given = Rich::text(given);
        for part in node.elements("name-part") {
            let text = if part.get("name") == "family" { &mut f } else { &mut given };
            self.decorate(text, part);
        }
        let suffix = s(&v["suffix"]);
        let mut name = if cjk || inverted {
            f.append(given, if cjk { "" } else { opt("sort-separator").unwrap_or(", ") });
            f
        } else {
            given.append(f, " ");
            given
        };
        if !short && !suffix.is_empty() {
            let sep = if inverted {
                opt("sort-separator").unwrap_or(", ")
            } else if v["comma-suffix"] == true {
                ", "
            } else {
                " "
            };
            let suffix = if opt("initialize-with") == Some("") { suffix.trim_end_matches('.') } else { suffix };
            name.append(Rich::text(suffix), sep);
        }
        name
    }
    fn people(&self, node: &Node, container: &Node, people: &[Value]) -> Rich {
        let opt = |k: &str| node.attr(k).or_else(|| self.area.attr(k)).or_else(|| self.p.style.root.attr(k));
        let number = |k: &str| opt(k).and_then(|v| v.parse::<usize>().ok());
        let subsequent = self.position.subsequent && !self.bib;
        let threshold = if subsequent { number("et-al-subsequent-min") } else { None }
            .or_else(|| number("et-al-min"))
            .unwrap_or(usize::MAX);
        let use_first = if subsequent { number("et-al-subsequent-use-first") } else { None }
            .or_else(|| number("et-al-use-first"))
            .unwrap_or(1);
        let children = people.iter().take_while(|v| !truncated(v)).count();
        let show = if people.len() >= threshold && !self.sorting { use_first.min(children) } else { children };
        if opt("form") == Some("count") {
            return Rich::text(children.to_string());
        }
        let rest = show < people.len();
        let delim = node.attr("delimiter").or_else(|| opt("name-delimiter")).unwrap_or(", ");
        let mut out = Rich::default();
        let and = match opt("and") {
            Some("symbol") => "&",
            Some("text") => self.p.term("and", "", false),
            _ => "",
        };
        // Text between the last of `count` names and its conjunction.
        let precedes = |out: &Rich, count: usize| {
            let inverted = matches!(opt("name-as-sort-order"), Some("all" | "first"));
            // The localized CJK conjunction is self-delimiting. For a pair,
            // an explicit serial delimiter still precedes it.
            if and.starts_with(east) {
                if opt("delimiter-precedes-last") == Some("always") && count == 2 && !out.last().is_some_and(east) {
                    delim
                } else {
                    ""
                }
            } else if serial(opt("delimiter-precedes-last").unwrap_or(""), count, inverted) {
                delim
            } else {
                " "
            }
        };
        for (i, person) in people[..show].iter().enumerate() {
            let item = self.name_value(node, person, i);
            if i != 0 && i == show - 1 && !rest && !and.is_empty() && !self.sorting {
                out.literal(precedes(&out, show));
                out.literal(and);
                if !and.ends_with(east) {
                    out.literal(" ");
                }
                out.push(item);
            } else {
                out.append(item, delim);
            }
        }
        if rest && show > 0 {
            if opt("et-al-use-last") == Some("true") && show + 1 < children {
                out.literal(delim);
                out.literal("… ");
                out.push(self.name_value(node, &people[children - 1], children - 1));
            } else {
                let etal = container.child("et-al").or_else(|| self.names_parent?.child("et-al"));
                let key = etal.and_then(|n| n.attr("term")).unwrap_or("et-al");
                let term = if self.layout_language == "en" {
                    self.p.fallback.term(key, "long", false).unwrap_or("")
                } else {
                    self.p.term(key, "", false)
                };
                // A list that its author cut short ("and others") keeps the
                // comma of a last name.
                let authored = people.len() < threshold;
                // It sorts as the name 1.x gives the unnamed authors.
                let term = if authored && self.sorting { "postextetalmark" } else { term };
                let marked = term.strip_suffix('.').filter(|_| authored && !self.bib);
                let mut tail = marked.map_or_else(|| Rich::text(term), |s| Rich::text(format!("{s}{UNBOUND}.")));
                if let Some(n) = etal {
                    self.decorate(&mut tail, n);
                }
                let delim = if authored {
                    let given = if and.is_empty() { delim } else { precedes(&out, show + 1) };
                    match given.trim() {
                        "," => ", ",
                        wide @ ("，" | "、") => wide,
                        _ if show > 1 => ", ",
                        _ if term.starts_with(east) && out.last().is_some_and(east) => "",
                        _ => " ",
                    }
                } else if serial(opt("delimiter-precedes-et-al").unwrap_or(""), show + 1, false) {
                    delim
                } else if term.starts_with(east) {
                    ""
                } else {
                    " "
                };
                out.append(tail, delim);
            }
        }
        self.decorate(&mut out, node);
        out
    }
    pub(super) fn names(&mut self, n: &'a Node, depth: usize) -> Result<Part> {
        let mut out = Rich::default();
        let parent = self.names_parent.unwrap_or(n);
        let blank = Node::default();
        let node = n.child("name").or_else(|| parent.child("name")).unwrap_or(&blank);
        let label = n.child("label").or_else(|| parent.child("label"));
        let before = n.child("name").is_some() && n.kids.first().is_some_and(|k| k.tag == "label");
        for role in n.get("variable").split_whitespace() {
            if self.consumed.contains(role) {
                continue;
            }
            let people = list(&self.data[role]);
            if people.is_empty() {
                continue;
            }
            if people.len() > 10000 {
                return Err(crate::Error::Limit("CSL contributors"));
            }
            let mut v = self.people(node, n, people);
            if let Some(l) = label {
                let plural = match l.get("plural") {
                    "always" => true,
                    "never" => false,
                    _ => people.len() > 1,
                };
                let mut word = Rich::text(self.p.term(role, l.get("form"), plural));
                self.decorate(&mut word, l);
                if before {
                    word.push(v);
                    v = word;
                } else {
                    v.push(word);
                }
            }
            if self.names_parent.is_some() {
                self.consumed.insert(role.to_owned());
            }
            out.append(v, n.attr("delimiter").or_else(|| self.p.style.root.attr("names-delimiter")).unwrap_or(", "));
        }
        if out.is_empty()
            && let Some(sub) = n.child("substitute")
        {
            let saved = self.names_parent.replace(n);
            for k in &sub.kids {
                let candidate = self.node(k, depth + 1)?;
                if !candidate.v.is_empty() || candidate.hit {
                    out = candidate.v;
                    break;
                }
            }
            self.names_parent = saved;
        }
        if !out.is_empty() && self.lead.is_empty() && self.names_parent.is_none() {
            self.lead = out.clone();
            if self.suppress {
                return Ok(Part::variable(Rich::default()));
            }
        }
        Ok(Part::variable(out))
    }
}
